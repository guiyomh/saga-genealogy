//! Port of gramps/plugins/importer/importxml.py
//!
//! Import a Gramps XML file (plain or gzip-compressed) into a database, as Gramps' `importData` and `GrampsParser` do: the same SAX-style dispatch on element names, the same handle and ID remapping, the same repairs (missing objects made "Unknown", family links completed), the same support of the older versions of the format.
//!
//! Where Gramps keeps a secondary object (an event reference, an attribute, an LDS ordinance…) in its list from the opening tag on and fills it while it stays in the list, the parser here holds the object and puts it in the same list at the closing tag: nothing else enters that list in between, so the result is the same.
//!
//! Gramps' `startElement` catches a `KeyError` raised by a start handler (a required attribute missing, an unknown bookmark target…) and disables that element for the rest of the file; the parser does the same. Any other exception of Gramps (`ValueError`, `AttributeError`…) aborts the import, and the transaction rolls back: here, [`ImportError::Uncaught`], with the database restored.
//!
//! Progress goes to the user's `callback` through an `UpdateCallback` (`saga_db::updatecallback`), at the start of each person, family, event, place, note, citation and source, and at the end of the database, as Gramps calls `update`; the count is the position in the file in bytes, of its size, where Gramps counts lines (`port/notes.md`, M7). A user who cancels stops the import there, and the transaction rolls back as for a failed import ([`ImportError::Cancelled`]).
//!
//! Deviations (`port/notes.md`, M3): Gramps' log warnings are not written; user warnings and errors are returned in [`ImportInfo::messages`]; the database feature `skip-import-additions`, which only Gramps' own tools set, is not ported; a note without a `type` attribute is "Unknown" (Gramps stores the integer -1 as a custom string); an old-style reference (`ref`, XML before 1.0) to an object already imported by ID returns its handle (Gramps raises a `TypeError`).

// The handlers set fields one by one, in the order of Gramps' setter calls, some of which can fail between two assignments.
#![allow(clippy::field_reassign_with_default)]

use std::collections::{HashMap, HashSet};
use std::io::Read;

use indexmap::IndexMap;
use quick_xml::Reader;
use quick_xml::events::Event as XmlEvent;
use regex::Regex;
use saga_calc::config::import_tag_name;
use saga_date::date::{Calendar, Date, DateVal, Modifier, NewYear, Quality, SetArgs};
use saga_db::dbconst::ObjKey;
use saga_db::file::{FileEnv, create_checksum, expand_media_path, isabs, join, media_path};
use saga_db::id::create_id;
use saga_db::libplaceimport::PlaceImport;
use saga_db::unknown::{UnknownArgs, UnknownObject, create_explanation_note, make_unknown};
use saga_db::updatecallback::UpdateCallback;
use saga_db::user::{NoUser, User};
use saga_db::{DbError, DbGeneric, DbObject, DbTxn};
use saga_i18n::glocale;
use saga_model::address::Address;
use saga_model::addressbase::AddressBase;
use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::grampstype::GrampsType;
use saga_model::ldsord::LdsOrd;
use saga_model::location::Location;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::nameorigintype::NameOriginType;
use saga_model::nametype::NameType;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::personref::PersonRef;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::researcher::Researcher;
use saga_model::src::Source;
use saga_model::srcattribute::SrcAttribute;
use saga_model::srcattrtype::SrcAttributeType;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleKind, StyleValue, StyledTextTagType};
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_model::tableobj::TableObject;
use saga_model::tag::Tag;
use saga_model::tagbase::TagBase;
use saga_model::url::Url;
use saga_model::urlbase::UrlBase;
use saga_model::urltype::UrlType;

use crate::libgrampsxml::GRAMPS_XML_VERSION_TUPLE;
use crate::pyutil::{attr_bool, escape, isdigit, py_int, rs, splitlines, strip};
use crate::{mime, name_display, utils_db};

/// `gramps.version.VERSION`.
pub const VERSION: &str = "6.0.8";

/// `URL_WIKISTRING` of gramps/gen/const.py.
const URL_WIKISTRING: &str = "https://gramps-project.org/wiki/index.php?title=";

fn tr(msgid: &str) -> String {
    glocale().gettext(msgid, "")
}

/// Python `%(name)s` substitution of a translated message.
fn subst(template: &str, args: &[(&str, &str)]) -> String {
    let mut out = template.to_owned();
    for (k, v) in args {
        out = out.replace(&format!("%({k})s"), v);
    }
    out
}

/// Why an import failed.
#[derive(Debug, Clone, PartialEq)]
pub enum ImportError {
    /// The file could not be opened (`"%s could not be opened"`, then the system's message).
    Open(String, String),
    /// `GrampsImportError`: the version checks and malformed files Gramps reports.
    Gramps(String, String),
    /// `ExpatError` or `IOError` while reading: the XML is not well formed, or not UTF-8.
    Read(String, String),
    /// An exception Gramps does not catch: the import stops and the transaction rolls back.
    Uncaught(String),
    /// The user cancelled the import (Saga): the transaction rolls back.
    Cancelled,
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::Open(a, b) | ImportError::Gramps(a, b) | ImportError::Read(a, b) => {
                write!(f, "{a}: {b}")
            }
            ImportError::Uncaught(msg) => f.write_str(msg),
            ImportError::Cancelled => f.write_str("import cancelled"),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<DbError> for ImportError {
    fn from(err: DbError) -> Self {
        ImportError::Uncaught(err.to_string())
    }
}

/// What a handler can raise: the `KeyError` that `startElement` catches, or anything else.
#[derive(Debug)]
enum Fail {
    Key(String),
    Err(ImportError),
}

impl From<ImportError> for Fail {
    fn from(err: ImportError) -> Self {
        Fail::Err(err)
    }
}

impl From<DbError> for Fail {
    fn from(err: DbError) -> Self {
        Fail::Err(err.into())
    }
}

type Res<T = ()> = Result<T, Fail>;

fn uncaught(msg: impl Into<String>) -> Fail {
    Fail::Err(ImportError::Uncaught(msg.into()))
}

/// The current object of a kind, or the `AttributeError` Gramps raises on `None`.
macro_rules! cur {
    ($opt:expr, $name:literal) => {
        $opt.as_mut()
            .ok_or_else(|| uncaught(concat!("AttributeError: 'NoneType' object (", $name, ")")))?
    };
}

/// The attributes of an element, in document order (expat gives a dictionary in that order).
#[derive(Debug, Clone, Default)]
pub struct Attrs(Vec<(String, String)>);

impl Attrs {
    fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn has(&self, key: &str) -> bool {
        self.0.iter().any(|(k, _)| k == key)
    }

    /// `attrs[key]`: a `KeyError` when absent.
    fn req(&self, key: &str) -> Res<&str> {
        self.get(key).ok_or_else(|| Fail::Key(key.to_owned()))
    }

    fn one(key: &str, value: &str) -> Self {
        Attrs(vec![(key.to_owned(), value.to_owned())])
    }
}

/// `int(text)`, or the `ValueError` Gramps does not catch.
fn int(text: &str) -> Res<i64> {
    py_int(text).ok_or_else(|| uncaught(format!("ValueError: invalid literal for int(): '{text}'")))
}

/// `int(attrs.get("change", self.change))`.
fn change_of(attrs: &Attrs, default: f64) -> Res<i64> {
    match attrs.get("change") {
        Some(v) => int(v),
        None => Ok(default.trunc() as i64),
    }
}

/// The kind of primary object a handle stands for: the `target` of Gramps' `inaugurate` and bookmarks.
fn target_name(key: ObjKey) -> &'static str {
    match key {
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

fn key_index(key: ObjKey) -> usize {
    key.number() as usize
}

/// `ImportInfo`: what the import did, for the report Gramps shows.
#[derive(Debug, Clone, Default)]
pub struct ImportInfo {
    /// `data_mergecandidate`, by table number: handle to description.
    pub data_mergecandidate: Vec<IndexMap<String, String>>,
    /// `data_newobject`, by table number.
    pub data_newobject: [usize; 11],
    /// `data_unknownobject`, by table number.
    pub data_unknownobject: [usize; 11],
    /// `data_families`: the family links that were added.
    pub data_families: String,
    /// `expl_note`: the Gramps ID of the note that explains the "Unknown" objects.
    pub expl_note: String,
    /// `data_relpath`: whether media with relative paths were imported.
    pub data_relpath: bool,
    /// The warnings (`user.warn`) and errors (`user.notify_error`) Gramps shows during the import, as (title, message).
    pub messages: Vec<(String, String)>,
}

/// The table order of `ImportInfo.keyorder`.
const KEYORDER: [ObjKey; 10] = [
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

/// One line of the report of `info_text`: a text, or a table of rows.
#[derive(Debug, Clone, PartialEq)]
pub enum InfoItem {
    Text(String),
    Table(Vec<Vec<String>>),
}

impl ImportInfo {
    fn new() -> Self {
        Self {
            data_mergecandidate: vec![IndexMap::new(); 11],
            ..Self::default()
        }
    }

    fn add_new(&mut self, key: ObjKey) {
        self.data_newobject[key_index(key)] += 1;
    }

    fn add_unknown(&mut self, key: ObjKey) {
        self.data_unknownobject[key_index(key)] += 1;
    }

    /// `add("merge-candidate", …)` with `_extract_mergeinfo`.
    fn add_merge_candidate(&mut self, key: ObjKey, handle: &str, text: Option<String>) {
        if let Some(text) = text {
            self.data_mergecandidate[key_index(key)].insert(handle.to_owned(), text);
        }
    }

    /// `info_text`: the report Gramps shows after the import.
    pub fn info_text(&self) -> Vec<InfoItem> {
        let names = [
            "People",
            "Families",
            "Sources",
            "Events",
            "Media Objects",
            "Places",
            "Repositories",
            "Notes",
            "Tags",
            "Citations",
        ];
        let any_unknown = self.data_unknownobject.iter().any(|&n| n > 0);
        let mut txt = vec![InfoItem::Text(tr("Number of new objects imported:"))];
        let mut table = Vec::new();
        for (key, name) in KEYORDER.iter().zip(names) {
            let label = tr("%s:").replace("%s", &tr(name));
            let mut row = vec![label, self.data_newobject[key_index(*key)].to_string()];
            if any_unknown {
                row.push(format!("({})", self.data_unknownobject[key_index(*key)]));
            }
            table.push(row);
        }
        txt.push(InfoItem::Table(table));
        if any_unknown {
            let total: usize = self.data_unknownobject.iter().sum();
            txt.push(InfoItem::Text(subst(
                &tr("\nThe imported file was not self-contained.\nTo correct for that, %(new)d objects were created and\ntheir typifying attribute was set to 'Unknown'.\nThe breakdown per category is depicted by the\nnumber in parentheses. Where possible these\n'Unknown' objects are referenced by note %(unknown)s.")
                    .replace("%(new)d", &total.to_string()),
                &[("unknown", &self.expl_note)],
            )));
        }
        if self.data_relpath {
            txt.push(InfoItem::Text(tr("\nMedia objects with relative paths have been\nimported. These paths are considered relative to\nthe media directory you can set in the preferences,\nor, if not set, relative to the user's directory.")));
        }
        if KEYORDER
            .iter()
            .any(|k| !self.data_mergecandidate[key_index(*k)].is_empty())
        {
            txt.push(InfoItem::Text(tr(
                "\nObjects that are candidates to be merged:",
            )));
            for key in KEYORDER {
                for text in self.data_mergecandidate[key_index(key)].values() {
                    txt.push(InfoItem::Text(text.clone()));
                }
            }
        }
        if !self.data_families.is_empty() {
            txt.push(InfoItem::Text(self.data_families.clone()));
        }
        txt
    }
}

/// Where the import runs: Gramps' environment (`gramps/gen/const.py`) and the database directory, for the media path.
#[derive(Debug, Clone)]
pub struct ImportOptions {
    /// `USER_HOME`, `USER_PICTURES` and the variables of media paths.
    pub env: FileEnv,
    /// `db.get_save_path()`.
    pub save_path: Option<String>,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            env: FileEnv::from_process(),
            save_path: None,
        }
    }
}

/// Read a file as `ImportOpenFileContextManager.open_file` does: gzip when it decompresses, else the bytes as they are.
fn read_file(filename: &str) -> Result<Vec<u8>, ImportError> {
    std::fs::read(filename).map_err(|err| {
        ImportError::Open(
            tr("%s could not be opened").replace("%s", filename),
            err.to_string(),
        )
    })
}

/// `open_file`: the content of a file compressed with gzip, as Gramps opens every file with `gzip.open` first.
fn decompress(filename: &str, raw: &[u8]) -> Result<Vec<u8>, ImportError> {
    if raw.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::MultiGzDecoder::new(raw)
            .read_to_end(&mut out)
            .map_err(|err| {
                ImportError::Read(
                    tr("Error reading %s").replace("%s", filename),
                    err.to_string(),
                )
            })?;
        Ok(out)
    } else {
        Ok(raw.to_vec())
    }
}

/// `importData`: import the Gramps XML file `filename` into `database`. The change time of objects without one is the file's modification time, as in Gramps.
pub fn import_data(
    database: &mut DbGeneric,
    filename: &str,
    options: &ImportOptions,
) -> Result<ImportInfo, ImportError> {
    let filename = saga_db::file::normpath(filename);
    let data = read_file(&filename)?;
    let change = std::fs::metadata(&filename)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0.0, |d| d.as_secs_f64());
    import_bytes(database, &filename, &data, change, options)
}

/// [`import_data`], reporting progress to `user`, who may cancel.
pub fn import_data_with_user(
    database: &mut DbGeneric,
    filename: &str,
    options: &ImportOptions,
    user: &mut dyn User,
) -> Result<ImportInfo, ImportError> {
    let filename = saga_db::file::normpath(filename);
    let data = read_file(&filename)?;
    let change = std::fs::metadata(&filename)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0.0, |d| d.as_secs_f64());
    import_bytes_with_user(database, &filename, &data, change, options, user)
}

/// `GrampsParser(...).parse`, on the content of a file, compressed or not: the import of `importData` once the file is read. On failure the transaction is rolled back and the database is left as it was.
pub fn import_bytes(
    database: &mut DbGeneric,
    filename: &str,
    data: &[u8],
    change: f64,
    options: &ImportOptions,
) -> Result<ImportInfo, ImportError> {
    import_bytes_with_user(database, filename, data, change, options, &mut NoUser)
}

/// [`import_bytes`], reporting progress to `user`, who may cancel.
pub fn import_bytes_with_user(
    database: &mut DbGeneric,
    filename: &str,
    data: &[u8],
    change: f64,
    options: &ImportOptions,
    user: &mut dyn User,
) -> Result<ImportInfo, ImportError> {
    let data = &decompress(filename, data)?;
    let read_only = database.readonly;
    database.readonly = false;
    let mut parser = GrampsParser::new(database, change, options);
    parser.progress = UpdateCallback::new(Box::new(user));
    let result = parser.parse(data);
    database.readonly = read_only;
    match result {
        Ok(info) => Ok(info),
        Err(err) => {
            database.transaction_abort(&mut saga_db::DbTxn::new("", true));
            Err(match err {
                ImportError::Read(_, msg) => ImportError::Read(
                    tr("Error reading %s").replace("%s", filename),
                    format!(
                        "{msg}\n{}",
                        tr("The file is probably either corrupt or not a valid Gramps database.")
                    ),
                ),
                other => other,
            })
        }
    }
}

/// `CHILD_REL_MAP` is unused by Gramps; `HANDLE` and `INSTANTIATED` index the entries of `import_handles`.
#[derive(Debug, Clone)]
struct HandleEntry {
    handle: String,
    instantiated: bool,
}

/// Where an attribute goes, chosen when it opens.
#[derive(Debug, Clone, Copy, PartialEq)]
enum AttrTarget {
    Photo,
    Object,
    Objref,
    Event,
    Eventref,
    Person,
    Family,
    None,
}

struct GrampsParser<'a> {
    db: &'a mut DbGeneric,
    /// `UpdateCallback.__init__(self, user.callback)`.
    progress: UpdateCallback<'a>,
    options: &'a ImportOptions,
    trans: DbTxn,
    gramps_version: String,
    xml_version: (i64, i64, i64),
    stext_list: Vec<String>,
    scomments_list: Vec<String>,
    note_list: Vec<String>,
    conf: i64,
    /// `gid2id`, `gid2fid`… by table number.
    gid2handle: Vec<HashMap<String, String>>,
    /// `idswap`, `fidswap`… by table number; the key is the ID as in the file, `None` when absent.
    idswap: Vec<HashMap<Option<String>, String>>,
    childref_map: HashMap<(String, String), ChildRef>,
    change: f64,
    info: ImportInfo,
    all_abs: bool,
    replace_import_handle: bool,
    import_researcher: bool,
    ord: Option<LdsOrd>,
    objref: Option<MediaRef>,
    object: Option<Media>,
    repo: Option<Repository>,
    reporef: Option<RepoRef>,
    use_p: bool,
    in_note: bool,
    in_stext: bool,
    in_scomments: bool,
    note: Option<Note>,
    note_text: Option<String>,
    note_tags: Vec<StyledTextTag>,
    in_witness: bool,
    photo: Option<Media>,
    person: Option<Person>,
    family: Option<Family>,
    address: Option<Address>,
    citation: Option<Citation>,
    in_old_sourceref: bool,
    source: Option<Source>,
    attribute: Option<Attribute>,
    attr_target: AttrTarget,
    srcattribute: Option<SrcAttribute>,
    placeobj: Option<Place>,
    placeref: Option<PlaceRef>,
    place_name: Option<PlaceName>,
    locations: i64,
    place_names: i64,
    place_import: PlaceImport,
    resname: String,
    resaddr: String,
    reslocality: String,
    rescity: String,
    resstate: String,
    rescon: String,
    respos: String,
    resphone: String,
    resemail: String,
    mediapath: String,
    name_formats: Vec<(i64, String, String, bool)>,
    name_formats_map: HashMap<i64, i64>,
    taken_name_format_numbers: Vec<i64>,
    event: Option<Event>,
    eventref: Option<EventRef>,
    childref: Option<ChildRef>,
    personref: Option<PersonRef>,
    name: Option<Name>,
    alt_name: bool,
    surname: Option<Surname>,
    surnamepat: Option<Surname>,
    home: Option<String>,
    owner: Researcher,
    tag: Option<Tag>,
    /// `self.default_tag`: the tag the preferences put on every object imported.
    default_tag: Option<Tag>,
    witness_comment: String,
    import_handles: IndexMap<String, IndexMap<&'static str, HandleEntry>>,
    /// Elements whose start handler raised a `KeyError`: `func_map[tag] = (None, None)`.
    disabled: HashSet<String>,
    grampsuri: Regex,
}

/// The elements whose start handler calls `update`.
const PROGRESS_TAGS: &[&str] = &[
    "placeobj", "event", "person", "family", "note", "citation", "source",
];

/// The elements Gramps' `func_map` gives a stop handler (characters are collected only for these).
const STOP_TAGS: &[&str] = &[
    "name",
    "first",
    "call",
    "aka",
    "last",
    "nick",
    "title",
    "suffix",
    "patronymic",
    "familynick",
    "group",
    "surname",
    "address",
    "alt_name",
    "attribute",
    "attr_type",
    "attr_value",
    "srcattribute",
    "childref",
    "personref",
    "citation",
    "city",
    "county",
    "country",
    "comment",
    "confidence",
    "ref",
    "database",
    "phone",
    "date",
    "cause",
    "code",
    "description",
    "event",
    "type",
    "witness",
    "eventref",
    "families",
    "family",
    "gender",
    "header",
    "mediapath",
    "note",
    "p",
    "people",
    "person",
    "img",
    "objref",
    "object",
    "page",
    "place",
    "places",
    "placeobj",
    "placeref",
    "ptitle",
    "pname",
    "locality",
    "lds_ord",
    "postal",
    "researcher",
    "resname",
    "resaddr",
    "reslocality",
    "rescity",
    "resstate",
    "rescountry",
    "respostal",
    "resphone",
    "resemail",
    "sauthor",
    "sabbrev",
    "scomments",
    "source",
    "sourceref",
    "spage",
    "spubinfo",
    "state",
    "stext",
    "stitle",
    "street",
    "tag",
    "text",
    "repository",
    "reporef",
    "rname",
];

/// Expat's attribute value normalization (white space characters become spaces), then the references.
fn attr_value(raw: &[u8]) -> Result<String, ImportError> {
    let raw =
        std::str::from_utf8(raw).map_err(|e| ImportError::Read(String::new(), e.to_string()))?;
    let normalized: String = raw
        .chars()
        .map(|c| {
            if matches!(c, '\t' | '\n' | '\r') {
                ' '
            } else {
                c
            }
        })
        .collect();
    quick_xml::escape::unescape(&normalized)
        .map(|v| v.into_owned())
        .map_err(|e| ImportError::Read(String::new(), e.to_string()))
}

/// The text of an entity or character reference, as expat expands it: the five predefined entities and character references.
fn resolve_ref(name: &str) -> Result<String, ImportError> {
    let text = format!("&{name};");
    quick_xml::escape::unescape(&text)
        .map(|v| v.into_owned())
        .map_err(|_| ImportError::Read(String::new(), format!("undefined entity &{name};")))
}

impl<'a> GrampsParser<'a> {
    fn new(database: &'a mut DbGeneric, change: f64, options: &'a ImportOptions) -> Self {
        let replace_import_handle = database.get_number_of_people() > 0;
        let total: usize = KEYORDER.iter().map(|k| database.get_number_of(*k)).sum();
        let taken_name_format_numbers = database
            .name_formats
            .iter()
            .filter_map(|f| f.get(0).and_then(serde_json::Value::as_i64))
            .collect();
        let default_tag = import_tag_name().map(|name| {
            // A tag Gramps cannot read is made again, as one it does not find.
            database
                .get_tag_from_name(&name)
                .ok()
                .flatten()
                .unwrap_or_else(|| Tag {
                    name,
                    ..Tag::default()
                })
        });
        let trans = database.transaction_begin(&tr("Gramps XML import"), true);
        Self {
            default_tag,
            db: database,
            progress: UpdateCallback::default(),
            options,
            trans,
            gramps_version: "unknown".to_owned(),
            xml_version: (1, 0, 0),
            stext_list: Vec::new(),
            scomments_list: Vec::new(),
            note_list: Vec::new(),
            conf: 2,
            gid2handle: vec![HashMap::new(); 11],
            idswap: vec![HashMap::new(); 11],
            childref_map: HashMap::new(),
            change,
            info: ImportInfo::new(),
            all_abs: true,
            replace_import_handle,
            import_researcher: total == 0,
            ord: None,
            objref: None,
            object: None,
            repo: None,
            reporef: None,
            use_p: false,
            in_note: false,
            in_stext: false,
            in_scomments: false,
            note: None,
            note_text: None,
            note_tags: Vec::new(),
            in_witness: false,
            photo: None,
            person: None,
            family: None,
            address: None,
            citation: None,
            in_old_sourceref: false,
            source: None,
            attribute: None,
            attr_target: AttrTarget::None,
            srcattribute: None,
            placeobj: None,
            placeref: None,
            place_name: None,
            locations: 0,
            place_names: 0,
            place_import: PlaceImport::new(),
            resname: String::new(),
            resaddr: String::new(),
            reslocality: String::new(),
            rescity: String::new(),
            resstate: String::new(),
            rescon: String::new(),
            respos: String::new(),
            resphone: String::new(),
            resemail: String::new(),
            mediapath: String::new(),
            name_formats: Vec::new(),
            name_formats_map: HashMap::new(),
            taken_name_format_numbers,
            event: None,
            eventref: None,
            childref: None,
            personref: None,
            name: None,
            alt_name: false,
            surname: None,
            surnamepat: None,
            home: None,
            owner: Researcher::default(),
            tag: None,
            witness_comment: String::new(),
            import_handles: IndexMap::new(),
            disabled: HashSet::new(),
            grampsuri: Regex::new(
                r"^gramps://(?P<object_class>[A-Z][a-z]+)/handle/(?P<handle>\w+)$",
            )
            .expect("valid regex"),
        }
    }

    // ---- handles and IDs ------------------------------------------------

    /// Store a new, empty object of a table with a handle: `add_func(prim_obj(), …)` for a class.
    fn add_empty(&mut self, key: ObjKey, handle: &str) -> Res {
        fn add<T: DbObject>(
            db: &mut DbGeneric,
            trans: &mut DbTxn,
            handle: &str,
        ) -> Result<(), DbError> {
            let mut obj = T::default();
            obj.set_handle(Some(handle.to_owned()));
            db.add(&mut obj, trans, false)?;
            Ok(())
        }
        let (db, trans) = (&mut *self.db, &mut self.trans);
        match key {
            ObjKey::Person => add::<Person>(db, trans, handle)?,
            ObjKey::Family => add::<Family>(db, trans, handle)?,
            ObjKey::Source => add::<Source>(db, trans, handle)?,
            ObjKey::Event => add::<Event>(db, trans, handle)?,
            ObjKey::Media => add::<Media>(db, trans, handle)?,
            ObjKey::Place => add::<Place>(db, trans, handle)?,
            ObjKey::Repository => add::<Repository>(db, trans, handle)?,
            ObjKey::Note => add::<Note>(db, trans, handle)?,
            ObjKey::Citation => add::<Citation>(db, trans, handle)?,
            ObjKey::Tag => {
                let mut tag = Tag::default();
                tag.set_handle(Some(handle.to_owned()));
                db.add_tag(&mut tag, trans);
            }
        }
        Ok(())
    }

    /// `inaugurate`: the handle an object of the file gets in the database, creating the object if needed. With `obj`, the object being read: it is filled with what the database holds and marked as instantiated.
    fn inaugurate<T: DbObject>(&mut self, handle: &str, obj: Option<&mut T>) -> Res<String> {
        let target = target_name(T::KEY);
        let handle = handle.replace('_', "");
        let orig_handle = handle.clone();
        let new_handle;
        if let Some(entry) = self
            .import_handles
            .get_mut(&orig_handle)
            .and_then(|targets| targets.get_mut(target))
        {
            let handle = entry.handle.clone();
            if let Some(obj) = obj {
                entry.instantiated = true;
                *obj = self.db.get_from_handle::<T>(&handle)?;
            }
            return Ok(handle);
        } else if self.import_handles.contains_key(&handle) {
            let mut h = create_id();
            while self.import_handles.contains_key(&h) {
                h = create_id();
            }
            self.import_handles[&orig_handle].insert(
                target,
                HandleEntry {
                    handle: h.clone(),
                    instantiated: false,
                },
            );
            new_handle = h;
        } else {
            let mut h = handle;
            if self.replace_import_handle {
                h = create_id();
                while self.import_handles.contains_key(&h) {
                    h = create_id();
                }
            } else {
                while self.db.has_handle(T::KEY, &h) {
                    h = create_id();
                }
            }
            let mut targets = IndexMap::new();
            targets.insert(
                target,
                HandleEntry {
                    handle: h.clone(),
                    instantiated: false,
                },
            );
            self.import_handles.insert(orig_handle.clone(), targets);
            new_handle = h;
        }
        match obj {
            None => self.add_empty(T::KEY, &new_handle)?,
            Some(obj) => {
                self.import_handles[&orig_handle][target].instantiated = true;
                obj.set_handle(Some(new_handle.clone()));
                self.db.add(obj, &mut self.trans, false)?;
            }
        }
        Ok(new_handle)
    }

    /// `id2user_format` of the table, for an ID that may be absent.
    fn id2user_format(&self, key: ObjKey, id: Option<&str>) -> Res<Option<String>> {
        match id {
            None => Ok(None),
            Some(id) => Ok(Some(self.db.id2user_format(key, id)?)),
        }
    }

    /// `legalize_id`: the ID an object of the file gets, the one of the file when it is free.
    fn legalize_id(&mut self, id: Option<&str>, key: ObjKey) -> Res<String> {
        let gramps_id = self.id2user_format(key, id)?;
        let k = id.map(str::to_owned);
        let known = self.idswap[key_index(key)]
            .get(&k)
            .is_some_and(|v| !v.is_empty());
        if gramps_id.is_none() || !known {
            let value = match gramps_id {
                Some(gid) if !self.db.has_gramps_id(key, &gid) => gid,
                _ => self.db.find_next_gramps_id(key)?,
            };
            self.idswap[key_index(key)].insert(k.clone(), value);
        }
        Ok(self.idswap[key_index(key)][&k].clone())
    }

    /// `inaugurate_id`: `inaugurate` for the old XML, where objects refer to each other by ID.
    fn inaugurate_id<T: DbObject>(&mut self, id: Option<&str>, obj: Option<&mut T>) -> Res<String> {
        let Some(id) = id else {
            return Err(ImportError::Gramps(
                tr("The Gramps Xml you are trying to import is malformed."),
                tr("Attributes that link the data together are missing."),
            )
            .into());
        };
        let key = T::KEY;
        let gramps_id = self.legalize_id(Some(id), key)?;
        if let Some(handle) = self.gid2handle[key_index(key)].get(&gramps_id).cloned() {
            if let Some(obj) = obj {
                *obj = self.db.get_from_handle::<T>(&handle)?;
            }
            Ok(handle)
        } else {
            let mut handle = create_id();
            while self.db.has_handle(key, &handle) {
                handle = create_id();
            }
            let mut fresh = T::default();
            let obj = match obj {
                Some(obj) => obj,
                None => &mut fresh,
            };
            obj.set_handle(Some(handle.clone()));
            obj.db_set_gramps_id(gramps_id.clone());
            self.db.add(obj, &mut self.trans, true)?;
            self.gid2handle[key_index(key)].insert(gramps_id, handle.clone());
            Ok(handle)
        }
    }

    /// The handle of a reference: `inaugurate` with `hlink`, else `inaugurate_id` with `ref`.
    fn link<T: DbObject>(&mut self, attrs: &Attrs) -> Res<String> {
        match attrs.get("hlink") {
            Some(h) => {
                let h = h.to_owned();
                self.inaugurate::<T>(&h, None)
            }
            None => {
                let r = attrs.get("ref").map(str::to_owned);
                self.inaugurate_id::<T>(r.as_deref(), None)
            }
        }
    }

    /// The common opening of a primary object with a handle: `inaugurate`, `legalize_id`, merge candidates.
    fn open_primary<T: DbObject>(&mut self, attrs: &Attrs, obj: &mut T) -> Res {
        if attrs.has("handle") {
            let orig_handle = attrs.req("handle")?.replace('_', "");
            let is_merge_candidate =
                self.replace_import_handle && self.db.has_handle(T::KEY, &orig_handle);
            self.inaugurate(&orig_handle, Some(obj))?;
            let gramps_id = self.legalize_id(attrs.get("id"), T::KEY)?;
            obj.db_set_gramps_id(gramps_id);
            if is_merge_candidate {
                let orig = self.db.get_from_handle::<T>(&orig_handle)?;
                let text = self.merge_text(T::KEY, &orig, obj);
                self.info.add_merge_candidate(T::KEY, &orig_handle, text);
            }
        } else {
            let id = attrs.get("id").map(str::to_owned);
            self.inaugurate_id(id.as_deref(), Some(obj))?;
        }
        Ok(())
    }

    /// `_extract_mergeinfo`.
    fn merge_text<T: DbObject>(&self, key: ObjKey, obj: &T, sec_obj: &T) -> Option<String> {
        let id1 = obj.db_gramps_id().unwrap_or_default();
        let id2 = sec_obj.db_gramps_id().unwrap_or_default();
        let kind = match key {
            ObjKey::Person => {
                let name = self
                    .db
                    .get_person_from_handle(obj.handle().map_or("", String::as_str))
                    .map(|p| name_display::display(&p))
                    .unwrap_or_default();
                return Some(
                    tr("  {id1} - {text} with {id2}")
                        .replace("{id1}", id1)
                        .replace("{text}", &name)
                        .replace("{id2}", id2),
                );
            }
            ObjKey::Tag => return None,
            ObjKey::Family => "Family",
            ObjKey::Source => "Source",
            ObjKey::Event => "Event",
            ObjKey::Media => "Media Object",
            ObjKey::Place => "Place",
            ObjKey::Repository => "Repository",
            ObjKey::Note => "Note",
            ObjKey::Citation => "Citation",
        };
        Some(
            tr("  {obj} {id1} with {id2}")
                .replace("{obj}", &tr(kind))
                .replace("{id1}", id1)
                .replace("{id2}", id2),
        )
    }

    // ---- parsing --------------------------------------------------------

    /// `parse`: read the whole file in one batch transaction, then the database-wide settings and the repairs.
    fn parse(mut self, data: &[u8]) -> Result<ImportInfo, ImportError> {
        self.progress.set_total(data.len() as f64);
        if let Some(tag) = self.default_tag.as_mut()
            && tag.handle.is_none()
        {
            self.db.add_tag(tag, &mut self.trans);
        }
        self.run_parser(data)?;
        // `stop_database`.
        self.update(data.len())?;

        if !self.name_formats.is_empty() {
            for (number, name, fmt_str, active) in &self.name_formats {
                self.db
                    .name_formats
                    .push(serde_json::json!([number, name, fmt_str, active]));
            }
        }
        if self.import_researcher {
            self.db.set_researcher(&self.owner);
        }
        if let Some(home) = self.home.clone() {
            let person = self.db.get_person_from_handle(&home)?;
            self.db.set_default_person_handle(person.handle.as_deref());
        }
        if !self.mediapath.is_empty() {
            if self.db.get_mediapath().is_none_or(|m| m.is_empty()) {
                self.db.set_mediapath(Some(&self.mediapath));
            } else {
                let env = &self.options.env;
                let save = self.options.save_path.as_deref();
                let current = media_path(self.db, save, env)
                    .map_err(|k| ImportError::Uncaught(format!("KeyError: {k}")))?;
                let new = expand_media_path(Some(&self.mediapath), save, env)
                    .map_err(|k| ImportError::Uncaught(format!("KeyError: {k}")))?;
                if current != new {
                    self.info.messages.push((
                        tr("Could not change media path"),
                        tr("The opened file has media path %s, which conflicts with the media path of the Family Tree you import into. The original media path has been retained. Copy the files to a correct directory or change the media path in the Preferences.")
                            .replace("%s", &self.mediapath),
                    ));
                }
            }
        }
        self.fix_not_instantiated().map_err(fail_to_error)?;
        self.fix_families().map_err(fail_to_error)?;
        self.db
            .transaction_commit(&mut self.trans)
            .map_err(|err| ImportError::Uncaught(err.to_string()))?;
        Ok(self.info)
    }

    /// The SAX loop of expat: `startElement`, `endElement` and `characters`, with Gramps' stack of stop handlers and texts.
    fn run_parser(&mut self, data: &[u8]) -> Result<(), ImportError> {
        let text = std::str::from_utf8(data).map_err(|e| {
            ImportError::Read(
                String::new(),
                format!("not well-formed (invalid token): {e}"),
            )
        })?;
        // XML end-of-line handling, as expat does it before anything else.
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut reader = Reader::from_str(&text);
        reader.config_mut().check_end_names = true;
        // (stop handler active, text) of the open elements, and of the current one.
        let mut stack: Vec<(Option<String>, String)> = Vec::new();
        let mut func: Option<String> = None;
        let mut tlist = String::new();
        let mut depth = 0usize;
        loop {
            let event = reader
                .read_event()
                .map_err(|e| ImportError::Read(String::new(), e.to_string()))?;
            match event {
                XmlEvent::Start(ref e) | XmlEvent::Empty(ref e) => {
                    let empty = matches!(event, XmlEvent::Empty(_));
                    let name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                    let mut attrs = Vec::new();
                    for a in e.attributes() {
                        let a =
                            a.map_err(|err| ImportError::Read(String::new(), err.to_string()))?;
                        let k = String::from_utf8_lossy(a.key.as_ref()).into_owned();
                        attrs.push((k, attr_value(&a.value)?));
                    }
                    stack.push((func.take(), std::mem::take(&mut tlist)));
                    depth += 1;
                    if PROGRESS_TAGS.contains(&name.as_str()) && !self.disabled.contains(&name) {
                        self.update(reader.buffer_position() as usize)?;
                    }
                    func = self
                        .start_element(&name, &Attrs(attrs))
                        .map_err(fail_to_error)?;
                    if empty {
                        self.end_element(&mut func, &mut tlist, &mut stack)?;
                        depth -= 1;
                    }
                }
                XmlEvent::End(_) => {
                    self.end_element(&mut func, &mut tlist, &mut stack)?;
                    depth -= 1;
                }
                XmlEvent::Text(t) => {
                    if func.is_some() {
                        let s = t
                            .decode()
                            .map_err(|e| ImportError::Read(String::new(), e.to_string()))?;
                        tlist.push_str(&s);
                    }
                }
                XmlEvent::CData(t) => {
                    if func.is_some() {
                        let s = t
                            .decode()
                            .map_err(|e| ImportError::Read(String::new(), e.to_string()))?;
                        tlist.push_str(&s);
                    }
                }
                XmlEvent::GeneralRef(r) => {
                    let name = r
                        .decode()
                        .map_err(|e| ImportError::Read(String::new(), e.to_string()))?;
                    let s = resolve_ref(&name)?;
                    if func.is_some() {
                        tlist.push_str(&s);
                    }
                }
                XmlEvent::Eof => break,
                _ => {}
            }
        }
        if depth != 0 {
            return Err(ImportError::Read(
                String::new(),
                "no element found".to_owned(),
            ));
        }
        Ok(())
    }

    /// `self.update(self.p.CurrentLineNumber)`, then stop if the user cancelled.
    fn update(&mut self, position: usize) -> Result<(), ImportError> {
        self.progress.update(Some(position));
        if self.progress.cancelled() {
            return Err(ImportError::Cancelled);
        }
        Ok(())
    }

    fn end_element(
        &mut self,
        func: &mut Option<String>,
        tlist: &mut String,
        stack: &mut Vec<(Option<String>, String)>,
    ) -> Result<(), ImportError> {
        if let Some(tag) = func.take() {
            let text = std::mem::take(tlist);
            self.stop_element(&tag, text).map_err(fail_to_error)?;
        }
        let (f, t) = stack.pop().unwrap_or_default();
        *func = f;
        *tlist = t;
        Ok(())
    }

    /// `startElement`: run the start handler; the element's stop handler, if it has one, becomes the current one. A `KeyError` disables the element.
    fn start_element(&mut self, tag: &str, attrs: &Attrs) -> Res<Option<String>> {
        if self.disabled.contains(tag) {
            return Ok(None);
        }
        match self.start(tag, attrs) {
            Ok(()) => Ok(STOP_TAGS.contains(&tag).then(|| tag.to_owned())),
            Err(Fail::Key(_)) => {
                self.disabled.insert(tag.to_owned());
                Ok(None)
            }
            Err(err) => Err(err),
        }
    }

    fn start(&mut self, tag: &str, attrs: &Attrs) -> Res {
        match tag {
            "name" => self.start_name(attrs),
            "aka" => self.start_name(attrs),
            "last" => self.start_last(attrs),
            "patronymic" => self.start_patronymic(attrs),
            "surname" => self.start_surname(attrs),
            "address" => self.start_address(attrs),
            "attribute" => self.start_attribute(attrs),
            "srcattribute" => self.start_srcattribute(attrs),
            "bookmark" => self.start_bmark(attrs),
            "format" => self.start_format(attrs),
            "child" => self.start_child(attrs),
            "childof" => self.start_childof(attrs),
            "childref" => self.start_childref(attrs),
            "personref" => self.start_personref(attrs),
            "citation" => self.start_citation(attrs),
            "citationref" => self.start_citationref(attrs),
            "created" => self.start_created(attrs),
            "database" => self.start_database(attrs),
            "event" => self.start_event(attrs),
            "witness" => self.start_witness(attrs),
            "eventref" => self.start_eventref(attrs),
            "data_item" => self.start_data_item(attrs),
            "family" => self.start_family(attrs),
            "rel" => self.start_rel(attrs),
            "region" => self.start_region(attrs),
            "father" => self.start_father(attrs),
            "map" => self.start_namemap(attrs),
            "mother" => self.start_mother(attrs),
            "note" => self.start_note(attrs),
            "noteref" => self.start_noteref(attrs),
            "parentin" => self.start_parentin(attrs),
            "people" => self.start_people(attrs),
            "person" => self.start_person(attrs),
            "img" => self.start_photo(attrs),
            "objref" => self.start_objref(attrs),
            "object" => self.start_media(attrs),
            "file" => self.start_file(attrs),
            "place" => self.start_place(attrs),
            "dateval" => self.start_dateval(attrs),
            "daterange" => self.start_compound_date(attrs, Modifier::Range),
            "datespan" => self.start_compound_date(attrs, Modifier::Span),
            "datestr" => self.start_datestr(attrs),
            "placeobj" => self.start_placeobj(attrs),
            "placeref" => self.start_placeref(attrs),
            "pname" => self.start_place_name(attrs),
            "location" => self.start_location(attrs),
            "lds_ord" => self.start_lds_ord(attrs),
            "temple" => self.start_temple(attrs),
            "status" => self.start_status(attrs),
            "sealed_to" => self.start_sealed_to(attrs),
            "coord" => self.start_coord(attrs),
            "pos" => self.start_pos(attrs),
            "range" => self.start_range(attrs),
            "source" => self.start_source(attrs),
            "sourceref" => self.start_sourceref(attrs),
            "style" => self.start_style(attrs),
            "tag" => self.start_tag(attrs),
            "tagref" => self.start_tagref(attrs),
            "url" => self.start_url(attrs),
            "repository" => self.start_repo(attrs),
            "reporef" => self.start_reporef(attrs),
            _ => Ok(()),
        }
    }

    fn stop_element(&mut self, tag: &str, text: String) -> Res {
        let r = match tag {
            "name" => self.stop_name(text),
            "first" => self.stop_first(text),
            "call" => self.stop_call(text),
            "aka" => self.stop_aka(),
            "last" => self.stop_last(text),
            "nick" => self.stop_nick(text),
            "title" => self.stop_title(text),
            "suffix" => self.stop_suffix(text),
            "patronymic" => self.stop_patronymic(text),
            "familynick" => self.stop_familynick(text),
            "group" => self.stop_group(text),
            "surname" => self.stop_surname(text),
            "address" => self.stop_address(),
            "alt_name" => self.stop_alt_name(text),
            "attribute" => self.stop_attribute(),
            "attr_type" => self.stop_attr_type(text),
            "attr_value" => self.stop_attr_value(text),
            "srcattribute" => self.stop_srcattribute(),
            "childref" => self.stop_childref(),
            "personref" => self.stop_personref(),
            "citation" => self.stop_citation(),
            "city" => {
                cur!(self.address, "address").city = text;
                Ok(())
            }
            "county" => {
                cur!(self.address, "address").county = text;
                Ok(())
            }
            "country" => {
                cur!(self.address, "address").country = text;
                Ok(())
            }
            "comment" => self.stop_comment(text),
            "confidence" => self.stop_confidence(text),
            "ref" => self.stop_ref(text),
            "database" | "people" | "place" => Ok(()),
            "phone" => {
                cur!(self.address, "address").phone = text;
                Ok(())
            }
            "date" => self.stop_date(text),
            "cause" => self.stop_cause(text),
            "code" => {
                cur!(self.placeobj, "placeobj").code = text;
                Ok(())
            }
            "description" => {
                cur!(self.event, "event").description = text;
                Ok(())
            }
            "event" => self.stop_event(),
            "type" => self.stop_type(text),
            "witness" => self.stop_witness(text),
            "eventref" => self.stop_eventref(),
            "families" => {
                self.family = None;
                Ok(())
            }
            "family" => self.stop_family(),
            "gender" => self.stop_gender(text),
            "header" => self.stop_header(),
            "mediapath" => {
                self.mediapath = text;
                Ok(())
            }
            "note" => self.stop_note(text),
            "p" => self.stop_ptag(text),
            "person" => self.stop_person(),
            "img" => {
                self.photo = None;
                Ok(())
            }
            "objref" => self.stop_objref(),
            "object" => self.stop_media(),
            "page" => {
                cur!(self.citation, "citation").page = text;
                Ok(())
            }
            "places" => self.stop_places(),
            "placeobj" => self.stop_placeobj(),
            "placeref" => self.stop_placeref(),
            "ptitle" => {
                cur!(self.placeobj, "placeobj").title = text;
                Ok(())
            }
            "pname" => self.stop_place_name(),
            "locality" => {
                cur!(self.address, "address").locality = text;
                Ok(())
            }
            "lds_ord" => self.stop_lds_ord(),
            "postal" => {
                cur!(self.address, "address").postal = text;
                Ok(())
            }
            "researcher" => self.stop_research(),
            "resname" => {
                self.resname = text;
                Ok(())
            }
            "resaddr" => {
                self.resaddr = text;
                Ok(())
            }
            "reslocality" => {
                self.reslocality = text;
                Ok(())
            }
            "rescity" => {
                self.rescity = text;
                Ok(())
            }
            "resstate" => {
                self.resstate = text;
                Ok(())
            }
            "rescountry" => {
                self.rescon = text;
                Ok(())
            }
            "respostal" => {
                self.respos = text;
                Ok(())
            }
            "resphone" => {
                self.resphone = text;
                Ok(())
            }
            "resemail" => {
                self.resemail = text;
                Ok(())
            }
            "sauthor" => {
                cur!(self.source, "source").author = text;
                Ok(())
            }
            "sabbrev" => {
                cur!(self.source, "source").abbrev = text;
                Ok(())
            }
            "scomments" => self.stop_scomments(text),
            "source" => self.stop_source(),
            "sourceref" => self.stop_sourceref(),
            "spage" => {
                cur!(self.citation, "citation").page = text;
                Ok(())
            }
            "spubinfo" => {
                cur!(self.source, "source").pubinfo = text;
                Ok(())
            }
            "state" => {
                cur!(self.address, "address").state = text;
                Ok(())
            }
            "stext" => self.stop_stext(text),
            "stitle" => {
                cur!(self.source, "source").title = text;
                Ok(())
            }
            "street" => {
                cur!(self.address, "address").street = text;
                Ok(())
            }
            "tag" => self.stop_tag(),
            "text" => {
                self.note_text = Some(text);
                Ok(())
            }
            "repository" => self.stop_repo(),
            "reporef" => self.stop_reporef(),
            "rname" => {
                cur!(self.repo, "repository").name = text;
                Ok(())
            }
            _ => Ok(()),
        };
        // A KeyError in a stop handler is not caught by Gramps.
        match r {
            Err(Fail::Key(k)) => Err(uncaught(format!("KeyError: '{k}'"))),
            other => other,
        }
    }

    // ---- header ---------------------------------------------------------

    fn start_database(&mut self, attrs: &Attrs) -> Res {
        match attrs.get("xmlns") {
            Some(xmlns) => {
                let parts: Vec<&str> = xmlns.split('/').collect();
                if parts.len() == 2 {
                    return Err(uncaught("IndexError: list index out of range"));
                }
                if parts.len() >= 2 && parts[2] != "gramps-project.org" {
                    self.xml_version = (0, 0, 0);
                } else if let Some(v) = parts.get(4) {
                    self.xml_version = version_str_to_tup(v);
                }
            }
            None => self.xml_version = (0, 0, 0),
        }
        Ok(())
    }

    fn start_created(&mut self, attrs: &Attrs) -> Res {
        // `num_srcs` and `num_places` are read but unused.
        for key in ["sources", "places"] {
            if let Some(v) = attrs.get(key) {
                int(v)?;
            }
        }
        if let Some(v) = attrs.get("version") {
            self.gramps_version = v.to_owned();
        }
        Ok(())
    }

    fn stop_header(&mut self) -> Res {
        let (a, b, c) = self.xml_version;
        let xmlversion_str = format!("{a}.{b}.{c}");
        if self.gramps_version == "unknown" {
            return Err(ImportError::Gramps(
                tr("Import file misses Gramps version"),
                tr("The .gramps file you are importing does not contain information about the version of Gramps with, which it was produced.\n\nThe file will not be imported."),
            )
            .into());
        }
        if self.xml_version > GRAMPS_XML_VERSION_TUPLE {
            return Err(ImportError::Gramps(
                String::new(),
                subst(
                    &tr("The .gramps file you are importing was made by version %(newer)s of Gramps, while you are running an older version %(older)s. The file will not be imported. Please upgrade to the latest version of Gramps and try again."),
                    &[("newer", &self.gramps_version), ("older", VERSION)],
                ),
            )
            .into());
        }
        let wiki = format!("{URL_WIKISTRING}Gramps_XML");
        if self.xml_version < (1, 0, 0) {
            return Err(ImportError::Gramps(
                tr("The file will not be imported"),
                subst(
                    &tr("The .gramps file you are importing was made by version %(oldgramps)s of Gramps, while you are running a more recent version %(newgramps)s.\n\nThe file will not be imported. Please use an older version of Gramps that supports version %(xmlversion)s of the xml.\nSee\n  %(gramps_wiki_xml_url)s\n for more info."),
                    &[
                        ("oldgramps", &self.gramps_version),
                        ("newgramps", VERSION),
                        ("xmlversion", &xmlversion_str),
                        ("gramps_wiki_xml_url", &wiki),
                    ],
                ),
            )
            .into());
        } else if self.xml_version < (1, 1, 0) {
            let msg = subst(
                &tr(
                    "The .gramps file you are importing was made by version %(oldgramps)s of Gramps, while you are running a much more recent version %(newgramps)s.\n\nEnsure after import everything is imported correctly. In the event of problems, please submit a bug and use an older version of Gramps in the meantime to import this file, which is version %(xmlversion)s of the xml.\nSee\n  %(gramps_wiki_xml_url)s\nfor more info.",
                ),
                &[
                    ("oldgramps", &self.gramps_version),
                    ("newgramps", VERSION),
                    ("xmlversion", &xmlversion_str),
                    ("gramps_wiki_xml_url", &wiki),
                ],
            );
            self.info.messages.push((tr("Old xml file"), msg));
        }
        Ok(())
    }

    fn stop_research(&mut self) -> Res {
        self.owner.name = self.resname.clone();
        self.owner.addr = self.resaddr.clone();
        self.owner.locality = self.reslocality.clone();
        self.owner.city = self.rescity.clone();
        self.owner.state = self.resstate.clone();
        self.owner.country = self.rescon.clone();
        self.owner.postal = self.respos.clone();
        self.owner.phone = self.resphone.clone();
        self.owner.email = self.resemail.clone();
        Ok(())
    }

    fn start_format(&mut self, attrs: &Attrs) -> Res {
        let mut number = int(attrs.req("number")?)?;
        let name = attrs.req("name")?.to_owned();
        let fmt_str = attrs.req("fmt_str")?.to_owned();
        let active = attrs.get("active").is_none_or(|v| !v.is_empty());
        if self.taken_name_format_numbers.contains(&number) {
            number = self.remap_name_format(number);
        }
        self.name_formats.push((number, name, fmt_str, active));
        Ok(())
    }

    fn remap_name_format(&mut self, old_number: i64) -> i64 {
        if let Some(n) = self.name_formats_map.get(&old_number) {
            return *n;
        }
        let mut new_number = -1;
        while self.taken_name_format_numbers.contains(&new_number) {
            new_number -= 1;
        }
        self.taken_name_format_numbers.push(new_number);
        self.name_formats_map.insert(old_number, new_number);
        new_number
    }

    fn start_namemap(&mut self, attrs: &Attrs) -> Res {
        let kind = attrs.get("type");
        let key = attrs.req("key")?.to_owned();
        let value = attrs.req("value")?.to_owned();
        if kind == Some("group_as") {
            if self.db.has_name_group_key(&key) {
                let present = self.db.get_name_group_mapping(&key);
                if value != present {
                    self.info.messages.push((
                        saga_i18n::own("Gramps ignored a name grouping"),
                        subst(
                            &tr("Your Family Tree groups name \"%(key)s\" together with \"%(parent)s\", did not change this grouping to \"%(value)s\"."),
                            &[("key", &key), ("parent", &present), ("value", &value)],
                        ),
                    ));
                }
            } else if value != "None" {
                self.db.set_name_group_mapping(&key, Some(&value));
            }
        }
        Ok(())
    }

    fn start_bmark(&mut self, attrs: &Attrs) -> Res {
        let target = attrs.get("target").unwrap_or("");
        if target.is_empty() {
            let handle = self.link::<Person>(attrs)?;
            self.db.bookmarks.append(handle);
            return Ok(());
        }
        let orig = attrs.req("hlink")?.replace('_', "");
        let handle = self
            .import_handles
            .get(&orig)
            .and_then(|t| t.get(target))
            .map(|e| e.handle.clone())
            .ok_or_else(|| Fail::Key(orig.clone()))?;
        let key = match target {
            "person" => ObjKey::Person,
            "family" => ObjKey::Family,
            "event" => ObjKey::Event,
            "source" => ObjKey::Source,
            "citation" => ObjKey::Citation,
            "place" => ObjKey::Place,
            "media" => ObjKey::Media,
            "repository" => ObjKey::Repository,
            "note" => ObjKey::Note,
            _ => return Ok(()),
        };
        if !self.db.has_handle(key, &handle) {
            return Err(DbError::Handle(handle).into());
        }
        let list = match key {
            ObjKey::Person => &mut self.db.bookmarks,
            ObjKey::Family => &mut self.db.family_bookmarks,
            ObjKey::Event => &mut self.db.event_bookmarks,
            ObjKey::Source => &mut self.db.source_bookmarks,
            ObjKey::Citation => &mut self.db.citation_bookmarks,
            ObjKey::Place => &mut self.db.place_bookmarks,
            ObjKey::Media => &mut self.db.media_bookmarks,
            ObjKey::Repository => &mut self.db.repo_bookmarks,
            _ => &mut self.db.note_bookmarks,
        };
        if !list.get().contains(&handle) {
            list.append(handle);
        }
        Ok(())
    }

    // ---- tags -----------------------------------------------------------

    /// `if self.default_tag: obj.add_tag(self.default_tag.handle)`.
    fn add_default_tag<T: TagBase>(&self, obj: &mut T) {
        if let Some(handle) = self.default_tag.as_ref().and_then(|t| t.handle.clone()) {
            obj.add_tag(handle);
        }
    }

    /// `convert_marker`: the old markers (`complete="1"`, `marker="word"`) become tags.
    fn convert_marker(&mut self, attrs: &Attrs) -> Res<Option<String>> {
        let tag_name = if attr_bool(attrs.get("complete")) {
            Some("Complete".to_owned())
        } else {
            attrs.get("marker").map(str::to_owned)
        };
        let Some(tag_name) = tag_name else {
            return Ok(None);
        };
        let tag_name = tr(&tag_name);
        let handle = match self.db.get_tag_from_name(&tag_name)? {
            Some(tag) => tag.handle.unwrap_or_default(),
            None => {
                let mut tag = Tag::default();
                tag.name = tag_name;
                tag.priority = self.db.get_number_of_tags() as i64;
                self.db.add_tag(&mut tag, &mut self.trans)
            }
        };
        Ok(Some(handle))
    }

    fn start_tag(&mut self, attrs: &Attrs) -> Res {
        if self.note.is_some() {
            return self.start_style(attrs);
        }
        let mut tag = Tag::default();
        let handle = attrs.req("handle")?.to_owned();
        self.inaugurate(&handle, Some(&mut tag))?;
        tag.change = change_of(attrs, self.change)?;
        self.info.add_new(ObjKey::Tag);
        tag.name = attrs
            .get("name")
            .map_or_else(|| tr("Unknown when imported"), str::to_owned);
        tag.color = attrs.get("color").unwrap_or("#000000000000").to_owned();
        tag.priority = match attrs.get("priority") {
            Some(p) => int(p)?,
            None => 0,
        };
        self.tag = Some(tag);
        Ok(())
    }

    fn stop_tag(&mut self) -> Res {
        if self.note.is_some() {
            return Ok(());
        }
        let mut tag = self
            .tag
            .take()
            .ok_or_else(|| uncaught("AttributeError: tag"))?;
        let change = tag.change as f64;
        self.db.commit_tag(&mut tag, &mut self.trans, Some(change));
        Ok(())
    }

    fn start_tagref(&mut self, attrs: &Attrs) -> Res {
        let hlink = attrs.req("hlink")?.to_owned();
        let handle = self.inaugurate::<Tag>(&hlink, None)?;
        if let Some(o) = self.person.as_mut() {
            o.add_tag(handle.clone());
        }
        if let Some(o) = self.family.as_mut() {
            o.add_tag(handle.clone());
        }
        if let Some(o) = self.object.as_mut() {
            o.add_tag(handle.clone());
        }
        if let Some(o) = self.note.as_mut() {
            o.add_tag(handle.clone());
        }
        if let Some(o) = self.event.as_mut() {
            o.add_tag(handle.clone());
        }
        if let Some(o) = self.placeobj.as_mut() {
            o.add_tag(handle.clone());
        }
        if let Some(o) = self.repo.as_mut() {
            o.add_tag(handle.clone());
        }
        if let Some(o) = self.source.as_mut() {
            o.add_tag(handle.clone());
        }
        if let Some(o) = self.citation.as_mut() {
            o.add_tag(handle);
        }
        Ok(())
    }

    // ---- people ---------------------------------------------------------

    fn start_person(&mut self, attrs: &Attrs) -> Res {
        let mut person = Person::default();
        self.open_primary(attrs, &mut person)?;
        person.private = attr_bool(attrs.get("priv"));
        person.change = change_of(attrs, self.change)?;
        self.info.add_new(ObjKey::Person);
        if let Some(tag) = self.convert_marker(attrs)? {
            person.add_tag(tag);
        }
        self.add_default_tag(&mut person);
        self.person = Some(person);
        Ok(())
    }

    fn stop_person(&mut self) -> Res {
        let mut person = self
            .person
            .take()
            .ok_or_else(|| uncaught("AttributeError: person"))?;
        let change = person.change as f64;
        self.db
            .commit_person(&mut person, &mut self.trans, Some(change));
        Ok(())
    }

    fn start_people(&mut self, attrs: &Attrs) -> Res {
        if let Some(home) = attrs.get("home") {
            let home = home.to_owned();
            self.home = Some(self.inaugurate::<Person>(&home, None)?);
        }
        Ok(())
    }

    fn stop_gender(&mut self, text: String) -> Res {
        let gender = match text.as_str() {
            "M" => Person::MALE,
            "F" => Person::FEMALE,
            "X" => Person::OTHER,
            _ => Person::UNKNOWN,
        };
        let _ = cur!(self.person, "person").set_gender(gender);
        Ok(())
    }

    fn start_childof(&mut self, attrs: &Attrs) -> Res {
        let handle = self.link::<Family>(attrs)?;
        let mut mrel = ChildRefType::new();
        let mut frel = ChildRefType::new();
        if let Some(v) = attrs.get("mrel") {
            mrel = ChildRefType::from_xml_str(v);
        }
        if let Some(v) = attrs.get("frel") {
            frel = ChildRefType::from_xml_str(v);
        }
        let person = cur!(self.person, "person");
        let mut childref = ChildRef::default();
        childref.r#ref = person.handle.clone();
        if !mrel.is_default() {
            childref.mrel = mrel;
        }
        if !frel.is_default() {
            childref.frel = frel;
        }
        let person_handle = person.handle.clone().unwrap_or_default();
        person.add_parent_family_handle(handle.clone());
        self.childref_map.insert((handle, person_handle), childref);
        Ok(())
    }

    fn start_parentin(&mut self, attrs: &Attrs) -> Res {
        let handle = self.link::<Family>(attrs)?;
        cur!(self.person, "person").add_family_handle(handle);
        Ok(())
    }

    fn start_personref(&mut self, attrs: &Attrs) -> Res {
        let mut personref = PersonRef::default();
        let Some(hlink) = attrs.get("hlink").map(str::to_owned) else {
            return Err(ImportError::Gramps(
                tr("The Gramps Xml you are trying to import is malformed."),
                tr("Any person reference must have a 'hlink' attribute."),
            )
            .into());
        };
        let handle = self.inaugurate::<Person>(&hlink, None)?;
        personref.r#ref = Some(handle);
        personref.private = attr_bool(attrs.get("priv"));
        personref.rel = attrs.req("rel")?.to_owned();
        if self.person.is_none() {
            return Err(uncaught("AttributeError: person"));
        }
        self.personref = Some(personref);
        Ok(())
    }

    fn stop_personref(&mut self) -> Res {
        if let Some(personref) = self.personref.take() {
            cur!(self.person, "person").add_person_ref(personref);
        }
        Ok(())
    }

    fn start_pos(&mut self, attrs: &Attrs) -> Res {
        // `person.position` is set but never stored.
        int(attrs.req("x")?)?;
        int(attrs.req("y")?)?;
        cur!(self.person, "person");
        Ok(())
    }

    fn start_url(&mut self, attrs: &Attrs) -> Res {
        let Some(href) = attrs.get("href") else {
            return Ok(());
        };
        let mut url = Url::default();
        url.path = href.to_owned();
        url.desc = attrs.get("description").unwrap_or("").to_owned();
        url.private = attr_bool(attrs.get("priv"));
        url.r#type = UrlType::from_xml_str(attrs.get("type").unwrap_or(""));
        if let Some(o) = self.person.as_mut() {
            o.add_url(url);
        } else if let Some(o) = self.placeobj.as_mut() {
            o.add_url(url);
        } else if let Some(o) = self.repo.as_mut() {
            o.add_url(url);
        }
        Ok(())
    }

    // ---- names ----------------------------------------------------------

    fn start_name(&mut self, attrs: &Attrs) -> Res {
        if self.person.is_some() {
            self.start_person_name(attrs)?;
        }
        if self.placeobj.is_some() {
            self.start_place_name(attrs)?;
        }
        Ok(())
    }

    fn start_person_name(&mut self, attrs: &Attrs) -> Res {
        if self.in_witness {
            return Ok(());
        }
        let mut name = Name::default();
        let name_type = attrs.get("type").unwrap_or("Birth Name");
        if self.xml_version == (1, 0, 0) && name_type == "Other Name" {
            name.r#type = NameType::from_value(NameType::UNKNOWN);
        } else {
            name.r#type = NameType::from_xml_str(name_type);
        }
        name.private = attr_bool(attrs.get("priv"));
        self.alt_name = attr_bool(attrs.get("alt"));
        self.name = Some(name);
        if let Some(v) = attrs.get("sort") {
            let sort_as = int(v)?;
            let n = self
                .name_formats_map
                .get(&sort_as)
                .copied()
                .unwrap_or(sort_as);
            cur!(self.name, "name").sort_as = n;
        }
        if let Some(v) = attrs.get("display") {
            let display_as = int(v)?;
            let n = self
                .name_formats_map
                .get(&display_as)
                .copied()
                .unwrap_or(display_as);
            cur!(self.name, "name").display_as = n;
        }
        Ok(())
    }

    fn stop_name(&mut self, text: String) -> Res {
        if self.person.is_some() {
            self.stop_person_name(text)?;
        }
        if self.placeobj.is_some() {
            self.stop_place_name()?;
        }
        Ok(())
    }

    /// The surnames of an old name (before 1.4.0): a patronymic and/or a surname.
    fn add_old_surnames(&mut self) -> Res {
        let surname = self.surname.take();
        let surnamepat = self.surnamepat.take();
        let name = cur!(self.name, "name");
        match (surnamepat, surname) {
            (None, Some(s)) => {
                name.add_surname(s);
                name.set_primary_surname(0);
            }
            (None, None) => {}
            (Some(p), None) => {
                name.add_surname(p);
                name.set_primary_surname(0);
            }
            (Some(p), Some(s)) => {
                name.add_surname(p);
                name.add_surname(s);
                name.set_primary_surname(1);
            }
        }
        Ok(())
    }

    fn witness_note(&mut self, text: String) -> Res {
        let private = cur!(self.event, "event").private;
        let mut note = Note::default();
        note.handle = Some(create_id());
        note.set(&text);
        note.r#type = NoteType::from_value(NoteType::EVENT);
        note.private = private;
        self.db.add_note(&mut note, &mut self.trans, true)?;
        self.db
            .commit_note(&mut note, &mut self.trans, Some(self.change));
        self.info.add_new(ObjKey::Note);
        cur!(self.event, "event").add_note(note.handle.clone().unwrap_or_default());
        Ok(())
    }

    fn stop_person_name(&mut self, text: String) -> Res {
        if self.in_witness {
            self.witness_note(tr("Witness name: %s").replace("%s", &text))?;
        } else {
            let alt = self.alt_name;
            {
                let name = cur!(self.name, "name");
                if name.r#type.eq_str("") {
                    name.r#type =
                        NameType::from_value(if alt { NameType::AKA } else { NameType::BIRTH });
                }
            }
            self.add_old_surnames()?;
            let name = self
                .name
                .take()
                .ok_or_else(|| uncaught("AttributeError: name"))?;
            let person = cur!(self.person, "person");
            if alt {
                person.add_alternate_name(name);
            } else {
                person.set_primary_name(name);
            }
        }
        self.name = None;
        self.surname = None;
        self.surnamepat = None;
        Ok(())
    }

    fn stop_aka(&mut self) -> Res {
        {
            let name = cur!(self.name, "name");
            if name.r#type.eq_str("") {
                name.r#type = NameType::from_value(NameType::AKA);
            }
        }
        self.add_old_surnames()?;
        let name = self
            .name
            .take()
            .ok_or_else(|| uncaught("AttributeError: name"))?;
        cur!(self.person, "person").add_alternate_name(name);
        Ok(())
    }

    fn start_surname(&mut self, attrs: &Attrs) -> Res {
        let mut surname = Surname::default();
        surname.prefix = attrs.get("prefix").unwrap_or("").to_owned();
        surname.primary = attrs.get("prim").unwrap_or("1") == "1";
        surname.connector = attrs.get("connector").unwrap_or("").to_owned();
        surname.origintype = NameOriginType::from_xml_str(attrs.get("derivation").unwrap_or(""));
        self.surname = Some(surname);
        Ok(())
    }

    fn stop_surname(&mut self, text: String) -> Res {
        if let Some(name) = self.name.as_mut() {
            let surname = cur!(self.surname, "surname");
            surname.surname = text;
            if name.surname_list.iter().any(|s| s.primary) {
                surname.primary = false;
            }
            let surname = self.surname.take().unwrap_or_default();
            name.add_surname(surname);
        }
        self.surname = None;
        Ok(())
    }

    fn start_last(&mut self, attrs: &Attrs) -> Res {
        let mut surname = Surname::default();
        surname.prefix = attrs.get("prefix").unwrap_or("").to_owned();
        self.surname = Some(surname);
        cur!(self.name, "name").group_as = attrs.get("group").unwrap_or("").to_owned();
        Ok(())
    }

    fn stop_last(&mut self, text: String) -> Res {
        if let Some(s) = self.surname.as_mut() {
            s.surname = text.clone();
        }
        let prefix_empty = strip(&cur!(self.surname, "surname").prefix).is_empty();
        if strip(&text).is_empty() && prefix_empty {
            self.surname = None;
        }
        Ok(())
    }

    fn start_patronymic(&mut self, _attrs: &Attrs) -> Res {
        let mut s = Surname::default();
        s.origintype = NameOriginType::from_value(NameOriginType::PATRONYMIC);
        self.surnamepat = Some(s);
        Ok(())
    }

    fn stop_patronymic(&mut self, text: String) -> Res {
        if let Some(s) = self.surnamepat.as_mut() {
            s.surname = text.clone();
        }
        if strip(&text).is_empty() {
            self.surnamepat = None;
        }
        Ok(())
    }

    fn stop_first(&mut self, text: String) -> Res {
        let lines = splitlines(&text);
        let text = if lines.len() != 1 {
            lines.concat()
        } else {
            text
        };
        cur!(self.name, "name").first_name = text;
        Ok(())
    }

    fn stop_call(&mut self, text: String) -> Res {
        cur!(self.name, "name").call = text;
        Ok(())
    }

    fn stop_group(&mut self, text: String) -> Res {
        if let Some(n) = self.name.as_mut() {
            n.group_as = text;
        }
        Ok(())
    }

    fn stop_suffix(&mut self, text: String) -> Res {
        if let Some(n) = self.name.as_mut() {
            n.suffix = text;
        }
        Ok(())
    }

    fn stop_title(&mut self, text: String) -> Res {
        if let Some(n) = self.name.as_mut() {
            n.title = text;
        }
        Ok(())
    }

    fn stop_nick(&mut self, text: String) -> Res {
        if let Some(n) = self.name.as_mut() {
            n.nick = text;
        } else if let Some(p) = self.person.as_mut() {
            let mut attr = Attribute::default();
            attr.r#type = AttributeType::from_value(AttributeType::NICKNAME);
            attr.value = text;
            p.add_attribute(attr);
        }
        Ok(())
    }

    fn stop_familynick(&mut self, text: String) -> Res {
        if let Some(n) = self.name.as_mut() {
            n.famnick = text;
        }
        Ok(())
    }

    // ---- families -------------------------------------------------------

    fn start_family(&mut self, attrs: &Attrs) -> Res {
        let mut family = Family::default();
        self.open_primary(attrs, &mut family)?;
        family.private = attr_bool(attrs.get("priv"));
        family.change = change_of(attrs, self.change)?;
        self.info.add_new(ObjKey::Family);
        if let Some(t) = attrs.get("type") {
            family.r#type = saga_model::familyreltype::FamilyRelType::from_xml_str(t);
        }
        if let Some(tag) = self.convert_marker(attrs)? {
            family.add_tag(tag);
        }
        self.add_default_tag(&mut family);
        self.family = Some(family);
        Ok(())
    }

    fn stop_family(&mut self) -> Res {
        let mut family = self
            .family
            .take()
            .ok_or_else(|| uncaught("AttributeError: family"))?;
        let change = family.change as f64;
        self.db
            .commit_family(&mut family, &mut self.trans, Some(change));
        Ok(())
    }

    fn start_rel(&mut self, attrs: &Attrs) -> Res {
        if let Some(t) = attrs.get("type") {
            let t = saga_model::familyreltype::FamilyRelType::from_xml_str(t);
            cur!(self.family, "family").r#type = t;
        }
        Ok(())
    }

    fn start_father(&mut self, attrs: &Attrs) -> Res {
        let handle = self.link::<Person>(attrs)?;
        cur!(self.family, "family").father_handle = Some(handle);
        Ok(())
    }

    fn start_mother(&mut self, attrs: &Attrs) -> Res {
        let handle = self.link::<Person>(attrs)?;
        cur!(self.family, "family").mother_handle = Some(handle);
        Ok(())
    }

    fn start_child(&mut self, attrs: &Attrs) -> Res {
        let handle = self.link::<Person>(attrs)?;
        let family = cur!(self.family, "family");
        let key = (family.handle.clone().unwrap_or_default(), handle);
        if let Some(childref) = self.childref_map.get(&key) {
            family.add_child_ref(childref.clone());
        }
        Ok(())
    }

    fn start_childref(&mut self, attrs: &Attrs) -> Res {
        let mut childref = ChildRef::default();
        let hlink = attrs.req("hlink")?.to_owned();
        childref.r#ref = Some(self.inaugurate::<Person>(&hlink, None)?);
        childref.private = attr_bool(attrs.get("priv"));
        let mut mrel = ChildRefType::new();
        if let Some(v) = attrs.get("mrel").filter(|v| !v.is_empty()) {
            mrel = ChildRefType::from_xml_str(v);
        }
        let mut frel = ChildRefType::new();
        if let Some(v) = attrs.get("frel").filter(|v| !v.is_empty()) {
            frel = ChildRefType::from_xml_str(v);
        }
        if !mrel.is_default() {
            childref.mrel = mrel;
        }
        if !frel.is_default() {
            childref.frel = frel;
        }
        if self.family.is_none() {
            return Err(uncaught("AttributeError: family"));
        }
        self.childref = Some(childref);
        Ok(())
    }

    fn stop_childref(&mut self) -> Res {
        if let Some(childref) = self.childref.take() {
            cur!(self.family, "family").add_child_ref(childref);
        }
        Ok(())
    }

    // ---- events ---------------------------------------------------------

    fn start_event(&mut self, attrs: &Attrs) -> Res {
        if self.person.is_some() || self.family.is_some() {
            // Gramps LEGACY: events written inside people or families.
            let mut event = Event::default();
            event.handle = Some(create_id());
            event.r#type = EventType::from_xml_str(attrs.req("type")?);
            self.db.add_event(&mut event, &mut self.trans, true)?;
            self.db
                .commit_event(&mut event, &mut self.trans, Some(self.change));
            self.info.add_new(ObjKey::Event);
            self.add_default_tag(&mut event);
            self.event = Some(event);
        } else {
            let mut event = Event::default();
            self.open_primary(attrs, &mut event)?;
            event.private = attr_bool(attrs.get("priv"));
            event.change = change_of(attrs, self.change)?;
            self.info.add_new(ObjKey::Event);
            self.add_default_tag(&mut event);
            self.event = Some(event);
        }
        Ok(())
    }

    fn stop_event(&mut self) -> Res {
        let (handle, private, is_birth, is_death) = {
            let event = cur!(self.event, "event");
            (
                event.handle.clone(),
                event.private,
                event.r#type.eq_int(EventType::BIRTH),
                event.r#type.eq_int(EventType::DEATH),
            )
        };
        if let Some(family) = self.family.as_mut() {
            let mut r = EventRef::default();
            r.r#ref = handle;
            r.private = private;
            r.role = EventRoleType::from_value(EventRoleType::FAMILY);
            family.add_event_ref(r);
        } else if let Some(person) = self.person.as_mut() {
            let mut r = EventRef::default();
            r.r#ref = handle;
            r.private = private;
            r.role = EventRoleType::from_value(EventRoleType::PRIMARY);
            if is_birth && person.get_birth_ref().is_none() {
                person.set_birth_ref(Some(r));
            } else if is_death && person.get_death_ref().is_none() {
                person.set_death_ref(Some(r));
            } else {
                person.add_event_ref(r);
            }
        }
        let needs_text = {
            let event = cur!(self.event, "event");
            event.description.is_empty() && !event.r#type.eq_int(EventType::CUSTOM)
        };
        if needs_text {
            let event_name = cur!(self.event, "event").r#type.string();
            let text = if let Some(family) = self.family.as_ref() {
                subst(
                    &tr("%(event_name)s of %(family)s"),
                    &[
                        ("event_name", &event_name),
                        ("family", &utils_db::family_name(family, self.db, None)?),
                    ],
                )
            } else if let Some(person) = self.person.as_ref() {
                subst(
                    &tr("%(event_name)s of %(person)s"),
                    &[
                        ("event_name", &event_name),
                        ("person", &name_display::display(person)),
                    ],
                )
            } else {
                String::new()
            };
            cur!(self.event, "event").description = text;
        }
        let mut event = self.event.take().unwrap_or_default();
        let change = event.change as f64;
        self.db
            .commit_event(&mut event, &mut self.trans, Some(change));
        Ok(())
    }

    fn start_eventref(&mut self, attrs: &Attrs) -> Res {
        let mut eventref = EventRef::default();
        let Some(hlink) = attrs.get("hlink").map(str::to_owned) else {
            return Err(ImportError::Gramps(
                tr("The Gramps Xml you are trying to import is malformed."),
                tr("Any event reference must have a 'hlink' attribute."),
            )
            .into());
        };
        let handle = self.inaugurate::<Event>(&hlink, None)?;
        eventref.r#ref = Some(handle.clone());
        eventref.private = attr_bool(attrs.get("priv"));
        if let Some(role) = attrs.get("role") {
            eventref.role = EventRoleType::from_xml_str(role);
        }
        self.db.get_event_from_handle(&handle)?;
        self.eventref = Some(eventref);
        Ok(())
    }

    fn stop_eventref(&mut self) -> Res {
        let Some(eventref) = self.eventref.take() else {
            return Ok(());
        };
        if let Some(family) = self.family.as_mut() {
            family.add_event_ref(eventref);
        } else if self.person.is_some() {
            let event = self
                .db
                .get_event_from_handle(eventref.r#ref.as_deref().unwrap_or(""))?;
            let primary = eventref.role.eq_int(EventRoleType::PRIMARY);
            let person = cur!(self.person, "person");
            if event.r#type.eq_int(EventType::BIRTH) && primary && person.get_birth_ref().is_none()
            {
                person.set_birth_ref(Some(eventref));
            } else if event.r#type.eq_int(EventType::DEATH)
                && primary
                && person.get_death_ref().is_none()
            {
                person.set_death_ref(Some(eventref));
            } else {
                person.add_event_ref(eventref);
            }
        }
        Ok(())
    }

    fn stop_type(&mut self, text: String) -> Res {
        if let Some(e) = self.event.as_mut() {
            e.r#type = EventType::from_xml_str(&text);
        } else if let Some(r) = self.repo.as_mut() {
            r.r#type = saga_model::repotype::RepositoryType::from_xml_str(&text);
        }
        Ok(())
    }

    fn stop_cause(&mut self, text: String) -> Res {
        let mut attr = Attribute::default();
        attr.r#type = AttributeType::from_value(AttributeType::CAUSE);
        attr.value = text;
        cur!(self.event, "event").add_attribute(attr);
        Ok(())
    }

    fn start_witness(&mut self, attrs: &Attrs) -> Res {
        self.in_witness = true;
        self.witness_comment = String::new();
        if let Some(name) = attrs.get("name") {
            let text = tr("Witness name: %s").replace("%s", name);
            return self.witness_note(text);
        }
        let mut person = Person::default();
        if let Some(h) = attrs.get("hlink").map(str::to_owned) {
            self.inaugurate(&h, Some(&mut person))?;
        } else if let Some(r) = attrs.get("ref").map(str::to_owned) {
            self.inaugurate_id(Some(&r), Some(&mut person))?;
        } else {
            return Ok(());
        }
        let mut event_ref = EventRef::default();
        event_ref.r#ref = cur!(self.event, "event").handle.clone();
        event_ref.role = EventRoleType::from_value(EventRoleType::WITNESS);
        person.event_ref_list.push(event_ref);
        self.db
            .commit_person(&mut person, &mut self.trans, Some(self.change));
        Ok(())
    }

    fn stop_comment(&mut self, text: String) -> Res {
        self.witness_comment = if strip(&text).is_empty() {
            String::new()
        } else {
            text
        };
        Ok(())
    }

    fn stop_witness(&mut self, text: String) -> Res {
        let text = if !self.witness_comment.is_empty() {
            Some(self.witness_comment.clone())
        } else if !strip(&text).is_empty() {
            Some(text)
        } else {
            None
        };
        if let Some(text) = text {
            self.witness_note(tr("Witness comment: %s").replace("%s", &text))?;
        }
        self.in_witness = false;
        Ok(())
    }

    fn stop_ref(&mut self, text: String) -> Res {
        let mut person = Person::default();
        self.inaugurate_id(Some(&text), Some(&mut person))?;
        let mut event_ref = EventRef::default();
        event_ref.r#ref = cur!(self.event, "event").handle.clone();
        event_ref.role = EventRoleType::from_value(EventRoleType::WITNESS);
        person.event_ref_list.push(event_ref);
        self.db
            .commit_person(&mut person, &mut self.trans, Some(self.change));
        Ok(())
    }

    fn stop_date(&mut self, text: String) -> Res {
        if !text.is_empty() {
            if let Some(a) = self.address.as_mut() {
                saga_date::datehandler::set_date(&mut a.date, &text);
            } else {
                saga_date::datehandler::set_date(&mut cur!(self.event, "event").date, &text);
            }
        }
        Ok(())
    }

    // ---- LDS ordinances -------------------------------------------------

    fn start_lds_ord(&mut self, attrs: &Attrs) -> Res {
        let mut ord = LdsOrd::default();
        ord.set_type_from_xml(attrs.req("type")?);
        ord.private = attr_bool(attrs.get("priv"));
        self.ord = Some(ord);
        Ok(())
    }

    fn stop_lds_ord(&mut self) -> Res {
        if let Some(ord) = self.ord.take() {
            if let Some(p) = self.person.as_mut() {
                p.lds_ord_list.push(ord);
            } else if let Some(f) = self.family.as_mut() {
                f.lds_ord_list.push(ord);
            }
        }
        Ok(())
    }

    fn start_temple(&mut self, attrs: &Attrs) -> Res {
        let val = attrs.req("val")?.to_owned();
        cur!(self.ord, "ord").temple = val;
        Ok(())
    }

    fn start_status(&mut self, attrs: &Attrs) -> Res {
        let val = attrs.req("val")?.to_owned();
        let ord = cur!(self.ord, "ord");
        match py_int(&val) {
            Some(n) => ord.status = n,
            None => {
                ord.set_status_from_xml(&val);
            }
        }
        Ok(())
    }

    fn start_sealed_to(&mut self, attrs: &Attrs) -> Res {
        let handle = match attrs.get("hlink").map(str::to_owned) {
            Some(h) => self.inaugurate::<Family>(&h, None)?,
            None => {
                let r = attrs.get("ref").map(str::to_owned);
                self.inaugurate_id::<Family>(r.as_deref(), None)?
            }
        };
        cur!(self.ord, "ord").famc = Some(handle);
        Ok(())
    }

    // ---- places ---------------------------------------------------------

    fn start_place(&mut self, attrs: &Attrs) -> Res {
        let handle = self.link::<Place>(attrs)?;
        if let Some(o) = self.ord.as_mut() {
            o.place = handle;
        } else if let Some(e) = self.event.as_mut() {
            e.place = handle;
        }
        Ok(())
    }

    fn start_placeobj(&mut self, attrs: &Attrs) -> Res {
        let mut place = Place::default();
        self.open_primary(attrs, &mut place)?;
        place.private = attr_bool(attrs.get("priv"));
        place.change = change_of(attrs, self.change)?;
        if self.xml_version == (1, 6, 0) {
            let mut place_name = PlaceName::default();
            place_name.value = attrs.get("name").unwrap_or("").to_owned();
            place.name = place_name;
        }
        if let Some(t) = attrs.get("type") {
            place.place_type = PlaceType::from_xml_str(t);
        }
        self.info.add_new(ObjKey::Place);
        self.place_names = 0;
        place.title = attrs.get("title").unwrap_or("").to_owned();
        self.locations = 0;
        self.add_default_tag(&mut place);
        self.placeobj = Some(place);
        Ok(())
    }

    fn stop_placeobj(&mut self) -> Res {
        let mut place = self
            .placeobj
            .take()
            .ok_or_else(|| uncaught("AttributeError: placeobj"))?;
        if place.name.value.is_empty() {
            place.name.value = place.title.clone();
        }
        let change = place.change as f64;
        self.db
            .commit_place(&mut place, &mut self.trans, Some(change));
        Ok(())
    }

    fn stop_places(&mut self) -> Res {
        self.placeobj = None;
        if self.xml_version < (1, 6, 0) {
            self.place_import
                .generate_hierarchy(self.db, &mut self.trans)?;
        }
        Ok(())
    }

    fn start_location(&mut self, attrs: &Attrs) -> Res {
        let g = |k: &str| attrs.get(k).unwrap_or("").to_owned();
        let mut loc = Location::default();
        loc.street = g("street");
        loc.locality = g("locality");
        loc.city = g("city");
        loc.parish = g("parish");
        loc.county = g("county");
        loc.state = g("state");
        loc.country = g("country");
        loc.postal = g("postal");
        loc.phone = g("phone");
        let locations = self.locations;
        let place = cur!(self.placeobj, "placeobj");
        if self.xml_version < (1, 6, 0) {
            if locations > 0 {
                place.add_alternate_locations(loc);
            } else {
                let location = [
                    g("street"),
                    g("locality"),
                    g("parish"),
                    g("city"),
                    g("county"),
                    g("state"),
                    g("country"),
                ];
                let handle = place.handle.clone().unwrap_or_default();
                // Python's loop leaves the last level when every name is empty.
                let level = location.iter().position(|n| !n.is_empty());
                let name = level.map_or(String::new(), |l| location[l].clone());
                let mut place_name = PlaceName::default();
                place_name.value = name;
                place.name = place_name;
                let type_num = match level {
                    Some(l) => 7 - l as i32,
                    None => PlaceType::UNKNOWN,
                };
                place.place_type = PlaceType::from_value(type_num);
                let codes: Vec<&str> = [attrs.get("postal"), attrs.get("phone")]
                    .into_iter()
                    .flatten()
                    .filter(|c| !c.is_empty())
                    .collect();
                place.code = codes.join(" ");
                self.place_import.store_location(location, handle);
            }
        } else {
            place.add_alternate_locations(loc);
        }
        self.locations += 1;
        Ok(())
    }

    fn start_coord(&mut self, attrs: &Attrs) -> Res {
        let place = cur!(self.placeobj, "placeobj");
        place.lat = attrs.get("lat").unwrap_or("").to_owned();
        place.long = attrs.get("long").unwrap_or("").to_owned();
        Ok(())
    }

    fn start_placeref(&mut self, attrs: &Attrs) -> Res {
        let mut placeref = PlaceRef::default();
        let hlink = attrs.req("hlink")?.to_owned();
        placeref.r#ref = Some(self.inaugurate::<Place>(&hlink, None)?);
        if self.placeobj.is_none() {
            return Err(uncaught("AttributeError: placeobj"));
        }
        self.placeref = Some(placeref);
        Ok(())
    }

    fn stop_placeref(&mut self) -> Res {
        if let Some(placeref) = self.placeref.take() {
            cur!(self.placeobj, "placeobj").add_placeref(placeref);
        }
        Ok(())
    }

    fn start_place_name(&mut self, attrs: &Attrs) -> Res {
        let mut place_name = PlaceName::default();
        place_name.value = attrs.req("value")?.to_owned();
        if let Some(lang) = attrs.get("lang") {
            place_name.lang = lang.to_owned();
        }
        cur!(self.placeobj, "placeobj");
        self.place_name = Some(place_name);
        Ok(())
    }

    fn stop_place_name(&mut self) -> Res {
        if let Some(place_name) = self.place_name.take() {
            let first = self.place_names == 0;
            let place = cur!(self.placeobj, "placeobj");
            if first {
                place.name = place_name;
            } else {
                place.add_alternative_name(place_name);
            }
            self.place_names += 1;
        }
        Ok(())
    }

    fn stop_alt_name(&mut self, text: String) -> Res {
        let mut place_name = PlaceName::default();
        place_name.value = text;
        cur!(self.placeobj, "placeobj").add_alternative_name(place_name);
        Ok(())
    }

    // ---- attributes and addresses ---------------------------------------

    fn start_attribute(&mut self, attrs: &Attrs) -> Res {
        let mut attribute = Attribute::default();
        attribute.private = attr_bool(attrs.get("priv"));
        if let Some(t) = attrs.get("type") {
            attribute.r#type = AttributeType::from_xml_str(t);
        }
        attribute.value = attrs.get("value").unwrap_or("").to_owned();
        self.attr_target = if self.photo.is_some() {
            AttrTarget::Photo
        } else if self.object.is_some() {
            AttrTarget::Object
        } else if self.objref.is_some() {
            AttrTarget::Objref
        } else if self.event.is_some() {
            AttrTarget::Event
        } else if self.eventref.is_some() {
            AttrTarget::Eventref
        } else if self.person.is_some() {
            AttrTarget::Person
        } else if self.family.is_some() {
            AttrTarget::Family
        } else {
            AttrTarget::None
        };
        self.attribute = Some(attribute);
        Ok(())
    }

    fn stop_attribute(&mut self) -> Res {
        if let Some(attribute) = self.attribute.take() {
            match self.attr_target {
                // Gramps changes the media of `<img>` after it is stored: the change is lost.
                AttrTarget::Photo | AttrTarget::None => {}
                AttrTarget::Object => cur!(self.object, "object").add_attribute(attribute),
                AttrTarget::Objref => cur!(self.objref, "objref").add_attribute(attribute),
                AttrTarget::Event => cur!(self.event, "event").add_attribute(attribute),
                AttrTarget::Eventref => cur!(self.eventref, "eventref").add_attribute(attribute),
                AttrTarget::Person => cur!(self.person, "person").add_attribute(attribute),
                AttrTarget::Family => cur!(self.family, "family").add_attribute(attribute),
            }
        }
        Ok(())
    }

    fn stop_attr_type(&mut self, text: String) -> Res {
        cur!(self.attribute, "attribute").r#type = AttributeType::from_string(&text);
        Ok(())
    }

    fn stop_attr_value(&mut self, text: String) -> Res {
        cur!(self.attribute, "attribute").value = text;
        Ok(())
    }

    fn start_srcattribute(&mut self, attrs: &Attrs) -> Res {
        let mut a = SrcAttribute::default();
        a.private = attr_bool(attrs.get("priv"));
        if let Some(t) = attrs.get("type") {
            a.r#type = SrcAttributeType::from_xml_str(t);
        }
        a.value = attrs.get("value").unwrap_or("").to_owned();
        if let Some(s) = self.source.as_mut() {
            s.add_attribute(a.clone());
        } else if let Some(c) = self.citation.as_mut() {
            c.add_attribute(a.clone());
        }
        self.srcattribute = Some(a);
        Ok(())
    }

    fn stop_srcattribute(&mut self) -> Res {
        self.srcattribute = None;
        Ok(())
    }

    fn start_data_item(&mut self, attrs: &Attrs) -> Res {
        let mut sa = SrcAttribute::default();
        sa.r#type = SrcAttributeType::from_string(attrs.req("key")?);
        sa.value = attrs.req("value")?.to_owned();
        if let Some(s) = self.source.as_mut() {
            s.add_attribute(sa);
        } else {
            cur!(self.citation, "citation").add_attribute(sa);
        }
        Ok(())
    }

    fn start_address(&mut self, attrs: &Attrs) -> Res {
        let mut address = Address::default();
        address.private = attr_bool(attrs.get("priv"));
        self.address = Some(address);
        Ok(())
    }

    fn stop_address(&mut self) -> Res {
        if let Some(address) = self.address.take() {
            if let Some(p) = self.person.as_mut() {
                p.add_address(address);
            } else if let Some(r) = self.repo.as_mut() {
                r.add_address(address);
            }
        }
        Ok(())
    }

    // ---- media ----------------------------------------------------------

    fn start_media(&mut self, attrs: &Attrs) -> Res {
        let mut media = Media::default();
        self.open_primary(attrs, &mut media)?;
        media.private = attr_bool(attrs.get("priv"));
        media.change = change_of(attrs, self.change)?;
        self.info.add_new(ObjKey::Media);
        media.mime = attrs.get("mime").unwrap_or("").to_owned();
        media.desc = attrs.get("description").unwrap_or("").to_owned();
        let src = attrs.get("src").unwrap_or("");
        if !src.is_empty() {
            media.set_path(src);
        }
        self.add_default_tag(&mut media);
        self.object = Some(media);
        Ok(())
    }

    fn stop_media(&mut self) -> Res {
        let mut media = self
            .object
            .take()
            .ok_or_else(|| uncaught("AttributeError: object"))?;
        let change = media.change as f64;
        self.db
            .commit_media(&mut media, &mut self.trans, Some(change));
        Ok(())
    }

    fn start_file(&mut self, attrs: &Attrs) -> Res {
        let mime = attrs.req("mime")?.to_owned();
        let object = cur!(self.object, "object");
        object.mime = mime;
        object.desc = attrs.get("description").unwrap_or("").to_owned();
        let src = attrs.req("src")?.to_owned();
        if !src.is_empty() {
            object.set_path(&src);
            if self.all_abs && !isabs(&src) {
                self.all_abs = false;
                self.info.data_relpath = true;
            }
        }
        let object = cur!(self.object, "object");
        if let Some(checksum) = attrs.get("checksum") {
            object.checksum = checksum.to_owned();
        } else {
            let full_path = if isabs(&src) {
                src
            } else {
                join(&[&self.mediapath, &src])
            };
            object.checksum = create_checksum(&full_path);
        }
        Ok(())
    }

    fn start_objref(&mut self, attrs: &Attrs) -> Res {
        let mut objref = MediaRef::default();
        let handle = self.link::<Media>(attrs)?;
        objref.r#ref = Some(handle);
        objref.private = attr_bool(attrs.get("priv"));
        self.objref = Some(objref);
        Ok(())
    }

    fn stop_objref(&mut self) -> Res {
        if let Some(objref) = self.objref.take() {
            if let Some(o) = self.event.as_mut() {
                o.add_media_reference(objref);
            } else if let Some(o) = self.family.as_mut() {
                o.add_media_reference(objref);
            } else if let Some(o) = self.source.as_mut() {
                o.add_media_reference(objref);
            } else if let Some(o) = self.person.as_mut() {
                o.add_media_reference(objref);
            } else if let Some(o) = self.placeobj.as_mut() {
                o.add_media_reference(objref);
            } else if let Some(o) = self.citation.as_mut() {
                o.add_media_reference(objref);
            }
        }
        Ok(())
    }

    fn start_region(&mut self, attrs: &Attrs) -> Res {
        let mut rect = [0i32; 4];
        for (i, k) in ["corner1_x", "corner1_y", "corner2_x", "corner2_y"]
            .iter()
            .enumerate()
        {
            let v = attrs.get(k).ok_or_else(|| {
                uncaught("TypeError: int() argument must be a string, not 'NoneType'")
            })?;
            rect[i] = int(v)? as i32;
        }
        cur!(self.objref, "objref").set_rectangle(Some(rect));
        Ok(())
    }

    fn start_photo(&mut self, attrs: &Attrs) -> Res {
        let mut photo = Media::default();
        let mut pref = MediaRef::default();
        pref.r#ref = photo.handle.clone();
        for (key, value) in &attrs.0 {
            match key.as_str() {
                "descrip" | "description" => photo.desc = value.clone(),
                "priv" => {
                    let v = int(value)? != 0;
                    pref.private = v;
                    photo.private = v;
                }
                "src" => photo.set_path(value),
                _ => {
                    let mut attr = Attribute::default();
                    attr.r#type = AttributeType::from_string(key);
                    attr.value = value.clone();
                    photo.add_attribute(attr);
                }
            }
        }
        photo.mime = mime::get_type(&photo.path);
        self.db.add_media(&mut photo, &mut self.trans, true)?;
        self.db
            .commit_media(&mut photo, &mut self.trans, Some(self.change));
        self.info.add_new(ObjKey::Media);
        if let Some(o) = self.family.as_mut() {
            o.add_media_reference(pref);
        } else if let Some(o) = self.source.as_mut() {
            o.add_media_reference(pref);
        } else if let Some(o) = self.person.as_mut() {
            o.add_media_reference(pref);
        } else if let Some(o) = self.placeobj.as_mut() {
            o.add_media_reference(pref);
        }
        self.photo = Some(photo);
        Ok(())
    }

    // ---- repositories ---------------------------------------------------

    fn start_repo(&mut self, attrs: &Attrs) -> Res {
        let mut repo = Repository::default();
        self.open_primary(attrs, &mut repo)?;
        repo.private = attr_bool(attrs.get("priv"));
        repo.change = change_of(attrs, self.change)?;
        self.info.add_new(ObjKey::Repository);
        self.add_default_tag(&mut repo);
        self.repo = Some(repo);
        Ok(())
    }

    fn stop_repo(&mut self) -> Res {
        let mut repo = self
            .repo
            .take()
            .ok_or_else(|| uncaught("AttributeError: repo"))?;
        let change = repo.change as f64;
        self.db
            .commit_repository(&mut repo, &mut self.trans, Some(change));
        Ok(())
    }

    fn start_reporef(&mut self, attrs: &Attrs) -> Res {
        let mut reporef = RepoRef::default();
        let handle = self.link::<Repository>(attrs)?;
        reporef.r#ref = Some(handle);
        reporef.call_number = attrs.get("callno").unwrap_or("").to_owned();
        if let Some(m) = attrs.get("medium") {
            reporef.media_type = saga_model::srcmediatype::SourceMediaType::from_xml_str(m);
        }
        reporef.private = attr_bool(attrs.get("priv"));
        if self.source.is_none() {
            return Err(uncaught("AttributeError: source"));
        }
        self.reporef = Some(reporef);
        Ok(())
    }

    fn stop_reporef(&mut self) -> Res {
        if let Some(reporef) = self.reporef.take() {
            cur!(self.source, "source").add_repo_reference(reporef);
        }
        Ok(())
    }

    // ---- sources and citations ------------------------------------------

    fn start_source(&mut self, attrs: &Attrs) -> Res {
        let mut source = Source::default();
        self.open_primary(attrs, &mut source)?;
        source.private = attr_bool(attrs.get("priv"));
        source.change = change_of(attrs, self.change)?;
        self.info.add_new(ObjKey::Source);
        self.add_default_tag(&mut source);
        self.source = Some(source);
        Ok(())
    }

    fn stop_source(&mut self) -> Res {
        let mut source = self
            .source
            .take()
            .ok_or_else(|| uncaught("AttributeError: source"))?;
        let change = source.change as f64;
        self.db
            .commit_source(&mut source, &mut self.trans, Some(change));
        Ok(())
    }

    fn start_citation(&mut self, attrs: &Attrs) -> Res {
        let mut citation = Citation::default();
        let orig_handle = attrs.req("handle")?.replace('_', "");
        let is_merge_candidate =
            self.replace_import_handle && self.db.has_citation_handle(&orig_handle);
        self.inaugurate(&orig_handle, Some(&mut citation))?;
        let gramps_id = self.legalize_id(attrs.get("id"), ObjKey::Citation)?;
        citation.gramps_id = Some(gramps_id);
        if is_merge_candidate {
            let orig = self.db.get_citation_from_handle(&orig_handle)?;
            let text = self.merge_text(ObjKey::Citation, &orig, &citation);
            self.info
                .add_merge_candidate(ObjKey::Citation, &orig_handle, text);
        }
        citation.private = attr_bool(attrs.get("priv"));
        citation.change = change_of(attrs, self.change)?;
        citation.confidence = if self.xml_version >= (1, 5, 1) {
            self.conf
        } else {
            0
        };
        self.info.add_new(ObjKey::Citation);
        self.add_default_tag(&mut citation);
        self.citation = Some(citation);
        Ok(())
    }

    fn stop_citation(&mut self) -> Res {
        let mut citation = self
            .citation
            .take()
            .ok_or_else(|| uncaught("AttributeError: citation"))?;
        let change = citation.change as f64;
        self.db
            .commit_citation(&mut citation, &mut self.trans, Some(change));
        Ok(())
    }

    fn stop_confidence(&mut self, text: String) -> Res {
        let n = int(&text)?;
        cur!(self.citation, "citation").confidence = n;
        Ok(())
    }

    /// `__add_citation`: the citation goes to the innermost object that takes citations.
    fn add_citation_here(&mut self, handle: String) -> Res {
        if let Some(o) = self.photo.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.ord.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.attribute.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.object.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.objref.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.event.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.eventref.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.address.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.name.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.placeobj.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.childref.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.family.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.personref.as_mut() {
            o.add_citation(handle);
        } else if let Some(o) = self.person.as_mut() {
            o.add_citation(handle);
        }
        Ok(())
    }

    fn start_citationref(&mut self, attrs: &Attrs) -> Res {
        let hlink = attrs.req("hlink")?.to_owned();
        let handle = self.inaugurate::<Citation>(&hlink, None)?;
        self.add_citation_here(handle)
    }

    fn start_sourceref(&mut self, attrs: &Attrs) -> Res {
        let handle = self.link::<Source>(attrs)?;
        if let Some(c) = self.citation.as_mut() {
            c.source_handle = Some(handle);
        } else {
            // Gramps LEGACY: before 1.5.0, a source reference becomes a citation.
            self.in_old_sourceref = true;
            let mut citation = Citation::default();
            citation.source_handle = Some(handle);
            citation.confidence = match attrs.get("conf") {
                Some(c) => int(c)?,
                None => self.conf,
            };
            citation.private = attr_bool(attrs.get("priv"));
            let citation_handle = self.db.add_citation(&mut citation, &mut self.trans, true)?;
            self.add_citation_here(citation_handle)?;
            self.citation = Some(citation);
        }
        Ok(())
    }

    fn stop_sourceref(&mut self) -> Res {
        if self.in_old_sourceref {
            let mut citation = self
                .citation
                .take()
                .ok_or_else(|| uncaught("AttributeError: citation"))?;
            let change = citation.change as f64;
            self.db
                .commit_citation(&mut citation, &mut self.trans, Some(change));
            self.in_old_sourceref = false;
        }
        Ok(())
    }

    /// A note made from the old text of a source reference (`stext`, `scomments`).
    fn citation_note(&mut self, text: String, note_type: i32) -> Res {
        let private = cur!(self.citation, "citation").private;
        let mut note = Note::default();
        note.handle = Some(create_id());
        note.private = private;
        note.set(&text);
        note.r#type = NoteType::from_value(note_type);
        self.db.add_note(&mut note, &mut self.trans, true)?;
        self.db
            .commit_note(&mut note, &mut self.trans, Some(self.change));
        self.info.add_new(ObjKey::Note);
        cur!(self.citation, "citation").add_note(note.handle.unwrap_or_default());
        Ok(())
    }

    fn stop_stext(&mut self, text: String) -> Res {
        let text = if self.use_p {
            self.use_p = false;
            self.stext_list
                .iter()
                .map(|t| rs(t))
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            text
        };
        self.citation_note(text, NoteType::SOURCE_TEXT)
    }

    fn stop_scomments(&mut self, text: String) -> Res {
        let text = if self.use_p {
            self.use_p = false;
            self.scomments_list
                .iter()
                .map(|t| rs(t))
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            text
        };
        self.citation_note(text, NoteType::CITATION)
    }

    // ---- notes ----------------------------------------------------------

    fn start_note(&mut self, attrs: &Attrs) -> Res {
        self.in_note = false;
        if attrs.has("handle") {
            let mut note = Note::default();
            let orig_handle = attrs.req("handle")?.replace('_', "");
            let is_merge_candidate =
                self.replace_import_handle && self.db.has_note_handle(&orig_handle);
            self.inaugurate(&orig_handle, Some(&mut note))?;
            let gramps_id = self.legalize_id(attrs.get("id"), ObjKey::Note)?;
            note.gramps_id = Some(gramps_id);
            if is_merge_candidate {
                // Gramps files the candidate under a misspelled category, which `ImportInfo.add` ignores.
            }
            note.private = attr_bool(attrs.get("priv"));
            note.change = change_of(attrs, self.change)?;
            self.info.add_new(ObjKey::Note);
            note.format = match attrs.get("format") {
                Some(f) => int(f)?,
                None => Note::FLOWED,
            };
            note.r#type = match attrs.get("type") {
                Some(t) => NoteType::from_xml_str(t),
                None => NoteType::from_value(NoteType::UNKNOWN),
            };
            if let Some(tag) = self.convert_marker(attrs)? {
                note.add_tag(tag);
            }
            self.note_text = None;
            self.note_tags = Vec::new();
            self.add_default_tag(&mut note);
            self.note = Some(note);
        } else {
            // Gramps LEGACY: notes written inside other objects become notes of their own.
            let mut note = Note::default();
            note.handle = Some(create_id());
            note.format = match attrs.get("format") {
                Some(f) => int(f)?,
                None => Note::FLOWED,
            };
            let (t, private) = if let Some(o) = &self.citation {
                (NoteType::CITATION, o.private)
            } else if let Some(o) = &self.address {
                (NoteType::ADDRESS, o.private)
            } else if let Some(o) = &self.ord {
                (NoteType::LDS, o.private)
            } else if let Some(o) = &self.attribute {
                (NoteType::ATTRIBUTE, o.private)
            } else if let Some(o) = &self.object {
                (NoteType::MEDIA, o.private)
            } else if let Some(o) = &self.objref {
                (NoteType::MEDIAREF, o.private)
            } else if let Some(o) = &self.photo {
                (NoteType::MEDIA, o.private)
            } else if let Some(o) = &self.name {
                (NoteType::PERSONNAME, o.private)
            } else if let Some(o) = &self.eventref {
                (NoteType::EVENTREF, o.private)
            } else if let Some(o) = &self.reporef {
                (NoteType::REPOREF, o.private)
            } else if let Some(o) = &self.source {
                (NoteType::SOURCE, o.private)
            } else if let Some(o) = &self.event {
                (NoteType::EVENT, o.private)
            } else if let Some(o) = &self.personref {
                (NoteType::ASSOCIATION, o.private)
            } else if let Some(o) = &self.person {
                (NoteType::PERSON, o.private)
            } else if let Some(o) = &self.childref {
                (NoteType::CHILDREF, o.private)
            } else if let Some(o) = &self.family {
                (NoteType::FAMILY, o.private)
            } else if let Some(o) = &self.placeobj {
                (NoteType::PLACE, o.private)
            } else if let Some(o) = &self.repo {
                (NoteType::REPO, o.private)
            } else {
                (note.r#type.value(), note.private)
            };
            note.r#type = NoteType::from_value(t);
            note.private = private;
            self.db.add_note(&mut note, &mut self.trans, true)?;
            self.db
                .commit_note(&mut note, &mut self.trans, Some(self.change));
            self.info.add_new(ObjKey::Note);
            self.add_default_tag(&mut note);
            self.note = Some(note);
        }
        Ok(())
    }

    fn stop_note(&mut self, text: String) -> Res {
        self.in_note = false;
        let text = if self.use_p {
            self.use_p = false;
            self.note_list
                .iter()
                .map(|t| rs(t))
                .collect::<Vec<_>>()
                .join("\n")
        } else if let Some(t) = self.note_text.clone() {
            t
        } else {
            text
        };
        let tags = std::mem::take(&mut self.note_tags);
        self.note_tags = tags.clone();
        let mut note = self
            .note
            .take()
            .ok_or_else(|| uncaught("AttributeError: note"))?;
        note.text = StyledText::new(text, tags);
        let handle = note.handle.clone().unwrap_or_default();
        if let Some(o) = self.address.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.ord.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.attribute.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.object.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.objref.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.photo.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.name.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.eventref.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.reporef.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.source.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.event.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.personref.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.person.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.childref.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.family.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.placeobj.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.repo.as_mut() {
            o.add_note(handle);
        }
        let change = note.change as f64;
        self.db
            .commit_note(&mut note, &mut self.trans, Some(change));
        Ok(())
    }

    fn start_noteref(&mut self, attrs: &Attrs) -> Res {
        let Some(hlink) = attrs.get("hlink").map(str::to_owned) else {
            return Err(ImportError::Gramps(
                tr("The Gramps Xml you are trying to import is malformed."),
                tr("Any note reference must have a 'hlink' attribute."),
            )
            .into());
        };
        let handle = self.inaugurate::<Note>(&hlink, None)?;
        if let Some(o) = self.citation.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.address.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.ord.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.attribute.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.object.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.objref.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.photo.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.name.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.eventref.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.reporef.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.source.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.event.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.personref.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.person.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.childref.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.family.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.placeobj.as_mut() {
            o.add_note(handle);
        } else if let Some(o) = self.repo.as_mut() {
            o.add_note(handle);
        }
        Ok(())
    }

    fn stop_ptag(&mut self, text: String) -> Res {
        self.use_p = true;
        if self.in_note {
            self.note_list.push(text);
        } else if self.in_stext {
            self.stext_list.push(text);
        } else if self.in_scomments {
            self.scomments_list.push(text);
        }
        Ok(())
    }

    fn start_style(&mut self, attrs: &Attrs) -> Res {
        let tagtype = StyledTextTagType::from_xml_str(&attrs.req("name")?.to_lowercase());
        let tagvalue = match attrs.get("value") {
            None => None,
            Some(val) => {
                let mut val = val.to_owned();
                if let Some(caps) = self.grampsuri.captures(&val) {
                    let class = &caps["object_class"];
                    let target = match class {
                        "Person" => Some("person"),
                        "Family" => Some("family"),
                        "Event" => Some("event"),
                        "Place" => Some("place"),
                        "Source" => Some("source"),
                        "Citation" => Some("citation"),
                        "Repository" => Some("repository"),
                        "Media" => Some("media"),
                        "Note" => Some("note"),
                        _ => None,
                    };
                    // An unknown class is a KeyError, which makes the value `None`.
                    let Some(target) = target else {
                        self.note_tags
                            .push(StyledTextTag::new(tagtype, None, Vec::new()));
                        return Ok(());
                    };
                    if let Some(entry) = self
                        .import_handles
                        .get(&caps["handle"])
                        .and_then(|t| t.get(target))
                    {
                        val = format!("gramps://{class}/handle/{}", entry.handle);
                    }
                }
                let kind = StyledTextTagType::STYLE_TYPE
                    .iter()
                    .find(|(code, _)| *code == tagtype.value())
                    .map(|(_, kind)| *kind);
                match kind {
                    None => None,
                    Some(StyleKind::Bool) => Some(StyleValue::Bool(!val.is_empty())),
                    Some(StyleKind::Str) => Some(StyleValue::Str(val)),
                    Some(StyleKind::Int) => match py_int(&val) {
                        Some(n) => Some(StyleValue::Int(n)),
                        None => return Ok(()),
                    },
                }
            }
        };
        self.note_tags
            .push(StyledTextTag::new(tagtype, tagvalue, Vec::new()));
        Ok(())
    }

    fn start_range(&mut self, attrs: &Attrs) -> Res {
        let start = int(attrs.req("start")?)?;
        let end = int(attrs.req("end")?)?;
        self.note_tags
            .last_mut()
            .ok_or_else(|| uncaught("IndexError: list index out of range"))?
            .ranges
            .push((start, end));
        Ok(())
    }

    // ---- dates ----------------------------------------------------------

    /// The date of the innermost object that has one.
    fn date_value(&mut self, fallback_place_name: bool) -> Res<&mut Date> {
        if let Some(o) = self.citation.as_mut() {
            Ok(&mut o.date)
        } else if let Some(o) = self.ord.as_mut() {
            Ok(&mut o.date)
        } else if let Some(o) = self.object.as_mut() {
            Ok(&mut o.date)
        } else if let Some(o) = self.address.as_mut() {
            Ok(&mut o.date)
        } else if let Some(o) = self.name.as_mut() {
            Ok(&mut o.date)
        } else if let Some(o) = self.event.as_mut() {
            Ok(&mut o.date)
        } else if let Some(o) = self.placeref.as_mut() {
            Ok(&mut o.date)
        } else if let Some(o) = self.place_name.as_mut() {
            Ok(&mut o.date)
        } else if fallback_place_name {
            Err(uncaught(
                "AttributeError: 'NoneType' object has no attribute 'get_date_object'",
            ))
        } else {
            Err(uncaught("UnboundLocalError: date_value"))
        }
    }

    fn start_dateval(&mut self, attrs: &Attrs) -> Res {
        let mut bce = 1;
        let mut val = attrs.req("val")?;
        if let Some(rest) = val.strip_prefix('-') {
            bce = -1;
            val = rest;
        }
        let start: Vec<&str> = val.split('-').collect();
        let (year, month, day) = ymd(&start, bce);
        let cal = calendar(attrs)?;
        let modifier = match attrs.get("type") {
            Some("about") => Modifier::About,
            Some("after") => Modifier::After,
            Some("before") => Modifier::Before,
            Some("from") => Modifier::From,
            Some(_) => Modifier::To,
            None => Modifier::None,
        };
        let qual = quality(attrs);
        let dualdated = attrs.get("dualdated") == Some("1");
        let newyear = newyear(attrs);
        let date_value = self.date_value(false)?;
        let result = date_value.set(SetArgs {
            quality: Some(qual),
            modifier: Some(modifier),
            calendar: Some(cal),
            value: Some(DateVal::single(day, month, year, dualdated)),
            text: None,
            newyear,
        });
        if result.is_err() {
            set_date_to_xml_text(date_value, "dateval", attrs);
        }
        Ok(())
    }

    fn start_compound_date(&mut self, attrs: &Attrs, mode: Modifier) -> Res {
        let parse = |text: &str| {
            let (bce, text) = match text.strip_prefix('-') {
                Some(rest) => (-1, rest),
                None => (1, text),
            };
            let parts: Vec<&str> = text.split('-').collect();
            ymd(&parts, bce)
        };
        let (year, month, day) = parse(attrs.req("start")?);
        let (rng_year, rng_month, rng_day) = parse(attrs.req("stop")?);
        let cal = calendar(attrs)?;
        let qual = quality(attrs);
        let dualdated = attrs.get("dualdated") == Some("1");
        let newyear = newyear(attrs);
        let date_value = self.date_value(false)?;
        let result = date_value.set(SetArgs {
            quality: Some(qual),
            modifier: Some(mode),
            calendar: Some(cal),
            value: Some(DateVal::compound(
                day, month, year, dualdated, rng_day, rng_month, rng_year, dualdated,
            )),
            text: None,
            newyear,
        });
        if result.is_err() {
            let element = if mode == Modifier::Span {
                "datespan"
            } else {
                "daterange"
            };
            set_date_to_xml_text(date_value, element, attrs);
        }
        Ok(())
    }

    fn start_datestr(&mut self, attrs: &Attrs) -> Res {
        let val = attrs.req("val")?.to_owned();
        self.date_value(true)?.set_as_text(val);
        Ok(())
    }

    // ---- repairs --------------------------------------------------------

    /// `fix_not_instantiated`: every object the file refers to but does not hold becomes an "Unknown" object, with a note that explains it.
    fn fix_not_instantiated(&mut self) -> Res {
        let mut uninstantiated: Vec<(String, &'static str)> = Vec::new();
        for (orig_handle, targets) in &self.import_handles {
            for (target, entry) in targets {
                if !entry.instantiated {
                    uninstantiated.push((orig_handle.clone(), target));
                }
            }
        }
        if uninstantiated.is_empty() {
            return Ok(());
        }
        let mut expl_note = create_explanation_note(self.db)?;
        self.db.commit_note(
            &mut expl_note,
            &mut self.trans,
            Some(saga_db::clock::time()),
        );
        self.info.expl_note = expl_note.gramps_id.clone().unwrap_or_default();
        let expl_handle = expl_note.handle.clone().unwrap_or_default();
        for (orig_handle, target) in uninstantiated {
            let class_arg = Attrs::one("handle", &orig_handle);
            let mut args = UnknownArgs::default();
            let obj = match target {
                "person" => {
                    self.start_person(&class_arg)?;
                    UnknownObject::Person(self.person.take().unwrap_or_default())
                }
                "family" => {
                    self.start_family(&class_arg)?;
                    UnknownObject::Family(self.family.take().unwrap_or_default())
                }
                "event" => {
                    self.start_event(&class_arg)?;
                    UnknownObject::Event(self.event.take().unwrap_or_default())
                }
                "place" => {
                    self.start_placeobj(&class_arg)?;
                    UnknownObject::Place(self.placeobj.take().unwrap_or_default())
                }
                "source" => {
                    self.start_source(&class_arg)?;
                    UnknownObject::Source(self.source.take().unwrap_or_default())
                }
                "citation" => {
                    let source_handle = create_id();
                    self.start_citation(&class_arg)?;
                    let citation = self.citation.take().unwrap_or_default();
                    self.start_source(&Attrs::one("handle", &source_handle))?;
                    args.source = self.source.take();
                    UnknownObject::Citation(citation)
                }
                "repository" => {
                    self.start_repo(&class_arg)?;
                    UnknownObject::Repository(self.repo.take().unwrap_or_default())
                }
                "media" => {
                    self.start_media(&class_arg)?;
                    UnknownObject::Media(self.object.take().unwrap_or_default())
                }
                "note" => {
                    self.start_note(&class_arg)?;
                    UnknownObject::Note(self.note.take().unwrap_or_default())
                }
                _ => {
                    self.start_tag(&class_arg)?;
                    UnknownObject::Tag(self.tag.take().unwrap_or_default())
                }
            };
            // The stop handlers Gramps passes as `commit_func` store the object with its own change time.
            let mut commit = |db: &mut DbGeneric,
                              trans: &mut DbTxn,
                              obj: &mut UnknownObject,
                              _time: f64| match obj {
                UnknownObject::Person(o) => {
                    let c = o.change as f64;
                    db.commit_person(o, trans, Some(c));
                }
                UnknownObject::Family(o) => {
                    let c = o.change as f64;
                    db.commit_family(o, trans, Some(c));
                }
                UnknownObject::Event(o) => {
                    let c = o.change as f64;
                    db.commit_event(o, trans, Some(c));
                }
                UnknownObject::Place(o) => {
                    if o.name.value.is_empty() {
                        o.name.value = o.title.clone();
                    }
                    let c = o.change as f64;
                    db.commit_place(o, trans, Some(c));
                }
                UnknownObject::Source(o) => {
                    let c = o.change as f64;
                    db.commit_source(o, trans, Some(c));
                }
                UnknownObject::Citation(o) => {
                    let c = o.change as f64;
                    db.commit_citation(o, trans, Some(c));
                }
                UnknownObject::Repository(o) => {
                    let c = o.change as f64;
                    db.commit_repository(o, trans, Some(c));
                }
                UnknownObject::Media(o) => {
                    let c = o.change as f64;
                    db.commit_media(o, trans, Some(c));
                }
                UnknownObject::Note(o) => {
                    let c = o.change as f64;
                    db.commit_note(o, trans, Some(c));
                }
                UnknownObject::Tag(o) => {
                    let c = o.change as f64;
                    db.commit_tag(o, trans, Some(c));
                }
            };
            let objs = make_unknown(
                self.db,
                &mut self.trans,
                obj,
                &expl_handle,
                &mut commit,
                args,
            )?;
            for obj in objs {
                if let Some(key) = ObjKey::from_class_name(obj.class_name()) {
                    self.info.add_unknown(key);
                }
            }
        }
        Ok(())
    }

    /// `fix_families`: add the links from people to the families that name them as father, mother or child.
    fn fix_families(&mut self) -> Res {
        let families: Vec<String> = self
            .import_handles
            .values()
            .filter_map(|t| t.get("family").map(|e| e.handle.clone()))
            .collect();
        for family_handle in families {
            let family = self.db.get_family_from_handle(&family_handle)?;
            let fid = family.gramps_id.clone().unwrap_or_default();
            for (parent, role) in [
                (family.father_handle.clone(), "father"),
                (family.mother_handle.clone(), "mother"),
            ] {
                let Some(parent) = parent.filter(|h| !h.is_empty()) else {
                    continue;
                };
                let mut person = self.db.get_person_from_handle(&parent)?;
                if !person.family_list.contains(&family_handle) {
                    person.add_family_handle(family_handle.clone());
                    self.db.commit_person(&mut person, &mut self.trans, None);
                    let template = if role == "father" {
                        "Error: family '%(family)s' father '%(father)s' does not refer back to the family. Reference added."
                    } else {
                        "Error: family '%(family)s' mother '%(mother)s' does not refer back to the family. Reference added."
                    };
                    let pid = person.gramps_id.clone().unwrap_or_default();
                    // Gramps formats the message before translating it.
                    let txt = tr(&subst(template, &[("family", &fid), (role, &pid)]));
                    self.info.data_families.push_str(&txt);
                    self.info.data_families.push('\n');
                }
            }
            for child_ref in &family.child_ref_list {
                let Some(child_handle) = child_ref.r#ref.as_deref() else {
                    continue;
                };
                let mut child = self.db.get_person_from_handle(child_handle)?;
                if !child.parent_family_list.contains(&family_handle) {
                    child.add_parent_family_handle(family_handle.clone());
                    self.db.commit_person(&mut child, &mut self.trans, None);
                    let cid = child.gramps_id.clone().unwrap_or_default();
                    let txt = tr(&subst(
                        "Error: family '%(family)s' child '%(child)s' does not refer back to the family. Reference added.",
                        &[("family", &fid), ("child", &cid)],
                    ));
                    self.info.data_families.push_str(&txt);
                    self.info.data_families.push('\n');
                }
            }
        }
        Ok(())
    }
}

fn fail_to_error(f: Fail) -> ImportError {
    match f {
        Fail::Key(k) => ImportError::Uncaught(format!("KeyError: '{k}'")),
        Fail::Err(e) => e,
    }
}

/// `version_str_to_tup(sversion, 3)`.
fn version_str_to_tup(sversion: &str) -> (i64, i64, i64) {
    let parts: Option<Vec<i64>> = sversion.split('.').map(py_int).collect();
    match parts {
        Some(mut v) => {
            v.resize(v.len().max(3), 0);
            (v[0], v[1], v[2])
        }
        None => (0, 0, 0),
    }
}

/// Year, month and day of the parts of an ISO date, 0 for what does not read as a number.
fn ymd(parts: &[&str], bce: i64) -> (i64, i64, i64) {
    let n = |i: usize| parts.get(i).and_then(|p| py_int(p)).unwrap_or(0);
    (n(0) * bce, n(1), n(2))
}

fn calendar(attrs: &Attrs) -> Res<Calendar> {
    match attrs.get("cformat") {
        None => Ok(Calendar::Gregorian),
        Some(name) => Calendar::ALL
            .iter()
            .copied()
            .find(|c| c.name() == name)
            .ok_or_else(|| uncaught(format!("ValueError: '{name}' is not in list"))),
    }
}

fn quality(attrs: &Attrs) -> Quality {
    match attrs.get("quality") {
        Some("estimated") => Quality::Estimated,
        Some("calculated") => Quality::Calculated,
        _ => Quality::None,
    }
}

fn newyear(attrs: &Attrs) -> NewYear {
    match attrs.get("newyear") {
        None => NewYear::Jan1,
        Some(v) if isdigit(v) => NewYear::from_code(py_int(v).unwrap_or(0)),
        Some(v) => Date::newyear_to_code(v),
    }
}

/// `_set_date_to_xml_text`: an invalid date keeps the XML element as its text.
fn set_date_to_xml_text(date_value: &mut Date, element: &str, attrs: &Attrs) {
    let xml = format!(
        "<{element} {}/>",
        attrs
            .0
            .iter()
            .map(|(k, v)| format!("{k}=\"{}\"", escape(v, &[('"', "&quot;")])))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let _ = date_value.set(SetArgs {
        modifier: Some(Modifier::TextOnly),
        text: Some(xml),
        ..SetArgs::default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_read_as_gramps_does() {
        assert_eq!(version_str_to_tup("1.7.2"), (1, 7, 2));
        assert_eq!(version_str_to_tup("1.7"), (1, 7, 0));
        assert_eq!(version_str_to_tup("1.x"), (0, 0, 0));
        assert_eq!(version_str_to_tup("1.2.3.4"), (1, 2, 3));
    }
}
