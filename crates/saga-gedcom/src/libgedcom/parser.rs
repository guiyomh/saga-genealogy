//! Port of `GedcomParser` of gramps/plugins/lib/libgedcom.py: its construction, the parsing loop and the helpers every record uses.
//!
//! The handlers of the records live in the sibling modules (`indi`, `fam`, `source`, `media`, `header`, `misc`), each an `impl GedcomParser` block; the parse tables are in [`super::dispatch`].

use std::collections::{HashMap, HashSet};
use std::path::Path;

use indexmap::IndexMap;
use saga_db::dbconst::ObjKey;
use saga_db::libplaceimport::PlaceImport;
use saga_db::unknown::{UnknownArgs, UnknownObject, create_explanation_note, make_unknown};
use saga_db::updatecallback::UpdateCallback;
use saga_db::user::User;
use saga_db::{DbError, DbGeneric, DbTxn};
use saga_model::baseobj::Equivalence;
use saga_model::family::Family;
use saga_model::location::Location;
use saga_model::locationbase::LocationBase;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::sagatype::SagaType;
use saga_model::secondaryobj::SecondaryObject;
use saga_model::src::Source;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
use saga_model::tableobj::TableObject;
use saga_model::tag::Tag;

use super::dispatch::{Tbl, lookup};
use super::lexer::{GedData, GedLine, Lexer};
use super::privacy::says_private;
use super::readers::{Reader, ReaderKind, ljust_cut};
use super::stageone::{GedcomError, GedcomStageOne};
use super::state::{CurrentState, IdFinder, IdMapper, Obj, PlaceParser};
use super::tables::*;
use crate::displayplace::PlaceDisplay;
use crate::tr;

/// What stops the parse: a `GedcomError`, or a database error.
#[derive(Debug, Clone, PartialEq)]
pub enum ParseError {
    Gedcom(GedcomError),
    Db(DbError),
    /// The user cancelled the import (Saga): the transaction rolls back as on an error.
    Cancelled,
}

impl From<GedcomError> for ParseError {
    fn from(err: GedcomError) -> Self {
        ParseError::Gedcom(err)
    }
}

impl From<DbError> for ParseError {
    fn from(err: DbError) -> Self {
        ParseError::Db(err)
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::Gedcom(e) => write!(f, "{e}"),
            ParseError::Db(e) => write!(f, "{e}"),
            ParseError::Cancelled => f.write_str("import cancelled"),
        }
    }
}

impl std::error::Error for ParseError {}

/// The result of a handler.
pub type PResult<T = ()> = Result<T, ParseError>;

/// A handler of a parse table: `func(line, state)`, for a parser of the tree borrowed for `'db`.
pub type Handler<'db> = fn(&mut GedcomParser<'db>, &mut GedLine, &mut CurrentState) -> PResult;

/// What `user.info` receives at the end of the import: the summary and the messages.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportReport {
    pub message: String,
    pub errors: String,
}

/// The messages of the import: `GedcomParser.errors` and `number_of_errors`.
#[derive(Debug, Clone, Default)]
pub struct Msgs {
    pub errors: Vec<String>,
    pub number_of_errors: i64,
    /// Saga: some of those in the note of the record read are about something private (`Lexer::private_lines`).
    pub(crate) has_private: bool,
}

impl Msgs {
    /// `__add_msg(problem)`, without line or state.
    pub fn add(&mut self, problem: &str) {
        if !problem.is_empty() {
            self.number_of_errors += 1;
        }
        self.errors.push(format!("{problem}\n"));
    }
}

/// `__find_from_handle`: the handle of a Gramps ID in `table`, created when missing.
pub fn find_from_handle(saga_id: &str, table: &mut IndexMap<String, String>) -> String {
    match table.get(saga_id) {
        Some(intid) if !intid.is_empty() => intid.clone(),
        _ => {
            let intid = saga_db::id::create_id();
            table.insert(saga_id.to_owned(), intid.clone());
            intid
        }
    }
}

/// `GedcomParser`.
pub struct GedcomParser<'db> {
    pub dbase: &'db mut DbGeneric,
    pub trans: DbTxn,
    pub msgs: Msgs,
    pub import_researcher: bool,
    pub emapper: IdFinder,
    pub famc_map: IndexMap<String, Vec<String>>,
    pub fams_map: IndexMap<String, Vec<String>>,
    pub place_parser: super::state::Shared<PlaceParser>,
    pub inline_srcs: IndexMap<String, String>,
    pub media_map: IndexMap<String, String>,
    pub note_type_map: IndexMap<String, i32>,
    pub genby: String,
    pub genvers: String,
    pub subm: String,
    pub use_def_src: bool,
    pub def_src: Option<Source>,
    pub default_tag: Option<Tag>,
    pub dir_path: String,
    pub is_ftw: bool,
    pub addr_is_detail: bool,
    /// The current line, which a handler may change before backing up (`__person_resi`).
    pub groups: Option<GedLine>,
    pub want_parse_warnings: bool,
    pub pid_map: IdMapper,
    pub fid_map: IdMapper,
    pub sid_map: IdMapper,
    pub oid_map: IdMapper,
    pub rid_map: IdMapper,
    pub nid_map: IdMapper,
    /// The records already read, by kind and number in the file ([`Self::record_id`]).
    pub records_read: HashSet<(ObjKey, String)>,
    pub gid2id: IndexMap<String, String>,
    pub oid2id: IndexMap<String, String>,
    pub sid2id: IndexMap<String, String>,
    pub lid2id: IndexMap<String, String>,
    pub fid2id: IndexMap<String, String>,
    pub rid2id: IndexMap<String, String>,
    pub nid2id: IndexMap<String, String>,
    pub repo2id: IndexMap<String, String>,
    pub place_import: PlaceImport,
    pub place_names: IndexMap<String, Vec<String>>,
    pub lexer: Lexer,
    pub filename: String,
    pub backoff: bool,
    pub geddir: String,
    pub error_count: i64,
    pub attrs: Vec<String>,
    pub gedattr: IndexMap<String, i32>,
    pub pd: PlaceDisplay,
    pub explanation: Option<Note>,
    pub missing_references: i64,
    pub report: Option<ImportReport>,
    /// What `user.warn` received, title then text.
    pub warnings: Vec<(String, String)>,
    /// Saga: read the witnesses Gramps drops (`witnesses.rs`). `false` behaves as Gramps.
    pub witnesses: bool,
    /// Saga: read the words of its own exports (`own.rs`). `false` behaves as Gramps.
    pub own_tags: bool,
    /// Saga: the lines that are about something private, by their numbers: the note that keeps one is private.
    pub(crate) private_lines: HashSet<usize>,
    /// Saga: what the citation just read says of itself for its event only.
    pub event_marks: Vec<saga_model::attribute::Attribute>,
    /// Saga: the texts of sources already read, by type, privacy and text: one that several citations have comes back as one note.
    pub texts: HashMap<(String, bool, String), String>,
    /// Saga: the witnesses of a family, resolved once every record is read.
    pub family_witnesses: Vec<super::witnesses::FamilyWitness>,
    /// `UpdateCallback.__init__(self, user.callback)`, then `set_total(stage_one.get_line_count())`: one step per line read.
    pub progress: UpdateCallback<'static>,
}

/// `os.path.basename(filename)`.
pub fn basename(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// `os.path.dirname(filename)`.
pub fn dirname(path: &str) -> String {
    saga_model::path::dirname(path).to_owned()
}

impl<'db> GedcomParser<'db> {
    /// `GedcomParser(dbase, ifile, filename, user, stage_one, default_source, default_tag_format)`. The tag format is already expanded by `time.strftime`.
    pub fn new(
        dbase: &'db mut DbGeneric,
        data: &[u8],
        filename: &str,
        stage_one: &GedcomStageOne,
        default_source: bool,
        default_tag_name: Option<&str>,
    ) -> Result<Self, ParseError> {
        let import_researcher = [
            ObjKey::Person,
            ObjKey::Family,
            ObjKey::Event,
            ObjKey::Place,
            ObjKey::Source,
            ObjKey::Citation,
            ObjKey::Media,
            ObjKey::Repository,
            ObjKey::Note,
        ]
        .iter()
        .map(|key| dbase.get_number_of(*key))
        .sum::<usize>()
            == 0;
        let mut event_ids = Vec::new();
        for event in dbase.iter_events() {
            event_ids.push(event?.saga_id.unwrap_or_default());
        }
        let emapper = IdFinder::new(event_ids, dbase.id_prefix(ObjKey::Event));
        let def_src = default_source.then(|| {
            let mut src = Source::new();
            let fname = basename(filename);
            let fname = fname.rsplit('\\').next().unwrap_or("").to_owned();
            src.set_title(tr("Import from GEDCOM (%s)").replacen("%s", &fname, 1));
            src
        });
        let default_tag = match default_tag_name {
            Some(name) => Some(match dbase.get_tag_from_name(name)? {
                Some(tag) => tag,
                None => {
                    let mut tag = Tag::new();
                    tag.set_name(name);
                    tag
                }
            }),
            None => None,
        };
        let mut place_names: IndexMap<String, Vec<String>> = IndexMap::new();
        for row in dbase.iter_raw_data(ObjKey::Place) {
            let (handle, val) = row?;
            let title = val
                .get("title")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_owned();
            place_names.entry(title).or_default().push(handle.clone());
        }
        let enc = stage_one.get_encoding();
        let reader = Reader::new(ReaderKind::for_encoding(&enc), data);
        let fullpath = std::path::PathBuf::from(saga_db::file::abspath(filename));
        let geddir = fullpath
            .parent()
            .map(saga_model::path::text)
            .unwrap_or_default();
        let attrs = PERSONALCONSTANTATTRIBUTES
            .iter()
            .map(|(_, v)| (*v).to_owned())
            .collect();
        let gedattr = PERSONALCONSTANTATTRIBUTES
            .iter()
            .map(|(k, v)| ((*v).to_owned(), *k))
            .collect();
        Ok(GedcomParser {
            dbase,
            trans: DbTxn::new(&tr("GEDCOM import"), true),
            msgs: Msgs::default(),
            import_researcher,
            emapper,
            famc_map: stage_one.get_famc_map().clone(),
            fams_map: stage_one.get_fams_map().clone(),
            place_parser: super::state::shared(PlaceParser::new(None)),
            inline_srcs: IndexMap::new(),
            media_map: IndexMap::new(),
            note_type_map: IndexMap::new(),
            genby: String::new(),
            genvers: String::new(),
            subm: String::new(),
            use_def_src: default_source,
            def_src,
            default_tag,
            dir_path: dirname(filename),
            is_ftw: false,
            addr_is_detail: false,
            groups: None,
            want_parse_warnings: true,
            pid_map: IdMapper::new(ObjKey::Person),
            fid_map: IdMapper::new(ObjKey::Family),
            sid_map: IdMapper::new(ObjKey::Source),
            oid_map: IdMapper::new(ObjKey::Media),
            rid_map: IdMapper::new(ObjKey::Repository),
            nid_map: IdMapper::new(ObjKey::Note),
            records_read: HashSet::new(),
            gid2id: IndexMap::new(),
            oid2id: IndexMap::new(),
            sid2id: IndexMap::new(),
            lid2id: IndexMap::new(),
            fid2id: IndexMap::new(),
            rid2id: IndexMap::new(),
            nid2id: IndexMap::new(),
            repo2id: IndexMap::new(),
            place_import: PlaceImport::new(),
            place_names,
            lexer: Lexer::new(reader),
            filename: filename.to_owned(),
            backoff: false,
            geddir,
            error_count: 0,
            attrs,
            gedattr,
            pd: PlaceDisplay::default(),
            explanation: None,
            missing_references: 0,
            report: None,
            warnings: Vec::new(),
            witnesses: false,
            own_tags: false,
            private_lines: HashSet::new(),
            event_marks: Vec::new(),
            texts: HashMap::new(),
            family_witnesses: Vec::new(),
            progress: {
                let mut progress = UpdateCallback::default();
                progress.set_total(stage_one.get_line_count() as f64);
                progress
            },
        })
    }

    /// `self.pid_map[gid]`.
    pub fn pid(&mut self, gid: &str) -> PResult<String> {
        Ok(self.pid_map.get(self.dbase, gid)?)
    }
    /// `self.fid_map[gid]`.
    pub fn fid(&mut self, gid: &str) -> PResult<String> {
        Ok(self.fid_map.get(self.dbase, gid)?)
    }
    /// `self.sid_map[gid]`.
    pub fn sid(&mut self, gid: &str) -> PResult<String> {
        Ok(self.sid_map.get(self.dbase, gid)?)
    }
    /// `self.oid_map[gid]`.
    pub fn oid(&mut self, gid: &str) -> PResult<String> {
        Ok(self.oid_map.get(self.dbase, gid)?)
    }
    /// `self.rid_map[gid]`.
    pub fn rid(&mut self, gid: &str) -> PResult<String> {
        Ok(self.rid_map.get(self.dbase, gid)?)
    }
    /// `self.nid_map[gid]`.
    pub fn nid(&mut self, gid: &str) -> PResult<String> {
        Ok(self.nid_map.get(self.dbase, gid)?)
    }

    /// The ID of the record that `line` begins, a new one when an earlier record of the same kind has the same number in the file: reading both into one object would lose the first.
    pub fn record_id(&mut self, line: &GedLine, key: ObjKey) -> PResult<String> {
        let xref = IdMapper::clean(&line.token_text);
        let map = match key {
            ObjKey::Person => &mut self.pid_map,
            ObjKey::Family => &mut self.fid_map,
            ObjKey::Source => &mut self.sid_map,
            ObjKey::Media => &mut self.oid_map,
            ObjKey::Repository => &mut self.rid_map,
            _ => &mut self.nid_map,
        };
        if xref.is_empty() || self.records_read.insert((key, xref.clone())) {
            return Ok(map.get(self.dbase, &line.token_text)?);
        }
        let id = map.another(self.dbase, &xref)?;
        self.add_msg(
            &format!("Number @{xref}@ used twice, read as {id}"),
            Some(line),
            None,
        );
        Ok(id)
    }

    /// `parse_gedcom_file`.
    /// The `user` of `GedcomParser(dbase, ifile, filename, user, …)`, who gets the progress and may cancel.
    pub fn set_user(&mut self, user: Box<dyn User>) {
        let total = self.progress.total;
        self.progress = UpdateCallback::new(user);
        self.progress.set_total(total);
    }

    pub fn parse_gedcom_file(&mut self) -> PResult {
        self.parse_header_head()?;
        self.want_parse_warnings = false;
        self.want_parse_warnings = true;
        if self.use_def_src
            && let Some(mut src) = self.def_src.take()
        {
            self.dbase.add_source(&mut src, &mut self.trans, true)?;
            self.def_src = Some(src);
        }
        if let Some(mut tag) = self.default_tag.take() {
            if tag.handle.is_none() {
                self.dbase.add_tag(&mut tag, &mut self.trans);
            }
            self.default_tag = Some(tag);
        }
        self.parse_header()?;
        self.parse_record()?;
        self.parse_trailer()?;
        self.resolve_family_witnesses()?;
        let inline: Vec<(String, String)> = self
            .inline_srcs
            .iter()
            .map(|(t, h)| (t.clone(), h.clone()))
            .collect();
        for (title, handle) in inline {
            let mut src = Source::new();
            src.set_handle(Some(handle));
            src.set_title(title);
            self.dbase.add_source(&mut src, &mut self.trans, true)?;
        }
        self.place_import
            .generate_hierarchy(self.dbase, &mut self.trans)?;
        self.check_xref()?;
        let message = if self.msgs.number_of_errors == 0 {
            tr("GEDCOM import report: No errors detected")
        } else {
            tr("GEDCOM import report: %s errors detected").replacen(
                "%s",
                &self.msgs.number_of_errors.to_string(),
                1,
            )
        };
        self.report = Some(ImportReport {
            message,
            errors: self.msgs.errors.concat(),
        });
        Ok(())
    }

    /// `__find_person_handle`.
    pub fn find_person_handle(&mut self, saga_id: &str) -> String {
        find_from_handle(saga_id, &mut self.gid2id)
    }
    /// `__find_family_handle`.
    pub fn find_family_handle(&mut self, saga_id: &str) -> String {
        find_from_handle(saga_id, &mut self.fid2id)
    }
    /// `__find_media_handle`.
    pub fn find_media_handle(&mut self, saga_id: &str) -> String {
        find_from_handle(saga_id, &mut self.oid2id)
    }
    /// `__find_note_handle`.
    pub fn find_note_handle(&mut self, saga_id: &str) -> String {
        find_from_handle(saga_id, &mut self.nid2id)
    }

    /// `__find_or_create_person`.
    pub fn find_or_create_person(&mut self, saga_id: &str) -> PResult<Person> {
        let intid = self.gid2id.get(saga_id).cloned().unwrap_or_default();
        if self.dbase.has_person_handle(&intid) {
            return Ok(self.dbase.get_person_from_handle(&intid)?);
        }
        let mut person = Person::new();
        let intid = find_from_handle(saga_id, &mut self.gid2id);
        person.set_handle(Some(intid));
        person.set_saga_id(Some(saga_id.to_owned()));
        Ok(person)
    }

    /// `__find_or_create_family`. The child counter Gramps adds to the object (`_child_ref_count = 0`) is the caller's.
    pub fn find_or_create_family(&mut self, saga_id: &str) -> PResult<Family> {
        let intid = self.fid2id.get(saga_id).cloned().unwrap_or_default();
        if self.dbase.has_family_handle(&intid) {
            return Ok(self.dbase.get_family_from_handle(&intid)?);
        }
        let mut family = Family::new();
        let intid = find_from_handle(saga_id, &mut self.fid2id);
        family.set_handle(Some(intid));
        family.set_saga_id(Some(saga_id.to_owned()));
        Ok(family)
    }

    /// `__find_or_create_media`.
    pub fn find_or_create_media(&mut self, saga_id: &str) -> PResult<Media> {
        let intid = self.oid2id.get(saga_id).cloned().unwrap_or_default();
        if self.dbase.has_media_handle(&intid) {
            return Ok(self.dbase.get_media_from_handle(&intid)?);
        }
        let mut obj = Media::new();
        let intid = find_from_handle(saga_id, &mut self.oid2id);
        obj.set_handle(Some(intid));
        obj.set_saga_id(Some(saga_id.to_owned()));
        Ok(obj)
    }

    /// `__find_or_create_source`.
    pub fn find_or_create_source(&mut self, saga_id: &str) -> PResult<Source> {
        let intid = self.sid2id.get(saga_id).cloned().unwrap_or_default();
        if self.dbase.has_source_handle(&intid) {
            return Ok(self.dbase.get_source_from_handle(&intid)?);
        }
        let mut obj = Source::new();
        let intid = find_from_handle(saga_id, &mut self.sid2id);
        obj.set_handle(Some(intid));
        obj.set_saga_id(Some(saga_id.to_owned()));
        Ok(obj)
    }

    /// `__find_or_create_repository`.
    pub fn find_or_create_repository(&mut self, saga_id: &str) -> PResult<Repository> {
        let intid = self.rid2id.get(saga_id).cloned().unwrap_or_default();
        if self.dbase.has_repository_handle(&intid) {
            return Ok(self.dbase.get_repository_from_handle(&intid)?);
        }
        let mut repository = Repository::new();
        let intid = find_from_handle(saga_id, &mut self.rid2id);
        repository.set_handle(Some(intid));
        repository.set_saga_id(Some(saga_id.to_owned()));
        Ok(repository)
    }

    /// `__find_or_create_note`.
    pub fn find_or_create_note(&mut self, saga_id: &str) -> PResult<Note> {
        let (saga_id, need_commit) = if saga_id.is_empty() {
            (self.dbase.find_next_note_saga_id()?, true)
        } else {
            (saga_id.to_owned(), false)
        };
        let intid = self.nid2id.get(&saga_id).cloned().unwrap_or_default();
        let mut note = if self.dbase.has_note_handle(&intid) {
            self.dbase.get_note_from_handle(&intid)?
        } else {
            let mut note = Note::new("");
            let intid = find_from_handle(&saga_id, &mut self.nid2id);
            note.set_handle(Some(intid));
            note.set_saga_id(Some(saga_id.clone()));
            note
        };
        if need_commit {
            self.dbase.add_note(&mut note, &mut self.trans, true)?;
        }
        Ok(note)
    }

    /// `__loc_is_empty`.
    pub fn loc_is_empty(location: Option<&Location>) -> bool {
        match location {
            None => true,
            Some(loc) => *loc == Location::new() || loc.is_empty(),
        }
    }

    /// `__find_place`: an existing place with the title, the first location and the enclosing places. Gramps compares the list of enclosing places to `None` for an LDS place, which never matches.
    /// Saga: `private`, when given, is the privacy that the place must have.
    pub fn find_place(
        &self,
        title: &str,
        location: Option<&Location>,
        placeref_list: Option<&[saga_model::placeref::PlaceRef]>,
        private: Option<bool>,
    ) -> PResult<Option<Place>> {
        let handles = self.place_names.get(title).cloned().unwrap_or_default();
        for place_handle in handles {
            let place = self.dbase.get_place_from_handle(&place_handle)?;
            if place.get_title() == title {
                let first = Self::get_first_loc(&place);
                let both_empty = Self::loc_is_empty(location) && Self::loc_is_empty(first.as_ref());
                let identical = !Self::loc_is_empty(location)
                    && !Self::loc_is_empty(first.as_ref())
                    && first
                        .as_ref()
                        .zip(location)
                        .is_some_and(|(f, l)| f.is_equivalent(l) == Equivalence::Identical);
                if private.is_some_and(|private| private != place.private) {
                    continue;
                }
                if (both_empty || identical)
                    && Self::same_placerefs(place.get_placeref_list(), placeref_list)
                {
                    return Ok(Some(place));
                }
            }
        }
        Ok(None)
    }

    /// `place.get_placeref_list() == placeref_list`. `PlaceRef` has no `__eq__`, so Python compares the references by identity: a place read from the database never shares one, and only two empty lists are equal.
    fn same_placerefs(
        list: &[saga_model::placeref::PlaceRef],
        other: Option<&[saga_model::placeref::PlaceRef]>,
    ) -> bool {
        other.is_some_and(|other| list.is_empty() && other.is_empty())
    }

    /// `__get_first_loc`.
    pub fn get_first_loc(place: &Place) -> Option<Location> {
        place.get_alternate_locations().first().cloned()
    }

    /// `__add_place`: store the place of a sub-state, or merge it into an existing one, and point the event at it.
    pub fn add_place(
        &mut self,
        event: &mut saga_model::event::Event,
        sub_state: &CurrentState,
    ) -> PResult {
        let Some(sub_place) = sub_state.place.clone() else {
            return Ok(());
        };
        let (title, first, placerefs) = {
            let p = sub_place.borrow();
            (
                p.get_title().to_owned(),
                Self::get_first_loc(&p),
                p.get_placeref_list().to_vec(),
            )
        };
        let pf = sub_state
            .pf
            .clone()
            .unwrap_or_else(|| self.place_parser.clone());
        // The place made from a private address says as much as the address. It is not that of the same address said publicly, whose notes and location anyone may read.
        {
            let mut place = sub_place.borrow_mut();
            place.private |= event.private && place.place_type.string() == tr("Address");
        }
        let private = Some(sub_place.borrow().private);
        match self.find_place(&title, first.as_ref(), Some(&placerefs), private)? {
            None => {
                let mut place = sub_place.borrow().clone();
                let place_title = self.pd.display(&*self.dbase, Some(&place), None, None)?;
                let location =
                    pf.borrow()
                        .load_place(&mut self.place_import, &mut place, &place_title);
                self.dbase.add_place(&mut place, &mut self.trans, true)?;
                let handle = place.handle.clone().unwrap_or_default();
                if let Some(location) = location {
                    self.place_import.store_location(location, handle.clone());
                }
                self.place_names
                    .entry(place.get_title().to_owned())
                    .or_default()
                    .push(handle.clone());
                event.place = handle;
                *sub_place.borrow_mut() = place;
            }
            Some(mut place) => {
                let acquisition = sub_place.borrow().clone();
                place.merge(&acquisition);
                let place_title = self.pd.display(&*self.dbase, Some(&place), None, None)?;
                let location =
                    pf.borrow()
                        .load_place(&mut self.place_import, &mut place, &place_title);
                self.dbase.commit_place(&mut place, &mut self.trans, None);
                let handle = place.handle.clone().unwrap_or_default();
                if let Some(location) = location {
                    self.place_import.store_location(location, handle.clone());
                }
                event.place = handle;
            }
        }
        Ok(())
    }

    /// `__find_file`: `(found, path)` of a media file, looked for where the GEDCOM file is and in the media directory.
    pub fn find_file(&self, fullname: &str, altpath: &str) -> (bool, String) {
        crate::mediafile::find_file(self.dbase, fullname, altpath)
    }

    /// `__get_next_line`: the next line, or the same one again after a backup.
    pub fn get_next_line(&mut self) -> PResult<GedLine> {
        if !self.backoff {
            let Self { lexer, msgs, .. } = self;
            self.groups = lexer.readline(&mut |m: &str| msgs.add(m));
            self.progress.update(None);
            if self.progress.cancelled() {
                return Err(ParseError::Cancelled);
            }
            if self.groups.is_none() {
                self.backoff = false;
                let msg = tr("Your GEDCOM file is corrupted. It appears to have been truncated.");
                self.msgs.add(&msg);
                return Err(GedcomError(msg).into());
            }
        }
        self.backoff = false;
        Ok(self.groups.clone().unwrap_or_else(|| unreachable!()))
    }

    /// `__chk_subordinate`: the one subordinate line with `token`, the others reported. A line that says it is private is kept in `state.private`, for the caller to take.
    pub fn chk_subordinate(
        &mut self,
        level: i64,
        state: &mut CurrentState,
        token: i32,
    ) -> PResult<Option<GedLine>> {
        let mut skips = 0;
        let mut got_line = None;
        loop {
            let line = self.get_next_line()?;
            if self.level_is_finished(&line, level) {
                if skips != 0 {
                    self.add_msg("", None, None);
                }
                return Ok(got_line);
            }
            if line.token == token {
                got_line = Some(line);
            } else if says_private(&line) {
                state.private = true;
            } else if let Some(details) = state.own.details.clone()
                && self.own_detail(&line, &details, state)?
            {
            } else {
                self.add_msg(
                    &tr("Line ignored as not understood"),
                    Some(&line),
                    Some(state),
                );
                skips += 1;
            }
        }
    }

    /// `__undefined`.
    pub fn undefined(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.not_recognized(line, state)
    }

    /// `__ignore`.
    pub fn ignore(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        if line.token == TOKEN_UNKNOWN {
            self.add_msg(
                &tr("Line ignored as not understood"),
                Some(line),
                Some(state),
            );
        } else {
            self.add_msg(
                &tr("Tag recognized but not supported"),
                Some(line),
                Some(state),
            );
        }
        self.skip_subordinate_levels(line.level + 1, state)
    }

    /// `__not_recognized`.
    pub fn not_recognized(&mut self, line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.add_msg(
            &tr("Line ignored as not understood"),
            Some(line),
            Some(state),
        );
        self.skip_subordinate_levels(line.level + 1, state)
    }

    /// `__skip_record`.
    pub fn skip_record(&mut self, _line: &mut GedLine, state: &mut CurrentState) -> PResult {
        self.skip_subordinate_levels(2, state)
    }

    /// `__skip_subordinate_levels`.
    pub fn skip_subordinate_levels(&mut self, level: i64, state: &mut CurrentState) -> PResult {
        let mut skips = 0;
        loop {
            let line = self.get_next_line()?;
            if self.level_is_finished(&line, level) {
                if skips != 0 {
                    self.add_msg("", None, None);
                }
                return Ok(());
            }
            self.add_msg(&tr("Skipped subordinate line"), Some(&line), Some(state));
            skips += 1;
        }
    }

    /// `__level_is_finished`.
    pub fn level_is_finished(&mut self, text: &GedLine, level: i64) -> bool {
        let done = text.level < level;
        if done {
            self.backup();
        }
        done
    }

    /// `__add_msg`.
    pub fn add_msg(
        &mut self,
        problem: &str,
        line: Option<&GedLine>,
        state: Option<&mut CurrentState>,
    ) {
        if !problem.is_empty() {
            self.msgs.number_of_errors += 1;
        }
        let is_private = line.is_some_and(|line| self.private_lines.contains(&line.line));
        // What goes to the report only does not make the note private.
        self.msgs.has_private |= state.is_some() && is_private;
        let message = match line {
            Some(line) => {
                let prob_width = 66;
                let problem = ljust_cut(problem, prob_width);
                let text = line
                    .data
                    .to_str()
                    .replace('\n', &format!("{:<width$}", "\n", width = prob_width + 22));
                format!(
                    "{problem}   Line {:>5}: {} {} {text}\n",
                    line.line, line.level, line.token_text
                )
            }
            None => format!("{problem}\n"),
        };
        if let Some(state) = state {
            state.msg += &message;
        }
        self.msgs.errors.push(message);
    }

    /// `__check_msgs`: a note with the messages of a record, attached to `obj` if there is one.
    pub fn check_msgs(
        &mut self,
        record_name: &str,
        state: &CurrentState,
        obj: Option<&Obj>,
    ) -> PResult {
        if state.msg.is_empty() {
            return Ok(());
        }
        let message = format!(
            "{}{record_name}:\n\n{}",
            tr("Records not imported into "),
            state.msg
        );
        let mut new_note = Note::new("");
        let tag = StyledTextTag::new(
            StyledTextTagType::from_value(StyledTextTagType::FONTFACE),
            Some(StyleValue::Str("Monospace".to_owned())),
            vec![(0, message.chars().count() as i64)],
        );
        new_note.set_styledtext(StyledText::new(message, vec![tag]));
        new_note.set_handle(Some(saga_db::id::create_id()));
        let saga_id = self.nid("")?;
        new_note.set_saga_id(Some(saga_id));
        new_note.set_type(NoteType::from_tuple(Some((
            NoteType::CUSTOM,
            Some(&tr("GEDCOM import")),
        ))));
        new_note.private = self.msgs.has_private;
        self.dbase.add_note(&mut new_note, &mut self.trans, true)?;
        if let Some(obj) = obj {
            obj.add_note(new_note.handle.as_deref().unwrap_or(""));
        }
        Ok(())
    }

    /// `_backup`.
    pub fn backup(&mut self) {
        self.backoff = true;
    }

    /// `__parse_level`: call the handler of each line of the level, `default` for the tokens the table lacks.
    pub fn parse_level(
        &mut self,
        state: &mut CurrentState,
        map: Tbl,
        default: Handler<'db>,
    ) -> PResult {
        let mut last = TOKEN_UNKNOWN;
        loop {
            let mut line = self.get_next_line()?;
            if line.level < state.level {
                self.backoff = true;
                return Ok(());
            }
            if says_private(&line) && self.mark_private(&line, last, map, state)? {
                continue;
            }
            if self.own_line(&line, last, map, state)? {
                continue;
            }
            last = line.token;
            let func = lookup(map, line.token).unwrap_or(default);
            func(self, &mut line, state)?;
        }
    }

    /// `__parse_trailer`.
    pub fn parse_trailer(&mut self) -> PResult {
        let mut line = self.get_next_line()?;
        if line.token != TOKEN_TRLR {
            let mut state = CurrentState::new(0);
            self.not_recognized(&mut line, &mut state)?;
            self.check_msgs(&tr("TRLR (trailer)"), &state, None)?;
        }
        Ok(())
    }

    /// `__parse_record`: the level 0 records.
    pub fn parse_record(&mut self) -> PResult {
        loop {
            self.msgs.has_private = false;
            let mut line = self.get_next_line()?;
            let key = line.data.text().to_owned();
            if line.token == TOKEN_TRLR {
                self.backup();
                break;
            }
            if line.token == TOKEN_UNKNOWN {
                let mut state = CurrentState::new(0);
                self.add_msg(&tr("Unknown tag"), Some(&line), Some(&mut state));
                self.skip_subordinate_levels(1, &mut state)?;
                self.check_msgs(&tr("Top Level"), &state, None)?;
            } else if key == "FAM" || key == "FAMILY" {
                self.parse_fam(&line)?;
            } else if key == "INDI" || key == "INDIVIDUAL" {
                self.parse_indi(&line)?;
            } else if key == "OBJE" || key == "OBJECT" {
                self.parse_obje(&line)?;
            } else if key == "REPO" || key == "REPOSITORY" {
                self.parse_repo(&line)?;
            } else if key == "SUBM" || key == "SUBMITTER" {
                self.parse_submitter(&line)?;
            } else if key == "SUBN" {
                let mut state = CurrentState::new(1);
                self.parse_submission(&line, &mut state)?;
                self.check_msgs(&tr("Top Level"), &state, None)?;
            } else if [TOKEN_SUBM, TOKEN_SUBN, TOKEN_IGNORE].contains(&line.token) {
                let mut state = CurrentState::new(0);
                self.skip_subordinate_levels(1, &mut state)?;
                self.check_msgs(&tr("Top Level"), &state, None)?;
            } else if key == "SOUR" || key == "SOURCE" {
                self.parse_source(&line, 1)?;
            } else if key.starts_with("SOUR ") || key.starts_with("SOURCE ") {
                let sid = self.sid(&key)?;
                let mut source = self.find_or_create_source(&sid)?;
                source.set_title(key.chars().skip(5).collect());
                self.dbase.commit_source(&mut source, &mut self.trans, None);
            } else if key.chars().take(4).collect::<String>() == "NOTE" {
                line.data = GedData::Str(key.chars().skip(5).collect());
                self.parse_inline_note(&line, 1)?;
            } else {
                let mut state = CurrentState::new(0);
                self.not_recognized(&mut line, &mut state)?;
                self.check_msgs(&tr("Top Level"), &state, None)?;
            }
        }
        Ok(())
    }

    /// `__check_xref`: create the objects referenced but missing, and fix the family links that do not point back.
    pub fn check_xref(&mut self) -> PResult {
        let explanation = create_explanation_note(self.dbase)?;
        let expl_handle = explanation.handle.clone().unwrap_or_default();
        self.explanation = Some(explanation);
        self.missing_references = 0;
        for (msg, key) in [
            ("INDI", ObjKey::Person),
            ("FAM", ObjKey::Family),
            ("SOUR", ObjKey::Source),
            ("OBJE", ObjKey::Media),
            ("REPO", ObjKey::Repository),
            ("NOTE", ObjKey::Note),
        ] {
            let map: Vec<(String, String)> = match key {
                ObjKey::Person => &self.pid_map,
                ObjKey::Family => &self.fid_map,
                ObjKey::Source => &self.sid_map,
                ObjKey::Media => &self.oid_map,
                ObjKey::Repository => &self.rid_map,
                _ => &self.nid_map,
            }
            .map()
            .iter()
            .map(|(a, b)| (a.clone(), b.clone()))
            .collect();
            for (input_id, saga_id) in map {
                if self.dbase.has_saga_id(key, &saga_id) {
                    continue;
                }
                let obj = match key {
                    ObjKey::Person => {
                        find_from_handle(&saga_id, &mut self.gid2id);
                        UnknownObject::Person(self.find_or_create_person(&saga_id)?)
                    }
                    ObjKey::Family => {
                        find_from_handle(&saga_id, &mut self.fid2id);
                        UnknownObject::Family(self.find_or_create_family(&saga_id)?)
                    }
                    ObjKey::Source => {
                        find_from_handle(&saga_id, &mut self.sid2id);
                        UnknownObject::Source(self.find_or_create_source(&saga_id)?)
                    }
                    ObjKey::Media => {
                        find_from_handle(&saga_id, &mut self.oid2id);
                        UnknownObject::Media(self.find_or_create_media(&saga_id)?)
                    }
                    ObjKey::Repository => {
                        find_from_handle(&saga_id, &mut self.rid2id);
                        UnknownObject::Repository(self.find_or_create_repository(&saga_id)?)
                    }
                    _ => {
                        find_from_handle(&saga_id, &mut self.nid2id);
                        UnknownObject::Note(self.find_or_create_note(&saga_id)?)
                    }
                };
                let mut commit =
                    |db: &mut DbGeneric, trans: &mut DbTxn, obj: &mut UnknownObject, time: f64| {
                        commit_unknown(db, trans, obj, time);
                    };
                make_unknown(
                    self.dbase,
                    &mut self.trans,
                    obj,
                    &expl_handle,
                    &mut commit,
                    UnknownArgs::default(),
                )?;
                self.missing_references += 1;
                let text = if msg == "FAM" {
                    tr(
                        "Error: %(msg)s  '%(saga_id)s' (input as @%(xref)s@) not in input GEDCOM. Record synthesised",
                    )
                } else {
                    tr(
                        "Error: %(msg)s '%(saga_id)s' (input as @%(xref)s@) not in input GEDCOM. Record with typifying attribute 'Unknown' created",
                    )
                };
                let text = text
                    .replace("%(msg)s", msg)
                    .replace("%(saga_id)s", &saga_id)
                    .replace("%(xref)s", &input_id);
                self.add_msg(&text, None, None);
            }
        }

        let input_fid = |fid_map: &IdMapper, saga_id: &str| -> String {
            fid_map
                .map()
                .iter()
                .find(|(_, v)| *v == saga_id)
                .map_or_else(|| "None".to_owned(), |(k, _)| k.clone())
        };
        let pids: Vec<(String, String)> = self
            .pid_map
            .map()
            .iter()
            .map(|(a, b)| (a.clone(), b.clone()))
            .collect();
        for (input_id, saga_id) in &pids {
            let person_handle = find_from_handle(saga_id, &mut self.gid2id);
            let mut person = self.dbase.get_person_from_handle(&person_handle)?;
            for family_handle in person.get_family_handle_list().clone() {
                let family = self.dbase.get_family_from_handle(&family_handle)?;
                if family.get_father_handle().map(String::as_str) != Some(person_handle.as_str())
                    && family.get_mother_handle().map(String::as_str)
                        != Some(person_handle.as_str())
                {
                    person.remove_family_handle(&family_handle);
                    self.dbase.commit_person(&mut person, &mut self.trans, None);
                    let fam_gid = family.saga_id.clone().unwrap_or_default();
                    let text = tr("Error: family '%(family)s' (input as @%(orig_family)s@) person %(person)s (input as %(orig_person)s) is not a member of the referenced family. Family reference removed from person")
                        .replace("%(family)s", &fam_gid)
                        .replace("%(orig_family)s", &input_fid(&self.fid_map, &fam_gid))
                        .replace("%(person)s", person.saga_id.as_deref().unwrap_or(""))
                        .replace("%(orig_person)s", input_id);
                    self.add_msg(&text, None, None);
                }
            }
        }

        let input_pid = |pid_map: &IdMapper, saga_id: &str| -> String {
            pid_map
                .map()
                .iter()
                .find(|(_, v)| *v == saga_id)
                .map_or_else(|| "None".to_owned(), |(k, _)| k.clone())
        };
        let fids: Vec<(String, String)> = self
            .fid_map
            .map()
            .iter()
            .map(|(a, b)| (a.clone(), b.clone()))
            .collect();
        for (input_id, saga_id) in &fids {
            let family_handle = find_from_handle(saga_id, &mut self.fid2id);
            let family = self.dbase.get_family_from_handle(&family_handle)?;
            let fam_gid = family.saga_id.clone().unwrap_or_default();
            for (parent_handle, role) in [
                (family.get_father_handle().cloned(), "father"),
                (family.get_mother_handle().cloned(), "mother"),
            ] {
                let Some(parent_handle) = parent_handle.filter(|h| !h.is_empty()) else {
                    continue;
                };
                let mut parent = self.dbase.get_person_from_handle(&parent_handle)?;
                if !parent.get_family_handle_list().contains(&family_handle) {
                    parent.add_family_handle(family_handle.clone());
                    self.dbase.commit_person(&mut parent, &mut self.trans, None);
                    let parent_gid = parent.saga_id.clone().unwrap_or_default();
                    let text = format!(
                        "Error: family '{fam_gid}' (input as @{input_id}@) {role} '{parent_gid}' (input as '{}') does not refer back to the family. Reference added.",
                        input_pid(&self.pid_map, &parent_gid)
                    );
                    self.add_msg(&text, None, None);
                }
            }
            for child_ref in family.get_child_ref_list() {
                let child_handle = child_ref.r#ref.clone().unwrap_or_default();
                let mut child = self.dbase.get_person_from_handle(&child_handle)?;
                if !child
                    .get_parent_family_handle_list()
                    .contains(&family_handle)
                {
                    child.add_parent_family_handle(family_handle.clone());
                    self.dbase.commit_person(&mut child, &mut self.trans, None);
                    let child_gid = child.saga_id.clone().unwrap_or_default();
                    let text = format!(
                        "Error: family '{fam_gid}' (input as @{input_id}@) child '{child_gid}' (input as '{}') does not refer back to the family. Reference added.",
                        input_pid(&self.pid_map, &child_gid)
                    );
                    self.add_msg(&text, None, None);
                }
            }
        }

        if self.missing_references != 0 {
            let mut explanation = self.explanation.take().unwrap_or_else(|| Note::new(""));
            self.dbase.commit_note(
                &mut explanation,
                &mut self.trans,
                Some(saga_db::clock::time()),
            );
            let txt = tr("\nThe imported file was not self-contained.\nTo correct for that, %(new)d objects were created and\ntheir typifying attribute was set to 'Unknown'.\nWhere possible these 'Unknown' objects are \nreferenced by note %(unknown)s.\n")
                .replace("%(new)d", &self.missing_references.to_string())
                .replace("%(unknown)s", explanation.saga_id.as_deref().unwrap_or(""));
            self.explanation = Some(explanation);
            self.add_msg(&txt, None, None);
            self.msgs.number_of_errors -= 1;
        }
        Ok(())
    }

    /// `__merge_address`: merge a free-form address into the structured one; the title it makes.
    pub fn merge_address<L: LocationBase>(
        &mut self,
        free_form_address: &str,
        addr: &mut L,
        line: &GedLine,
        state: &mut CurrentState,
    ) -> String {
        let free_form_address = free_form_address.replace('\n', ", ");
        if addr.get_street().is_empty()
            && addr.get_locality().is_empty()
            && addr.get_city().is_empty()
            && addr.get_state().is_empty()
            && addr.get_postal_code().is_empty()
        {
            addr.set_street(free_form_address.clone());
            return free_form_address;
        }
        let strip = |s: &str| -> String {
            s.trim_matches(|c: char| c == ',' || " \t\n\r\x0b\x0c".contains(c))
                .to_owned()
        };
        let mut str_list: Vec<String> = Vec::new();
        for func in [
            addr.get_street(),
            addr.get_locality(),
            addr.get_city(),
            addr.get_state(),
            addr.get_postal_code(),
            addr.get_country(),
        ] {
            str_list.extend(func.split('\n').map(strip));
        }
        for elmn in free_form_address.split(',') {
            if !str_list.contains(&strip(elmn)) {
                let msg = tr("ADDR element ignored '%s'").replacen("%s", elmn, 1);
                self.add_msg(&msg, Some(line), Some(state));
            }
        }
        let mut title = String::new();
        for elmn in &str_list {
            if !elmn.is_empty() {
                if !title.is_empty() {
                    title += ", ";
                }
                title += elmn;
            }
        }
        title
    }

    /// `__parse_submitter`.
    pub fn parse_submitter(&mut self, line: &GedLine) -> PResult {
        use saga_model::addressbase::AddressBase;
        use saga_model::refbase::RefBase;
        let researcher = super::state::shared(saga_model::researcher::Researcher::new());
        let repo = super::state::shared(Repository::new());
        let mut state = CurrentState::new(1);
        state.res = Some(researcher.clone());
        state.repo = Some(repo.clone());
        self.parse_level(&mut state, Tbl::SubmParseTbl, Self::undefined)?;
        let res = state.res.clone().unwrap_or(researcher);
        if line.token_text == self.subm && self.import_researcher {
            self.dbase.set_researcher(&res.borrow());
        }
        let localized_submitter = tr("(Submitter):");
        let res_name = res.borrow().get_name().to_owned();
        let submitter_name = if res_name.is_empty() {
            format!("SUBM {localized_submitter} @{}@", line.token_text)
        } else {
            format!(
                "SUBM {localized_submitter} (@{}@) {res_name}",
                line.token_text
            )
        };
        if self.use_def_src {
            let rid = self.rid("")?;
            {
                let mut r = repo.borrow_mut();
                r.set_name(submitter_name.clone());
                r.set_handle(Some(saga_db::id::create_id()));
                r.set_saga_id(Some(rid));
                let res = res.borrow();
                let mut addr = saga_model::address::Address::new();
                addr.set_street(res.get_street().to_owned());
                addr.set_locality(res.get_locality().to_owned());
                addr.set_city(res.get_city().to_owned());
                addr.set_state(res.get_state().to_owned());
                addr.set_country(res.get_country().to_owned());
                addr.set_postal_code(res.get_postal_code().to_owned());
                addr.set_county(res.get_county().to_owned());
                addr.set_phone(res.get_phone().to_owned());
                r.add_address(addr);
                r.set_type(saga_model::repotype::RepositoryType::from_tuple(Some((
                    saga_model::repotype::RepositoryType::CUSTOM,
                    Some(&tr("GEDCOM data")),
                ))));
            }
            self.check_msgs(
                &submitter_name,
                &state,
                Some(&Obj::Repository(repo.clone())),
            )?;
            let change = repo.borrow().change;
            let mut r = repo.borrow().clone();
            self.dbase
                .commit_repository(&mut r, &mut self.trans, Some(change as f64));
            let mut repo_ref = saga_model::reporef::RepoRef::new();
            repo_ref.set_reference_handle(r.handle.clone());
            repo_ref.set_media_type(saga_model::srcmediatype::SourceMediaType::from_tuple(Some(
                (saga_model::srcmediatype::SourceMediaType::UNKNOWN, Some("")),
            )));
            if let Some(mut src) = self.def_src.take() {
                src.add_repo_reference(repo_ref);
                self.dbase.commit_source(&mut src, &mut self.trans, None);
                self.def_src = Some(src);
            }
        } else {
            self.check_msgs(&submitter_name, &state, None)?;
        }
        Ok(())
    }
}

/// The `commit_func` of `__check_xref`: `commit_<class>(obj, trans, time)`.
fn commit_unknown(db: &mut DbGeneric, trans: &mut DbTxn, obj: &mut UnknownObject, time: f64) {
    match obj {
        UnknownObject::Person(o) => db.commit_person(o, trans, Some(time)),
        UnknownObject::Family(o) => db.commit_family(o, trans, Some(time)),
        UnknownObject::Event(o) => db.commit_event(o, trans, Some(time)),
        UnknownObject::Place(o) => db.commit_place(o, trans, Some(time)),
        UnknownObject::Source(o) => db.commit_source(o, trans, Some(time)),
        UnknownObject::Citation(o) => db.commit_citation(o, trans, Some(time)),
        UnknownObject::Repository(o) => db.commit_repository(o, trans, Some(time)),
        UnknownObject::Media(o) => db.commit_media(o, trans, Some(time)),
        UnknownObject::Note(o) => db.commit_note(o, trans, Some(time)),
        UnknownObject::Tag(o) => db.commit_tag(o, trans, Some(time)),
    }
}
