//! The scripting port implemented with Rhai.
//!
//! Scripts are Rhai source: a set of functions the core calls by name. A
//! call to a function that neither the script nor Rhai defines goes to the
//! host the core passed with the call, so the core's whole host interface
//! is reachable without this crate knowing its names. A Rhai built-in of
//! the same name and argument types wins: `log(2.0)` is a logarithm, while
//! `log("text")` reaches the host.
//!
//! The interpreter runs on the thread that calls it, so scripts run in a
//! browser tab as they do everywhere else. Rhai's callbacks must own what
//! they use, while the host is only lent for the length of one call; a
//! scoped thread-local holds the lent host for exactly that long. Nothing
//! runs between calls.
//!
//! Scripts are sandboxed: there are no modules, no files, no clock and no
//! `eval`; every call has an operation budget; text, lists and nesting
//! have fixed limits.

use ow_port_script::{
    ScriptCapabilities, ScriptError, ScriptHandle, ScriptHost, ScriptPort, ScriptValue,
};
use rhai::{AST, CallFnOptions, Dynamic, Engine, EvalAltResult, Position, Scope};
use scoped_tls_hkt::scoped_thread_local;
use std::collections::BTreeMap;

/// The deepest chain of script functions calling script functions.
const MOST_CALL_LEVELS: usize = 32;
/// The deepest nesting of an expression, outside and inside a function.
const MOST_EXPRESSION_DEPTH: (usize, usize) = (64, 32);
/// The longest text a script may build, in bytes. An operation may copy a
/// whole text or a whole list, so these two bound how long a call can take
/// and how much memory it can hold.
const LONGEST_TEXT_BYTES: usize = 4_096;
/// The longest list or map a script may build, in items.
const LONGEST_LIST_ITEMS: usize = 100;
/// The most variables there may be at once in one function.
const MOST_VARIABLES: usize = 256;
/// The most functions one script may define.
const MOST_FUNCTIONS: usize = 512;

scoped_thread_local! {
    /// The host lent with the call in progress; unset between calls.
    static mut HOST: for<'a> &'a mut (dyn ScriptHost + 'a)
}

/// Asks the host lent with the call in progress for a function.
fn ask_host(function: &str, arguments: &[ScriptValue]) -> Result<ScriptValue, String> {
    if HOST.is_set() {
        HOST.with(|host| host.call_host(function, arguments))
    } else {
        Err("no host was lent to the script".to_owned())
    }
}

/// A Rhai error carrying these words.
fn raised(words: String) -> Box<EvalAltResult> {
    Box::new(EvalAltResult::ErrorRuntime(words.into(), Position::NONE))
}

/// A port value as a Rhai value.
fn to_rhai(value: &ScriptValue) -> Dynamic {
    match value {
        ScriptValue::Unit => Dynamic::UNIT,
        ScriptValue::Bool(flag) => Dynamic::from_bool(*flag),
        ScriptValue::Int(number) => Dynamic::from_int(*number),
        ScriptValue::Float(number) => Dynamic::from_float(*number),
        ScriptValue::Text(text) => text.as_str().into(),
        ScriptValue::List(items) => Dynamic::from_array(items.iter().map(to_rhai).collect()),
    }
}

/// A Rhai value as a port value, or the name of the kind of value the
/// port cannot carry.
fn from_rhai(value: Dynamic) -> Result<ScriptValue, String> {
    let value = value.flatten();
    if value.is_unit() {
        return Ok(ScriptValue::Unit);
    }
    if let Ok(flag) = value.as_bool() {
        return Ok(ScriptValue::Bool(flag));
    }
    if let Ok(number) = value.as_int() {
        return Ok(ScriptValue::Int(number));
    }
    if value.is_float() {
        return value
            .as_float()
            .map(ScriptValue::Float)
            .map_err(str::to_owned);
    }
    if value.is_string() {
        return value
            .into_string()
            .map(ScriptValue::Text)
            .map_err(str::to_owned);
    }
    if value.is_array() {
        let items = value.into_array().map_err(str::to_owned)?;
        return items
            .into_iter()
            .map(from_rhai)
            .collect::<Result<Vec<_>, _>>()
            .map(ScriptValue::List);
    }
    Err(format!(
        "a value of kind {} cannot leave a script",
        value.type_name()
    ))
}

/// A failed call as a port error.
fn call_error(error: &EvalAltResult) -> ScriptError {
    let mut cause = error;
    while let EvalAltResult::ErrorInFunctionCall(_, _, inner, _) = cause {
        cause = inner;
    }
    match cause {
        EvalAltResult::ErrorTooManyOperations(_) => ScriptError::BudgetExceeded,
        _ => ScriptError::Runtime(error.to_string()),
    }
}

/// An interpreter with the sandbox limits set and its unknown functions
/// and printing sent to the host.
fn engine() -> Engine {
    let mut engine = Engine::new();
    engine.disable_symbol("eval");
    engine.set_max_call_levels(MOST_CALL_LEVELS);
    engine.set_max_expr_depths(MOST_EXPRESSION_DEPTH.0, MOST_EXPRESSION_DEPTH.1);
    engine.set_max_string_size(LONGEST_TEXT_BYTES);
    engine.set_max_array_size(LONGEST_LIST_ITEMS);
    engine.set_max_map_size(LONGEST_LIST_ITEMS);
    engine.set_max_functions(MOST_FUNCTIONS);
    engine.set_max_variables(MOST_VARIABLES);

    // Rhai marks this hook as one whose shape may change between
    // releases; the version is pinned in the workspace manifest.
    #[allow(deprecated)]
    engine.on_missing_function(|name, arguments, is_method_call, _context| {
        if is_method_call {
            return Ok(None);
        }
        let mut values = Vec::with_capacity(arguments.len());
        for argument in arguments.iter() {
            values.push(from_rhai(argument.flatten_clone()).map_err(raised)?);
        }
        ask_host(name, &values)
            .map(|answer| Some(to_rhai(&answer)))
            .map_err(|why| raised(format!("{name}: {why}")))
    });

    // `print` and `debug` write to the host's log, when it has one.
    engine.on_print(|text| {
        let _ = ask_host("log", &[ScriptValue::Text(text.to_owned())]);
    });
    engine.on_debug(|text, _source, _position| {
        let _ = ask_host("log", &[ScriptValue::Text(text.to_owned())]);
    });
    engine
}

/// The scripting port implemented with Rhai.
pub struct RhaiScript {
    /// The interpreter, with no script in it.
    engine: Engine,
    /// The number the next script gets.
    next_id: u64,
    /// The compiled scripts.
    loaded: BTreeMap<ScriptHandle, AST>,
}

impl std::fmt::Debug for RhaiScript {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RhaiScript")
            .field("scripts", &self.loaded.len())
            .finish_non_exhaustive()
    }
}

impl Default for RhaiScript {
    fn default() -> Self {
        Self::new()
    }
}

impl RhaiScript {
    /// A new adapter with no scripts.
    pub fn new() -> Self {
        Self {
            engine: engine(),
            next_id: 0,
            loaded: BTreeMap::new(),
        }
    }
}

impl ScriptPort for RhaiScript {
    fn capabilities(&self) -> ScriptCapabilities {
        ScriptCapabilities {
            adapter_name: "rhai".to_owned(),
            language: "rhai".to_owned(),
            executes: true,
        }
    }

    fn load(&mut self, name: &str, source: &str) -> Result<ScriptHandle, ScriptError> {
        let ast = self
            .engine
            .compile(source)
            .map_err(|error| ScriptError::Compile(format!("{name}: {error}")))?;
        self.next_id += 1;
        let handle = ScriptHandle(self.next_id);
        self.loaded.insert(handle, ast);
        Ok(handle)
    }

    fn unload(&mut self, script: ScriptHandle) -> Result<(), ScriptError> {
        self.loaded
            .remove(&script)
            .map(|_| ())
            .ok_or(ScriptError::UnknownScript(script))
    }

    fn has_function(&self, script: ScriptHandle, function: &str) -> bool {
        self.loaded
            .get(&script)
            .is_some_and(|ast| ast.iter_functions().any(|defined| defined.name == function))
    }

    fn call(
        &mut self,
        script: ScriptHandle,
        function: &str,
        arguments: &[ScriptValue],
        host: &mut dyn ScriptHost,
        operation_budget: u64,
    ) -> Result<ScriptValue, ScriptError> {
        let ast = self
            .loaded
            .get(&script)
            .ok_or(ScriptError::UnknownScript(script))?;
        let mut takes = ast
            .iter_functions()
            .filter(|defined| defined.name == function)
            .map(|defined| defined.params.len())
            .peekable();
        if takes.peek().is_none() {
            return Err(ScriptError::UnknownFunction(function.to_owned()));
        }
        if !takes.any(|parameters| parameters == arguments.len()) {
            return Err(ScriptError::Runtime(format!(
                "{function} does not take {} values",
                arguments.len()
            )));
        }
        self.engine.set_max_operations(operation_budget.max(1));
        let engine = &self.engine;
        let arguments: Vec<Dynamic> = arguments.iter().map(to_rhai).collect();
        // The script's top-level statements are not run again: only the
        // function is.
        let options = CallFnOptions::new().eval_ast(false);
        HOST.set(host, || {
            engine.call_fn_with_options::<Dynamic>(
                options,
                &mut Scope::new(),
                ast,
                function,
                arguments,
            )
        })
        .map_err(|error| call_error(&error))
        .and_then(|value| from_rhai(value).map_err(ScriptError::Runtime))
    }
}
