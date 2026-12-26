//! The WebAssembly adapter against the scripting port's checks.

use earth_script_wasm::WasmScript;
use ow_conformance::{self as conformance, ScriptSamples};

const SAMPLES: ScriptSamples<'static> = ScriptSamples {
    source: r#"
(module
  (import "ow" "int" (func $int (param i64) (result i32)))
  (import "ow" "as_int" (func $as_int (param i32) (result i64)))
  (import "ow" "list" (func $list (result i32)))
  (import "ow" "push" (func $push (param i32 i32)))
  (import "ow" "call" (func $call (param i32 i32 i32) (result i32)))
  (import "ow" "fail" (func $fail (param i32 i32)))
  (memory (export "memory") 1)
  (data (i32.const 0) "echo")
  (data (i32.const 8) "count")
  (data (i32.const 16) "no")
  (func (export "add_one") (param $n i32) (result i32)
    (call $int (i64.add (call $as_int (local.get $n)) (i64.const 1))))
  (func (export "pass") (param $value i32) (result i32)
    (local $arguments i32)
    (local.set $arguments (call $list))
    (call $push (local.get $arguments) (local.get $value))
    (call $call (i32.const 0) (i32.const 4) (local.get $arguments)))
  (func (export "twice")
    (drop (call $call (i32.const 8) (i32.const 5) (call $list)))
    (drop (call $call (i32.const 8) (i32.const 5) (call $list))))
  (func (export "spin") (loop $again (br $again)))
  (func (export "fail") (call $fail (i32.const 16) (i32.const 2))))
"#,
    broken: "(module (func (export \"add_one\") (param i32) (result i32)",
};

#[test]
fn passes_the_script_checks() {
    let mut port = WasmScript::new();
    conformance::check_script(&mut port).into_result().unwrap();
    conformance::check_script_runs(&mut port, &SAMPLES)
        .into_result()
        .unwrap();
}

/// The core's scripted scenario with its script in WebAssembly text.
const STORM_RUN: &str = include_str!("../../../../scenarios/storm-run-wasm.scenario");

#[test]
fn the_scripted_scenario_replays_on_webassembly() {
    let report = ow_runtime::play::check::check_replay_of(
        STORM_RUN,
        || Box::new(ow_null::NullPhysics::new()),
        || Box::new(WasmScript::new()),
    )
    .unwrap();
    assert!(report.ticks > 300, "{report:?}");
    assert!(report.money_cents >= 28_000, "{report:?}");
}

use ow_port_script::{ScriptError, ScriptHost, ScriptPort, ScriptValue};

struct NoHost;

impl ScriptHost for NoHost {
    fn call_host(&mut self, function: &str, _: &[ScriptValue]) -> Result<ScriptValue, String> {
        Err(format!("no host function named {function}"))
    }
}

const SANDBOX: &str = r#"
(module
  (import "ow" "int" (func $int (param i64) (result i32)))
  (import "ow" "as_int" (func $as_int (param i32) (result i64)))
  (import "ow" "text" (func $text (param i32 i32) (result i32)))
  (import "ow" "list" (func $list (result i32)))
  (import "ow" "push" (func $push (param i32 i32)))
  (import "ow" "len" (func $len (param i32) (result i32)))
  (import "ow" "at" (func $at (param i32 i32) (result i32)))
  (import "ow" "read" (func $read (param i32 i32)))
  (import "ow" "kind" (func $kind (param i32) (result i32)))
  (memory (export "memory") 1)
  (global $count (mut i64) (i64.const 0))
  ;; Counts its calls in a global, which lasts from call to call.
  (func (export "next") (result i32)
    (global.set $count (i64.add (global.get $count) (i64.const 1)))
    (call $int (global.get $count)))
  ;; Gives back a value that was never made.
  (func (export "stray") (result i32) (i32.const 77))
  ;; Asks for memory until it is refused, then gives how many pages it has.
  (func (export "grow") (result i32)
    (loop $more
      (br_if $more (i32.ne (memory.grow (i32.const 1)) (i32.const -1))))
    (call $int (i64.extend_i32_u (memory.size))))
  ;; Makes values for ever.
  (func (export "hoard")
    (loop $more (drop (call $int (i64.const 1))) (br $more)))
  ;; Calls itself for ever.
  (func $deep (export "deep") (call $deep))
  ;; Divides by nothing.
  (func (export "divide") (result i32)
    (call $int (i64.div_s (i64.const 1) (i64.const 0))))
  ;; Reads text from beyond its memory.
  (func (export "beyond") (result i32) (call $text (i32.const 65530) (i32.const 100)))
  ;; Writes the text it is given into memory backwards and gives it back.
  (func (export "reverse") (param $given i32) (result i32)
    (local $n i32) (local $i i32)
    (local.set $n (call $len (local.get $given)))
    (call $read (local.get $given) (i32.const 0))
    (block $done
      (loop $each
        (br_if $done (i32.ge_u (local.get $i) (local.get $n)))
        (i32.store8
          (i32.add (i32.const 1024) (local.get $i))
          (i32.load8_u (i32.sub (i32.sub (local.get $n) (i32.const 1)) (local.get $i))))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $each)))
    (call $text (i32.const 1024) (local.get $n)))
  ;; The sum of a list of whole numbers.
  (func (export "sum") (param $given i32) (result i32)
    (local $i i32) (local $total i64)
    (block $done
      (loop $each
        (br_if $done (i32.ge_s (local.get $i) (call $len (local.get $given))))
        (local.set $total
          (i64.add (local.get $total) (call $as_int (call $at (local.get $given) (local.get $i)))))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $each)))
    (call $int (local.get $total)))
  ;; Not for the core: it takes a number that is not a handle.
  (func (export "raw") (param i64)))
"#;

#[test]
fn the_sandbox_holds() {
    let mut port = WasmScript::new();
    let script = port.load("sandbox", SANDBOX).unwrap();
    let call = |port: &mut WasmScript, name: &str, arguments: &[ScriptValue]| {
        port.call(script, name, arguments, &mut NoHost, 100_000)
    };

    // What a script keeps lasts from call to call.
    assert_eq!(call(&mut port, "next", &[]), Ok(ScriptValue::Int(1)));
    assert_eq!(call(&mut port, "next", &[]), Ok(ScriptValue::Int(2)));

    // Values pass through the script's memory and lists are read.
    assert_eq!(
        call(
            &mut port,
            "reverse",
            &[ScriptValue::Text("storm".to_owned())]
        ),
        Ok(ScriptValue::Text("mrots".to_owned()))
    );
    let numbers = ScriptValue::List((1..=4).map(ScriptValue::Int).collect());
    assert_eq!(call(&mut port, "sum", &[numbers]), Ok(ScriptValue::Int(10)));

    // Memory stops growing at the limit, and the script is told so.
    let pages = earth_script_wasm::MEMORY_MOST_BYTES as i64 / 65_536;
    assert_eq!(call(&mut port, "grow", &[]), Ok(ScriptValue::Int(pages)));

    // Each of these is an error, and the adapter goes on working.
    assert!(matches!(
        call(&mut port, "stray", &[]),
        Err(ScriptError::Runtime(_))
    ));
    assert!(matches!(
        call(&mut port, "divide", &[]),
        Err(ScriptError::Runtime(_))
    ));
    assert!(matches!(
        call(&mut port, "beyond", &[]),
        Err(ScriptError::Runtime(_))
    ));
    assert!(call(&mut port, "deep", &[]).is_err());
    assert!(matches!(
        call(&mut port, "sum", &[ScriptValue::Int(3)]),
        Err(ScriptError::Runtime(_))
    ));
    assert!(matches!(
        call(&mut port, "next", &[ScriptValue::Unit]),
        Err(ScriptError::Runtime(_))
    ));
    // Making values for ever ends at the budget or at what may be held,
    // whichever comes first.
    assert!(call(&mut port, "hoard", &[]).is_err());
    assert_eq!(
        port.call(script, "hoard", &[], &mut NoHost, u64::MAX / 16),
        Err(ScriptError::Runtime(
            "the script holds more values than it may".to_owned()
        ))
    );

    // A function whose parameters are not handles is not one the core
    // may call.
    assert!(!port.has_function(script, "raw"));

    // A failed call leaves the script to start afresh.
    assert_eq!(call(&mut port, "next", &[]), Ok(ScriptValue::Int(1)));

    // A module that asks for something the adapter does not offer is
    // refused when it is loaded.
    let wanting = r#"(module (import "env" "system" (func (param i32))))"#;
    assert!(matches!(
        port.load("wanting", wanting),
        Err(ScriptError::Compile(_))
    ));
}
