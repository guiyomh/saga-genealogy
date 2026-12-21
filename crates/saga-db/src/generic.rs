//! Port of gramps/gen/db/generic.py
//!
//! `DbGeneric`, the database every Gramps backend shares, with the storage of `gramps/plugins/db/dbapi/dbapi.py` replaced by memory. Objects are stored as their JSON state, as Gramps 6 stores them, and every read builds a new object from it: changing an object changes the database only through `commit_*`, as in Gramps.
//!
//! Each table keeps its rows in insertion order (SQLite's rowid order, which an update keeps), and an index of Gramps IDs. The orders follow what SQLite returns for Gramps' queries: `SELECT handle FROM person` reads the primary key index, so handle lists are sorted; `SELECT gramps_id FROM person` reads the `gramps_id` index, so ID lists are sorted, equal IDs in insertion order; `SELECT handle, json_data FROM person` scans the table, so iterations follow insertion order.
//!
//! Ported as far as the file formats need it (`port/notes.md`, M3): add, commit, get, has, remove, iterate, ID templates, metadata, bookmarks, researcher, name groups, tags by name, transactions. The reference map is kept (`find_backlink_handles`), but its changes are not recorded in transactions (`REFERENCE_KEY` records, for undo). Not yet: undo, signals, the surname list, gender statistics, the sets of custom types, cursors, sorted handle lists, schema upgrades.

use std::fmt;

use indexmap::IndexMap;
use regex::Regex;
use saga_model::baseobj::{FromState, Handle, StateError};
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::researcher::Researcher;
use saga_model::src::Source;
use saga_model::tableobj::TableObject;
use saga_model::tag::Tag;
use serde_json::Value;

use crate::bookmarks::DbBookmarks;
use crate::clock;
use crate::dbconst::{ALL_KEYS, ObjKey, TXNADD, TXNDEL, TXNUPD};
use crate::id::{create_id, random_float_string};
use crate::pyformat::{PyFormatError, int_of_digits, isdigit, percent_int};
use crate::txn::DbTxn;

/// The errors Gramps raises from the database.
#[derive(Debug, Clone, PartialEq)]
pub enum DbError {
    /// `HandleError` of gramps/gen/errors.py.
    Handle(String),
    /// A stored state that does not build an object.
    State(StateError),
    /// The `TypeError` or `ValueError` of an ID template that `_validated_id_prefix` let through.
    Format(PyFormatError),
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbError::Handle(msg) => write!(f, "HandleError: {msg}"),
            DbError::State(err) => write!(f, "{err}"),
            DbError::Format(err) => write!(f, "{err:?}"),
        }
    }
}

impl std::error::Error for DbError {}

impl From<StateError> for DbError {
    fn from(err: StateError) -> Self {
        DbError::State(err)
    }
}

/// A class the database stores in a table of its own: the primary objects and `Tag`.
pub trait DbObject: TableObject + FromState + Clone + 'static {
    /// The table, `CLASS_TO_KEY_MAP[cls.__name__]`.
    const KEY: ObjKey;

    /// The Gramps ID; `None` for `Tag`, which has none.
    fn db_gramps_id(&self) -> Option<&str>;

    /// Set the Gramps ID; ignored by `Tag`.
    fn db_set_gramps_id(&mut self, gramps_id: String);
}

macro_rules! primary_db_object {
    ($($ty:ty => $key:ident),* $(,)?) => {$(
        impl DbObject for $ty {
            const KEY: ObjKey = ObjKey::$key;

            fn db_gramps_id(&self) -> Option<&str> {
                self.gramps_id().map(String::as_str)
            }

            fn db_set_gramps_id(&mut self, gramps_id: String) {
                self.set_gramps_id(Some(gramps_id));
            }
        }
    )*};
}

primary_db_object!(
    Person => Person,
    Family => Family,
    Source => Source,
    Event => Event,
    Media => Media,
    Place => Place,
    Repository => Repository,
    Note => Note,
    Citation => Citation,
);

impl DbObject for Tag {
    const KEY: ObjKey = ObjKey::Tag;

    fn db_gramps_id(&self) -> Option<&str> {
        None
    }

    fn db_set_gramps_id(&mut self, _gramps_id: String) {}
}

/// One table: rows in insertion order, and the index of the `gramps_id` column (or the `name` column of `tag`).
#[derive(Debug, Clone, Default)]
struct Table {
    rows: IndexMap<Handle, Value>,
    /// Secondary column value to the handles that hold it, in insertion order.
    index: IndexMap<String, Vec<Handle>>,
}

impl Table {
    fn secondary(key: ObjKey, data: &Value) -> Option<String> {
        let column = if key == ObjKey::Tag {
            "name"
        } else {
            "gramps_id"
        };
        data.get(column).and_then(Value::as_str).map(str::to_owned)
    }

    fn unindex(&mut self, key: ObjKey, handle: &str) {
        if let Some(old) = self.rows.get(handle).and_then(|d| Self::secondary(key, d))
            && let Some(handles) = self.index.get_mut(&old)
        {
            handles.retain(|h| h != handle);
            if handles.is_empty() {
                self.index.shift_remove(&old);
            }
        }
    }

    fn put(&mut self, key: ObjKey, handle: Handle, data: Value) {
        self.unindex(key, &handle);
        if let Some(value) = Self::secondary(key, &data) {
            let handles = self.index.entry(value).or_default();
            // Rows keep their place on update, as SQLite rows keep their rowid.
            let position = self.rows.get_index_of(&handle);
            handles.push(handle.clone());
            if position.is_some() {
                let rows = &self.rows;
                handles.sort_by_key(|h| rows.get_index_of(h).unwrap_or(usize::MAX));
            }
        }
        self.rows.insert(handle, data);
    }

    fn remove(&mut self, key: ObjKey, handle: &str) -> Option<Value> {
        self.unindex(key, handle);
        self.rows.shift_remove(handle)
    }

    fn first_with(&self, value: &str) -> Option<&Value> {
        self.index
            .get(value)
            .and_then(|hs| hs.first())
            .and_then(|h| self.rows.get(h))
    }
}

/// An ID template and the method `__id2user_format` makes from it.
#[derive(Debug, Clone)]
struct IdTemplate {
    /// `person_prefix`, `family_prefix`…: a Python format for one integer.
    prefix: String,
    /// The text before the `%0Nd` of the template, when it has that form.
    user_format_prefix: Option<String>,
    /// `pmap_index`, `fmap_index`…: where the search for a free ID starts.
    map_index: i64,
}

/// The `reference` table: one row per object and handle it references, in rowid order.
#[derive(Debug, Clone, Default)]
struct References {
    /// rowid to `(obj_handle, obj_class, ref_handle, ref_class)`.
    rows: std::collections::BTreeMap<u64, (Handle, String, Handle, String)>,
    /// `obj_handle` to the rowids of its rows.
    by_obj: std::collections::HashMap<Handle, Vec<u64>>,
    next_rowid: u64,
}

impl References {
    fn delete_obj(&mut self, obj_handle: &str) {
        for rowid in self.by_obj.remove(obj_handle).unwrap_or_default() {
            self.rows.remove(&rowid);
        }
    }

    fn insert(&mut self, obj_handle: &str, obj_class: &str, ref_handle: &str, ref_class: &str) {
        self.next_rowid += 1;
        let rowid = self.next_rowid;
        self.rows.insert(
            rowid,
            (
                obj_handle.to_owned(),
                obj_class.to_owned(),
                ref_handle.to_owned(),
                ref_class.to_owned(),
            ),
        );
        self.by_obj
            .entry(obj_handle.to_owned())
            .or_default()
            .push(rowid);
    }
}

/// `DbGeneric` over memory.
#[derive(Debug, Clone)]
pub struct DbGeneric {
    tables: Vec<Table>,
    references: References,
    templates: Vec<IdTemplate>,
    metadata: IndexMap<String, Value>,
    name_groups: IndexMap<String, String>,
    pub readonly: bool,
    pub name_formats: Vec<Value>,
    pub owner: Researcher,
    pub bookmarks: DbBookmarks,
    pub family_bookmarks: DbBookmarks,
    pub event_bookmarks: DbBookmarks,
    pub place_bookmarks: DbBookmarks,
    pub citation_bookmarks: DbBookmarks,
    pub source_bookmarks: DbBookmarks,
    pub repo_bookmarks: DbBookmarks,
    pub media_bookmarks: DbBookmarks,
    pub note_bookmarks: DbBookmarks,
}

impl Default for DbGeneric {
    fn default() -> Self {
        Self::new()
    }
}

/// The class letter and default template of each table, in key order (`DbGeneric.__init__`).
const DEFAULT_TEMPLATES: [(ObjKey, &str); 9] = [
    (ObjKey::Person, "I"),
    (ObjKey::Family, "F"),
    (ObjKey::Source, "S"),
    (ObjKey::Event, "E"),
    (ObjKey::Media, "O"),
    (ObjKey::Place, "P"),
    (ObjKey::Repository, "R"),
    (ObjKey::Note, "N"),
    (ObjKey::Citation, "C"),
];

fn default_letter(key: ObjKey) -> &'static str {
    DEFAULT_TEMPLATES
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, l)| *l)
        .unwrap_or("")
}

/// `DbGeneric._validated_id_prefix`.
pub fn validated_id_prefix(val: Option<&str>, default: &str) -> String {
    match val {
        Some(val) if !val.is_empty() => match percent_int(val, 1) {
            Ok(_) => val.to_owned(),
            Err(PyFormatError::Type(_)) => format!("{val}%d"),
            Err(PyFormatError::Value(_)) => format!("{default}%04d"),
        },
        _ => format!("{default}%04d"),
    }
}

/// The prefix part of `__id2user_format`: `(.*)%[0 ](\d+)[diu]$`, matched from the start.
fn user_format_prefix(id_pattern: &str) -> Option<String> {
    let re = Regex::new(r"^(.*)%[0 ](\d+)[diu]\n?\z").ok()?;
    re.captures(id_pattern)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_owned())
}

/// `data_to_object` for a stored state: a default object updated with the state, as `json_utils` builds it.
fn from_state<T: FromState>(data: &Value) -> Result<T, DbError> {
    let mut obj = T::default();
    obj.set_object_state(data)?;
    Ok(obj)
}

impl DbGeneric {
    /// `DbGeneric()` then `load`: an empty, open database with the default ID templates.
    pub fn new() -> Self {
        let mut db = Self {
            tables: vec![Table::default(); ALL_KEYS.len()],
            references: References::default(),
            templates: vec![
                IdTemplate {
                    prefix: String::new(),
                    user_format_prefix: None,
                    map_index: 0
                };
                ALL_KEYS.len()
            ],
            metadata: IndexMap::new(),
            name_groups: IndexMap::new(),
            readonly: false,
            name_formats: Vec::new(),
            owner: Researcher::default(),
            bookmarks: DbBookmarks::default(),
            family_bookmarks: DbBookmarks::default(),
            event_bookmarks: DbBookmarks::default(),
            place_bookmarks: DbBookmarks::default(),
            citation_bookmarks: DbBookmarks::default(),
            source_bookmarks: DbBookmarks::default(),
            repo_bookmarks: DbBookmarks::default(),
            media_bookmarks: DbBookmarks::default(),
            note_bookmarks: DbBookmarks::default(),
        };
        for (key, letter) in DEFAULT_TEMPLATES {
            db.set_id_prefix(key, Some(&format!("{letter}%04d")));
        }
        db
    }

    fn table(&self, key: ObjKey) -> &Table {
        &self.tables[key.index()]
    }

    fn table_mut(&mut self, key: ObjKey) -> &mut Table {
        &mut self.tables[key.index()]
    }

    // ---- ID templates -------------------------------------------------

    /// `set_<class>_id_prefix`.
    pub fn set_id_prefix(&mut self, key: ObjKey, val: Option<&str>) {
        let prefix = validated_id_prefix(val, default_letter(key));
        let template = &mut self.templates[key.index()];
        template.user_format_prefix = user_format_prefix(&prefix);
        template.prefix = prefix;
    }

    /// The template, `person_prefix`, `family_prefix`…
    pub fn id_prefix(&self, key: ObjKey) -> &str {
        &self.templates[key.index()].prefix
    }

    /// `pmap_index`, `fmap_index`…
    pub fn map_index(&self, key: ObjKey) -> i64 {
        self.templates[key.index()].map_index
    }

    /// `set_prefixes`.
    #[allow(clippy::too_many_arguments)]
    pub fn set_prefixes(
        &mut self,
        person: Option<&str>,
        media: Option<&str>,
        family: Option<&str>,
        source: Option<&str>,
        citation: Option<&str>,
        place: Option<&str>,
        event: Option<&str>,
        repository: Option<&str>,
        note: Option<&str>,
    ) {
        self.set_id_prefix(ObjKey::Person, person);
        self.set_id_prefix(ObjKey::Media, media);
        self.set_id_prefix(ObjKey::Family, family);
        self.set_id_prefix(ObjKey::Source, source);
        self.set_id_prefix(ObjKey::Citation, citation);
        self.set_id_prefix(ObjKey::Place, place);
        self.set_id_prefix(ObjKey::Event, event);
        self.set_id_prefix(ObjKey::Repository, repository);
        self.set_id_prefix(ObjKey::Note, note);
    }

    /// `id2user_format`, `fid2user_format`…: rewrite an ID that starts with the template's text and continues with digits in the template's format.
    pub fn id2user_format(&self, key: ObjKey, gramps_id: &str) -> Result<String, DbError> {
        let template = &self.templates[key.index()];
        if let Some(prefix) = &template.user_format_prefix
            && !gramps_id.is_empty()
            && let Some(number) = gramps_id.strip_prefix(prefix.as_str())
            && isdigit(number)
        {
            let value = int_of_digits(number).ok_or_else(|| {
                DbError::Format(PyFormatError::Value(format!(
                    "invalid literal for int() with base 10: '{number}'"
                )))
            })?;
            return percent_int(&template.prefix, value).map_err(DbError::Format);
        }
        Ok(gramps_id.to_owned())
    }

    /// `_find_next_gramps_id` and `find_next_<class>_gramps_id`.
    pub fn find_next_gramps_id(&mut self, key: ObjKey) -> Result<String, DbError> {
        let prefix = self.templates[key.index()].prefix.clone();
        let mut map_index = self.templates[key.index()].map_index;
        let mut index = percent_int(&prefix, map_index).map_err(DbError::Format)?;
        while self.has_gramps_id(key, &index) {
            map_index += 1;
            index = percent_int(&prefix, map_index).map_err(DbError::Format)?;
        }
        self.templates[key.index()].map_index = map_index + 1;
        Ok(index)
    }

    // ---- reading ------------------------------------------------------

    /// `_has_handle`.
    pub fn has_handle(&self, key: ObjKey, handle: &str) -> bool {
        self.table(key).rows.contains_key(handle)
    }

    /// `_has_gramps_id`.
    pub fn has_gramps_id(&self, key: ObjKey, gramps_id: &str) -> bool {
        key != ObjKey::Tag && self.table(key).index.contains_key(gramps_id)
    }

    /// `_get_raw_data`: the stored state.
    pub fn get_raw_data(&self, key: ObjKey, handle: &str) -> Option<&Value> {
        self.table(key).rows.get(handle)
    }

    /// `_get_raw_from_id_data`.
    pub fn get_raw_from_id_data(&self, key: ObjKey, gramps_id: &str) -> Option<&Value> {
        if key == ObjKey::Tag {
            return None;
        }
        self.table(key).first_with(gramps_id)
    }

    /// `_get_from_handle`: a `HandleError` for an empty or unknown handle.
    pub fn get_from_handle<T: DbObject>(&self, handle: &str) -> Result<T, DbError> {
        if handle.is_empty() {
            return Err(DbError::Handle("Handle is empty".to_owned()));
        }
        match self.get_raw_data(T::KEY, handle) {
            Some(data) => from_state(data),
            None => Err(DbError::Handle(format!("Handle {handle} not found"))),
        }
    }

    /// `get_<class>_from_gramps_id`: `None` when no object has that ID.
    pub fn get_from_gramps_id<T: DbObject>(&self, gramps_id: &str) -> Result<Option<T>, DbError> {
        match self.get_raw_from_id_data(T::KEY, gramps_id) {
            Some(data) => from_state(data).map(Some),
            None => Ok(None),
        }
    }

    /// `get_<class>_handles` with `sort_handles=False`: in handle order, as SQLite reads the primary key index.
    pub fn get_handles(&self, key: ObjKey) -> Vec<Handle> {
        let mut handles: Vec<Handle> = self.table(key).rows.keys().cloned().collect();
        handles.sort();
        handles
    }

    /// `_get_gramps_ids`: in ID order, as SQLite reads the `gramps_id` index.
    pub fn get_gramps_ids(&self, key: ObjKey) -> Vec<String> {
        let mut ids: Vec<String> = self
            .table(key)
            .rows
            .values()
            .filter_map(|d| {
                d.get("gramps_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .collect();
        ids.sort();
        ids
    }

    /// `_get_number_of`.
    pub fn get_number_of(&self, key: ObjKey) -> usize {
        self.table(key).rows.len()
    }

    /// `_iter_objects`: every object of a class, in insertion order.
    pub fn iter_objects<T: DbObject>(&self) -> impl Iterator<Item = Result<T, DbError>> + '_ {
        self.table(T::KEY).rows.values().map(from_state)
    }

    /// `_iter_raw_data`.
    pub fn iter_raw_data(&self, key: ObjKey) -> impl Iterator<Item = (&Handle, &Value)> {
        self.table(key).rows.iter()
    }

    /// `get_tag_from_name`.
    pub fn get_tag_from_name(&self, name: &str) -> Result<Option<Tag>, DbError> {
        match self.table(ObjKey::Tag).first_with(name) {
            Some(data) => from_state(data).map(Some),
            None => Ok(None),
        }
    }

    // ---- writing ------------------------------------------------------

    /// `transaction_begin`, with the new `DbTxn`.
    pub fn transaction_begin(&mut self, msg: &str, batch: bool) -> DbTxn {
        DbTxn::new(msg, batch)
    }

    /// `transaction_commit`.
    pub fn transaction_commit(&mut self, transaction: &mut DbTxn) {
        transaction.clear();
    }

    /// `_commit_base` of `DBAPI`: store the object, set its change time, record the commit. Returns the old state.
    pub fn commit_base<T: DbObject>(
        &mut self,
        obj: &mut T,
        trans: &mut DbTxn,
        change_time: Option<f64>,
    ) -> Option<Value> {
        let time = match change_time {
            Some(t) if t != 0.0 => t,
            _ => clock::time(),
        };
        obj.set_change_time(time as i64);
        let handle = obj.handle().cloned().unwrap_or_default();
        let new_data = obj.get_object_state();
        let old_data = self.table(T::KEY).rows.get(&handle).cloned();
        self.table_mut(T::KEY)
            .put(T::KEY, handle.clone(), new_data.clone());
        self.update_backlinks(obj, &handle);
        if !trans.batch {
            let kind = if old_data.is_some() { TXNUPD } else { TXNADD };
            trans.add(
                T::KEY.number(),
                kind,
                handle,
                old_data.clone(),
                Some(new_data),
            );
        }
        old_data
    }

    /// `commit_<class>`.
    pub fn commit<T: DbObject>(
        &mut self,
        obj: &mut T,
        trans: &mut DbTxn,
        change_time: Option<f64>,
    ) {
        self.commit_base(obj, trans, change_time);
    }

    /// `_add_base` and `add_tag`: give the object a handle and, if asked, a free Gramps ID, then commit it.
    pub fn add<T: DbObject>(
        &mut self,
        obj: &mut T,
        trans: &mut DbTxn,
        set_gid: bool,
    ) -> Result<Handle, DbError> {
        if obj.handle().is_none_or(String::is_empty) {
            obj.set_handle(Some(create_id()));
        }
        if T::KEY != ObjKey::Tag {
            if obj.db_gramps_id().is_none_or(str::is_empty) && set_gid {
                let gid = self.find_next_gramps_id(T::KEY)?;
                obj.db_set_gramps_id(gid);
            }
            if obj.db_gramps_id().is_none_or(str::is_empty) {
                obj.db_set_gramps_id(random_float_string());
            }
        }
        self.commit(obj, trans, None);
        Ok(obj.handle().cloned().unwrap_or_default())
    }

    /// `_update_backlinks` of `DBAPI`: replace the object's rows of the reference table by the handles it references now, each once.
    fn update_backlinks<T: DbObject>(&mut self, obj: &T, handle: &str) {
        self.references.delete_obj(handle);
        let mut current: Vec<(String, Handle)> = Vec::new();
        for reference in obj.get_referenced_handles_recursively() {
            if !current.contains(&reference) {
                current.push(reference);
            }
        }
        let class = T::KEY.class_name();
        for (ref_class, ref_handle) in current {
            self.references
                .insert(handle, class, &ref_handle, &ref_class);
        }
    }

    /// `find_backlink_handles`: the `(class, handle)` of the objects that reference `handle`, optionally only of some classes.
    pub fn find_backlink_handles(
        &self,
        handle: &str,
        include_classes: Option<&[&str]>,
    ) -> Vec<(String, Handle)> {
        self.references
            .rows
            .values()
            .filter(|(_, obj_class, ref_handle, _)| {
                ref_handle == handle
                    && include_classes.is_none_or(|classes| classes.contains(&obj_class.as_str()))
            })
            .map(|(obj_handle, obj_class, _, _)| (obj_class.clone(), obj_handle.clone()))
            .collect()
    }

    /// `_do_remove` of `DBAPI`.
    pub fn remove(&mut self, key: ObjKey, handle: &str, trans: &mut DbTxn) {
        if self.readonly || handle.is_empty() {
            return;
        }
        if let Some(data) = self.table_mut(key).remove(key, handle) {
            self.references.delete_obj(handle);
            if !trans.batch {
                trans.add(key.number(), TXNDEL, handle.to_owned(), Some(data), None);
            }
        }
    }

    // ---- metadata -----------------------------------------------------

    /// `_get_metadata`: `default` when absent (Gramps' `"_"` default, an empty list, is `Value::Array`).
    pub fn get_metadata(&self, key: &str, default: Value) -> Value {
        self.metadata.get(key).cloned().unwrap_or(default)
    }

    /// `_set_metadata`.
    pub fn set_metadata(&mut self, key: &str, value: Value) {
        self.metadata.insert(key.to_owned(), value);
    }

    /// `_get_metadata_keys`.
    pub fn get_metadata_keys(&self) -> Vec<String> {
        self.metadata.keys().cloned().collect()
    }

    /// `get_default_handle`.
    pub fn get_default_handle(&self) -> Option<Handle> {
        self.metadata
            .get("default-person-handle")
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    /// `set_default_person_handle`.
    pub fn set_default_person_handle(&mut self, handle: Option<&str>) {
        self.set_metadata(
            "default-person-handle",
            handle.map_or(Value::Null, Value::from),
        );
    }

    /// `get_default_person`.
    pub fn get_default_person(&self) -> Result<Option<Person>, DbError> {
        match self.get_default_handle() {
            Some(handle) if !handle.is_empty() => self.get_from_handle::<Person>(&handle).map(Some),
            _ => Ok(None),
        }
    }

    /// `get_mediapath`.
    pub fn get_mediapath(&self) -> Option<String> {
        self.metadata
            .get("media-path")
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    /// `set_mediapath`.
    pub fn set_mediapath(&mut self, mediapath: Option<&str>) {
        self.set_metadata("media-path", mediapath.map_or(Value::Null, Value::from));
    }

    /// `get_researcher`.
    pub fn get_researcher(&self) -> &Researcher {
        &self.owner
    }

    /// `set_researcher`.
    pub fn set_researcher(&mut self, owner: &Researcher) {
        self.owner.set_from(owner);
    }

    // ---- name groups --------------------------------------------------

    /// `get_name_group_keys`: sorted by name.
    pub fn get_name_group_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.name_groups.keys().cloned().collect();
        keys.sort();
        keys
    }

    /// `get_name_group_mapping`: the group of a surname, or the surname itself.
    pub fn get_name_group_mapping(&self, surname: &str) -> String {
        self.name_groups
            .get(surname)
            .cloned()
            .unwrap_or_else(|| surname.to_owned())
    }

    /// `has_name_group_key`.
    pub fn has_name_group_key(&self, key: &str) -> bool {
        self.name_groups.contains_key(key)
    }

    /// `set_name_group_mapping`: `None` removes the mapping.
    pub fn set_name_group_mapping(&mut self, name: &str, group: Option<&str>) {
        match group {
            Some(group) => {
                self.name_groups.insert(name.to_owned(), group.to_owned());
            }
            None => {
                self.name_groups.shift_remove(name);
            }
        }
    }
}

/// The per-class methods of Gramps (`add_person`, `get_person_from_handle`…), over the generic ones.
macro_rules! class_methods {
    ($ty:ty, $key:ident, $add:ident, $commit:ident, $get:ident, $get_id:ident, $has:ident, $has_id:ident, $next:ident, $handles:ident, $ids:ident, $count:ident, $raw:ident, $remove:ident, $iter:ident) => {
        impl DbGeneric {
            #[doc = concat!("`", stringify!($add), "`.")]
            pub fn $add(
                &mut self,
                obj: &mut $ty,
                trans: &mut DbTxn,
                set_gid: bool,
            ) -> Result<Handle, DbError> {
                self.add(obj, trans, set_gid)
            }

            #[doc = concat!("`", stringify!($commit), "`.")]
            pub fn $commit(&mut self, obj: &mut $ty, trans: &mut DbTxn, change_time: Option<f64>) {
                self.commit(obj, trans, change_time)
            }

            #[doc = concat!("`", stringify!($get), "`.")]
            pub fn $get(&self, handle: &str) -> Result<$ty, DbError> {
                self.get_from_handle(handle)
            }

            #[doc = concat!("`", stringify!($get_id), "`.")]
            pub fn $get_id(&self, gramps_id: &str) -> Result<Option<$ty>, DbError> {
                self.get_from_gramps_id(gramps_id)
            }

            #[doc = concat!("`", stringify!($has), "`.")]
            pub fn $has(&self, handle: &str) -> bool {
                self.has_handle(ObjKey::$key, handle)
            }

            #[doc = concat!("`", stringify!($has_id), "`.")]
            pub fn $has_id(&self, gramps_id: &str) -> bool {
                self.has_gramps_id(ObjKey::$key, gramps_id)
            }

            #[doc = concat!("`", stringify!($next), "`.")]
            pub fn $next(&mut self) -> Result<String, DbError> {
                self.find_next_gramps_id(ObjKey::$key)
            }

            #[doc = concat!("`", stringify!($handles), "`, in handle order.")]
            pub fn $handles(&self) -> Vec<Handle> {
                self.get_handles(ObjKey::$key)
            }

            #[doc = concat!("`", stringify!($ids), "`.")]
            pub fn $ids(&self) -> Vec<String> {
                self.get_gramps_ids(ObjKey::$key)
            }

            #[doc = concat!("`", stringify!($count), "`.")]
            pub fn $count(&self) -> usize {
                self.get_number_of(ObjKey::$key)
            }

            #[doc = concat!("`", stringify!($raw), "`.")]
            pub fn $raw(&self, handle: &str) -> Option<&Value> {
                self.get_raw_data(ObjKey::$key, handle)
            }

            #[doc = concat!("`", stringify!($remove), "`.")]
            pub fn $remove(&mut self, handle: &str, trans: &mut DbTxn) {
                self.remove(ObjKey::$key, handle, trans)
            }

            #[doc = concat!("`", stringify!($iter), "`.")]
            pub fn $iter(&self) -> impl Iterator<Item = Result<$ty, DbError>> + '_ {
                self.iter_objects::<$ty>()
            }
        }
    };
}

class_methods!(
    Person,
    Person,
    add_person,
    commit_person,
    get_person_from_handle,
    get_person_from_gramps_id,
    has_person_handle,
    has_person_gramps_id,
    find_next_person_gramps_id,
    get_person_handles,
    get_person_gramps_ids,
    get_number_of_people,
    get_raw_person_data,
    remove_person,
    iter_people
);
class_methods!(
    Family,
    Family,
    add_family,
    commit_family,
    get_family_from_handle,
    get_family_from_gramps_id,
    has_family_handle,
    has_family_gramps_id,
    find_next_family_gramps_id,
    get_family_handles,
    get_family_gramps_ids,
    get_number_of_families,
    get_raw_family_data,
    remove_family,
    iter_families
);
class_methods!(
    Source,
    Source,
    add_source,
    commit_source,
    get_source_from_handle,
    get_source_from_gramps_id,
    has_source_handle,
    has_source_gramps_id,
    find_next_source_gramps_id,
    get_source_handles,
    get_source_gramps_ids,
    get_number_of_sources,
    get_raw_source_data,
    remove_source,
    iter_sources
);
class_methods!(
    Citation,
    Citation,
    add_citation,
    commit_citation,
    get_citation_from_handle,
    get_citation_from_gramps_id,
    has_citation_handle,
    has_citation_gramps_id,
    find_next_citation_gramps_id,
    get_citation_handles,
    get_citation_gramps_ids,
    get_number_of_citations,
    get_raw_citation_data,
    remove_citation,
    iter_citations
);
class_methods!(
    Event,
    Event,
    add_event,
    commit_event,
    get_event_from_handle,
    get_event_from_gramps_id,
    has_event_handle,
    has_event_gramps_id,
    find_next_event_gramps_id,
    get_event_handles,
    get_event_gramps_ids,
    get_number_of_events,
    get_raw_event_data,
    remove_event,
    iter_events
);
class_methods!(
    Media,
    Media,
    add_media,
    commit_media,
    get_media_from_handle,
    get_media_from_gramps_id,
    has_media_handle,
    has_media_gramps_id,
    find_next_media_gramps_id,
    get_media_handles,
    get_media_gramps_ids,
    get_number_of_media,
    get_raw_media_data,
    remove_media,
    iter_media
);
class_methods!(
    Place,
    Place,
    add_place,
    commit_place,
    get_place_from_handle,
    get_place_from_gramps_id,
    has_place_handle,
    has_place_gramps_id,
    find_next_place_gramps_id,
    get_place_handles,
    get_place_gramps_ids,
    get_number_of_places,
    get_raw_place_data,
    remove_place,
    iter_places
);
class_methods!(
    Repository,
    Repository,
    add_repository,
    commit_repository,
    get_repository_from_handle,
    get_repository_from_gramps_id,
    has_repository_handle,
    has_repository_gramps_id,
    find_next_repository_gramps_id,
    get_repository_handles,
    get_repository_gramps_ids,
    get_number_of_repositories,
    get_raw_repository_data,
    remove_repository,
    iter_repositories
);
class_methods!(
    Note,
    Note,
    add_note,
    commit_note,
    get_note_from_handle,
    get_note_from_gramps_id,
    has_note_handle,
    has_note_gramps_id,
    find_next_note_gramps_id,
    get_note_handles,
    get_note_gramps_ids,
    get_number_of_notes,
    get_raw_note_data,
    remove_note,
    iter_notes
);

impl DbGeneric {
    /// `add_tag`.
    pub fn add_tag(&mut self, tag: &mut Tag, trans: &mut DbTxn) -> Handle {
        self.add(tag, trans, false).unwrap_or_default()
    }

    /// `commit_tag`.
    pub fn commit_tag(&mut self, tag: &mut Tag, trans: &mut DbTxn, change_time: Option<f64>) {
        self.commit(tag, trans, change_time)
    }

    /// `get_tag_from_handle`.
    pub fn get_tag_from_handle(&self, handle: &str) -> Result<Tag, DbError> {
        self.get_from_handle(handle)
    }

    /// `has_tag_handle`.
    pub fn has_tag_handle(&self, handle: &str) -> bool {
        self.has_handle(ObjKey::Tag, handle)
    }

    /// `get_tag_handles`, in handle order.
    pub fn get_tag_handles(&self) -> Vec<Handle> {
        self.get_handles(ObjKey::Tag)
    }

    /// `get_number_of_tags`.
    pub fn get_number_of_tags(&self) -> usize {
        self.get_number_of(ObjKey::Tag)
    }

    /// `get_raw_tag_data`.
    pub fn get_raw_tag_data(&self, handle: &str) -> Option<&Value> {
        self.get_raw_data(ObjKey::Tag, handle)
    }

    /// `remove_tag`.
    pub fn remove_tag(&mut self, handle: &str, trans: &mut DbTxn) {
        self.remove(ObjKey::Tag, handle, trans)
    }

    /// `iter_tags`.
    pub fn iter_tags(&self) -> impl Iterator<Item = Result<Tag, DbError>> + '_ {
        self.iter_objects::<Tag>()
    }
}
