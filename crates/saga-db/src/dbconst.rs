//! Port of gramps/gen/db/dbconst.py
//!
//! The keys of the object tables, the transaction types, their maps (`CLASS_TO_KEY_MAP`, `KEY_TO_CLASS_MAP`, `KEY_TO_NAME_MAP` are `ObjKey::from_class_name`, `ObjKey::class_name` and `ObjKey::table_name`) and `ARRAYSIZE`. Not ported (`port/notes.md`, M5): the constants of the Berkeley DB backend (`DBPAGE`, `DBMODE`, `DBCACHE`, `DBLOCKS`, `DBOBJECTS`, `DBUNDO`, `DBMODE_R`, `DBMODE_W`, `DBLOGNAME`) and the files of Gramps' tree directory (`DBEXT`, `DBUNDOFN`, `DBLOCKFN`, `DBRECOVFN`, `BDBVERSFN`, `DBBACKEND`, `SCHVERSFN`, `PCKVERSFN`): a Saga tree is one SQLite file, and its lock is named after it (`crate::utils::lock_path`).

/// The object tables, with their Gramps key numbers (`PERSON_KEY`…). `REFERENCE_KEY` (7) is the reference map, not an object table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ObjKey {
    Person = 0,
    Family = 1,
    Source = 2,
    Event = 3,
    Media = 4,
    Place = 5,
    Repository = 6,
    Note = 8,
    Tag = 9,
    Citation = 10,
}

pub const PERSON_KEY: ObjKey = ObjKey::Person;
pub const FAMILY_KEY: ObjKey = ObjKey::Family;
pub const SOURCE_KEY: ObjKey = ObjKey::Source;
pub const EVENT_KEY: ObjKey = ObjKey::Event;
pub const MEDIA_KEY: ObjKey = ObjKey::Media;
pub const PLACE_KEY: ObjKey = ObjKey::Place;
pub const REPOSITORY_KEY: ObjKey = ObjKey::Repository;
pub const REFERENCE_KEY: i32 = 7;
pub const NOTE_KEY: ObjKey = ObjKey::Note;
pub const TAG_KEY: ObjKey = ObjKey::Tag;
pub const CITATION_KEY: ObjKey = ObjKey::Citation;

/// `ARRAYSIZE`: the rows a SQL iteration reads at a time.
pub const ARRAYSIZE: i64 = 1000;

/// `TXNADD`, `TXNUPD`, `TXNDEL`.
pub const TXNADD: i32 = 0;
pub const TXNUPD: i32 = 1;
pub const TXNDEL: i32 = 2;

/// Every object table, in key order.
pub const ALL_KEYS: [ObjKey; 10] = [
    ObjKey::Person,
    ObjKey::Family,
    ObjKey::Source,
    ObjKey::Event,
    ObjKey::Media,
    ObjKey::Place,
    ObjKey::Repository,
    ObjKey::Note,
    ObjKey::Tag,
    ObjKey::Citation,
];

impl ObjKey {
    /// The Gramps key number.
    pub fn number(self) -> i32 {
        self as i32
    }

    /// `KEY_TO_CLASS_MAP`.
    pub fn class_name(self) -> &'static str {
        match self {
            ObjKey::Person => "Person",
            ObjKey::Family => "Family",
            ObjKey::Source => "Source",
            ObjKey::Event => "Event",
            ObjKey::Media => "Media",
            ObjKey::Place => "Place",
            ObjKey::Repository => "Repository",
            ObjKey::Note => "Note",
            ObjKey::Tag => "Tag",
            ObjKey::Citation => "Citation",
        }
    }

    /// `KEY_TO_NAME_MAP`: the table name.
    pub fn table_name(self) -> &'static str {
        match self {
            ObjKey::Person => "person",
            ObjKey::Family => "family",
            ObjKey::Source => "source",
            ObjKey::Event => "event",
            ObjKey::Media => "media",
            ObjKey::Place => "place",
            ObjKey::Repository => "repository",
            ObjKey::Note => "note",
            ObjKey::Tag => "tag",
            ObjKey::Citation => "citation",
        }
    }

    /// The key of a Gramps key number; `None` for `REFERENCE_KEY` and unknown numbers.
    pub fn from_number(number: i32) -> Option<ObjKey> {
        ALL_KEYS.into_iter().find(|k| k.number() == number)
    }

    /// `CLASS_TO_KEY_MAP`.
    pub fn from_class_name(name: &str) -> Option<ObjKey> {
        ALL_KEYS.into_iter().find(|k| k.class_name() == name)
    }

    /// The slot of the key in per-table arrays.
    pub(crate) fn index(self) -> usize {
        ALL_KEYS.iter().position(|k| *k == self).unwrap_or(0)
    }
}
