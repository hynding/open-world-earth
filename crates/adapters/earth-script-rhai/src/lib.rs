//! The scripting port implemented with Rhai.
//!
//! Scripts are Rhai source: a set of functions the core calls by name. A
//! call to a function that neither the script nor Rhai defines goes to the
//! host the core passed with the call, so the core's whole host interface
//! is reachable without this crate knowing its names. A Rhai built-in of
//! the same name and argument types wins: `log(2.0)` is a logarithm, while
//! `log("text")` reaches the host.
//!
//! The interpreter lives on a worker thread of its own. A call sends the
//! worker an order and then serves the script's host calls on the calling
//! thread until the worker reports the result, so the host is only ever
//! touched by the thread that lent it, and only during the call. Nothing
//! runs between calls.
//!
//! Scripts are sandboxed: there are no modules, no files, no clock and no
//! `eval`; every call has an operation budget; text, lists and nesting
//! have fixed limits.

use ow_port_script::{
    ScriptCapabilities, ScriptError, ScriptHandle, ScriptHost, ScriptPort, ScriptValue,
};
use rhai::{AST, CallFnOptions, Dynamic, Engine, EvalAltResult, Position, Scope};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// The deepest chain of script functions calling script functions.
const MOST_CALL_LEVELS: usize = 32;
/// The deepest nesting of an expression, outside and inside a function.
const MOST_EXPRESSION_DEPTH: (usize, usize) = (64, 32);
/// The longest text a script may build, in bytes.
const LONGEST_TEXT_BYTES: usize = 65_536;
/// The longest list or map a script may build, in items.
const LONGEST_LIST_ITEMS: usize = 10_000;
/// The most functions one script may define.
const MOST_FUNCTIONS: usize = 512;

/// What the port asks of the worker.
enum Order {
    /// Compile a script and keep it under this number.
    Load {
        /// The number the port gave the script.
        id: u64,
        /// The Rhai source.
        source: String,
    },
    /// Forget a script.
    Unload(u64),
    /// Call a function of a script.
    Call {
        /// The script's number.
        id: u64,
        /// The function's name.
        function: String,
        /// The values to pass.
        arguments: Vec<ScriptValue>,
        /// The most operations the call may use.
        budget: u64,
    },
}

/// What the worker tells the port.
enum Report {
    /// A script compiled: the name and parameter count of each function
    /// it defines. Or it did not.
    Loaded(Result<Vec<(String, usize)>, ScriptError>),
    /// The running script calls a host function and waits for the answer.
    Host {
        /// The host function's name.
        function: String,
        /// The values passed.
        arguments: Vec<ScriptValue>,
    },
    /// The call ended.
    Done(Result<ScriptValue, ScriptError>),
}

/// The worker's way back to the port, shared with the interpreter's
/// callbacks.
struct Bridge {
    /// Reports to the port.
    reports: Mutex<Sender<Report>>,
    /// The port's answers to host calls.
    answers: Mutex<Receiver<Result<ScriptValue, String>>>,
}

impl Bridge {
    /// Sends a report; false when the port has gone.
    fn report(&self, report: Report) -> bool {
        self.reports
            .lock()
            .is_ok_and(|reports| reports.send(report).is_ok())
    }

    /// Asks the host for a function and waits for its answer.
    fn ask(&self, function: &str, arguments: Vec<ScriptValue>) -> Result<ScriptValue, String> {
        let gone = || "the host has gone".to_owned();
        if !self.report(Report::Host {
            function: function.to_owned(),
            arguments,
        }) {
            return Err(gone());
        }
        self.answers
            .lock()
            .map_err(|_| gone())?
            .recv()
            .map_err(|_| gone())?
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
/// and printing sent over the bridge.
fn engine(bridge: &Arc<Bridge>) -> Engine {
    let mut engine = Engine::new();
    engine.disable_symbol("eval");
    engine.set_max_call_levels(MOST_CALL_LEVELS);
    engine.set_max_expr_depths(MOST_EXPRESSION_DEPTH.0, MOST_EXPRESSION_DEPTH.1);
    engine.set_max_string_size(LONGEST_TEXT_BYTES);
    engine.set_max_array_size(LONGEST_LIST_ITEMS);
    engine.set_max_map_size(LONGEST_LIST_ITEMS);
    engine.set_max_functions(MOST_FUNCTIONS);

    let host = Arc::clone(bridge);
    // Rhai marks this hook as one whose shape may change between
    // releases; the version is pinned in the workspace manifest.
    #[allow(deprecated)]
    engine.on_missing_function(move |name, arguments, is_method_call, _context| {
        if is_method_call {
            return Ok(None);
        }
        let mut values = Vec::with_capacity(arguments.len());
        for argument in arguments.iter() {
            values.push(from_rhai(argument.flatten_clone()).map_err(raised)?);
        }
        host.ask(name, values)
            .map(|answer| Some(to_rhai(&answer)))
            .map_err(|why| raised(format!("{name}: {why}")))
    });

    // `print` and `debug` write to the host's log, when it has one.
    let printer = Arc::clone(bridge);
    engine.on_print(move |text| {
        let _ = printer.ask("log", vec![ScriptValue::Text(text.to_owned())]);
    });
    let debugger = Arc::clone(bridge);
    engine.on_debug(move |text, _source, _position| {
        let _ = debugger.ask("log", vec![ScriptValue::Text(text.to_owned())]);
    });
    engine
}

/// The worker: owns the interpreter and the compiled scripts, and does
/// what the port orders until the port is dropped.
fn work(orders: &Receiver<Order>, bridge: &Arc<Bridge>) {
    let mut engine = engine(bridge);
    let mut scripts: BTreeMap<u64, AST> = BTreeMap::new();
    while let Ok(order) = orders.recv() {
        let report = match order {
            Order::Load { id, source } => Report::Loaded(match engine.compile(&source) {
                Ok(ast) => {
                    let functions = ast
                        .iter_functions()
                        .map(|function| (function.name.to_owned(), function.params.len()))
                        .collect();
                    scripts.insert(id, ast);
                    Ok(functions)
                }
                Err(error) => Err(ScriptError::Compile(error.to_string())),
            }),
            Order::Unload(id) => {
                scripts.remove(&id);
                continue;
            }
            Order::Call {
                id,
                function,
                arguments,
                budget,
            } => Report::Done(match scripts.get(&id) {
                None => Err(ScriptError::UnknownScript(ScriptHandle(id))),
                Some(ast) => {
                    engine.set_max_operations(budget.max(1));
                    let arguments: Vec<Dynamic> = arguments.iter().map(to_rhai).collect();
                    // The script's top-level statements are not run again:
                    // only the function is.
                    let options = CallFnOptions::new().eval_ast(false);
                    engine
                        .call_fn_with_options::<Dynamic>(
                            options,
                            &mut Scope::new(),
                            ast,
                            &function,
                            arguments,
                        )
                        .map_err(|error| call_error(&error))
                        .and_then(|value| from_rhai(value).map_err(ScriptError::Runtime))
                }
            }),
        };
        if !bridge.report(report) {
            return;
        }
    }
}

/// The port's ends of the channels to a running worker.
struct Worker {
    /// Orders to the worker.
    orders: Sender<Order>,
    /// The worker's reports.
    reports: Receiver<Report>,
    /// Answers to the running script's host calls.
    answers: Sender<Result<ScriptValue, String>>,
}

/// The scripting port implemented with Rhai.
pub struct RhaiScript {
    /// The worker, or `None` when its thread could not be started.
    worker: Option<Worker>,
    /// The number the next script gets.
    next_id: u64,
    /// Each loaded script's functions: name and parameter count.
    loaded: BTreeMap<ScriptHandle, Vec<(String, usize)>>,
}

impl std::fmt::Debug for RhaiScript {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RhaiScript")
            .field("running", &self.worker.is_some())
            .field("scripts", &self.loaded.len())
            .finish()
    }
}

impl Default for RhaiScript {
    fn default() -> Self {
        Self::new()
    }
}

impl RhaiScript {
    /// A new adapter with no scripts. Starts the interpreter's thread; if
    /// the system refuses one, every load reports an error.
    pub fn new() -> Self {
        let (orders, orders_in) = channel();
        let (reports_out, reports) = channel();
        let (answers, answers_in) = channel();
        let bridge = Arc::new(Bridge {
            reports: Mutex::new(reports_out),
            answers: Mutex::new(answers_in),
        });
        let started = std::thread::Builder::new()
            .name("scripts".to_owned())
            .spawn(move || work(&orders_in, &bridge));
        Self {
            worker: started.ok().map(|_| Worker {
                orders,
                reports,
                answers,
            }),
            next_id: 0,
            loaded: BTreeMap::new(),
        }
    }

    /// The error for a worker that is not there or has stopped.
    fn stopped() -> ScriptError {
        ScriptError::Runtime("the script interpreter is not running".to_owned())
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
        let worker = self.worker.as_ref().ok_or_else(Self::stopped)?;
        let id = self.next_id + 1;
        worker
            .orders
            .send(Order::Load {
                id,
                source: source.to_owned(),
            })
            .map_err(|_| Self::stopped())?;
        loop {
            match worker.reports.recv().map_err(|_| Self::stopped())? {
                Report::Loaded(Ok(functions)) => {
                    self.next_id = id;
                    let handle = ScriptHandle(id);
                    self.loaded.insert(handle, functions);
                    return Ok(handle);
                }
                Report::Loaded(Err(ScriptError::Compile(why))) => {
                    return Err(ScriptError::Compile(format!("{name}: {why}")));
                }
                Report::Loaded(Err(error)) => return Err(error),
                // Nothing else is owed while a script compiles.
                Report::Host { .. } | Report::Done(_) => {}
            }
        }
    }

    fn unload(&mut self, script: ScriptHandle) -> Result<(), ScriptError> {
        if self.loaded.remove(&script).is_none() {
            return Err(ScriptError::UnknownScript(script));
        }
        if let Some(worker) = &self.worker {
            // A worker that has stopped holds nothing to forget.
            let _ = worker.orders.send(Order::Unload(script.0));
        }
        Ok(())
    }

    fn has_function(&self, script: ScriptHandle, function: &str) -> bool {
        self.loaded
            .get(&script)
            .is_some_and(|functions| functions.iter().any(|(name, _)| name == function))
    }

    fn call(
        &mut self,
        script: ScriptHandle,
        function: &str,
        arguments: &[ScriptValue],
        host: &mut dyn ScriptHost,
        operation_budget: u64,
    ) -> Result<ScriptValue, ScriptError> {
        let functions = self
            .loaded
            .get(&script)
            .ok_or(ScriptError::UnknownScript(script))?;
        if !functions.iter().any(|(name, _)| name == function) {
            return Err(ScriptError::UnknownFunction(function.to_owned()));
        }
        if !functions
            .iter()
            .any(|(name, parameters)| name == function && *parameters == arguments.len())
        {
            return Err(ScriptError::Runtime(format!(
                "{function} does not take {} values",
                arguments.len()
            )));
        }
        let worker = self.worker.as_ref().ok_or_else(Self::stopped)?;
        worker
            .orders
            .send(Order::Call {
                id: script.0,
                function: function.to_owned(),
                arguments: arguments.to_vec(),
                budget: operation_budget,
            })
            .map_err(|_| Self::stopped())?;
        loop {
            match worker.reports.recv().map_err(|_| Self::stopped())? {
                Report::Host {
                    function,
                    arguments,
                } => {
                    let answer = host.call_host(&function, &arguments);
                    worker.answers.send(answer).map_err(|_| Self::stopped())?;
                }
                Report::Done(result) => return result,
                Report::Loaded(_) => {}
            }
        }
    }
}
