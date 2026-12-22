//! Port of gramps/gen/utils/callback.py
//!
//! `Callback`: the signals of the database code, a subset of GObject's signals. A class that emits signals declares them with the types of their arguments; functions connect to a signal and are called, in connection order, each time it is emitted.
//!
//! Deviations (`port/notes.md`, M5):
//! - the methods take `&self` (the maps are in cells), so that a callback holding the emitter can emit again, as Gramps' recursion tests do;
//! - arguments are [`Arg`] values and the declared types [`ArgType`], checked as `isinstance` checks them; `ArgType::Object` takes any argument, as `object` does;
//! - `disable_all_signals`, `enable_all_signals` and `log_all` act on the current thread, not on the process: Rust tests run in parallel threads;
//! - a callback that panics is caught and reported through `_warn`, as Gramps catches the exception; the warnings give the caller's file and line but not its function, which Rust does not know (`?`).

use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::fmt;
use std::panic::{AssertUnwindSafe, Location, catch_unwind};
use std::rc::Rc;

use indexmap::IndexMap;

/// A signal argument.
#[derive(Clone)]
pub enum Arg {
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<Arg>),
    Dict(Vec<(Arg, Arg)>),
    /// Any other value, as an instance of a class.
    Object(Rc<dyn Any>),
}

impl Arg {
    /// A list of strings, as the database's object signals carry their handles.
    pub fn handles(handles: &[String]) -> Arg {
        Arg::List(handles.iter().cloned().map(Arg::Str).collect())
    }

    /// The strings of the argument: itself for a string, those of a list, none otherwise.
    pub fn strings(&self) -> Vec<String> {
        match self {
            Arg::Str(s) => vec![s.clone()],
            Arg::List(items) => items
                .iter()
                .filter_map(|item| match item {
                    Arg::Str(s) => Some(s.clone()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Python's `repr(type(arg))`.
    fn type_repr(&self) -> String {
        match self {
            Arg::Int(_) => "<class 'int'>".to_owned(),
            Arg::Float(_) => "<class 'float'>".to_owned(),
            Arg::Str(_) => "<class 'str'>".to_owned(),
            Arg::List(_) => "<class 'list'>".to_owned(),
            Arg::Dict(_) => "<class 'dict'>".to_owned(),
            Arg::Object(_) => "<class 'object'>".to_owned(),
        }
    }
}

impl fmt::Debug for Arg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Arg::Int(i) => write!(f, "{i}"),
            Arg::Float(x) => write!(f, "{x:?}"),
            Arg::Str(s) => write!(f, "'{s}'"),
            Arg::List(items) => f.debug_list().entries(items).finish(),
            Arg::Dict(items) => f
                .debug_map()
                .entries(items.iter().map(|(k, v)| (k, v)))
                .finish(),
            Arg::Object(_) => write!(f, "<object>"),
        }
    }
}

/// The declared type of a signal argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgType {
    Int,
    Float,
    Str,
    List,
    Dict,
    /// `object`: any argument.
    Object,
    /// A class: an [`Arg::Object`] holding a value of that Rust type.
    Class(TypeId, &'static str),
}

impl ArgType {
    /// The class `T`.
    pub fn class<T: Any>() -> ArgType {
        ArgType::Class(TypeId::of::<T>(), std::any::type_name::<T>())
    }

    /// `isinstance(arg, self)`.
    fn is_instance(&self, arg: &Arg) -> bool {
        match (self, arg) {
            (ArgType::Object, _) => true,
            (ArgType::Int, Arg::Int(_))
            | (ArgType::Float, Arg::Float(_))
            | (ArgType::Str, Arg::Str(_))
            | (ArgType::List, Arg::List(_))
            | (ArgType::Dict, Arg::Dict(_)) => true,
            (ArgType::Class(id, _), Arg::Object(value)) => (**value).type_id() == *id,
            _ => false,
        }
    }

    /// Python's `repr` of the type.
    fn repr(&self) -> String {
        match self {
            ArgType::Int => "<class 'int'>".to_owned(),
            ArgType::Float => "<class 'float'>".to_owned(),
            ArgType::Str => "<class 'str'>".to_owned(),
            ArgType::List => "<class 'list'>".to_owned(),
            ArgType::Dict => "<class 'dict'>".to_owned(),
            ArgType::Object => "<class 'object'>".to_owned(),
            ArgType::Class(_, name) => format!("<class '{name}'>"),
        }
    }
}

/// The signature of a signal: `None` for a signal without argument.
pub type Signature = Option<Vec<ArgType>>;

/// A connected function.
pub type CallbackFn = Rc<RefCell<dyn FnMut(&[Arg])>>;

/// A connected function and its key.
type Connected = (usize, CallbackFn);

/// The function `_warn` writes with (replaced by tests, as Gramps' tests replace `_warn`).
pub type WarnFn = Box<dyn Fn(&str)>;

thread_local! {
    /// `__BLOCK_ALL_SIGNALS`, per thread.
    static BLOCK_ALL_SIGNALS: Cell<bool> = const { Cell::new(false) };
    /// `__LOG_ALL`, per thread.
    static LOG_ALL: Cell<bool> = const { Cell::new(false) };
}

/// `Callback`.
pub struct Callback {
    /// `self.__class__.__name__`, for the log and warnings.
    class_name: String,
    /// `__enable_logging`.
    enable_logging: Cell<bool>,
    /// `__block_instance_signals`.
    block_instance_signals: Cell<bool>,
    /// `__callback_map`.
    callback_map: RefCell<IndexMap<String, Vec<Connected>>>,
    /// `__signal_map`.
    signal_map: IndexMap<String, Signature>,
    /// `_current_key`.
    current_key: Cell<usize>,
    /// `_current_signals`.
    current_signals: RefCell<Vec<String>>,
    /// A replacement of `_warn`.
    warn: RefCell<Option<WarnFn>>,
}

impl fmt::Debug for Callback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Callback")
            .field("class_name", &self.class_name)
            .field("signals", &self.signal_map.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl Callback {
    /// `Callback.__init__` for a class declaring `signals` (its `__signals__`).
    pub fn new(class_name: &str, signals: &[(&str, Signature)]) -> Self {
        Self::with_classes(class_name, &[signals])
    }

    /// `Callback.__init__` for a class whose inheritance tree declares `classes`, the class first, then its bases depth first, as `trav` lists them. A signal declared twice is a clash, which Gramps reports on the standard error.
    pub fn with_classes(class_name: &str, classes: &[&[(&str, Signature)]]) -> Self {
        let mut signal_map = IndexMap::new();
        for signals in classes {
            for (name, signature) in *signals {
                if signal_map.contains_key(*name) {
                    eprintln!("Warning: signal name clash: {name}");
                }
                signal_map.insert((*name).to_owned(), signature.clone());
            }
        }
        let callback = Self {
            class_name: class_name.to_owned(),
            enable_logging: Cell::new(false),
            block_instance_signals: Cell::new(false),
            callback_map: RefCell::new(IndexMap::new()),
            signal_map,
            current_key: Cell::new(0),
            current_signals: RefCell::new(Vec::new()),
            warn: RefCell::new(None),
        };
        callback.log(&format!(
            "registered signals: \n   {}\n",
            callback
                .signal_map
                .iter()
                .map(|(k, v)| format!("{k}: {}", signature_repr(v)))
                .collect::<Vec<_>>()
                .join("\n   ")
        ));
        callback
    }

    /// The signals this instance can emit.
    pub fn signals(&self) -> impl Iterator<Item = &str> {
        self.signal_map.keys().map(String::as_str)
    }

    /// `connect`: call `callback` each time `signal_name` is emitted; the key `disconnect` takes, `None` for a signal the class does not declare.
    pub fn connect(
        &self,
        signal_name: &str,
        callback: impl FnMut(&[Arg]) + 'static,
    ) -> Option<usize> {
        self.connect_rc(signal_name, Rc::new(RefCell::new(callback)))
    }

    /// `connect` with a shared function.
    pub fn connect_rc(&self, signal_name: &str, callback: CallbackFn) -> Option<usize> {
        if !self.signal_map.contains_key(signal_name) {
            self.log(&format!(
                "Warning: attempt to connect to unknown signal: {signal_name}\n"
            ));
            return None;
        }
        let key = self.current_key.get() + 1;
        self.current_key.set(key);
        self.log(&format!(
            "Connecting callback to signal: {signal_name} with key: {key}\n"
        ));
        self.callback_map
            .borrow_mut()
            .entry(signal_name.to_owned())
            .or_default()
            .push((key, callback));
        Some(key)
    }

    /// `disconnect`: forget the function connected under `key`.
    pub fn disconnect(&self, key: usize) {
        let mut map = self.callback_map.borrow_mut();
        for (signal_name, callbacks) in map.iter_mut() {
            if let Some(pos) = callbacks.iter().position(|(k, _)| *k == key) {
                self.log(&format!(
                    "Disconnecting callback from signal: {signal_name} with key: {key}\n"
                ));
                callbacks.remove(pos);
            }
        }
    }

    /// `disconnect_all`.
    pub fn disconnect_all(&self) {
        self.callback_map.borrow_mut().clear();
    }

    /// `emit`: call the functions connected to `signal_name` with `args`, after Gramps' checks; a failed check is reported through `_warn` and nothing is called.
    #[track_caller]
    pub fn emit(&self, signal_name: &str, args: &[Arg]) {
        if BLOCK_ALL_SIGNALS.with(Cell::get) || self.block_instance_signals.get() {
            return;
        }
        let caller = Location::caller();
        let frame_info = format!(
            "         from: file: {}\n               line: {}\n               func: ?\n",
            caller.file(),
            caller.line()
        );
        let Some(arg_types) = self.signal_map.get(signal_name) else {
            self.warn_msg(&format!(
                "Attempt to emit to unknown signal: {signal_name}\n{frame_info}"
            ));
            return;
        };
        if self
            .current_signals
            .borrow()
            .iter()
            .any(|s| s == signal_name)
        {
            self.warn_msg(&format!(
                "Signal recursion blocked. Signals was : {signal_name}\n{}",
                frame_info.replacen("         from", "        from", 1)
            ));
            return;
        }
        self.current_signals
            .borrow_mut()
            .push(signal_name.to_owned());
        self.emit_checked(signal_name, arg_types, args, &frame_info);
        let mut current = self.current_signals.borrow_mut();
        if let Some(pos) = current.iter().position(|s| s == signal_name) {
            current.remove(pos);
        }
    }

    /// The body of `emit`'s `try` block.
    fn emit_checked(
        &self,
        signal_name: &str,
        arg_types: &Signature,
        args: &[Arg],
        frame_info: &str,
    ) {
        if arg_types.is_none() && !args.is_empty() {
            self.warn_msg(&format!(
                "Signal emitted with wrong number of args: {signal_name}\n{frame_info}"
            ));
            return;
        }
        if !args.is_empty() {
            let arg_types = arg_types.as_deref().unwrap_or_default();
            if args.len() != arg_types.len() {
                self.warn_msg(&format!(
                    "Signal emitted with wrong number of args: {signal_name}\n{frame_info}"
                ));
                return;
            }
            for (arg, arg_type) in args.iter().zip(arg_types) {
                if !arg_type.is_instance(arg) {
                    self.warn_msg(&format!(
                        "Signal emitted with wrong arg types: {signal_name}\n{frame_info}    arg passed was: {arg:?}, type of arg passed {},  type should be: {}\n",
                        arg.type_repr(),
                        arg_type.repr()
                    ));
                    return;
                }
            }
        }
        let callbacks: Vec<Connected> = match self.callback_map.borrow().get(signal_name) {
            Some(callbacks) => callbacks.clone(),
            None => return,
        };
        self.log(&format!("emitting signal: {signal_name}\n"));
        for (key, function) in callbacks {
            self.log(&format!("Calling callback with key: {key}\n"));
            let Ok(mut function) = function.try_borrow_mut() else {
                self.warn_msg("Badly formed entry in callback map.\n");
                continue;
            };
            if let Err(panic) = catch_unwind(AssertUnwindSafe(|| (*function)(args))) {
                let message = panic
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_owned())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_default();
                self.warn_msg(&format!(
                    "Exception occurred in callback function.\n{message}\n"
                ));
            }
        }
    }

    /// `disable_signals`: block the signals of this instance.
    pub fn disable_signals(&self) {
        self.block_instance_signals.set(true);
    }

    /// `enable_signals`.
    pub fn enable_signals(&self) {
        self.block_instance_signals.set(false);
    }

    /// `disable_logging`.
    pub fn disable_logging(&self) {
        self.enable_logging.set(false);
    }

    /// `enable_logging`.
    pub fn enable_logging(&self) {
        self.enable_logging.set(true);
    }

    /// `_log`: on the standard error, when logging is on.
    fn log(&self, msg: &str) {
        if LOG_ALL.with(Cell::get) || self.enable_logging.get() {
            eprint!("{}: {msg}", self.class_name);
        }
    }

    /// Replace `_warn`, as Gramps' tests assign `t._warn`; `None` restores it.
    pub fn set_warn(&self, warn: Option<WarnFn>) {
        *self.warn.borrow_mut() = warn;
    }

    /// `_warn`: on the standard error, or through the replacement.
    fn warn_msg(&self, msg: &str) {
        match &*self.warn.borrow() {
            Some(warn) => warn(msg),
            None => eprint!("Warning: {}: {msg}", self.class_name),
        }
    }

    /// `log_all`, for the current thread.
    pub fn log_all(enable: bool) {
        LOG_ALL.with(|c| c.set(enable));
    }

    /// `disable_all_signals`, for the current thread.
    pub fn disable_all_signals() {
        BLOCK_ALL_SIGNALS.with(|c| c.set(true));
    }

    /// `enable_all_signals`, for the current thread.
    pub fn enable_all_signals() {
        BLOCK_ALL_SIGNALS.with(|c| c.set(false));
    }
}

/// Python's `str` of a signature, for the log.
fn signature_repr(signature: &Signature) -> String {
    match signature {
        None => "None".to_owned(),
        Some(types) => format!(
            "({})",
            types
                .iter()
                .map(ArgType::repr)
                .map(|r| format!("{r}, "))
                .collect::<String>()
                .trim_end()
        ),
    }
}
