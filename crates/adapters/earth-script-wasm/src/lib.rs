//! The scripting port implemented with WebAssembly, run by the wasmi
//! interpreter.
//!
//! A script is a WebAssembly module in the text format. The functions the
//! core may call are the module's exported functions whose parameters are
//! all `i32` and which give back one `i32` or nothing.
//!
//! # Values
//!
//! Every value that crosses is a *handle*: an `i32` naming a value the
//! adapter holds for the length of one call. A script makes and reads
//! values through the functions it imports from the module `ow`:
//!
//! | Import | Meaning |
//! |---|---|
//! | `unit() -> i32` | no value |
//! | `bool(i32) -> i32` | true unless the number is 0 |
//! | `int(i64) -> i32` | a whole number |
//! | `float(f64) -> i32` | a number with a fraction |
//! | `text(ptr: i32, len: i32) -> i32` | UTF-8 text read from the script's memory |
//! | `list() -> i32` | a new, empty list |
//! | `push(list: i32, value: i32)` | adds a copy of a value to the end of a list |
//! | `kind(value: i32) -> i32` | 0 none, 1 bool, 2 whole, 3 fraction, 4 text, 5 list |
//! | `as_bool(value: i32) -> i32` | 1 or 0 |
//! | `as_int(value: i32) -> i64` | a whole number, or true and false as 1 and 0 |
//! | `as_float(value: i32) -> f64` | either kind of number |
//! | `len(value: i32) -> i32` | bytes of a text, or items of a list |
//! | `at(list: i32, index: i32) -> i32` | a copy of one item of a list |
//! | `read(text: i32, ptr: i32)` | writes a text's bytes into the script's memory |
//! | `same(a: i32, b: i32) -> i32` | 1 when two values are equal |
//! | `call(name_ptr: i32, name_len: i32, arguments: i32) -> i32` | calls the host function of that name with a list of arguments |
//! | `fail(ptr: i32, len: i32)` | stops the script with an error of its own |
//!
//! Text is read from and written to the memory the module exports as
//! `memory`. A handle is good until the call it was made in returns.
//!
//! # Limits
//!
//! Each call is given fuel in proportion to its operation budget, and a
//! script that runs out is stopped. A script's memory may not grow past
//! [`MEMORY_MOST_BYTES`] and it may not hold more than [`HELD_MOST_BYTES`]
//! of values at once. What a script keeps in its memory and globals lasts
//! from call to call, until a call fails: then the script starts afresh.
//!
//! # No threads
//!
//! A host function is reached by pausing the interpreter: the import
//! notes what was asked and stops, the adapter asks the host on the
//! caller's own stack, and the interpreter is resumed with the answer.
//! So this adapter runs wherever the interpreter does, a browser tab
//! included.

use ow_port_script::{
    ScriptCapabilities, ScriptError, ScriptHandle, ScriptHost, ScriptPort, ScriptValue,
};
use std::collections::BTreeMap;
use std::fmt;
use wasmi::errors::HostError;
use wasmi::{
    Caller, Config, Engine, Error, ExternType, Instance, Linker, Module, ResumableCall, Store,
    StoreLimits, StoreLimitsBuilder, Val, ValType,
};

/// The most a script's memory may grow to, in bytes.
pub const MEMORY_MOST_BYTES: usize = 16 * 1024 * 1024;
/// The most a script may hold in values during one call, in bytes,
/// counting 16 for each value and one for each byte of text.
pub const HELD_MOST_BYTES: usize = 4 * 1024 * 1024;
/// The fuel one operation of a call's budget buys. One line of a
/// scripting language is several WebAssembly instructions.
const FUEL_PER_OPERATION: u64 = 8;
/// The fuel a module is given to set itself up when it is loaded.
const FUEL_TO_START: u64 = 1_000_000;
/// What each value counts for against [`HELD_MOST_BYTES`], before its
/// text, in bytes.
const VALUE_BYTES: usize = 16;

/// Why a script's own import stopped it.
#[derive(Debug)]
enum Stop {
    /// The script asked for a host function; the call goes on once it
    /// has the answer.
    Asked,
    /// The script failed, or used an import wrongly.
    Failed(String),
}

impl fmt::Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Asked => f.write_str("the script asked for a host function"),
            Self::Failed(why) => f.write_str(why),
        }
    }
}

impl HostError for Stop {}

fn failed(why: impl Into<String>) -> Error {
    Error::host(Stop::Failed(why.into()))
}

/// What the adapter keeps for a script while it runs.
struct State {
    /// The values the running call's handles name.
    values: Vec<ScriptValue>,
    /// What the values weigh against [`HELD_MOST_BYTES`], in bytes.
    held_bytes: usize,
    /// The host function the script is waiting for, and its arguments.
    asked: Option<(String, Vec<ScriptValue>)>,
    limits: StoreLimits,
}

/// What a value weighs against [`HELD_MOST_BYTES`], in bytes.
fn weight(value: &ScriptValue) -> usize {
    VALUE_BYTES
        + match value {
            ScriptValue::Text(text) => text.len(),
            ScriptValue::List(items) => items.iter().map(weight).sum(),
            _ => 0,
        }
}

impl State {
    fn new() -> Self {
        Self {
            values: Vec::new(),
            held_bytes: 0,
            asked: None,
            limits: StoreLimitsBuilder::new()
                .memory_size(MEMORY_MOST_BYTES)
                .memories(1)
                .instances(1)
                .build(),
        }
    }

    /// Holds a value and gives its handle.
    fn hold(&mut self, value: ScriptValue) -> Result<i32, Error> {
        self.held_bytes += weight(&value);
        if self.held_bytes > HELD_MOST_BYTES || self.values.len() >= i32::MAX as usize {
            return Err(failed("the script holds more values than it may"));
        }
        self.values.push(value);
        Ok((self.values.len() - 1) as i32)
    }

    fn value(&self, handle: i32) -> Result<&ScriptValue, Error> {
        usize::try_from(handle)
            .ok()
            .and_then(|index| self.values.get(index))
            .ok_or_else(|| failed(format!("{handle} is not a value of this call")))
    }

    fn forget(&mut self) {
        self.values.clear();
        self.held_bytes = 0;
        self.asked = None;
    }
}

/// The text in the script's memory from `ptr` for `len` bytes.
fn memory_text(caller: &Caller<'_, State>, ptr: i32, len: i32) -> Result<String, Error> {
    let memory = caller
        .get_export("memory")
        .and_then(wasmi::Extern::into_memory)
        .ok_or_else(|| failed("the script exports no memory to read text from"))?;
    let (start, len) = (ptr as u32 as usize, len as u32 as usize);
    let bytes = memory
        .data(caller)
        .get(start..start.saturating_add(len))
        .ok_or_else(|| failed("text was asked for from outside the script's memory"))?;
    String::from_utf8(bytes.to_vec()).map_err(|_| failed("the script's text is not UTF-8"))
}

/// Defines the `ow` imports.
fn link(engine: &Engine) -> Result<Linker<State>, Error> {
    let mut linker = Linker::<State>::new(engine);
    linker.func_wrap("ow", "unit", |mut caller: Caller<'_, State>| {
        caller.data_mut().hold(ScriptValue::Unit)
    })?;
    linker.func_wrap("ow", "bool", |mut caller: Caller<'_, State>, v: i32| {
        caller.data_mut().hold(ScriptValue::Bool(v != 0))
    })?;
    linker.func_wrap("ow", "int", |mut caller: Caller<'_, State>, v: i64| {
        caller.data_mut().hold(ScriptValue::Int(v))
    })?;
    linker.func_wrap("ow", "float", |mut caller: Caller<'_, State>, v: f64| {
        caller.data_mut().hold(ScriptValue::Float(v))
    })?;
    linker.func_wrap(
        "ow",
        "text",
        |mut caller: Caller<'_, State>, ptr: i32, len: i32| {
            let text = memory_text(&caller, ptr, len)?;
            caller.data_mut().hold(ScriptValue::Text(text))
        },
    )?;
    linker.func_wrap("ow", "list", |mut caller: Caller<'_, State>| {
        caller.data_mut().hold(ScriptValue::List(Vec::new()))
    })?;
    linker.func_wrap(
        "ow",
        "push",
        |mut caller: Caller<'_, State>, list: i32, value: i32| {
            let state = caller.data_mut();
            let value = state.value(value)?.clone();
            state.held_bytes += weight(&value);
            if state.held_bytes > HELD_MOST_BYTES {
                return Err(failed("the script holds more values than it may"));
            }
            let slot = usize::try_from(list)
                .ok()
                .and_then(|index| state.values.get_mut(index));
            match slot {
                Some(ScriptValue::List(items)) => {
                    items.push(value);
                    Ok(())
                }
                _ => Err(failed("push needs a list")),
            }
        },
    )?;
    linker.func_wrap("ow", "kind", |caller: Caller<'_, State>, value: i32| {
        Ok::<i32, Error>(match caller.data().value(value)? {
            ScriptValue::Unit => 0,
            ScriptValue::Bool(_) => 1,
            ScriptValue::Int(_) => 2,
            ScriptValue::Float(_) => 3,
            ScriptValue::Text(_) => 4,
            ScriptValue::List(_) => 5,
        })
    })?;
    linker.func_wrap(
        "ow",
        "as_bool",
        |caller: Caller<'_, State>, value: i32| match caller.data().value(value)? {
            ScriptValue::Bool(v) => Ok(i32::from(*v)),
            other => Err(failed(format!("{other:?} is not true or false"))),
        },
    )?;
    linker.func_wrap(
        "ow",
        "as_int",
        |caller: Caller<'_, State>, value: i32| match caller.data().value(value)? {
            ScriptValue::Int(v) => Ok(*v),
            ScriptValue::Bool(v) => Ok(i64::from(*v)),
            other => Err(failed(format!("{other:?} is not a whole number"))),
        },
    )?;
    linker.func_wrap(
        "ow",
        "as_float",
        |caller: Caller<'_, State>, value: i32| match caller.data().value(value)? {
            ScriptValue::Float(v) => Ok(*v),
            ScriptValue::Int(v) => Ok(*v as f64),
            other => Err(failed(format!("{other:?} is not a number"))),
        },
    )?;
    linker.func_wrap("ow", "len", |caller: Caller<'_, State>, value: i32| {
        let len = match caller.data().value(value)? {
            ScriptValue::Text(text) => text.len(),
            ScriptValue::List(items) => items.len(),
            other => return Err(failed(format!("{other:?} has no length"))),
        };
        i32::try_from(len).map_err(|_| failed("too long to measure"))
    })?;
    linker.func_wrap(
        "ow",
        "at",
        |mut caller: Caller<'_, State>, list: i32, index: i32| {
            let state = caller.data_mut();
            let item = match state.value(list)? {
                ScriptValue::List(items) => usize::try_from(index)
                    .ok()
                    .and_then(|index| items.get(index))
                    .cloned()
                    .ok_or_else(|| failed(format!("the list has no item {index}")))?,
                _ => return Err(failed("at needs a list")),
            };
            state.hold(item)
        },
    )?;
    linker.func_wrap(
        "ow",
        "read",
        |mut caller: Caller<'_, State>, text: i32, ptr: i32| {
            let bytes = match caller.data().value(text)? {
                ScriptValue::Text(text) => text.clone().into_bytes(),
                _ => return Err(failed("read needs a text")),
            };
            let memory = caller
                .get_export("memory")
                .and_then(wasmi::Extern::into_memory)
                .ok_or_else(|| failed("the script exports no memory to write text to"))?;
            let start = ptr as u32 as usize;
            memory
                .data_mut(&mut caller)
                .get_mut(start..start.saturating_add(bytes.len()))
                .ok_or_else(|| failed("text was to be written outside the script's memory"))?
                .copy_from_slice(&bytes);
            Ok(())
        },
    )?;
    linker.func_wrap("ow", "same", |caller: Caller<'_, State>, a: i32, b: i32| {
        let state = caller.data();
        Ok::<i32, Error>(i32::from(state.value(a)? == state.value(b)?))
    })?;
    linker.func_wrap(
        "ow",
        "call",
        |mut caller: Caller<'_, State>, ptr: i32, len: i32, arguments: i32| {
            let name = memory_text(&caller, ptr, len)?;
            let state = caller.data_mut();
            let arguments = match state.value(arguments)? {
                ScriptValue::List(items) => items.clone(),
                _ => return Err(failed("call needs a list of arguments")),
            };
            state.asked = Some((name, arguments));
            // The adapter answers on the caller's stack and resumes the
            // script with the handle of the answer.
            Err::<i32, Error>(Error::host(Stop::Asked))
        },
    )?;
    linker.func_wrap(
        "ow",
        "fail",
        |caller: Caller<'_, State>, ptr: i32, len: i32| {
            let why =
                memory_text(&caller, ptr, len).unwrap_or_else(|_| "the script failed".to_owned());
            Err::<(), Error>(failed(why))
        },
    )?;
    Ok(linker)
}

/// A script that has been loaded.
struct Loaded {
    module: Module,
    /// The functions the core may call, with how many values each takes
    /// and whether it gives one back.
    functions: BTreeMap<String, (usize, bool)>,
    /// The running copy: its memory and globals last between calls.
    running: Option<(Store<State>, Instance)>,
}

/// Runs WebAssembly scripts.
pub struct WasmScript {
    engine: Engine,
    /// The `ow` imports, or why they could not be defined.
    linker: Result<Linker<State>, String>,
    next: u64,
    scripts: BTreeMap<ScriptHandle, Loaded>,
}

impl fmt::Debug for WasmScript {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WasmScript")
            .field("scripts", &self.scripts.len())
            .finish_non_exhaustive()
    }
}

impl Default for WasmScript {
    fn default() -> Self {
        Self::new()
    }
}

impl WasmScript {
    /// An adapter with no scripts loaded.
    pub fn new() -> Self {
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let linker = link(&engine).map_err(|error| error.to_string());
        Self {
            engine,
            linker,
            next: 0,
            scripts: BTreeMap::new(),
        }
    }

    /// Starts a fresh copy of a module.
    fn start(&self, module: &Module) -> Result<(Store<State>, Instance), String> {
        let linker = self.linker.as_ref().map_err(Clone::clone)?;
        let mut store = Store::new(&self.engine, State::new());
        store.limiter(|state| &mut state.limits);
        store
            .set_fuel(FUEL_TO_START)
            .map_err(|error| error.to_string())?;
        let instance = linker
            .instantiate_and_start(&mut store, module)
            .map_err(|error| error.to_string())?;
        Ok((store, instance))
    }
}

/// Turns what stopped a call into the port's error.
fn stopped(error: &Error) -> ScriptError {
    if error.as_trap_code() == Some(wasmi::TrapCode::OutOfFuel) {
        return ScriptError::BudgetExceeded;
    }
    match error.downcast_ref::<Stop>() {
        Some(Stop::Failed(why)) => ScriptError::Runtime(why.clone()),
        _ => ScriptError::Runtime(error.to_string()),
    }
}

impl ScriptPort for WasmScript {
    fn capabilities(&self) -> ScriptCapabilities {
        ScriptCapabilities {
            adapter_name: "wasmi".to_owned(),
            language: "WebAssembly text".to_owned(),
            executes: true,
        }
    }

    fn load(&mut self, name: &str, source: &str) -> Result<ScriptHandle, ScriptError> {
        let compile = |why: String| ScriptError::Compile(format!("{name}: {why}"));
        let module = Module::new(&self.engine, source.as_bytes())
            .map_err(|error| compile(error.to_string()))?;
        let mut functions = BTreeMap::new();
        for export in module.exports() {
            if let ExternType::Func(ty) = export.ty() {
                let handles = |types: &[ValType]| types.iter().all(|ty| *ty == ValType::I32);
                if handles(ty.params()) && handles(ty.results()) && ty.results().len() <= 1 {
                    functions.insert(
                        export.name().to_owned(),
                        (ty.params().len(), ty.results().len() == 1),
                    );
                }
            }
        }
        // A module that cannot be started, for want of an import or by
        // its own start function, is refused here and not at its first
        // call.
        let running = self.start(&module).map_err(compile)?;
        self.next += 1;
        let handle = ScriptHandle(self.next);
        self.scripts.insert(
            handle,
            Loaded {
                module,
                functions,
                running: Some(running),
            },
        );
        Ok(handle)
    }

    fn unload(&mut self, script: ScriptHandle) -> Result<(), ScriptError> {
        self.scripts
            .remove(&script)
            .map(|_| ())
            .ok_or(ScriptError::UnknownScript(script))
    }

    fn has_function(&self, script: ScriptHandle, function: &str) -> bool {
        self.scripts
            .get(&script)
            .is_some_and(|loaded| loaded.functions.contains_key(function))
    }

    fn call(
        &mut self,
        script: ScriptHandle,
        function: &str,
        arguments: &[ScriptValue],
        host: &mut dyn ScriptHost,
        operation_budget: u64,
    ) -> Result<ScriptValue, ScriptError> {
        let (takes, gives) = {
            let loaded = self
                .scripts
                .get(&script)
                .ok_or(ScriptError::UnknownScript(script))?;
            *loaded
                .functions
                .get(function)
                .ok_or_else(|| ScriptError::UnknownFunction(function.to_owned()))?
        };
        if takes != arguments.len() {
            return Err(ScriptError::Runtime(format!(
                "{function} takes {takes} values and was given {}",
                arguments.len()
            )));
        }
        // The running copy is taken out for the call and put back only
        // if the call ends well: a failed call leaves the script to
        // start afresh.
        let running = match self
            .scripts
            .get_mut(&script)
            .and_then(|loaded| loaded.running.take())
        {
            Some(running) => running,
            None => {
                let module = self
                    .scripts
                    .get(&script)
                    .map(|loaded| loaded.module.clone())
                    .ok_or(ScriptError::UnknownScript(script))?;
                self.start(&module).map_err(ScriptError::Runtime)?
            }
        };
        let (mut store, instance) = running;
        let result = run(
            &mut store,
            instance,
            (function, gives),
            arguments,
            host,
            operation_budget,
        );
        store.data_mut().forget();
        if result.is_ok()
            && let Some(loaded) = self.scripts.get_mut(&script)
        {
            loaded.running = Some((store, instance));
        }
        result
    }
}

/// Runs one function of a running script to its end, answering the host
/// functions it asks for on the way. `function` is its name and whether
/// it gives a value back.
fn run(
    store: &mut Store<State>,
    instance: Instance,
    function: (&str, bool),
    arguments: &[ScriptValue],
    host: &mut dyn ScriptHost,
    operation_budget: u64,
) -> Result<ScriptValue, ScriptError> {
    let (function, gives) = function;
    let func = instance
        .get_func(&*store, function)
        .ok_or_else(|| ScriptError::UnknownFunction(function.to_owned()))?;
    store
        .set_fuel(operation_budget.saturating_mul(FUEL_PER_OPERATION))
        .map_err(|error| stopped(&error))?;
    let mut inputs = Vec::with_capacity(arguments.len());
    for argument in arguments {
        let handle = store
            .data_mut()
            .hold(argument.clone())
            .map_err(|error| stopped(&error))?;
        inputs.push(Val::I32(handle));
    }
    let mut outputs = if gives { vec![Val::I32(0)] } else { Vec::new() };
    let mut call = func
        .call_resumable(&mut *store, &inputs, &mut outputs)
        .map_err(|error| stopped(&error))?;
    loop {
        match call {
            ResumableCall::Finished => break,
            ResumableCall::OutOfFuel(_) => return Err(ScriptError::BudgetExceeded),
            ResumableCall::HostTrap(paused) => {
                match paused.host_error().downcast_ref::<Stop>() {
                    Some(Stop::Asked) => {}
                    _ => return Err(stopped(paused.host_error())),
                }
                let (name, asked) = store.data_mut().asked.take().ok_or_else(|| {
                    ScriptError::Runtime("the script paused without asking".to_owned())
                })?;
                let answer = host
                    .call_host(&name, &asked)
                    .map_err(ScriptError::Runtime)?;
                let handle = store
                    .data_mut()
                    .hold(answer)
                    .map_err(|error| stopped(&error))?;
                call = paused
                    .resume(&mut *store, &[Val::I32(handle)], &mut outputs)
                    .map_err(|error| stopped(&error))?;
            }
        }
    }
    match outputs.first() {
        None => Ok(ScriptValue::Unit),
        Some(Val::I32(handle)) => store
            .data()
            .value(*handle)
            .cloned()
            .map_err(|error| stopped(&error)),
        Some(other) => Err(ScriptError::Runtime(format!(
            "{function} gave back {other:?}, which is not a value"
        ))),
    }
}
