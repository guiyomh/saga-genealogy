//! Port of gramps/gen/db/generic.py
//!
//! `DbGeneric`, the database every Gramps backend shares, over a [`Storage`]: in memory ([`MemoryStorage`]) or in a `.saga` file (`crate::sqlite::SqliteStorage`), the part `gramps/plugins/db/dbapi/dbapi.py` plays in Gramps. Objects are stored as their JSON state, as Gramps 6 stores them, and every read builds a new object from it: changing an object changes the database only through `commit_*`, as in Gramps. The orders of reads are those SQLite gives for Gramps' queries; `crate::storage` lists them.
//!
//! Ported so far (`port/notes.md`, M3 and M5): add, commit, get, has, remove, iterate, ID templates, metadata and what `load` and `close` read and write there, bookmarks, researcher, name groups, tags by name, transactions with rollback, the reference map and its records in transactions, undo and redo (`crate::undoredo`), the object signals, the surname list, gender statistics, the sets of custom types. `rebuild_secondary`, `reindex_reference_map` and `request_rebuild` (M6, for the rebuild tools). Sorted handle lists (`get_handles_sorted`) and the place tree iteration (`iter_raw_place_tree_data`), M5's end.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

use indexmap::{IndexMap, IndexSet};

use regex::Regex;
use saga_model::baseobj::{BaseObject, FromState, Handle, StateError};
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::genderstats::GenderStats;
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
use crate::callback::{Arg, ArgType, Callback, Signature};
use crate::clock;
use crate::commit::{CUSTOM_KEYS, CommitExtras};
use crate::dbconst::{ALL_KEYS, ObjKey, REFERENCE_KEY, TXNADD, TXNDEL, TXNUPD};
use crate::exceptions::DbException;
use crate::id::{create_id, random_float_string};
use crate::pyformat::{PyFormatError, int_of_digits, isdigit, percent_int};
use crate::storage::{MemoryStorage, Storage, StorageError};
use crate::txn::{DbTxn, reference_row};
use crate::undoredo::{DbUndo, Sigs, undo_sigs};

/// The value of a storage operation whose caller has no error to return: on a failure, the default value, and the error is kept in `fault`. A write that fails this way fails its transaction at the commit; `DbGeneric::transaction_begin` forgets a failure met before it, which is none of the new transaction's business. Reads by handle and iterations do not come here: they return their error (`port/notes.md`, M9).
pub(crate) fn note<T: Default>(
    fault: &RefCell<Option<StorageError>>,
    result: Result<T, StorageError>,
) -> T {
    result.unwrap_or_else(|err| {
        fault.borrow_mut().get_or_insert(err);
        T::default()
    })
}

/// An open transaction and its database ([`DbGeneric::transaction`]). Dropped without [`Transaction::commit`], it is rolled back, so that no path out of a function leaves a transaction open.
pub struct Transaction<'db> {
    db: &'db mut DbGeneric,
    trans: DbTxn,
    open: bool,
}

impl Transaction<'_> {
    /// The database and the transaction, for the calls that take both.
    pub fn parts(&mut self) -> (&mut DbGeneric, &mut DbTxn) {
        (self.db, &mut self.trans)
    }

    /// `transaction_commit`. On an error the transaction is rolled back.
    pub fn commit(mut self) -> Result<(), DbError> {
        self.open = false;
        self.db.transaction_commit(&mut self.trans)
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) {
        if self.open {
            self.db.transaction_abort(&mut self.trans);
        }
    }
}

/// The errors Gramps raises from the database.
#[derive(Debug, Clone, PartialEq)]
pub enum DbError {
    /// `HandleError` of gramps/gen/errors.py.
    Handle(String),
    /// A stored state that does not build an object.
    State(StateError),
    /// The `TypeError` or `ValueError` of an ID template that `_validated_id_prefix` let through.
    Format(PyFormatError),
    /// An error of the storage: the `sqlite3.Error` of Gramps' backend.
    Storage(StorageError),
    /// An exception of gramps/gen/db/exceptions.py.
    Exception(DbException),
    /// A file that is not a Saga tree (no Saga metadata, or not SQLite).
    NotSagaTree(String),
    /// Another computer that edits the tree does not allow the change, for the reason given (`crate::changes`).
    Refused(String),
    /// The objects are not any more as the change found them: another computer changed them.
    Changed,
    /// Someone else changed the same things since the editor opened (`crate::combine`).
    Conflict(Vec<crate::combine::Conflict>),
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbError::Handle(msg) => write!(f, "HandleError: {msg}"),
            DbError::State(err) => write!(f, "{err}"),
            DbError::Format(err) => write!(f, "{err:?}"),
            DbError::Storage(msg) => write!(f, "{msg}"),
            DbError::Exception(err) => write!(f, "{err}"),
            DbError::NotSagaTree(path) => write!(f, "{path}: not a Saga family tree"),
            DbError::Refused(reason) => write!(f, "{reason}"),
            DbError::Changed => write!(f, "changed on another computer since"),
            DbError::Conflict(conflicts) => {
                write!(
                    f,
                    "{} fields changed on another computer too",
                    conflicts.len()
                )
            }
        }
    }
}

impl std::error::Error for DbError {}

impl From<StorageError> for DbError {
    fn from(err: StorageError) -> Self {
        DbError::Storage(err)
    }
}

impl From<StateError> for DbError {
    fn from(err: StateError) -> Self {
        DbError::State(err)
    }
}

/// A class the database stores in a table of its own: the primary objects and `Tag`.
pub trait DbObject: TableObject + FromState + CommitExtras + Clone + 'static {
    /// The table, `CLASS_TO_KEY_MAP[cls.__name__]`.
    const KEY: ObjKey;

    /// The Gramps ID; `None` for `Tag`, which has none.
    fn db_saga_id(&self) -> Option<&str>;

    /// Set the Gramps ID; ignored by `Tag`.
    fn db_set_saga_id(&mut self, saga_id: String);
}

macro_rules! primary_db_object {
    ($($ty:ty => $key:ident),* $(,)?) => {$(
        impl DbObject for $ty {
            const KEY: ObjKey = ObjKey::$key;

            fn db_saga_id(&self) -> Option<&str> {
                self.saga_id().map(String::as_str)
            }

            fn db_set_saga_id(&mut self, saga_id: String) {
                self.set_saga_id(Some(saga_id));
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

    fn db_saga_id(&self) -> Option<&str> {
        None
    }

    fn db_set_saga_id(&mut self, _saga_id: String) {}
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

/// A function connected to a signal: it gets the strings the signal carries (the handles of an object signal, the name and group of `person-groupname-rebuild`, none for the others).
pub type SignalCallback = Box<dyn FnMut(&[Handle])>;

/// The object classes whose signals `DbGeneric` declares, in Gramps' order.
const SIGNAL_CLASSES: [&str; 10] = [
    "person",
    "family",
    "event",
    "place",
    "repository",
    "source",
    "citation",
    "media",
    "note",
    "tag",
];

/// `DbGeneric.__signals__`: the object signals (`person-add`…, a list of handles; `person-rebuild`…, none), the long operations, `home-person-changed` and `person-groupname-rebuild`.
fn db_signals() -> Callback {
    let mut signals: Vec<(String, Signature)> = Vec::new();
    for obj in SIGNAL_CLASSES {
        for (op, signature) in [
            ("add", Some(vec![ArgType::List])),
            ("update", Some(vec![ArgType::List])),
            ("delete", Some(vec![ArgType::List])),
            ("rebuild", None),
        ] {
            signals.push((format!("{obj}-{op}"), signature));
        }
    }
    signals.push(("long-op-start".into(), Some(vec![ArgType::Object])));
    signals.push(("long-op-heartbeat".into(), None));
    signals.push(("long-op-end".into(), None));
    signals.push(("home-person-changed".into(), None));
    signals.push((
        "person-groupname-rebuild".into(),
        Some(vec![ArgType::Str, ArgType::Str]),
    ));
    let declared: Vec<(&str, Signature)> = signals
        .iter()
        .map(|(name, signature)| (name.as_str(), signature.clone()))
        .collect();
    Callback::new("DbGeneric", &declared)
}

/// `DbGeneric`, over a [`Storage`].
#[derive(Debug)]
pub struct DbGeneric {
    pub(crate) storage: Box<dyn Storage>,
    /// Who hears of the changes made here, on a tree edited from several computers.
    pub(crate) watch: Option<Box<dyn crate::changes::Watch>>,
    /// What the next transaction started from, and whether the last one took something from another computer (`crate::combine`).
    pub(crate) since: Option<crate::combine::Since>,
    pub(crate) combined: bool,
    /// Where the media files are copied, for a tree that is on another computer.
    pub(crate) media_copies: Option<String>,
    /// `self.transaction is not None`: a transaction is open.
    in_transaction: bool,
    /// The first storage error met by an operation that cannot return one (see [`note`]).
    pub(crate) fault: RefCell<Option<StorageError>>,
    templates: Vec<IdTemplate>,
    /// `undodb`.
    pub undodb: DbUndo,
    /// `genderStats`.
    pub gender_stats: GenderStats,
    /// The sets of custom types (`event_names`, `family_attributes`…), by their metadata key (`event_names`, `fattr_names`…), in insertion order.
    custom_types: IndexMap<&'static str, IndexSet<String>>,
    /// `has_changed`: the number of committed transactions.
    pub has_changed: u64,
    /// The `Callback` part of `DbGeneric`.
    signals: Callback,
    /// `__feature` of `DbReadBase`: the features set on this database.
    features: IndexMap<String, Value>,
    /// `_bm_changes`: the bookmark changes of this session.
    bm_changes: u64,
    /// `_directory`: the `.saga` file, for a tree on disk.
    save_path: Option<PathBuf>,
    /// This tree wrote the lock beside its file, and removes it when it closes. A copy read in memory, or a tree opened read-only, did not, and leaves alone the lock of whoever holds the file.
    holds_lock: bool,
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

/// A tree that holds the lock of its file and is dropped without [`DbGeneric::close`] is closed all the same: its bookmarks and counters are written and its lock is removed, so that an error path that lets the tree go does not leave it locked. An error of that close has nobody to go to; call `close` to see it.
impl Drop for DbGeneric {
    fn drop(&mut self) {
        if self.holds_lock {
            self.abort_open_transaction();
            let _ = self.close();
        }
    }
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

/// The metadata of the nine bookmark lists (`load`, `_set_all_metadata`); the second item is unused.
const BOOKMARK_KEYS: [(&str, ()); 9] = [
    ("bookmarks", ()),
    ("family_bookmarks", ()),
    ("event_bookmarks", ()),
    ("source_bookmarks", ()),
    ("citation_bookmarks", ()),
    ("repo_bookmarks", ()),
    ("media_bookmarks", ()),
    ("place_bookmarks", ()),
    ("note_bookmarks", ()),
];

/// The metadata holding the title of a tree (`name.txt` in Gramps).
pub const NAME_KEY: &str = "saga_name";

/// The metadata key of an automatic backup: the tree it copies (`of`) and when (`at`, in seconds since the epoch). A Saga addition.
pub const AUTOBACKUP_KEY: &str = "saga_autobackup";

/// The metadata of a table's `*map_index` counter.
fn map_index_key(key: ObjKey) -> &'static str {
    match key {
        ObjKey::Person => "pmap_index",
        ObjKey::Family => "fmap_index",
        ObjKey::Source => "smap_index",
        ObjKey::Event => "emap_index",
        ObjKey::Media => "omap_index",
        ObjKey::Place => "lmap_index",
        ObjKey::Repository => "rmap_index",
        ObjKey::Note => "nmap_index",
        ObjKey::Citation => "cmap_index",
        _ => "tmap_index",
    }
}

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
pub(crate) fn from_state<T: FromState>(data: &Value) -> Result<T, DbError> {
    let mut obj = T::default();
    obj.set_object_state(data)?;
    Ok(obj)
}

impl DbGeneric {
    /// `DbGeneric()` then `load` of `:memory:`: an empty, open database in memory with the default ID templates.
    pub fn new() -> Self {
        Self::with_storage(Box::new(MemoryStorage::new()))
    }

    /// `DbGeneric()` then `load`, over a storage: the metadata `load` reads are read from it.
    pub fn with_storage(storage: Box<dyn Storage>) -> Self {
        let mut db = Self {
            storage,
            watch: None,
            since: None,
            combined: false,
            media_copies: None,
            in_transaction: false,
            fault: RefCell::new(None),
            templates: vec![
                IdTemplate {
                    prefix: String::new(),
                    user_format_prefix: None,
                    map_index: 0
                };
                ALL_KEYS.len()
            ],
            undodb: DbUndo::new(),
            gender_stats: GenderStats::new(None),
            custom_types: IndexMap::new(),
            has_changed: 0,
            signals: db_signals(),
            features: IndexMap::new(),
            bm_changes: 0,
            save_path: None,
            holds_lock: false,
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
        db.load_metadata();
        db
    }

    /// `load` of a `.saga` file: read-only if asked or if the file is not writable (`__check_readonly`); otherwise the lock is written beside the file (`write_lock_file`). The file must be a Saga tree of a format this version reads.
    pub fn load(path: &Path, readonly: bool) -> Result<Self, DbError> {
        let readonly =
            readonly || std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly());
        let storage = crate::sqlite::SqliteStorage::open(path, readonly)?;
        if !readonly {
            crate::utils::write_lock_file(path)
                .map_err(|err| StorageError::Io(format!("{}: {err}", path.display())))?;
        }
        let mut db = Self::with_storage(Box::new(storage));
        db.readonly = readonly;
        db.save_path = Some(path.to_owned());
        db.holds_lock = !readonly;
        Ok(db)
    }

    /// The tree at `path` as it is now, copied in memory and read-only: no lock is written, and one that is there is left alone, since nothing the copy does reaches the file (`crate::sqlite::SqliteStorage::snapshot`).
    pub fn load_snapshot(path: &Path) -> Result<Self, DbError> {
        let storage = crate::sqlite::SqliteStorage::snapshot(path)?;
        let mut db = Self::with_storage(Box::new(storage));
        db.readonly = true;
        db.save_path = Some(path.to_owned());
        Ok(db)
    }

    /// `make_database` then `load` of a new tree: create the `.saga` file, with `title` in its metadata (Gramps writes it in `name.txt`), and open it. Refuses an existing file.
    pub fn create(path: &Path, title: &str) -> Result<Self, DbError> {
        let storage = crate::sqlite::SqliteStorage::create(path)?;
        let mut db = Self::with_storage(Box::new(storage));
        db.set_metadata(NAME_KEY, Value::from(title));
        if let Some(err) = db.take_storage_error() {
            return Err(err);
        }
        crate::utils::write_lock_file(path)
            .map_err(|err| StorageError::Io(format!("{}: {err}", path.display())))?;
        db.save_path = Some(path.to_owned());
        db.holds_lock = true;
        Ok(db)
    }

    /// `get_save_path`: the `.saga` file, `None` for a tree in memory.
    pub fn get_save_path(&self) -> Option<&Path> {
        self.save_path.as_deref()
    }

    /// `get_dbname`: the title of the tree, from its metadata (Gramps reads `name.txt`).
    pub fn get_dbname(&self) -> Option<String> {
        note(&self.fault, self.storage.get_metadata(NAME_KEY))
            .and_then(|v| v.as_str().map(str::to_owned))
    }

    /// `get_dbid`: the name of the tree's file (Gramps takes the name of the tree's directory, `brief_name`); `None` for a tree in memory.
    pub fn get_dbid(&self) -> Option<String> {
        self.save_path
            .as_deref()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
    }

    /// `get_feature`: the value set for `feature`, `None` unless set.
    pub fn get_feature(&self, feature: &str) -> Option<&Value> {
        self.features.get(feature)
    }

    /// `set_feature`.
    pub fn set_feature(&mut self, feature: &str, value: Value) {
        self.features.insert(feature.to_owned(), value);
    }

    /// `requires_login`: no login dialog for this backend.
    pub fn requires_login(&self) -> bool {
        false
    }

    /// `version_supported`.
    pub fn version_supported(&self) -> bool {
        true
    }

    /// `report_bm_change`: one more bookmark change in this session.
    pub fn report_bm_change(&mut self) {
        self.bm_changes += 1;
    }

    /// `db_has_bm_changes`: whether there were bookmark changes in this session.
    pub fn db_has_bm_changes(&self) -> bool {
        self.bm_changes > 0
    }

    /// `get_summary`: the number of objects of each class, the version of Saga's format (Gramps gives its schema version) and what the backend adds, by translated key.
    pub fn get_summary(&self) -> IndexMap<String, String> {
        let tr = |msgid: &str| saga_i18n::glocale().gettext(msgid, "");
        let mut summary = IndexMap::new();
        for (msgid, key) in [
            ("Number of people", ObjKey::Person),
            ("Number of families", ObjKey::Family),
            ("Number of sources", ObjKey::Source),
            ("Number of citations", ObjKey::Citation),
            ("Number of events", ObjKey::Event),
            ("Number of media", ObjKey::Media),
            ("Number of places", ObjKey::Place),
            ("Number of repositories", ObjKey::Repository),
            ("Number of notes", ObjKey::Note),
            ("Number of tags", ObjKey::Tag),
        ] {
            summary.insert(tr(msgid), self.get_number_of(key).to_string());
        }
        summary.insert(
            tr("Schema version"),
            crate::sqlite::FORMAT_VERSION.to_string(),
        );
        summary.extend(self.storage.summary());
        summary
    }

    /// The part of `load` that reads the metadata into the database's attributes.
    fn load_metadata(&mut self) {
        let list = |db: &Self, key: &str| db.get_metadata(key, Value::Array(Vec::new()));
        self.name_formats = match list(self, "name_formats") {
            Value::Array(formats) => formats,
            _ => Vec::new(),
        };
        if let Some(owner) = note(&self.fault, self.storage.get_metadata("researcher")) {
            let mut researcher = Researcher::default();
            if researcher.set_object_state(&owner).is_ok() {
                self.owner = researcher;
            }
        }
        for (name, _) in BOOKMARK_KEYS {
            let handles: Vec<Handle> = match list(self, name) {
                Value::Array(items) => items
                    .iter()
                    .filter_map(|h| h.as_str().map(str::to_owned))
                    .collect(),
                _ => Vec::new(),
            };
            self.bookmarks_mut(name).load(handles);
        }
        for key in CUSTOM_KEYS {
            let values: IndexSet<String> = match note(&self.fault, self.storage.get_metadata(key)) {
                Some(Value::Array(items)) => items
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect(),
                _ => IndexSet::new(),
            };
            self.custom_types.insert(key, values);
        }
        self.gender_stats =
            GenderStats::new(Some(note(&self.fault, self.storage.get_gender_stats())));
        for (key, _) in DEFAULT_TEMPLATES {
            let index = self
                .get_metadata(map_index_key(key), Value::from(0))
                .as_i64()
                .unwrap_or(0);
            self.templates[key.index()].map_index = index;
        }
    }

    /// `_set_all_metadata`: write the database's attributes into the metadata.
    pub fn set_all_metadata(&mut self) {
        self.set_metadata("name_formats", Value::Array(self.name_formats.clone()));
        self.set_metadata("researcher", self.owner.get_object_state());
        for (name, _) in BOOKMARK_KEYS {
            let handles = Value::from(self.bookmarks_ref(name).get().to_vec());
            self.set_metadata(name, handles);
        }
        for key in CUSTOM_KEYS {
            let values = Value::from(self.get_custom_types(key));
            self.set_metadata(key, values);
        }
        if self.has_changed > 0 {
            note(
                &self.fault,
                self.storage.save_gender_stats(&self.gender_stats.stats),
            );
        }
        for (key, _) in DEFAULT_TEMPLATES {
            let index = self.templates[key.index()].map_index;
            self.set_metadata(map_index_key(key), Value::from(index));
        }
    }

    fn bookmarks_ref(&self, name: &str) -> &DbBookmarks {
        match name {
            "family_bookmarks" => &self.family_bookmarks,
            "event_bookmarks" => &self.event_bookmarks,
            "place_bookmarks" => &self.place_bookmarks,
            "citation_bookmarks" => &self.citation_bookmarks,
            "source_bookmarks" => &self.source_bookmarks,
            "repo_bookmarks" => &self.repo_bookmarks,
            "media_bookmarks" => &self.media_bookmarks,
            "note_bookmarks" => &self.note_bookmarks,
            _ => &self.bookmarks,
        }
    }

    fn bookmarks_mut(&mut self, name: &str) -> &mut DbBookmarks {
        match name {
            "family_bookmarks" => &mut self.family_bookmarks,
            "event_bookmarks" => &mut self.event_bookmarks,
            "place_bookmarks" => &mut self.place_bookmarks,
            "citation_bookmarks" => &mut self.citation_bookmarks,
            "source_bookmarks" => &mut self.source_bookmarks,
            "repo_bookmarks" => &mut self.repo_bookmarks,
            "media_bookmarks" => &mut self.media_bookmarks,
            "note_bookmarks" => &mut self.note_bookmarks,
            _ => &mut self.bookmarks,
        }
    }

    /// The storage, for the backends' own operations.
    pub fn storage(&self) -> &dyn Storage {
        self.storage.as_ref()
    }

    /// The first storage error met since the last call by an operation that cannot return one ([`note`]).
    pub fn take_storage_error(&mut self) -> Option<DbError> {
        self.fault.get_mut().take().map(DbError::Storage)
    }

    /// Write the whole tree in a new file at `path`, a tree of its own named `title`, while this one stays open; `autobackup_of` marks it as an automatic backup of that tree. A Saga addition.
    pub fn save_copy(
        &mut self,
        path: &Path,
        title: &str,
        autobackup_of: Option<&Path>,
    ) -> Result<(), DbError> {
        if !self.readonly {
            // The bookmarks and the like are only written at close.
            self.set_all_metadata();
        }
        if let Some(err) = self.take_storage_error() {
            return Err(err);
        }
        self.storage.save_copy(path)?;
        let mut copy = crate::sqlite::SqliteStorage::open(path, false)?;
        copy.set_metadata(NAME_KEY, &Value::from(title))?;
        let mark = autobackup_of.map_or(
            Value::Null,
            |of| serde_json::json!({"of": of.to_string_lossy(), "at": crate::clock::time()}),
        );
        copy.set_metadata(AUTOBACKUP_KEY, &mark)?;
        self.mark_copy(&mut copy)?;
        Ok(copy.close()?)
    }

    /// `close`: write the attributes into the metadata, close the storage, then remove the lock this tree wrote (Gramps removes it whatever the mode). Returns the first storage error, if any.
    pub fn close(&mut self) -> Result<(), DbError> {
        if !self.readonly {
            self.set_all_metadata();
        }
        let error = self.take_storage_error();
        let closed = self.storage.close();
        if let Some(path) = self.save_path.take()
            && std::mem::take(&mut self.holds_lock)
        {
            crate::utils::clear_lock_file(&path);
        }
        match error {
            Some(err) => Err(err),
            None => Ok(closed?),
        }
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
    pub fn id2user_format(&self, key: ObjKey, saga_id: &str) -> Result<String, DbError> {
        let template = &self.templates[key.index()];
        if let Some(prefix) = &template.user_format_prefix
            && !saga_id.is_empty()
            && let Some(number) = saga_id.strip_prefix(prefix.as_str())
            && isdigit(number)
        {
            let value = int_of_digits(number).ok_or_else(|| {
                DbError::Format(PyFormatError::Value(format!(
                    "invalid literal for int() with base 10: '{number}'"
                )))
            })?;
            return percent_int(&template.prefix, value).map_err(DbError::Format);
        }
        Ok(saga_id.to_owned())
    }

    /// `_find_next_saga_id` and `find_next_<class>_saga_id`.
    pub fn find_next_saga_id(&mut self, key: ObjKey) -> Result<String, DbError> {
        let prefix = self.templates[key.index()].prefix.clone();
        let mut map_index = self.templates[key.index()].map_index;
        let mut index = percent_int(&prefix, map_index).map_err(DbError::Format)?;
        while self.has_saga_id(key, &index) {
            map_index += 1;
            index = percent_int(&prefix, map_index).map_err(DbError::Format)?;
        }
        self.templates[key.index()].map_index = map_index + 1;
        Ok(index)
    }

    // ---- reading ------------------------------------------------------

    /// `_has_handle`.
    pub fn has_handle(&self, key: ObjKey, handle: &str) -> bool {
        note(&self.fault, self.storage.has_handle(key, handle))
    }

    /// `_has_saga_id`.
    pub fn has_saga_id(&self, key: ObjKey, saga_id: &str) -> bool {
        key != ObjKey::Tag && note(&self.fault, self.storage.has_secondary(key, saga_id))
    }

    /// `_get_raw_data`: the stored state.
    pub fn get_raw_data(&self, key: ObjKey, handle: &str) -> Option<Value> {
        note(&self.fault, self.storage.get_raw_data(key, handle))
    }

    /// `_get_raw_from_id_data`.
    pub fn get_raw_from_id_data(&self, key: ObjKey, saga_id: &str) -> Option<Value> {
        if key == ObjKey::Tag {
            return None;
        }
        note(
            &self.fault,
            self.storage.get_raw_from_secondary(key, saga_id),
        )
    }

    /// `_get_from_handle`: a `HandleError` for an empty or unknown handle.
    pub fn get_from_handle<T: DbObject>(&self, handle: &str) -> Result<T, DbError> {
        if handle.is_empty() {
            return Err(DbError::Handle("Handle is empty".to_owned()));
        }
        match self.storage.get_raw_data(T::KEY, handle)? {
            Some(data) => from_state(&data),
            None => Err(DbError::Handle(format!("Handle {handle} not found"))),
        }
    }

    /// `get_<class>_from_saga_id`: `None` when no object has that ID.
    pub fn get_from_saga_id<T: DbObject>(&self, saga_id: &str) -> Result<Option<T>, DbError> {
        if T::KEY == ObjKey::Tag {
            return Ok(None);
        }
        match self.storage.get_raw_from_secondary(T::KEY, saga_id)? {
            Some(data) => from_state(&data).map(Some),
            None => Ok(None),
        }
    }

    /// `get_<class>_handles` with `sort_handles=False`: in handle order, as SQLite reads the primary key index.
    pub fn get_handles(&self, key: ObjKey) -> Vec<Handle> {
        note(&self.fault, self.storage.get_handles(key))
    }

    /// `get_<class>_handles(sort_handles=True, locale)` of gramps/plugins/db/dbapi/dbapi.py: the handles sorted as Gramps' SQL sorts them, with `sort_key` giving the locale's collation key of a string (Gramps' `locale.strcoll` compares those keys). People by surname, citations by page, sources and places by title, media by description, tags by name, all with the collation; families by the father's surname, else the mother's, compared byte by byte (Gramps' `COLLATE` applies to the last term only), then by the father's given name with the collation. A missing value sorts first, as SQLite's `NULL`; ties keep table order. Events, repositories and notes have no sorted list: their handles come unsorted.
    pub fn get_handles_sorted(
        &self,
        key: ObjKey,
        sort_key: &dyn Fn(&str) -> String,
    ) -> Vec<Handle> {
        let column = match key {
            ObjKey::Person => None,
            ObjKey::Family => return self.get_family_handles_sorted(sort_key),
            ObjKey::Citation => Some("page"),
            ObjKey::Source | ObjKey::Place => Some("title"),
            ObjKey::Media => Some("desc"),
            ObjKey::Tag => Some("name"),
            _ => return self.get_handles(key),
        };
        let mut rows: Vec<(Option<String>, Handle)> = self
            .raw_rows(key)
            .into_iter()
            .map(|(handle, data)| {
                let value = match column {
                    None => Some(crate::storage::person_names(&data).1),
                    Some(column) => data.get(column).and_then(Value::as_str).map(str::to_owned),
                };
                (value.map(|v| sort_key(&v)), handle)
            })
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        rows.into_iter().map(|(_, handle)| handle).collect()
    }

    /// The family list of [`DbGeneric::get_handles_sorted`].
    fn get_family_handles_sorted(&self, sort_key: &dyn Fn(&str) -> String) -> Vec<Handle> {
        let names: HashMap<Handle, (String, String)> = self
            .raw_rows(ObjKey::Person)
            .into_iter()
            .map(|(handle, data)| (handle, crate::storage::person_names(&data)))
            .collect();
        let parent = |data: &Value, role: &str| {
            data.get(role)
                .and_then(Value::as_str)
                .and_then(|handle| names.get(handle))
        };
        // ((surname, given name key), handle)
        type Row = ((Option<String>, Option<String>), Handle);
        let mut rows: Vec<Row> = self
            .raw_rows(ObjKey::Family)
            .into_iter()
            .map(|(handle, data)| {
                let father = parent(&data, "father_handle");
                let mother = parent(&data, "mother_handle");
                let surname = match father {
                    Some((_, surname)) => Some(surname.clone()),
                    None => mother.map(|(_, surname)| surname.clone()),
                };
                let given = father.map(|(given, _)| sort_key(given));
                ((surname, given), handle)
            })
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        rows.into_iter().map(|(_, handle)| handle).collect()
    }

    /// `_get_saga_ids`: in ID order, as SQLite reads the `saga_id` index.
    pub fn get_saga_ids(&self, key: ObjKey) -> Vec<String> {
        note(&self.fault, self.storage.get_saga_ids(key))
    }

    /// `_get_number_of`.
    pub fn get_number_of(&self, key: ObjKey) -> usize {
        note(&self.fault, self.storage.get_number_of(key))
    }

    /// `_iter_objects`: every object of a class, in insertion order.
    pub fn iter_objects<T: DbObject>(&self) -> impl Iterator<Item = Result<T, DbError>> + '_ {
        self.storage
            .iter_raw_data(T::KEY)
            .map(|row| from_state(&row?.1))
    }

    /// `_iter_raw_data`: `(handle, state)` in insertion order.
    pub fn iter_raw_data(
        &self,
        key: ObjKey,
    ) -> impl Iterator<Item = Result<(Handle, Value), DbError>> + '_ {
        self.storage
            .iter_raw_data(key)
            .map(|row| row.map_err(DbError::from))
    }

    /// Every row of a table, for the lists whose callers have no error to return ([`note`]).
    fn raw_rows(&self, key: ObjKey) -> Vec<(Handle, Value)> {
        note(&self.fault, self.storage.iter_raw_data(key).collect())
    }

    /// `_iter_raw_place_tree_data` of gramps/plugins/db/dbapi/dbapi.py (`get_place_tree_cursor`): the places enclosed by no place, then depth first the places each one encloses, the places of one parent in table order, as `SELECT ... WHERE enclosed_by = ?` reads them. A place is enclosed by the place of its first place reference, as the `enclosed_by` column holds.
    pub fn iter_raw_place_tree_data(&self) -> impl Iterator<Item = (Handle, Value)> + use<> {
        let mut enclosed: HashMap<String, Vec<(Handle, Value)>> = HashMap::new();
        for (handle, data) in self.raw_rows(ObjKey::Place) {
            let by = data["placeref_list"]
                .get(0)
                .and_then(|r| r["ref"].as_str())
                .unwrap_or("")
                .to_owned();
            enclosed.entry(by).or_default().push((handle, data));
        }
        let mut out = Vec::new();
        let mut to_do = vec![String::new()];
        while let Some(handle) = to_do.pop() {
            for (child, data) in enclosed.remove(&handle).into_iter().flatten() {
                to_do.push(child.clone());
                out.push((child, data));
            }
        }
        out.into_iter()
    }

    /// `_iter_handles`: the handles of a table, as `SELECT handle` reads them (sorted).
    pub fn iter_handles(&self, key: ObjKey) -> impl Iterator<Item = Handle> + use<> {
        note(&self.fault, self.storage.get_handles(key)).into_iter()
    }

    /// `marriage_from_eventref_list` of gramps/gen/db/base.py: the first event of the list that is a marriage; an unknown event is skipped, where Gramps raises `HandleError`.
    pub fn marriage_from_eventref_list(
        &self,
        eventref_list: &[saga_model::eventref::EventRef],
    ) -> Option<Event> {
        eventref_list
            .iter()
            .filter_map(|eventref| eventref.r#ref.as_deref())
            .filter_map(|handle| self.get_from_handle::<Event>(handle).ok())
            .find(|event| event.r#type.is_marriage())
    }

    /// `get_total` of gramps/gen/db/base.py: the number of primary objects and tags.
    pub fn get_total(&self) -> usize {
        ALL_KEYS.iter().map(|key| self.get_number_of(*key)).sum()
    }

    /// `find_initial_person`: the default person, else the first person by handle.
    pub fn find_initial_person(&self) -> Result<Option<Person>, DbError> {
        if let Some(handle) = self.get_default_handle().filter(|h| !h.is_empty())
            && let Ok(person) = self.get_from_handle::<Person>(&handle)
        {
            return Ok(Some(person));
        }
        match self.storage.get_handles(ObjKey::Person)?.first() {
            Some(handle) => self.get_from_handle::<Person>(handle).map(Some),
            None => Ok(None),
        }
    }

    /// `get_tag_from_name`.
    pub fn get_tag_from_name(&self, name: &str) -> Result<Option<Tag>, DbError> {
        match self.storage.get_raw_from_secondary(ObjKey::Tag, name)? {
            Some(data) => from_state(&data).map(Some),
            None => Ok(None),
        }
    }

    // ---- writing ------------------------------------------------------

    /// `transaction_begin`, with the new `DbTxn`: `BEGIN`.
    pub fn transaction_begin(&mut self, msg: &str, batch: bool) -> DbTxn {
        // A failure met before this transaction is not its own.
        self.fault.get_mut().take();
        note(&self.fault, self.storage.begin());
        self.in_transaction = true;
        DbTxn::new(msg, batch)
    }

    /// `transaction_commit`: `COMMIT`, then the signals of the objects the transaction changed (unless batch), then the transaction goes to the undo database. A storage error met since `transaction_begin` rolls the transaction back and is returned (`port/notes.md`, M5). What the others changed meanwhile goes with it when `save_since` was called (`crate::combine`), and the watch of the tree, if any, may refuse it (`crate::changes`).
    pub fn transaction_commit(&mut self, transaction: &mut DbTxn) -> Result<(), DbError> {
        self.in_transaction = false;
        if let Some(err) = self.fault.get_mut().take() {
            self.roll_back();
            transaction.forget();
            return Err(DbError::Storage(err));
        }
        if let Some(since) = self.since.take()
            && let Err(err) = self.combine(transaction, &since)
        {
            self.roll_back();
            transaction.forget();
            return Err(err);
        }
        let change = self.watched(transaction, false);
        if let Err(err) = self.ask_watch(change.as_ref()) {
            self.roll_back();
            transaction.forget();
            return Err(err);
        }
        let written = self.write_transaction(transaction);
        self.tell_watch(change.as_ref(), written.is_ok());
        written?;
        // A transaction that changed no record has nothing to take back: Undo would offer it and do nothing. A batch keeps no record of what it changed.
        if transaction.batch || !transaction.records.is_empty() {
            let msg = transaction.get_description().to_owned();
            self.undodb.commit(transaction.clone(), &msg);
        }
        self.forget_stale_redo();
        transaction.clear();
        Ok(())
    }

    /// The part of `transaction_commit` that writes: `COMMIT`, then the signals.
    pub(crate) fn write_transaction(&mut self, transaction: &mut DbTxn) -> Result<(), DbError> {
        self.in_transaction = false;
        if let Some(err) = self.fault.get_mut().take() {
            self.roll_back();
            transaction.forget();
            return Err(DbError::Storage(err));
        }
        if let Err(err) = self.storage.commit() {
            self.roll_back();
            transaction.forget();
            return Err(err.into());
        }
        if !transaction.batch {
            for (signal, handles) in commit_signals(transaction) {
                self.emit_handles(&signal, &handles);
            }
        }
        self.has_changed += 1;
        Ok(())
    }

    /// `transaction_abort`: `ROLLBACK`; the transaction forgets its records, and the storage its error, which the next transaction would else fail on.
    pub fn transaction_abort(&mut self, transaction: &mut DbTxn) {
        self.roll_back();
        self.in_transaction = false;
        transaction.forget();
    }

    /// `ROLLBACK`, with the failure that led to it forgotten. A rollback that fails itself has nothing more to undo: the error the caller reports is the one that made it roll back.
    fn roll_back(&mut self) {
        self.fault.get_mut().take();
        let _ = self.storage.rollback();
    }

    /// `with DbTxn(msg, db) as trans:` around `body`: committed when `body` succeeds, aborted when it fails (`DbTxn.__exit__`). Prefer it to `transaction_begin`, whose caller must abort by itself.
    pub fn with_txn<R, E: From<DbError>>(
        &mut self,
        msg: &str,
        body: impl FnOnce(&mut Self, &mut DbTxn) -> Result<R, E>,
    ) -> Result<R, E> {
        self.scoped(msg, false, body)
    }

    /// [`DbGeneric::with_txn`] for a batch transaction, which emits no signal per object and whose caller asks for a rebuild (`DbTxn(msg, db, batch=True)`).
    pub fn with_batch_txn<R, E: From<DbError>>(
        &mut self,
        msg: &str,
        body: impl FnOnce(&mut Self, &mut DbTxn) -> Result<R, E>,
    ) -> Result<R, E> {
        self.scoped(msg, true, body)
    }

    fn scoped<R, E: From<DbError>>(
        &mut self,
        msg: &str,
        batch: bool,
        body: impl FnOnce(&mut Self, &mut DbTxn) -> Result<R, E>,
    ) -> Result<R, E> {
        let mut transaction = self.transaction(msg, batch);
        let (db, trans) = transaction.parts();
        let result = body(db, trans)?;
        transaction.commit()?;
        Ok(result)
    }

    /// A transaction that aborts itself: rolled back when it is dropped without [`Transaction::commit`], on an early return as on a panic.
    pub fn transaction(&mut self, msg: &str, batch: bool) -> Transaction<'_> {
        let trans = self.transaction_begin(msg, batch);
        Transaction {
            db: self,
            trans,
            open: true,
        }
    }

    /// `ROLLBACK` of the transaction that is open, if any, for a caller that no longer holds its `DbTxn`. The undo history is untouched: an open transaction is not in it yet.
    pub fn abort_open_transaction(&mut self) {
        if self.in_transaction {
            self.roll_back();
            self.in_transaction = false;
        }
    }

    // ---- signals ------------------------------------------------------

    /// `connect`: call `callback` each time `signal` (`person-add`, `family-update`, `home-person-changed`…) is emitted, with the strings it carries; the key that `disconnect` takes, `None` for a signal the database does not declare, as in Gramps.
    pub fn connect(&mut self, signal: &str, mut callback: SignalCallback) -> Option<usize> {
        self.signals.connect(signal, move |args: &[Arg]| {
            let strings: Vec<Handle> = args.iter().flat_map(Arg::strings).collect();
            callback(&strings)
        })
    }

    /// `disconnect`: forget the function connected under `key`.
    pub fn disconnect(&mut self, key: usize) {
        self.signals.disconnect(key);
    }

    /// `emit`: call the functions connected to `signal` with `args`, after `Callback`'s checks.
    #[track_caller]
    pub fn emit(&self, signal: &str, args: &[Arg]) {
        self.signals.emit(signal, args);
    }

    /// `emit(signal, (handles,))`, as the object signals are emitted.
    fn emit_handles(&self, signal: &str, handles: &[Handle]) {
        self.signals.emit(signal, &[Arg::handles(handles)]);
    }

    /// The database's `Callback`: blocking its signals (`disable_signals`, `enable_signals`), logging.
    pub fn signals(&self) -> &Callback {
        &self.signals
    }

    // ---- undo and redo ------------------------------------------------

    /// `_txn_begin`: `BEGIN`, unless a transaction is open.
    fn txn_begin(&mut self) {
        if !self.in_transaction {
            // A failure met before this replay is not its own.
            self.fault.get_mut().take();
            note(&self.fault, self.storage.begin());
        }
    }

    /// `_txn_commit`: `COMMIT`, unless a transaction is open; a storage error rolls back and is returned, as Gramps' `_txn_abort` after an exception.
    fn txn_commit(&mut self) -> Result<(), DbError> {
        if let Some(err) = self.fault.get_mut().take() {
            if !self.in_transaction {
                self.roll_back();
            }
            return Err(DbError::Storage(err));
        }
        if !self.in_transaction
            && let Err(err) = self.storage.commit()
        {
            self.roll_back();
            return Err(err.into());
        }
        Ok(())
    }

    /// `get_undodb`.
    pub fn get_undodb(&self) -> &DbUndo {
        &self.undodb
    }

    /// `undo`: revert the last committed transaction. `false` when the database is read-only or there is nothing to undo.
    pub fn undo(&mut self) -> Result<bool, DbError> {
        if self.readonly {
            return Ok(false);
        }
        let Some(txn) = self.undodb.undoq.pop_back() else {
            return Ok(false);
        };
        let change = self.watched(&txn, true);
        if let Err(err) = self.may_replay(change.as_ref()) {
            if err != DbError::Changed {
                self.undodb.undoq.push_back(txn);
            }
            return Err(err);
        }
        let result = self.replay(&txn, true);
        self.tell_watch(change.as_ref(), result.is_ok());
        match result {
            Ok(()) => self.undodb.redoq.push_back(txn),
            // Nothing was undone: the transaction is still the next one to undo.
            Err(_) => self.undodb.undoq.push_back(txn),
        }
        result.map(|()| true)
    }

    /// `redo`: replay the last undone transaction. `false` when the database is read-only or there is nothing to redo.
    pub fn redo(&mut self) -> Result<bool, DbError> {
        if self.readonly {
            return Ok(false);
        }
        let Some(txn) = self.undodb.redoq.pop_back() else {
            return Ok(false);
        };
        let change = self.watched(&txn, false);
        if let Err(err) = self.may_replay(change.as_ref()) {
            if err != DbError::Changed {
                self.undodb.redoq.push_back(txn);
            }
            return Err(err);
        }
        let result = self.replay(&txn, false);
        self.tell_watch(change.as_ref(), result.is_ok());
        match result {
            Ok(()) => {
                self.undodb.undoq.push_back(txn);
                self.forget_stale_redo();
            }
            // Nothing was redone: the transaction is still the next one to redo.
            Err(_) => self.undodb.redoq.push_back(txn),
        }
        result.map(|()| true)
    }

    /// Forget what was undone when it can no longer be done again on the tree as it is: something newer has changed the same objects, and doing it again would erase that. What was undone before it goes too, as it came after. No Gramps counterpart: Gramps writes over the newer change.
    fn forget_stale_redo(&mut self) {
        let stale = self.undodb.diverged
            && self.undodb.last_redo().is_some_and(|txn| {
                self.check_change(&crate::changes::Change::of(txn, false))
                    .is_err()
            });
        if stale {
            self.undodb.redoq.clear();
        }
    }

    /// On a tree edited from several computers, what another one changed since is not undone: the transaction is then forgotten ([`DbError::Changed`]).
    fn may_replay(&mut self, change: Option<&crate::changes::Change>) -> Result<(), DbError> {
        if let Some(change) = change {
            self.check_change(change)?;
        }
        self.ask_watch(change)
    }

    /// `_undo` and `_redo` of `DbGenericUndo`: the records backwards with their old data, or forwards with their new data, then the signals.
    fn replay(&mut self, txn: &DbTxn, undo: bool) -> Result<(), DbError> {
        let mut sigs: Sigs = Default::default();
        self.txn_begin();
        for recno in txn.get_recnos(undo) {
            let record = &txn.records[recno];
            let data = if undo {
                &record.old_data
            } else {
                &record.new_data
            };
            if record.obj_type == REFERENCE_KEY {
                self.undo_reference(
                    data.as_ref(),
                    &record.handle,
                    record.ref_handle.as_deref().unwrap_or(""),
                );
            } else if let Some(key) = ObjKey::from_number(record.obj_type) {
                self.undo_data(data.as_ref(), &record.handle, key);
                sigs[record.obj_type as usize][record.trans_type as usize]
                    .push(record.handle.clone());
            }
        }
        // The screens are told once the replay is written, not before: a replay that fails changed nothing.
        self.txn_commit()?;
        for (signal, handles) in undo_sigs(&sigs, undo) {
            self.emit_handles(&signal, &handles);
        }
        Ok(())
    }

    /// `undo_reference`: put back or take away a row of the reference table.
    pub fn undo_reference(&mut self, data: Option<&Value>, obj_handle: &str, ref_handle: &str) {
        match data.and_then(reference_row) {
            Some(row) => note(&self.fault, self.storage.insert_reference(&row)),
            None => note(
                &self.fault,
                self.storage.delete_reference(obj_handle, ref_handle),
            ),
        }
    }

    /// `undo_data`: put back or take away an object's state.
    pub fn undo_data(&mut self, data: Option<&Value>, handle: &str, key: ObjKey) {
        match data {
            Some(data) => note(&self.fault, self.storage.put(key, handle, data)),
            None => {
                note(&self.fault, self.storage.remove(key, handle));
            }
        }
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
        let old_data = note(&self.fault, self.storage.get_raw_data(T::KEY, &handle));
        note(&self.fault, self.storage.put(T::KEY, &handle, &new_data));
        self.update_backlinks(obj, &handle, trans);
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

    /// `commit_<class>`: `_commit_base`, then, for a person, the gender statistics, and for every class the custom types it uses. The surname list needs nothing: `DBAPI` reads it from the table (`get_surname_list`).
    pub fn commit<T: DbObject>(
        &mut self,
        obj: &mut T,
        trans: &mut DbTxn,
        change_time: Option<f64>,
    ) {
        let old_data = self.commit_base(obj, trans, change_time);
        self.count_object(obj, old_data.as_ref());
    }

    /// The part of `commit_<class>` after `_commit_base`.
    pub(crate) fn count_object<T: DbObject>(&mut self, obj: &T, old_data: Option<&Value>) {
        if let Some(person) = obj.as_person() {
            match old_data.and_then(|data| from_state::<Person>(data).ok()) {
                Some(old_person) => {
                    if old_person.gender != person.gender
                        || old_person.primary_name.first_name != person.primary_name.first_name
                    {
                        self.gender_stats.uncount_person(Some(&old_person));
                        self.gender_stats.count_person(Some(person), false);
                    }
                }
                None => self.gender_stats.count_person(Some(person), false),
            }
        }
        for (set, value) in obj.custom_types() {
            self.custom_types.entry(set).or_default().insert(value);
        }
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
            if obj.db_saga_id().is_none_or(str::is_empty) && set_gid {
                let gid = self.find_next_saga_id(T::KEY)?;
                obj.db_set_saga_id(gid);
            }
            if obj.db_saga_id().is_none_or(str::is_empty) {
                obj.db_set_saga_id(random_float_string());
            }
        }
        self.commit(obj, trans, None);
        Ok(obj.handle().cloned().unwrap_or_default())
    }

    /// `_update_backlinks` of `DBAPI`: replace the object's rows of the reference table by the handles it references now, each once. Unless batch, the rows added and those gone are recorded in the transaction, added first.
    pub(crate) fn update_backlinks<T: DbObject>(
        &mut self,
        obj: &T,
        handle: &str,
        trans: &mut DbTxn,
    ) {
        let existing = if trans.batch {
            Vec::new()
        } else {
            note(&self.fault, self.storage.get_references(handle))
        };
        note(&self.fault, self.storage.delete_references(handle));
        let mut current: Vec<(String, Handle)> = Vec::new();
        for reference in obj.get_referenced_handles_recursively() {
            if !current.contains(&reference) {
                current.push(reference);
            }
        }
        let class = T::KEY.class_name();
        let row = |(ref_class, ref_handle): &(String, Handle)| {
            (
                handle.to_owned(),
                class.to_owned(),
                ref_handle.clone(),
                ref_class.clone(),
            )
        };
        for reference in &current {
            note(&self.fault, self.storage.insert_reference(&row(reference)));
        }
        if !trans.batch {
            for reference in current.iter().filter(|r| !existing.contains(r)) {
                trans.add_reference(
                    TXNADD,
                    handle.to_owned(),
                    reference.1.clone(),
                    None,
                    Some(&row(reference)),
                );
            }
            for reference in existing.iter().filter(|r| !current.contains(r)) {
                trans.add_reference(
                    TXNDEL,
                    handle.to_owned(),
                    reference.1.clone(),
                    Some(&row(reference)),
                    None,
                );
            }
        }
    }

    /// `find_backlink_handles`: the `(class, handle)` of the objects that reference `handle`, optionally only of some classes.
    pub fn find_backlink_handles(
        &self,
        handle: &str,
        include_classes: Option<&[&str]>,
    ) -> Vec<(String, Handle)> {
        note(&self.fault, self.storage.find_backlinks(handle))
            .into_iter()
            .filter(|(obj_class, _)| {
                include_classes.is_none_or(|classes| classes.contains(&obj_class.as_str()))
            })
            .collect()
    }

    /// `_do_remove` and `_remove_backlinks` of `DBAPI`: the object's rows of the reference table go first, recorded unless batch, then the object.
    pub fn remove(&mut self, key: ObjKey, handle: &str, trans: &mut DbTxn) {
        if self.readonly
            || handle.is_empty()
            || !note(&self.fault, self.storage.has_handle(key, handle))
        {
            return;
        }
        let references = note(&self.fault, self.storage.get_references(handle));
        note(&self.fault, self.storage.delete_references(handle));
        if !trans.batch {
            let class = key.class_name();
            for (ref_class, ref_handle) in references {
                let row = (
                    handle.to_owned(),
                    class.to_owned(),
                    ref_handle.clone(),
                    ref_class,
                );
                trans.add_reference(TXNDEL, handle.to_owned(), ref_handle, Some(&row), None);
            }
        }
        if let Some(data) = note(&self.fault, self.storage.remove(key, handle))
            && !trans.batch
        {
            trans.add(key.number(), TXNDEL, handle.to_owned(), Some(data), None);
        }
    }

    // ---- rebuilds -------------------------------------------------------

    /// `reindex_reference_map` of `DBAPI`: empty the reference table, then insert the references of every object, table by table, in one storage transaction. Gramps inserts an object's references from a Python `set`, in an order that changes from run to run; here they are in the order `get_referenced_handles_recursively` gives them, without repeats (`port/notes.md`, M6). The progress callback is not taken.
    pub fn reindex_reference_map(&mut self) -> Result<(), DbError> {
        fn table<T: DbObject>(db: &mut DbGeneric) -> Result<(), DbError> {
            let objects: Vec<T> = db.iter_objects::<T>().collect::<Result<_, _>>()?;
            let class = T::KEY.class_name();
            for obj in objects {
                let handle = obj.handle().cloned().unwrap_or_default();
                let mut references: Vec<(String, Handle)> = Vec::new();
                for reference in obj.get_referenced_handles_recursively() {
                    if !references.contains(&reference) {
                        references.push(reference);
                    }
                }
                for (ref_class, ref_handle) in references {
                    note(
                        &db.fault,
                        db.storage.insert_reference(&(
                            handle.clone(),
                            class.to_owned(),
                            ref_handle,
                            ref_class,
                        )),
                    );
                }
            }
            Ok(())
        }
        self.txn_begin();
        note(&self.fault, self.storage.clear_references());
        let result = (|| {
            table::<Person>(self)?;
            table::<Family>(self)?;
            table::<Event>(self)?;
            table::<Place>(self)?;
            table::<Source>(self)?;
            table::<Citation>(self)?;
            table::<Media>(self)?;
            table::<Repository>(self)?;
            table::<Note>(self)?;
            table::<Tag>(self)
        })();
        if let Err(err) = result {
            if !self.in_transaction {
                self.roll_back();
            }
            return Err(err);
        }
        self.txn_commit()
    }

    /// `rebuild_secondary` of `DBAPI`: store every object again, so that its secondary columns (Gramps ID, names, the enclosing place…) are computed anew, then read the gender statistics back from storage. Nothing for a read-only database. The progress callback is not taken.
    pub fn rebuild_secondary(&mut self) -> Result<(), DbError> {
        if self.readonly {
            return Ok(());
        }
        self.txn_begin();
        for key in [
            ObjKey::Person,
            ObjKey::Family,
            ObjKey::Event,
            ObjKey::Place,
            ObjKey::Repository,
            ObjKey::Source,
            ObjKey::Citation,
            ObjKey::Media,
            ObjKey::Note,
            ObjKey::Tag,
        ] {
            for handle in note(&self.fault, self.storage.get_handles(key)) {
                if let Some(data) = note(&self.fault, self.storage.get_raw_data(key, &handle)) {
                    note(&self.fault, self.storage.put(key, &handle, &data));
                }
            }
        }
        self.txn_commit()?;
        self.gender_stats =
            GenderStats::new(Some(note(&self.fault, self.storage.get_gender_stats())));
        Ok(())
    }

    /// `request_rebuild`: emit the `<class>-rebuild` signal of every class, for the views to read the tree again.
    pub fn request_rebuild(&mut self) {
        for class in [
            "person",
            "family",
            "place",
            "source",
            "citation",
            "media",
            "event",
            "repository",
            "note",
            "tag",
        ] {
            self.emit(&format!("{class}-rebuild"), &[]);
        }
    }

    // ---- what commit keeps beside the tables --------------------------

    /// `get_surname_list` of `DBAPI`: the distinct surnames of the person table, sorted.
    pub fn get_surname_list(&self) -> Vec<String> {
        note(&self.fault, self.storage.get_surname_list())
    }

    /// The rows of the interface's person list (handle, Gramps ID, surname, given name, gender) in table order, read from the `person` table's columns without the people's JSON. Saga's addition (`port/notes.md`, M7).
    pub fn get_person_list_rows(&self) -> Vec<crate::storage::PersonListRow> {
        note(&self.fault, self.storage.get_person_list_rows())
    }

    /// `get_gender_stats` of `DBAPI`: the statistics stored at the last `close`.
    pub fn get_gender_stats(&self) -> IndexMap<String, saga_model::genderstats::NameCounts> {
        note(&self.fault, self.storage.get_gender_stats())
    }

    /// `save_gender_stats` of `DBAPI`: replace the stored statistics.
    pub fn save_gender_stats(&mut self, stats: &GenderStats) {
        note(&self.fault, self.storage.save_gender_stats(&stats.stats));
    }

    /// The set of custom types stored under a metadata key (`event_names`, `fattr_names`…), in insertion order.
    pub fn get_custom_types(&self, key: &str) -> Vec<String> {
        self.custom_types
            .get(key)
            .map(|set| set.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Drop a value from a set of custom types, as `fix_duplicated_event_role_names` of gramps/plugins/tool/check.py does with `event_role_names.discard`.
    pub fn discard_custom_type(&mut self, key: &str, value: &str) {
        if let Some(set) = self.custom_types.get_mut(key) {
            set.shift_remove(value);
        }
    }

    /// `get_event_types`.
    pub fn get_event_types(&self) -> Vec<String> {
        self.get_custom_types("event_names")
    }

    /// `get_family_attribute_types`.
    pub fn get_family_attribute_types(&self) -> Vec<String> {
        self.get_custom_types("fattr_names")
    }

    /// `get_person_attribute_types`.
    pub fn get_person_attribute_types(&self) -> Vec<String> {
        self.get_custom_types("pattr_names")
    }

    /// `get_source_attribute_types`.
    pub fn get_source_attribute_types(&self) -> Vec<String> {
        self.get_custom_types("sattr_names")
    }

    /// `get_child_reference_types`.
    pub fn get_child_reference_types(&self) -> Vec<String> {
        self.get_custom_types("child_refs")
    }

    /// `get_family_relation_types`.
    pub fn get_family_relation_types(&self) -> Vec<String> {
        self.get_custom_types("family_rels")
    }

    /// `get_event_roles`.
    pub fn get_event_roles(&self) -> Vec<String> {
        self.get_custom_types("event_roles")
    }

    /// `get_name_types`.
    pub fn get_name_types(&self) -> Vec<String> {
        self.get_custom_types("name_types")
    }

    /// `get_origin_types`.
    pub fn get_origin_types(&self) -> Vec<String> {
        self.get_custom_types("origin_types")
    }

    /// `get_repository_types`.
    pub fn get_repository_types(&self) -> Vec<String> {
        self.get_custom_types("repo_types")
    }

    /// `get_note_types`.
    pub fn get_note_types(&self) -> Vec<String> {
        self.get_custom_types("note_types")
    }

    /// `get_source_media_types`.
    pub fn get_source_media_types(&self) -> Vec<String> {
        self.get_custom_types("sm_types")
    }

    /// `get_url_types`.
    pub fn get_url_types(&self) -> Vec<String> {
        self.get_custom_types("url_types")
    }

    /// `get_media_attribute_types`.
    pub fn get_media_attribute_types(&self) -> Vec<String> {
        self.get_custom_types("mattr_names")
    }

    /// `get_event_attribute_types`.
    pub fn get_event_attribute_types(&self) -> Vec<String> {
        self.get_custom_types("eattr_names")
    }

    /// `get_place_types`.
    pub fn get_place_types(&self) -> Vec<String> {
        self.get_custom_types("place_types")
    }

    // ---- metadata -----------------------------------------------------

    /// `_get_metadata`: `default` when absent (Gramps' `"_"` default, an empty list, is `Value::Array`).
    pub fn get_metadata(&self, key: &str, default: Value) -> Value {
        note(&self.fault, self.storage.get_metadata(key)).unwrap_or(default)
    }

    /// `_set_metadata`.
    pub fn set_metadata(&mut self, key: &str, value: Value) {
        note(&self.fault, self.storage.set_metadata(key, &value));
    }

    /// `_get_metadata_keys`.
    pub fn get_metadata_keys(&self) -> Vec<String> {
        note(&self.fault, self.storage.get_metadata_keys())
    }

    /// `get_default_handle`.
    pub fn get_default_handle(&self) -> Option<Handle> {
        note(
            &self.fault,
            self.storage.get_metadata("default-person-handle"),
        )
        .and_then(|v| v.as_str().map(str::to_owned))
    }

    /// `set_default_person_handle`.
    pub fn set_default_person_handle(&mut self, handle: Option<&str>) {
        self.set_metadata(
            "default-person-handle",
            handle.map_or(Value::Null, Value::from),
        );
        self.emit("home-person-changed", &[]);
    }

    /// `get_default_person`.
    pub fn get_default_person(&self) -> Result<Option<Person>, DbError> {
        match self.get_default_handle() {
            Some(handle) if !handle.is_empty() => self.get_from_handle::<Person>(&handle).map(Some),
            _ => Ok(None),
        }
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
        note(&self.fault, self.storage.get_name_group_keys())
    }

    /// `get_name_group_mapping`: the group of a surname, or the surname itself.
    pub fn get_name_group_mapping(&self, surname: &str) -> String {
        note(&self.fault, self.storage.get_name_group(surname))
            .unwrap_or_else(|| surname.to_owned())
    }

    /// `has_name_group_key`.
    pub fn has_name_group_key(&self, key: &str) -> bool {
        note(&self.fault, self.storage.get_name_group(key)).is_some()
    }

    /// `set_name_group_mapping`: `None` removes the mapping.
    pub fn set_name_group_mapping(&mut self, name: &str, group: Option<&str>) {
        note(&self.fault, self.storage.set_name_group(name, group));
        self.emit(
            "person-groupname-rebuild",
            &[
                Arg::Str(name.to_owned()),
                Arg::Str(group.unwrap_or("").to_owned()),
            ],
        );
    }
}

/// The signals `transaction_commit` emits: deletes, adds then updates, by key; an add or update of an object the transaction also deletes is left out.
fn commit_signals(transaction: &DbTxn) -> Vec<(String, Vec<Handle>)> {
    let mut signals = Vec::new();
    for trans_type in [TXNDEL, TXNADD, TXNUPD] {
        for obj_type in 0..11 {
            let Some(key) = ObjKey::from_number(obj_type) else {
                continue;
            };
            let Some(pairs) = transaction.by_type.get(&(obj_type, trans_type)) else {
                continue;
            };
            let deleted = transaction.by_type.get(&(obj_type, TXNDEL));
            let handles: Vec<Handle> = pairs
                .iter()
                .filter(|(handle, _)| {
                    trans_type == TXNDEL
                        || !deleted.is_some_and(|d| d.contains(&(handle.clone(), None)))
                })
                .map(|(handle, _)| handle.clone())
                .collect();
            if !handles.is_empty() {
                let action = match trans_type {
                    TXNADD => "-add",
                    TXNUPD => "-update",
                    _ => "-delete",
                };
                signals.push((format!("{}{action}", key.table_name()), handles));
            }
        }
    }
    signals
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
            pub fn $get_id(&self, saga_id: &str) -> Result<Option<$ty>, DbError> {
                self.get_from_saga_id(saga_id)
            }

            #[doc = concat!("`", stringify!($has), "`.")]
            pub fn $has(&self, handle: &str) -> bool {
                self.has_handle(ObjKey::$key, handle)
            }

            #[doc = concat!("`", stringify!($has_id), "`.")]
            pub fn $has_id(&self, saga_id: &str) -> bool {
                self.has_saga_id(ObjKey::$key, saga_id)
            }

            #[doc = concat!("`", stringify!($next), "`.")]
            pub fn $next(&mut self) -> Result<String, DbError> {
                self.find_next_saga_id(ObjKey::$key)
            }

            #[doc = concat!("`", stringify!($handles), "`, in handle order.")]
            pub fn $handles(&self) -> Vec<Handle> {
                self.get_handles(ObjKey::$key)
            }

            #[doc = concat!("`", stringify!($ids), "`.")]
            pub fn $ids(&self) -> Vec<String> {
                self.get_saga_ids(ObjKey::$key)
            }

            #[doc = concat!("`", stringify!($count), "`.")]
            pub fn $count(&self) -> usize {
                self.get_number_of(ObjKey::$key)
            }

            #[doc = concat!("`", stringify!($raw), "`.")]
            pub fn $raw(&self, handle: &str) -> Option<Value> {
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
    get_person_from_saga_id,
    has_person_handle,
    has_person_saga_id,
    find_next_person_saga_id,
    get_person_handles,
    get_person_saga_ids,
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
    get_family_from_saga_id,
    has_family_handle,
    has_family_saga_id,
    find_next_family_saga_id,
    get_family_handles,
    get_family_saga_ids,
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
    get_source_from_saga_id,
    has_source_handle,
    has_source_saga_id,
    find_next_source_saga_id,
    get_source_handles,
    get_source_saga_ids,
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
    get_citation_from_saga_id,
    has_citation_handle,
    has_citation_saga_id,
    find_next_citation_saga_id,
    get_citation_handles,
    get_citation_saga_ids,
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
    get_event_from_saga_id,
    has_event_handle,
    has_event_saga_id,
    find_next_event_saga_id,
    get_event_handles,
    get_event_saga_ids,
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
    get_media_from_saga_id,
    has_media_handle,
    has_media_saga_id,
    find_next_media_saga_id,
    get_media_handles,
    get_media_saga_ids,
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
    get_place_from_saga_id,
    has_place_handle,
    has_place_saga_id,
    find_next_place_saga_id,
    get_place_handles,
    get_place_saga_ids,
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
    get_repository_from_saga_id,
    has_repository_handle,
    has_repository_saga_id,
    find_next_repository_saga_id,
    get_repository_handles,
    get_repository_saga_ids,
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
    get_note_from_saga_id,
    has_note_handle,
    has_note_saga_id,
    find_next_note_saga_id,
    get_note_handles,
    get_note_saga_ids,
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
    pub fn get_raw_tag_data(&self, handle: &str) -> Option<Value> {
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
