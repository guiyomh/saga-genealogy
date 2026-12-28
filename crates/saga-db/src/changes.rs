//! What a transaction changes, as another copy of the tree can apply it (a Saga addition, `port/notes.md`, M9): several computers edit one tree, each on its own copy, and the one that shares it keeps the order.
//!
//! A [`Watch`] set on the database hears of each transaction, undo and redo before it is written, and may refuse it. [`DbGeneric::apply`] writes what another computer did; it does not go to the undo queue, so that everyone undoes only their own actions.

use indexmap::IndexMap;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_model::tag::Tag;
use serde_json::{Value, json};

use crate::dbconst::{ObjKey, TXNADD, TXNUPD};
use crate::generic::{DbError, DbGeneric, DbObject, NAME_KEY, from_state, note};
use crate::txn::DbTxn;

/// The metadata key of the level from which a record is complete (`saga_calc::records::Level`), a Saga addition everyone who shares the tree sees.
pub const RECORD_LEVEL_KEY: &str = "saga-record-level";

/// The state of an object before and after a change, `None` where it does not exist.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectChange {
    pub key: ObjKey,
    pub handle: Handle,
    pub old: Option<Value>,
    pub new: Option<Value>,
}

/// What one transaction changed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Change {
    /// The description of the transaction.
    pub message: String,
    /// A batch keeps no record of what it changed: only the whole tree tells.
    pub batch: bool,
    /// Each object once.
    pub objects: Vec<ObjectChange>,
    /// The home person afterwards, when people are deleted: a merge gives the role to the one kept.
    pub home: Option<Handle>,
}

impl Change {
    /// What `txn` did, or what undoing it does.
    pub fn of(txn: &DbTxn, undo: bool) -> Self {
        let mut objects: IndexMap<(i32, Handle), ObjectChange> = IndexMap::new();
        for record in &txn.records {
            let Some(key) = ObjKey::from_number(record.obj_type) else {
                continue;
            };
            objects
                .entry((record.obj_type, record.handle.clone()))
                .and_modify(|object| object.new.clone_from(&record.new_data))
                .or_insert_with(|| ObjectChange {
                    key,
                    handle: record.handle.clone(),
                    old: record.old_data.clone(),
                    new: record.new_data.clone(),
                });
        }
        let mut objects: Vec<ObjectChange> = objects.into_values().collect();
        objects.retain(|object| object.old != object.new);
        if undo {
            for object in &mut objects {
                std::mem::swap(&mut object.old, &mut object.new);
            }
        }
        Change {
            message: txn.get_description().to_owned(),
            batch: txn.batch,
            objects,
            home: None,
        }
    }

    /// Several changes made one after the other, as one that has the message of the first; `None` when nothing is changed in the end.
    pub fn merged(changes: impl IntoIterator<Item = Change>) -> Option<Self> {
        let mut changes = changes.into_iter();
        let mut merged = changes.next()?;
        for change in changes {
            merged.batch |= change.batch;
            merged.home = change.home.or(merged.home);
            for object in change.objects {
                let same = |o: &&mut ObjectChange| o.key == object.key && o.handle == object.handle;
                match merged.objects.iter_mut().find(same) {
                    Some(before) => before.new = object.new,
                    None => merged.objects.push(object),
                }
            }
        }
        merged.objects.retain(|object| object.old != object.new);
        (!merged.is_empty()).then_some(merged)
    }

    /// Whether there is nothing to tell the others.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty() && !self.batch
    }

    fn object(&self, handle: &str) -> Option<&ObjectChange> {
        self.objects.iter().find(|object| object.handle == handle)
    }

    pub fn to_json(&self) -> Value {
        let objects: Vec<Value> = self
            .objects
            .iter()
            .map(|object| {
                json!({
                    "class": object.key.class_name(),
                    "handle": object.handle,
                    "old": object.old,
                    "new": object.new,
                })
            })
            .collect();
        json!({"message": self.message, "objects": objects, "home": self.home})
    }

    /// `None` when `value` is not a change.
    pub fn from_json(value: &Value) -> Option<Self> {
        let state = |value: &Value| (!value.is_null()).then(|| value.clone());
        let objects = value["objects"].as_array()?.iter().map(|object| {
            Some(ObjectChange {
                key: ObjKey::from_class_name(object["class"].as_str()?)?,
                handle: object["handle"].as_str()?.to_owned(),
                old: state(&object["old"]),
                new: state(&object["new"]),
            })
        });
        Some(Change {
            message: value["message"].as_str().unwrap_or_default().to_owned(),
            batch: false,
            objects: objects.collect::<Option<_>>()?,
            home: value["home"].as_str().map(str::to_owned),
        })
    }
}

/// A change that a [`Watch`] does not allow; the field is the reason, in the user's language, shown as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// Hears of the changes made here.
pub trait Watch: std::fmt::Debug {
    /// Before a change is written; the text of a refusal is shown to the user.
    fn ask(&mut self, change: &Change) -> Result<(), Refused>;

    /// The change allowed was written, or could not be.
    fn done(&mut self, change: &Change, written: bool);
}

/// Call `$db.$method::<T>($args)` for the class of `$key`.
macro_rules! of_class {
    ($key:expr, $db:ident.$method:ident($($arg:expr),*)) => {
        match $key {
            ObjKey::Person => $db.$method::<Person>($($arg),*),
            ObjKey::Family => $db.$method::<Family>($($arg),*),
            ObjKey::Source => $db.$method::<Source>($($arg),*),
            ObjKey::Event => $db.$method::<Event>($($arg),*),
            ObjKey::Media => $db.$method::<Media>($($arg),*),
            ObjKey::Place => $db.$method::<Place>($($arg),*),
            ObjKey::Repository => $db.$method::<Repository>($($arg),*),
            ObjKey::Note => $db.$method::<Note>($($arg),*),
            ObjKey::Tag => $db.$method::<Tag>($($arg),*),
            ObjKey::Citation => $db.$method::<Citation>($($arg),*),
        }
    };
}

impl DbGeneric {
    /// Set who hears of the changes made here, or nobody.
    pub fn set_watch(&mut self, watch: Option<Box<dyn Watch>>) {
        self.watch = watch;
    }

    pub fn has_watch(&self) -> bool {
        self.watch.is_some()
    }

    /// What `txn` does, for the watch; `None` when nobody listens or nothing changes.
    pub(crate) fn watched(&self, txn: &DbTxn, undo: bool) -> Option<Change> {
        self.watch.as_ref()?;
        let mut change = Change::of(txn, undo);
        if change
            .objects
            .iter()
            .any(|object| object.key == ObjKey::Person && object.new.is_none())
        {
            change.home = self.get_default_handle();
        }
        (!change.is_empty()).then_some(change)
    }

    pub(crate) fn ask_watch(&mut self, change: Option<&Change>) -> Result<(), DbError> {
        match (&mut self.watch, change) {
            (Some(watch), Some(change)) => watch
                .ask(change)
                .map_err(|Refused(reason)| DbError::Refused(reason)),
            _ => Ok(()),
        }
    }

    pub(crate) fn tell_watch(&mut self, change: Option<&Change>, written: bool) {
        if let (Some(watch), Some(change)) = (&mut self.watch, change) {
            watch.done(change, written);
        }
    }

    /// Whether `change` can be made on the tree as it is: its objects are still as it found them, what it links to exists, nothing is left linking to what it deletes, and it takes no ID already used. Else [`DbError::Changed`].
    pub fn check_change(&self, change: &Change) -> Result<(), DbError> {
        for object in &change.objects {
            if self.get_raw_data(object.key, &object.handle) != object.old {
                return Err(DbError::Changed);
            }
            match &object.new {
                Some(new) => of_class!(object.key, self.check_links(change, object, new))?,
                None => {
                    let backlinks = self.find_backlink_handles(&object.handle, None);
                    if backlinks.iter().any(|(_, h)| change.object(h).is_none()) {
                        return Err(DbError::Changed);
                    }
                }
            }
        }
        Ok(())
    }

    fn check_links<T: DbObject>(
        &self,
        change: &Change,
        object: &ObjectChange,
        new: &Value,
    ) -> Result<(), DbError> {
        let state: T = from_state(new)?;
        if state.handle() != Some(&object.handle) {
            return Err(DbError::Handle(object.handle.clone()));
        }
        // A link that was already broken is not this change's.
        let before = match &object.old {
            Some(old) => from_state::<T>(old)?.get_referenced_handles_recursively(),
            None => Vec::new(),
        };
        for reference in state.get_referenced_handles_recursively() {
            let (class, handle) = &reference;
            let there = match (change.object(handle), ObjKey::from_class_name(class)) {
                (Some(object), _) => object.new.is_some(),
                (None, Some(key)) => self.has_handle(key, handle),
                (None, None) => true,
            };
            if !there && !before.contains(&reference) {
                return Err(DbError::Changed);
            }
        }
        if object.old.is_none()
            && let Some(id) = state.db_saga_id()
            && let Some(other) = self.get_raw_from_id_data(T::KEY, id)
            && other["handle"]
                .as_str()
                .is_none_or(|other| change.object(other).is_none())
        {
            return Err(DbError::Changed);
        }
        Ok(())
    }

    /// Write what another computer changed, and emit its signals; it cannot be undone here. `checked`: only when [`Self::check_change`] allows it; else the objects take their new state whatever they are. `false` when the tree was already so.
    pub fn apply(&mut self, change: &Change, checked: bool) -> Result<bool, DbError> {
        if checked {
            self.check_change(change)?;
        }
        let mut trans = self.transaction_begin(&change.message, false);
        if let Err(error) = self.write_objects(change, &mut trans) {
            self.transaction_abort(&mut trans);
            return Err(error);
        }
        if trans.is_empty() {
            self.transaction_abort(&mut trans);
            return Ok(false);
        }
        if let Some(home) = &change.home
            && self
                .get_default_handle()
                .is_some_and(|now| change.object(&now).is_some_and(|o| o.new.is_none()))
        {
            self.set_default_person_handle(Some(home));
        }
        self.write_transaction(&mut trans)?;
        Ok(true)
    }

    /// Write a change the user accepted, which another program of this computer prepared on a copy of the tree: when [`Self::check_change`] allows it, and as a transaction made here, which can be undone and which the watch hears of.
    pub fn apply_own(&mut self, change: &Change) -> Result<(), DbError> {
        self.check_change(change)?;
        self.with_txn(&change.message, |db, trans| db.write_objects(change, trans))
    }

    /// Give each object of a change its new state, unless it has it.
    fn write_objects(&mut self, change: &Change, trans: &mut DbTxn) -> Result<(), DbError> {
        for object in &change.objects {
            let old = self.get_raw_data(object.key, &object.handle);
            if old == object.new {
                continue;
            }
            match &object.new {
                Some(new) => self.write_state(object.key, &object.handle, old, new, trans)?,
                None => {
                    // What it is not to do on a tree open for reading, it does here all the same: the change is not the user's.
                    let readonly = std::mem::replace(&mut self.readonly, false);
                    self.remove(object.key, &object.handle, trans);
                    self.readonly = readonly;
                }
            }
        }
        Ok(())
    }

    /// Give the object of a class known by its key the state `new`.
    pub(crate) fn write_state(
        &mut self,
        key: ObjKey,
        handle: &str,
        old: Option<Value>,
        new: &Value,
        trans: &mut DbTxn,
    ) -> Result<(), DbError> {
        of_class!(key, self.put_state(handle, old, new, trans))
    }

    /// Give an object exactly the state another computer gave it, its change time included.
    fn put_state<T: DbObject>(
        &mut self,
        handle: &str,
        old: Option<Value>,
        new: &Value,
        trans: &mut DbTxn,
    ) -> Result<(), DbError> {
        let object: T = from_state(new)?;
        note(&self.fault, self.storage.put(T::KEY, handle, new));
        self.update_backlinks(&object, handle, trans);
        let kind = if old.is_some() { TXNUPD } else { TXNADD };
        trans.add(
            T::KEY.number(),
            kind,
            handle.to_owned(),
            old.clone(),
            Some(new.clone()),
        );
        self.count_object(&object, old.as_ref());
        Ok(())
    }

    /// What the tree holds beside its objects and everyone sees: its title, home person, name formats, media folder, owner, surname groups and the level from which a record is complete. To know when they change.
    pub fn shared_settings(&self) -> Value {
        let get = |key: &str| self.get_metadata(key, Value::Null);
        let groups: Vec<Value> = self
            .get_name_group_keys()
            .iter()
            .map(|name| json!([name, self.get_name_group_mapping(name)]))
            .collect();
        json!({
            "title": get(NAME_KEY),
            "home": self.get_default_handle(),
            "formats": self.name_formats,
            "media": self.own_mediapath(),
            "owner": get("researcher"),
            "groups": groups,
            "records": get(RECORD_LEVEL_KEY),
        })
    }

    /// Take the [`Self::shared_settings`] of another copy of the tree.
    pub fn take_settings(&mut self, other: &DbGeneric) {
        if self.shared_settings() == other.shared_settings() {
            return;
        }
        self.set_metadata(NAME_KEY, other.get_metadata(NAME_KEY, Value::Null));
        self.set_default_person_handle(other.get_default_handle().as_deref());
        self.name_formats.clone_from(&other.name_formats);
        self.set_metadata("name_formats", Value::Array(self.name_formats.clone()));
        self.set_mediapath(other.own_mediapath().as_deref());
        let owner = other.get_researcher().clone();
        self.set_researcher(&owner);
        self.set_metadata(
            RECORD_LEVEL_KEY,
            other.get_metadata(RECORD_LEVEL_KEY, Value::Null),
        );
        for name in self.get_name_group_keys() {
            self.set_name_group_mapping(&name, None);
        }
        for name in other.get_name_group_keys() {
            let group = other.get_name_group_mapping(&name);
            self.set_name_group_mapping(&name, Some(&group));
        }
    }
}
