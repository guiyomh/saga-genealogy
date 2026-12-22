//! Port of gramps/gen/utils/callman.py: `CallbackManager`, which connects a view or an editor to the database's object signals and calls it only for the handles it registered.
//!
//! The database is not kept in the manager, as Rust does not let a view hold the database it shares: the methods that connect or disconnect take it (`port/notes.md`, M7). A callback is called with the affected handles, and with no handle for the `-rebuild` signals that Gramps calls without argument.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use saga_db::generic::DbGeneric;
use saga_model::baseobj::{BaseObject, Handle};

pub const PERSONKEY: &str = "person";
pub const FAMILYKEY: &str = "family";
pub const EVENTKEY: &str = "event";
pub const PLACEKEY: &str = "place";
pub const MEDIAKEY: &str = "media";
pub const SOURCEKEY: &str = "source";
pub const CITATIONKEY: &str = "citation";
pub const REPOKEY: &str = "repository";
pub const NOTEKEY: &str = "note";
pub const TAGKEY: &str = "tag";

pub const ADD: &str = "-add";
pub const UPDATE: &str = "-update";
pub const DELETE: &str = "-delete";
pub const REBUILD: &str = "-rebuild";

/// `KEYS`.
pub const KEYS: [&str; 10] = [
    PERSONKEY,
    FAMILYKEY,
    EVENTKEY,
    PLACEKEY,
    MEDIAKEY,
    SOURCEKEY,
    CITATIONKEY,
    REPOKEY,
    NOTEKEY,
    TAGKEY,
];
/// `METHODS`.
pub const METHODS: [&str; 4] = [ADD, UPDATE, DELETE, REBUILD];
/// `METHODS_LIST`.
pub const METHODS_LIST: [&str; 3] = [ADD, UPDATE, DELETE];
/// `METHODS_NONE`.
pub const METHODS_NONE: [&str; 1] = [REBUILD];

/// A function called with the handles a signal affected.
pub type Callback = Rc<dyn Fn(&[Handle])>;

/// The handles to track, by key of `KEYS`.
pub type HandleDict = HashMap<&'static str, Vec<Handle>>;

/// `CLASS2KEY`.
pub fn class2key(classname: &str) -> Option<&'static str> {
    Some(match classname {
        "Person" => PERSONKEY,
        "Family" => FAMILYKEY,
        "Event" => EVENTKEY,
        "Place" => PLACEKEY,
        "Media" => MEDIAKEY,
        "Source" => SOURCEKEY,
        "Citation" => CITATIONKEY,
        "Repository" => REPOKEY,
        "Note" => NOTEKEY,
        "Tag" => TAGKEY,
        _ => return None,
    })
}

fn empty_dict() -> HandleDict {
    KEYS.iter().map(|key| (*key, Vec::new())).collect()
}

#[derive(Default)]
struct Inner {
    handles: HandleDict,
    callbacks: HashMap<String, Callback>,
}

impl Inner {
    /// `__do_callback`.
    fn do_callback(&self, signal: &str, arg: Option<&[Handle]>) -> Option<(Callback, Vec<Handle>)> {
        let key = signal.split('-').next().unwrap_or_default();
        let registered = self.handles.get(key)?;
        let callback = self.callbacks.get(signal)?.clone();
        match arg {
            Some(handles) => {
                let affected: Vec<Handle> = registered
                    .iter()
                    .filter(|h| handles.contains(h))
                    .cloned()
                    .collect();
                (!affected.is_empty()).then_some((callback, affected))
            }
            None => (!registered.is_empty()).then_some((callback, Vec::new())),
        }
    }
}

/// `CallbackManager`.
pub struct CallbackManager {
    inner: Rc<RefCell<Inner>>,
    /// The database keys of the connected signals.
    connected: HashMap<String, usize>,
    custom_signal_keys: Vec<usize>,
}

impl Default for CallbackManager {
    fn default() -> Self {
        Self::new()
    }
}

impl CallbackManager {
    /// `__init__`.
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(Inner {
                handles: empty_dict(),
                callbacks: HashMap::new(),
            })),
            connected: HashMap::new(),
            custom_signal_keys: Vec::new(),
        }
    }

    /// `disconnect_all`: disconnect from the database and forget the callbacks.
    pub fn disconnect_all(&mut self, db: &mut DbGeneric) {
        for key in self.custom_signal_keys.drain(..) {
            db.disconnect(key);
        }
        for (_, key) in self.connected.drain() {
            db.disconnect(key);
        }
        self.inner.borrow_mut().callbacks.clear();
    }

    /// `register_obj`: track the primary objects `baseobj` references, directly only or also through its secondary objects.
    pub fn register_obj<T: BaseObject + ?Sized>(&mut self, baseobj: &T, directonly: bool) {
        let dict = if directonly {
            directhandledict(baseobj)
        } else {
            handledict(baseobj)
        };
        self.register_handles(&dict);
    }

    /// `register_handles`: add handles to track.
    pub fn register_handles(&mut self, ahandledict: &HandleDict) {
        let mut inner = self.inner.borrow_mut();
        for key in KEYS {
            if let Some(handles) = ahandledict.get(key) {
                let list = inner.handles.entry(key).or_default();
                for handle in handles {
                    if !list.contains(handle) {
                        list.push(handle.clone());
                    }
                }
            }
        }
    }

    /// `unregister_handles`: stop tracking handles.
    pub fn unregister_handles(&mut self, ahandledict: &HandleDict) {
        let mut inner = self.inner.borrow_mut();
        for key in KEYS {
            if let Some(handles) = ahandledict.get(key) {
                let list = inner.handles.entry(key).or_default();
                for handle in handles {
                    if let Some(index) = list.iter().position(|h| h == handle) {
                        list.remove(index);
                    }
                }
            }
        }
    }

    /// `unregister_all`.
    pub fn unregister_all(&mut self) {
        self.inner.borrow_mut().handles = empty_dict();
    }

    /// The handles tracked under `key`.
    pub fn registered(&self, key: &str) -> Vec<Handle> {
        self.inner
            .borrow()
            .handles
            .get(key)
            .cloned()
            .unwrap_or_default()
    }

    /// `register_callbacks`: the callback of a key (`person`) serves its four signals, that of a signal (`person-add`) that signal only, and replaces an earlier one. A signal already connected is disconnected from `db`.
    pub fn register_callbacks(&mut self, db: &mut DbGeneric, callbackdict: &[(&str, Callback)]) {
        let get = |name: &str| {
            callbackdict
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, f)| f.clone())
        };
        for key in KEYS {
            if let Some(function) = get(key) {
                for method in METHODS {
                    self.add_callback(db, &format!("{key}{method}"), function.clone());
                }
            }
            for method in METHODS {
                let signal = format!("{key}{method}");
                if let Some(function) = get(&signal) {
                    self.add_callback(db, &signal, function);
                }
            }
        }
    }

    /// `connect_all`: connect the signals of `keys` to the callbacks registered.
    pub fn connect_all(&mut self, db: &mut DbGeneric, keys: &[&str]) {
        for key in keys {
            for method in METHODS_LIST {
                let signal = format!("{key}{method}");
                self.do_unconnect(db, &signal);
                if let Some(id) = db.connect(&signal, self.callbackcreator(&signal, false)) {
                    self.connected.insert(signal, id);
                }
            }
            for method in METHODS_NONE {
                let signal = format!("{key}{method}");
                self.do_unconnect(db, &signal);
                if let Some(id) = db.connect(&signal, self.callbackcreator(&signal, true)) {
                    self.connected.insert(signal, id);
                }
            }
        }
    }

    /// `add_db_signal`: a database signal outside the object signals.
    pub fn add_db_signal(&mut self, db: &mut DbGeneric, name: &str, callback: Callback) {
        if let Some(id) = db.connect(name, Box::new(move |handles| callback(handles))) {
            self.custom_signal_keys.push(id);
        }
    }

    /// `__add_callback`.
    fn add_callback(&mut self, db: &mut DbGeneric, signal: &str, callback: Callback) {
        self.do_unconnect(db, signal);
        self.inner
            .borrow_mut()
            .callbacks
            .insert(signal.to_owned(), callback);
    }

    /// `__do_unconnect`.
    fn do_unconnect(&mut self, db: &mut DbGeneric, signal: &str) {
        if let Some(key) = self.connected.remove(signal) {
            db.disconnect(key);
        }
    }

    /// `__callbackcreator`.
    fn callbackcreator(&self, signal: &str, noarg: bool) -> saga_db::generic::SignalCallback {
        let inner = Rc::clone(&self.inner);
        let signal = signal.to_owned();
        Box::new(move |handles| {
            let call = inner
                .borrow()
                .do_callback(&signal, (!noarg).then_some(handles));
            if let Some((callback, affected)) = call {
                callback(&affected);
            }
        })
    }
}

/// `directhandledict`: the primary objects `baseobj` references directly.
pub fn directhandledict<T: BaseObject + ?Sized>(baseobj: &T) -> HandleDict {
    let mut handles = empty_dict();
    for (classn, handle) in baseobj.get_referenced_handles() {
        if let Some(key) = class2key(&classn) {
            handles.entry(key).or_default().push(handle);
        }
    }
    handles
}

/// `handledict`: the primary objects `baseobj` references, directly or through its secondary objects.
pub fn handledict<T: BaseObject + ?Sized>(baseobj: &T) -> HandleDict {
    let mut handles = empty_dict();
    for (classn, handle) in baseobj.get_referenced_handles_recursively() {
        if let Some(key) = class2key(&classn) {
            handles.entry(key).or_default().push(handle);
        }
    }
    handles
}
