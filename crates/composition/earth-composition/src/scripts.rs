//! One scripting port over the scripting adapters of this build: each
//! script runs on the adapter for the language it is written in.
//!
//! A scenario does not say what language its script is in, and need not:
//! a WebAssembly module in the text format begins `(module`, and nothing
//! else does. Everything else is taken for Rhai, which the desktop and
//! the server have and a browser tab has not, because the Rhai adapter
//! runs scripts on a thread of its own.

use ow_port_script::{
    ScriptCapabilities, ScriptError, ScriptHandle, ScriptHost, ScriptPort, ScriptValue,
};
use std::collections::BTreeMap;

/// Which adapter a script went to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Language {
    #[cfg(not(target_arch = "wasm32"))]
    Rhai,
    Wasm,
}

/// True when a script's source is a WebAssembly module in the text
/// format: `(module` after any white space and comments.
pub fn is_webassembly_text(source: &str) -> bool {
    let mut rest = source.trim_start();
    loop {
        if let Some(after) = rest.strip_prefix(";;") {
            rest = after.split_once('\n').map_or("", |(_, rest)| rest);
        } else if let Some(after) = rest.strip_prefix("(;") {
            rest = after.split_once(";)").map_or("", |(_, rest)| rest);
        } else {
            return rest.starts_with("(module");
        }
        rest = rest.trim_start();
    }
}

/// The scripting adapters of this build behind one port.
#[derive(Debug, Default)]
pub struct Scripts {
    #[cfg(not(target_arch = "wasm32"))]
    rhai: earth_script_rhai::RhaiScript,
    wasm: earth_script_wasm::WasmScript,
    next: u64,
    /// Where each script went, and the handle that adapter knows it by.
    loaded: BTreeMap<ScriptHandle, (Language, ScriptHandle)>,
}

impl Scripts {
    /// The adapters with no scripts loaded.
    pub fn new() -> Self {
        Self::default()
    }

    fn adapter(&mut self, language: Language) -> &mut dyn ScriptPort {
        match language {
            #[cfg(not(target_arch = "wasm32"))]
            Language::Rhai => &mut self.rhai,
            Language::Wasm => &mut self.wasm,
        }
    }

    fn adapter_ref(&self, language: Language) -> &dyn ScriptPort {
        match language {
            #[cfg(not(target_arch = "wasm32"))]
            Language::Rhai => &self.rhai,
            Language::Wasm => &self.wasm,
        }
    }
}

impl ScriptPort for Scripts {
    fn capabilities(&self) -> ScriptCapabilities {
        let wasm = self.wasm.capabilities();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let rhai = self.rhai.capabilities();
            ScriptCapabilities {
                adapter_name: format!("{} and {}", rhai.adapter_name, wasm.adapter_name),
                language: format!("{} or {}", rhai.language, wasm.language),
                executes: true,
            }
        }
        #[cfg(target_arch = "wasm32")]
        wasm
    }

    fn load(&mut self, name: &str, source: &str) -> Result<ScriptHandle, ScriptError> {
        let language = if is_webassembly_text(source) {
            Language::Wasm
        } else {
            #[cfg(not(target_arch = "wasm32"))]
            {
                Language::Rhai
            }
            #[cfg(target_arch = "wasm32")]
            {
                return Err(ScriptError::Compile(format!(
                    "{name}: a browser tab runs scripts written in WebAssembly text only"
                )));
            }
        };
        let theirs = self.adapter(language).load(name, source)?;
        self.next += 1;
        let handle = ScriptHandle(self.next);
        self.loaded.insert(handle, (language, theirs));
        Ok(handle)
    }

    fn unload(&mut self, script: ScriptHandle) -> Result<(), ScriptError> {
        let (language, theirs) = self
            .loaded
            .remove(&script)
            .ok_or(ScriptError::UnknownScript(script))?;
        self.adapter(language).unload(theirs)
    }

    fn has_function(&self, script: ScriptHandle, function: &str) -> bool {
        self.loaded.get(&script).is_some_and(|(language, theirs)| {
            self.adapter_ref(*language).has_function(*theirs, function)
        })
    }

    fn call(
        &mut self,
        script: ScriptHandle,
        function: &str,
        arguments: &[ScriptValue],
        host: &mut dyn ScriptHost,
        operation_budget: u64,
    ) -> Result<ScriptValue, ScriptError> {
        let (language, theirs) = *self
            .loaded
            .get(&script)
            .ok_or(ScriptError::UnknownScript(script))?;
        self.adapter(language)
            .call(theirs, function, arguments, host, operation_budget)
            .map_err(|error| match error {
                // The caller knows the script by its own handle.
                ScriptError::UnknownScript(_) => ScriptError::UnknownScript(script),
                other => other,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoHost;

    impl ScriptHost for NoHost {
        fn call_host(&mut self, function: &str, _: &[ScriptValue]) -> Result<ScriptValue, String> {
            Err(format!("no host function named {function}"))
        }
    }

    const IN_WEBASSEMBLY: &str = r#"
        ;; Seven, the long way round.
        (; and a comment
           over two lines ;)
        (module
          (import "ow" "int" (func $int (param i64) (result i32)))
          (func (export "seven") (result i32) (call $int (i64.const 7))))
    "#;

    #[test]
    fn a_script_is_known_by_how_it_begins() {
        assert!(is_webassembly_text(IN_WEBASSEMBLY));
        assert!(is_webassembly_text("(module)"));
        assert!(!is_webassembly_text("fn seven() { 7 }"));
        assert!(!is_webassembly_text("// (module\nfn seven() { 7 }"));
        assert!(!is_webassembly_text(";; only a comment"));
        assert!(!is_webassembly_text(""));
    }

    #[test]
    fn each_script_runs_on_the_adapter_for_its_language() {
        let mut scripts = Scripts::new();
        ow_conformance::check_script(&mut scripts)
            .into_result()
            .unwrap();
        let wasm = scripts.load("wasm", IN_WEBASSEMBLY).unwrap();
        let rhai = scripts.load("rhai", "fn seven() { 7 }").unwrap();
        assert_ne!(wasm, rhai);
        for script in [wasm, rhai] {
            assert!(scripts.has_function(script, "seven"));
            assert_eq!(
                scripts.call(script, "seven", &[], &mut NoHost, 1_000),
                Ok(ScriptValue::Int(7))
            );
        }
        scripts.unload(wasm).unwrap();
        assert_eq!(
            scripts.call(wasm, "seven", &[], &mut NoHost, 1_000),
            Err(ScriptError::UnknownScript(wasm))
        );
        assert_eq!(
            scripts.call(rhai, "seven", &[], &mut NoHost, 1_000),
            Ok(ScriptValue::Int(7))
        );
        assert!(matches!(
            scripts.load("broken", "(module (func"),
            Err(ScriptError::Compile(_))
        ));
        assert!(matches!(
            scripts.load("broken", "fn seven( {"),
            Err(ScriptError::Compile(_))
        ));
    }
}
