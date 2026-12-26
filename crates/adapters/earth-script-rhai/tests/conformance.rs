//! The Rhai adapter against the scripting port's checks, and running the
//! core's scripted scenario.

use earth_script_rhai::RhaiScript;
use ow_conformance::{self as conformance, ScriptSamples};
use ow_port_script::{ScriptError, ScriptHost, ScriptPort, ScriptValue};

const SAMPLES: ScriptSamples<'static> = ScriptSamples {
    source: r#"
        fn add_one(n) { n + 1 }
        fn pass(value) { echo(value) }
        fn twice() { count(); count(); }
        fn spin() { loop { } }
        fn fail() { throw "no"; }
    "#,
    broken: "fn add_one(n) { n + ",
};

#[test]
fn passes_the_script_checks() {
    let mut port = RhaiScript::new();
    conformance::check_script(&mut port).into_result().unwrap();
    conformance::check_script_runs(&mut port, &SAMPLES)
        .into_result()
        .unwrap();
}

struct Log(Vec<String>);

impl ScriptHost for Log {
    fn call_host(
        &mut self,
        function: &str,
        arguments: &[ScriptValue],
    ) -> Result<ScriptValue, String> {
        match (function, arguments) {
            ("log", [ScriptValue::Text(text)]) => {
                self.0.push(text.clone());
                Ok(ScriptValue::Unit)
            }
            _ => Err(format!("no host function named {function}")),
        }
    }
}

#[test]
fn the_sandbox_holds() {
    let mut port = RhaiScript::new();
    let script = port
        .load(
            "sandbox",
            r#"
            fn shout() { print("printed"); log("logged"); }
            fn deep(n) { deep(n + 1) }
            fn long() { let text = "x"; loop { text += text; } }
            fn map() { #{ a: 1 } }
            fn mixed(seconds) { seconds >= 12 && "a" != "b" }
            "#,
        )
        .unwrap();
    let mut log = Log(Vec::new());
    assert_eq!(
        port.call(script, "shout", &[], &mut log, 1_000),
        Ok(ScriptValue::Unit)
    );
    assert_eq!(log.0, ["printed", "logged"]);
    assert!(matches!(
        port.call(script, "deep", &[ScriptValue::Int(0)], &mut log, 1_000_000),
        Err(ScriptError::Runtime(_))
    ));
    assert!(matches!(
        port.call(script, "long", &[], &mut log, 1_000_000),
        Err(ScriptError::Runtime(_))
    ));
    assert!(matches!(
        port.call(script, "map", &[], &mut log, 1_000),
        Err(ScriptError::Runtime(_))
    ));
    assert_eq!(
        port.call(
            script,
            "mixed",
            &[ScriptValue::Float(12.5)],
            &mut log,
            1_000
        ),
        Ok(ScriptValue::Bool(true))
    );
    assert!(matches!(
        port.call(script, "shout", &[ScriptValue::Int(1)], &mut log, 1_000),
        Err(ScriptError::Runtime(_))
    ));
    assert!(matches!(
        port.load("eval", "fn f() { eval(\"1\") }"),
        Err(ScriptError::Compile(_))
    ));
    assert!(matches!(
        port.load("clock", "fn f() { timestamp() }")
            .and_then(|clock| port.call(clock, "f", &[], &mut log, 1_000)),
        Err(ScriptError::Runtime(_))
    ));
}

#[test]
fn the_scripted_scenario_replays_on_rhai() {
    let report = ow_runtime::play::check::check_replay(
        || Box::new(ow_null::NullPhysics::new()),
        || Box::new(RhaiScript::new()),
    )
    .unwrap();
    assert!(report.ticks > 300, "{report:?}");
    assert!(report.money_cents >= 28_000, "{report:?}");
}
