//! Port of gramps/plugins/tool/check.py
//!
//! "Check and Repair Database": `CheckIntegrity` runs its passes in one transaction, which Undo takes back (that of `Check.__init__` is a batch), and `build_report` writes what it fixed. [`check`] is the tool run from the command line (`cli=1`): it returns what Gramps prints. The progress meter, the report window and the dialog that asks what to do with a missing media file are left to the interface; from the command line Gramps only lists missing media files (`bad_photo`), and so does Saga.
//!
//! Gramps walks several Python sets (`invalid_*_references`, the deduplicated parent family list), in an order that changes from run to run; Saga walks them in sorted order (`port/notes.md`, M6). Kept from Gramps: the quirks listed in `port/notes.md`, M6 (a stale family handle in one broken-link entry, items skipped while a list shrinks under its loop, every note committed by `check_note_links`, the duplicate spouse report that lists the broken parent links, the tag line written twice).

use saga_model::person::Gender;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use indexmap::IndexMap;
use saga_db::dbconst::ObjKey;
use saga_db::file::{FileEnv, create_checksum, find_file, media_path_full};
use saga_db::id::create_id;
use saga_db::unknown::{UnknownArgs, UnknownObject, make_unknown};
use saga_db::{DbError, clock, generic::DbGeneric};
use saga_db::{DbObject, DbTxn};
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
use saga_model::tableobj::TableObject;
use saga_model::tag::Tag;

use super::{ToolError, tr};
use crate::display_name::displayer;
use crate::utils_db::family_name;

fn ngettext(singular: &str, plural: &str, n: usize) -> String {
    let text = saga_i18n::glocale().ngettext(singular, plural, n as i64);
    let msgid = if n == 1 { singular } else { plural };
    let text = if msgid.contains("Gramps") {
        saga_i18n::saga_words(msgid, &text)
    } else {
        text
    };
    text.replace("{quantity}", &n.to_string())
}

/// `strip_dict`: the control characters `fix_ctrlchars_in_notes` turns into spaces (all below 32 except tab, line feed and carriage return).
fn is_stripped(c: char) -> bool {
    let code = c as u32;
    code < 9 || (11..13).contains(&code) || (14..32).contains(&code)
}

/// The object, or `None` for Gramps' `HandleError`.
fn found<T>(result: Result<T, DbError>) -> Result<Option<T>, ToolError> {
    match result {
        Ok(obj) => Ok(Some(obj)),
        Err(DbError::Handle(_)) => Ok(None),
        Err(err) => Err(err.into()),
    }
}

fn commit<T: DbObject>(db: &mut DbGeneric, trans: &mut DbTxn, obj: &mut T) {
    db.commit(obj, trans, None);
}

/// `class_<x>` and `commit_<x>` of `CheckIntegrity`: an "Unknown" object is added with a new Gramps ID.
fn add_unknown(
    db: &mut DbGeneric,
    trans: &mut DbTxn,
    obj: &mut UnknownObject,
) -> Result<(), DbError> {
    match obj {
        UnknownObject::Person(o) => db.add(o, trans, true).map(drop),
        UnknownObject::Family(o) => db.add(o, trans, true).map(drop),
        UnknownObject::Event(o) => db.add(o, trans, true).map(drop),
        UnknownObject::Place(o) => db.add(o, trans, true).map(drop),
        UnknownObject::Source(o) => db.add(o, trans, true).map(drop),
        UnknownObject::Citation(o) => db.add(o, trans, true).map(drop),
        UnknownObject::Repository(o) => db.add(o, trans, true).map(drop),
        UnknownObject::Media(o) => db.add(o, trans, true).map(drop),
        UnknownObject::Note(o) => db.add(o, trans, true).map(drop),
        UnknownObject::Tag(o) => {
            db.add_tag(o, trans);
            Ok(())
        }
    }
}

fn unknown_of(class: &str, handle: &str) -> UnknownObject {
    let handle = Some(handle.to_owned());
    macro_rules! new {
        ($ty:ty, $variant:ident) => {{
            let mut o = <$ty>::default();
            o.set_handle(handle);
            UnknownObject::$variant(o)
        }};
    }
    match class {
        "Person" => new!(Person, Person),
        "Family" => new!(Family, Family),
        "Event" => new!(Event, Event),
        "Place" => new!(Place, Place),
        "Source" => new!(Source, Source),
        "Citation" => new!(Citation, Citation),
        "Repository" => new!(Repository, Repository),
        "Media" => new!(Media, Media),
        "Note" => new!(Note, Note),
        _ => new!(Tag, Tag),
    }
}

/// The verifications of the tree, as the window lists them: a Saga addition, Gramps only names what it fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Verification {
    FamilyLinks,
    SpousesTwice,
    ParentsSwapped,
    EmptyFamilies,
    EmptyRecords,
    SameIds,
    BirthsAndDeaths,
    EventRoles,
    NameFormats,
    MissingRecords,
    NoteLinks,
    PlaceNames,
    ControlCharacters,
    MissingFiles,
}

/// What is wrong with a record. A family is named by its people and its ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The family names a father or a mother that does not exist: the link goes.
    ParentMissing,
    /// The person is a parent of the family, which their record does not say: it is added there.
    ParentUnaware(String),
    /// The family names a child that does not exist: the link goes.
    ChildMissing,
    /// The person is a child and a parent of the family: they are no longer its child.
    ChildIsParent(String),
    /// The person is a child of the family, which their record does not say: it is added there.
    ChildUnaware(String),
    /// The family lists a child several times: once is enough.
    ChildTwice,
    /// The record of the person lists their parents' family several times.
    ParentsTwice,
    /// The record of the person names a family, as child or as parent, that does not exist.
    FamilyMissing,
    /// The record of the person names a family that does not know them, as child or as parent.
    FamilyUnaware(String),
    /// The record of the person lists the family of a couple several times.
    CoupleTwice(String),
    ParentsSwapped,
    EmptyFamily,
    EmptyRecord,
    /// An earlier record has this ID; the new one.
    SameId(String),
    /// The birth is stored as an event of this type.
    BirthType(String),
    /// The death is stored as an event of this type.
    DeathType(String),
    /// A role of the user bears the name of a role of Saga.
    RoleTwice,
    NameFormat,
    /// The record refers to one of this table that does not exist.
    RecordMissing(ObjKey),
    NoteLink,
    PlaceNames,
    ControlCharacters,
    /// The file of the media is not there. Nothing is changed.
    FileMissing,
}

impl Problem {
    pub fn verification(&self) -> Verification {
        match self {
            Problem::ParentMissing
            | Problem::ParentUnaware(_)
            | Problem::ChildMissing
            | Problem::ChildIsParent(_)
            | Problem::ChildUnaware(_)
            | Problem::ChildTwice
            | Problem::ParentsTwice
            | Problem::FamilyMissing
            | Problem::FamilyUnaware(_) => Verification::FamilyLinks,
            Problem::CoupleTwice(_) => Verification::SpousesTwice,
            Problem::ParentsSwapped => Verification::ParentsSwapped,
            Problem::EmptyFamily => Verification::EmptyFamilies,
            Problem::EmptyRecord => Verification::EmptyRecords,
            Problem::SameId(_) => Verification::SameIds,
            Problem::BirthType(_) | Problem::DeathType(_) => Verification::BirthsAndDeaths,
            Problem::RoleTwice => Verification::EventRoles,
            Problem::NameFormat => Verification::NameFormats,
            Problem::RecordMissing(_) => Verification::MissingRecords,
            Problem::NoteLink => Verification::NoteLinks,
            Problem::PlaceNames => Verification::PlaceNames,
            Problem::ControlCharacters => Verification::ControlCharacters,
            Problem::FileMissing => Verification::MissingFiles,
        }
    }
}

/// A problem, with the record that has it as it was before the correction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub problem: Problem,
    /// The record: its table and handle; `None` for an event role, which is no record.
    pub record: Option<(ObjKey, Handle)>,
    /// The name of a person, the title of a source, the first words of a note…; may be empty.
    pub name: String,
    pub saga_id: String,
}

/// What [`verify`] found, or what [`repair`] corrected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub findings: Vec<Finding>,
    /// The table of the references does not say what the records say: it is to be made again, no record is wrong.
    pub bad_reference_map: bool,
    /// What Gramps prints.
    pub text: String,
}

/// A folder only this user can read, removed with what it holds.
struct PrivateDir(PathBuf);

impl PrivateDir {
    fn new() -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!("saga-verify-{}", create_id()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&path)?;
        }
        // Elsewhere, the temporary folder is already the user's own.
        #[cfg(not(unix))]
        std::fs::create_dir(&path)?;
        Ok(PrivateDir(path))
    }
}

impl Drop for PrivateDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What `CheckIntegrity` found and fixed.
pub struct CheckIntegrity<'a> {
    db: &'a mut DbGeneric,
    trans: DbTxn,
    env: FileEnv,
    /// The file of the tree, from which the media are looked for.
    save_path: Option<String>,
    /// Whether this is only a verification, on a copy of the tree.
    verifying: bool,
    /// Whether to do what Gramps does and that corrects nothing: store the notes without a problem again, make an "Unknown" object for an empty reference, remove the "Unknown" family of an ordinance to make it again.
    as_gramps: bool,
    pub findings: Vec<Finding>,
    pub bad_photo: Vec<Handle>,
    pub replaced_photo: Vec<Handle>,
    pub removed_photo: Vec<Handle>,
    pub empty_family: Vec<String>,
    pub broken_links: Vec<(Handle, Handle)>,
    pub duplicate_links: Vec<(Handle, Handle)>,
    pub broken_parent_links: Vec<(Handle, Handle)>,
    pub fam_rel: Vec<Handle>,
    pub invalid_events: BTreeSet<Handle>,
    pub invalid_birth_events: BTreeSet<Handle>,
    pub invalid_death_events: BTreeSet<Handle>,
    pub invalid_person_references: BTreeSet<Handle>,
    pub invalid_family_references: BTreeSet<Handle>,
    pub invalid_place_references: BTreeSet<Handle>,
    pub invalid_source_references: BTreeSet<Handle>,
    pub invalid_citation_references: BTreeSet<Handle>,
    pub invalid_repo_references: BTreeSet<Handle>,
    pub invalid_media_references: BTreeSet<Handle>,
    pub invalid_note_references: BTreeSet<Handle>,
    pub invalid_tag_references: BTreeSet<Handle>,
    /// Never filled, as in Gramps.
    pub invalid_dates: Vec<Handle>,
    pub removed_name_format: Vec<Handle>,
    pub empty_objects: IndexMap<&'static str, Vec<Handle>>,
    pub replaced_sourceref: Vec<Handle>,
    pub place_errors: usize,
    pub duplicated_saga_ids: usize,
    pub bad_backlinks: usize,
    pub bad_note_links: usize,
    pub duplicated_event_role_names: usize,
    pub duplicated_event_role_references: usize,
    explanation: Note,
}

/// `Check.__init__` from the command line: nothing for a read-only tree; otherwise the passes, the reference map rebuilt when backlinks were wrong, the rebuild signals, and what Gramps prints (the report, or that no error was found).
pub fn check(db: &mut DbGeneric, env: FileEnv) -> Result<Option<String>, ToolError> {
    Ok(run(db, env, true)?.map(|checked| checked.text))
}

/// [`check`] from the window, once the user has seen what [`verify`] found: the same passes, but for what Gramps does and that corrects nothing (`CheckIntegrity::as_gramps`; `port/notes.md`, M9). An error rolls the transaction back.
pub fn repair(db: &mut DbGeneric, env: FileEnv) -> Result<Option<Checked>, ToolError> {
    run(db, env, false)
}

fn run(db: &mut DbGeneric, env: FileEnv, as_gramps: bool) -> Result<Option<Checked>, ToolError> {
    if db.readonly {
        return Ok(None);
    }
    // Not a batch, unlike Gramps: a batch keeps no record of what it changed, and Undo would then offer to take the repair back and change nothing.
    let trans = db.transaction_begin(&tr("Check Integrity"), false);
    let mut checker = CheckIntegrity::new(db, trans, env);
    checker.as_gramps = as_gramps;
    if let Err(err) = checker.passes() {
        // `DbTxn.__exit__` aborts the transaction on an exception.
        checker.db.transaction_abort(&mut checker.trans);
        return Err(err);
    }
    let mut trans = std::mem::replace(&mut checker.trans, DbTxn::new("", true));
    checker.db.transaction_commit(&mut trans)?;
    if checker.bad_backlinks > 0 {
        checker.db.reindex_reference_map()?;
    }
    checker.db.request_rebuild();
    checker.checked().map(Some)
}

/// What [`repair`] would correct, without a change to the tree: the passes correct as they look, one after the other, so they run on a copy of the tree, which is then thrown away. A Saga addition; a read-only tree can be verified too.
pub fn verify(db: &mut DbGeneric, env: FileEnv) -> Result<Checked, ToolError> {
    let dir = PrivateDir::new()
        .map_err(|error| DbError::Storage(saga_db::StorageError::Io(error.to_string())))?;
    let path = dir.0.join("copy.saga");
    db.save_copy(&path, "", None)?;
    let mut copy = DbGeneric::load(&path, false)?;
    let trans = copy.transaction_begin("", true);
    let mut checker = CheckIntegrity::new(&mut copy, trans, env);
    checker.save_path = file_of(db);
    checker.verifying = true;
    checker.as_gramps = false;
    let result = checker.passes().and_then(|()| checker.checked());
    // The transaction was not committed: closing drops it.
    let _ = copy.close();
    result
}

fn file_of(db: &DbGeneric) -> Option<String> {
    db.get_save_path().map(|p| p.to_string_lossy().into_owned())
}

impl<'a> CheckIntegrity<'a> {
    /// `CheckIntegrity.__init__`: the explanation note gets its handle now, its Gramps ID when it is added.
    pub fn new(db: &'a mut DbGeneric, trans: DbTxn, env: FileEnv) -> Self {
        let text = tr("Objects referenced by this note were referenced but missing so that is why they have been created when you ran Check and Repair on %s.")
            .replacen("%s", &clock::strftime_x_x(), 1);
        let mut explanation = Note::new(&text);
        explanation.set_handle(Some(create_id()));
        CheckIntegrity {
            save_path: file_of(db),
            db,
            trans,
            env,
            verifying: false,
            as_gramps: true,
            findings: Vec::new(),
            bad_photo: Vec::new(),
            replaced_photo: Vec::new(),
            removed_photo: Vec::new(),
            empty_family: Vec::new(),
            broken_links: Vec::new(),
            duplicate_links: Vec::new(),
            broken_parent_links: Vec::new(),
            fam_rel: Vec::new(),
            invalid_events: BTreeSet::new(),
            invalid_birth_events: BTreeSet::new(),
            invalid_death_events: BTreeSet::new(),
            invalid_person_references: BTreeSet::new(),
            invalid_family_references: BTreeSet::new(),
            invalid_place_references: BTreeSet::new(),
            invalid_source_references: BTreeSet::new(),
            invalid_citation_references: BTreeSet::new(),
            invalid_repo_references: BTreeSet::new(),
            invalid_media_references: BTreeSet::new(),
            invalid_note_references: BTreeSet::new(),
            invalid_tag_references: BTreeSet::new(),
            invalid_dates: Vec::new(),
            removed_name_format: Vec::new(),
            empty_objects: IndexMap::new(),
            replaced_sourceref: Vec::new(),
            place_errors: 0,
            duplicated_saga_ids: 0,
            bad_backlinks: 0,
            bad_note_links: 0,
            duplicated_event_role_names: 0,
            duplicated_event_role_references: 0,
            explanation,
        }
    }

    /// The passes of `Check.__init__`, in the transaction.
    fn passes(&mut self) -> Result<(), ToolError> {
        self.cleanup_empty_objects()?;
        self.fix_encoding();
        self.fix_alt_place_names()?;
        self.fix_ctrlchars_in_notes()?;
        self.cleanup_missing_photos()?;
        self.cleanup_deleted_name_formats()?;
        let mut prev_total = None;
        let mut total = 0;
        while prev_total != Some(total) {
            prev_total = Some(total);
            self.check_for_broken_family_links()?;
            self.check_parent_relationships()?;
            self.cleanup_empty_families()?;
            self.cleanup_duplicate_spouses()?;
            total = self.family_errors();
        }
        self.fix_duplicated_sagaid()?;
        self.check_events()?;
        self.check_person_references()?;
        self.check_family_references()?;
        self.check_place_references()?;
        self.check_source_references()?;
        self.check_citation_references()?;
        self.check_media_references()?;
        self.check_repo_references()?;
        self.check_note_references()?;
        self.check_tag_references()?;
        if !self.verifying {
            // No record is wrong for a checksum: nothing to tell.
            self.check_checksum()?;
        }
        self.check_media_sourceref();
        self.check_note_links()?;
        self.check_backlinks()?;
        self.fix_duplicated_event_role_names()
    }

    fn checked(&mut self) -> Result<Checked, ToolError> {
        let (errors, text) = self.build_report()?;
        Ok(Checked {
            findings: std::mem::take(&mut self.findings),
            bad_reference_map: self.bad_backlinks > 0,
            text: if errors == 0 {
                tr("No errors were found: the database has passed internal checks.")
            } else {
                text
            },
        })
    }

    /// Record a problem of this object, before its correction is stored.
    fn note(&mut self, problem: Problem, key: ObjKey, handle: &str) -> Result<(), ToolError> {
        let (name, saga_id) = self.describe(key, handle)?;
        self.findings.push(Finding {
            problem,
            record: Some((key, handle.to_owned())),
            name,
            saga_id,
        });
        Ok(())
    }

    /// The name and the ID of an object, as the user knows it.
    fn describe(&self, key: ObjKey, handle: &str) -> Result<(String, String), ToolError> {
        let words = |text: &str| {
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if text.chars().count() > 80 {
                text.chars().take(80).collect::<String>() + "…"
            } else {
                text
            }
        };
        let (name, id) = match key {
            ObjKey::Person => {
                let o: Person = self.load(handle)?;
                (displayer().display(&o)?, o.saga_id)
            }
            ObjKey::Family => {
                let o: Family = self.load(handle)?;
                // A family with a parent that does not exist has no name.
                let name = family_name(&o, &*self.db, Some("")).unwrap_or_default();
                (name, o.saga_id)
            }
            ObjKey::Event => {
                let o: Event = self.load(handle)?;
                // Whose event it is says more than its description.
                let owner = self
                    .db
                    .find_backlink_handles(handle, Some(&["Person", "Family"]))
                    .into_iter()
                    .find_map(|(class, owner)| {
                        let key = if class == "Person" {
                            ObjKey::Person
                        } else {
                            ObjKey::Family
                        };
                        let (name, _) = self.describe(key, &owner).ok()?;
                        (!name.is_empty()).then_some(name)
                    });
                let name = match owner.unwrap_or_else(|| words(&o.description)) {
                    detail if detail.is_empty() => o.r#type.string(),
                    detail => format!("{}, {detail}", o.r#type.string()),
                };
                (name, o.saga_id)
            }
            ObjKey::Place => {
                let o: Place = self.load(handle)?;
                (o.name.value.clone(), o.saga_id)
            }
            ObjKey::Source => {
                let o: Source = self.load(handle)?;
                (words(&o.title), o.saga_id)
            }
            ObjKey::Citation => {
                let o: Citation = self.load(handle)?;
                (words(&o.page), o.saga_id)
            }
            ObjKey::Repository => {
                let o: Repository = self.load(handle)?;
                (words(&o.name), o.saga_id)
            }
            ObjKey::Media => {
                let o: Media = self.load(handle)?;
                let name = if o.desc.is_empty() { &o.path } else { &o.desc };
                (words(name), o.saga_id)
            }
            ObjKey::Note => {
                let o: Note = self.load(handle)?;
                (words(&o.text.string), o.saga_id)
            }
            ObjKey::Tag => (self.load::<Tag>(handle)?.name.clone(), None),
        };
        Ok((name, id.unwrap_or_default()))
    }

    /// The name of a family in a sentence: its people and its ID.
    fn family_text(&self, handle: &str) -> Result<String, ToolError> {
        let (name, id) = self.describe(ObjKey::Family, handle)?;
        Ok(match (name.is_empty(), id.is_empty()) {
            (true, _) => id,
            (_, true) => name,
            _ => format!("{name} ({id})"),
        })
    }

    fn get<T: DbObject>(&self, handle: &str) -> Result<Option<T>, ToolError> {
        found(self.db.get_from_handle::<T>(handle))
    }

    fn load<T: DbObject>(&self, handle: &str) -> Result<T, ToolError> {
        Ok(self.db.get_from_handle::<T>(handle)?)
    }

    fn handles(&self, key: ObjKey) -> Vec<Handle> {
        self.db.get_handles(key)
    }

    fn explanation_handle(&self) -> String {
        self.explanation.handle().cloned().unwrap_or_default()
    }

    /// `make_unknown` with `class_<x>` and `commit_<x>`.
    fn make_unknown(
        &mut self,
        obj: UnknownObject,
        explanation: &str,
        args: UnknownArgs,
    ) -> Result<Vec<UnknownObject>, ToolError> {
        let mut error = None;
        let mut commit =
            |db: &mut DbGeneric, trans: &mut DbTxn, obj: &mut UnknownObject, _time: f64| {
                if let Err(err) = add_unknown(db, trans, obj) {
                    error.get_or_insert(err);
                }
            };
        let created = make_unknown(
            self.db,
            &mut self.trans,
            obj,
            explanation,
            &mut commit,
            args,
        )?;
        match error {
            Some(err) => Err(err.into()),
            None => Ok(created),
        }
    }

    /// Record that this object refers to one that does not exist.
    fn missing(&mut self, what: ObjKey, key: ObjKey, handle: &str) -> Result<(), ToolError> {
        self.note(Problem::RecordMissing(what), key, handle)
    }

    fn unknown(&mut self, class: &str, handle: &str) -> Result<(), ToolError> {
        let explanation = self.explanation_handle();
        self.make_unknown(
            unknown_of(class, handle),
            &explanation,
            UnknownArgs::default(),
        )?;
        Ok(())
    }

    /// `family_errors`.
    pub fn family_errors(&self) -> usize {
        self.broken_parent_links.len()
            + self.broken_links.len()
            + self.empty_family.len()
            + self.duplicate_links.len()
    }

    /// `cleanup_deleted_name_formats`: names that use a deleted name format go back to the default one; the formats are then dropped from the name displayer, and the tree keeps the displayer's custom formats.
    pub fn cleanup_deleted_name_formats(&mut self) -> Result<(), ToolError> {
        let deleted: Vec<i64> = self
            .db
            .name_formats
            .iter()
            .filter(|f| !f[3].as_bool().unwrap_or(false))
            .filter_map(|f| f[0].as_i64())
            .collect();
        for person_handle in self.handles(ObjKey::Person) {
            let mut person: Person = self.load(&person_handle)?;
            let mut changed = false;
            for name in
                std::iter::once(&mut person.primary_name).chain(person.alternate_names.iter_mut())
            {
                if deleted.contains(&name.sort_as) {
                    name.sort_as = Name::DEF;
                    changed = true;
                }
                if deleted.contains(&name.display_as) {
                    name.display_as = Name::DEF;
                    changed = true;
                }
            }
            if changed {
                self.note(Problem::NameFormat, ObjKey::Person, &person_handle)?;
                commit(self.db, &mut self.trans, &mut person);
                self.removed_name_format.push(person_handle);
            }
        }
        if self.verifying {
            // The name displayer is that of the whole application.
            return Ok(());
        }
        let mut nd = displayer();
        for number in deleted {
            nd.del_name_format(number);
        }
        self.db.name_formats = nd
            .get_name_format(false, true, false)
            .into_iter()
            .map(|(num, name, fmt, act)| serde_json::json!([num, name, fmt, act]))
            .collect();
        Ok(())
    }

    /// `cleanup_duplicate_spouses`.
    pub fn cleanup_duplicate_spouses(&mut self) -> Result<(), ToolError> {
        for handle in self.handles(ObjKey::Person) {
            let mut person: Person = self.load(&handle)?;
            let splist = person.family_list.clone();
            let unique: HashSet<&Handle> = splist.iter().collect();
            if splist.len() != unique.len() {
                let mut new_list: Vec<Handle> = Vec::new();
                for value in splist.iter().collect::<BTreeSet<_>>() {
                    if splist.iter().filter(|h| *h == value).count() > 1 {
                        let family = self.family_text(value)?;
                        self.note(Problem::CoupleTwice(family), ObjKey::Person, &handle)?;
                    }
                }
                for value in splist {
                    if !new_list.contains(&value) {
                        self.duplicate_links.push((handle.clone(), value.clone()));
                        new_list.push(value);
                    }
                }
                person.family_list = new_list;
                commit(self.db, &mut self.trans, &mut person);
            }
        }
        Ok(())
    }

    /// `fix_encoding`: Gramps decodes media paths, descriptions and MIME types stored as bytes; Saga stores them as text, so there is nothing to fix.
    pub fn fix_encoding(&mut self) {}

    /// `fix_ctrlchars_in_notes`.
    pub fn fix_ctrlchars_in_notes(&mut self) -> Result<(), ToolError> {
        for handle in self.handles(ObjKey::Note) {
            let mut note: Note = self.load(&handle)?;
            let old_text = note.text.string.clone();
            let new_text: String = old_text
                .chars()
                .map(|c| if is_stripped(c) { ' ' } else { c })
                .collect();
            if old_text != new_text {
                self.note(Problem::ControlCharacters, ObjKey::Note, &handle)?;
                note.text.string = new_text;
                commit(self.db, &mut self.trans, &mut note);
            }
        }
        Ok(())
    }

    /// `fix_alt_place_names`: drop the empty alternative names, those equal to the name, and repeats.
    pub fn fix_alt_place_names(&mut self) -> Result<(), ToolError> {
        for handle in self.handles(ObjKey::Place) {
            let mut place: Place = self.load(&handle)?;
            let mut fixed = Vec::new();
            let mut fixup = false;
            for name in &place.alt_names {
                if name.value.is_empty() || *name == place.name || fixed.contains(name) {
                    fixup = true;
                    continue;
                }
                fixed.push(name.clone());
            }
            if fixup {
                self.note(Problem::PlaceNames, ObjKey::Place, &handle)?;
                place.alt_names = fixed;
                commit(self.db, &mut self.trans, &mut place);
                self.place_errors += 1;
            }
        }
        Ok(())
    }

    /// `check_for_broken_family_links`.
    pub fn check_for_broken_family_links(&mut self) -> Result<(), ToolError> {
        let fhandle_list = self.handles(ObjKey::Family);
        // Gramps' loop variable, which a later loop reads after it changed (see below).
        let mut family_handle = Handle::new();
        for fh in &fhandle_list {
            family_handle = fh.clone();
            let mut family: Family = self.load(&family_handle)?;
            let mut father_handle = family.father_handle.clone().filter(|h| !h.is_empty());
            let mut mother_handle = family.mother_handle.clone().filter(|h| !h.is_empty());
            let mut father = None;
            let mut mother = None;
            if let Some(h) = father_handle.clone() {
                father = self.get::<Person>(&h)?;
                if father.is_none() {
                    self.note(Problem::ParentMissing, ObjKey::Family, &family_handle)?;
                    family.father_handle = None;
                    commit(self.db, &mut self.trans, &mut family);
                    self.broken_parent_links.push((h, family_handle.clone()));
                    father_handle = None;
                }
            }
            if let Some(h) = mother_handle.clone() {
                mother = self.get::<Person>(&h)?;
                if mother.is_none() {
                    self.note(Problem::ParentMissing, ObjKey::Family, &family_handle)?;
                    family.mother_handle = None;
                    commit(self.db, &mut self.trans, &mut family);
                    self.broken_parent_links.push((h, family_handle.clone()));
                    mother_handle = None;
                }
            }
            if let (Some(h), Some(father)) = (&father_handle, &mut father)
                && !father.family_list.contains(&family_handle)
            {
                self.broken_parent_links
                    .push((h.clone(), family_handle.clone()));
                let text = self.family_text(&family_handle)?;
                self.note(Problem::ParentUnaware(text), ObjKey::Person, h)?;
                father.add_family_handle(family_handle.clone());
                commit(self.db, &mut self.trans, father);
            }
            if let (Some(h), Some(mother)) = (&mother_handle, &mut mother)
                && !mother.family_list.contains(&family_handle)
            {
                self.broken_parent_links
                    .push((h.clone(), family_handle.clone()));
                let text = self.family_text(&family_handle)?;
                self.note(Problem::ParentUnaware(text), ObjKey::Person, h)?;
                mother.add_family_handle(family_handle.clone());
                commit(self.db, &mut self.trans, mother);
            }
            // Gramps walks the list the family had; `remove_child_ref` gives the family a new one.
            for child_ref in family.child_ref_list.clone() {
                let child_handle = child_ref.r#ref.clone().unwrap_or_default();
                match self.get::<Person>(&child_handle)? {
                    None => {
                        self.note(Problem::ChildMissing, ObjKey::Family, &family_handle)?;
                        family.remove_child_ref(&child_ref);
                        commit(self.db, &mut self.trans, &mut family);
                        self.broken_links
                            .push((child_handle, family_handle.clone()));
                    }
                    Some(mut child) => {
                        if Some(&child_handle) == father_handle.as_ref()
                            || Some(&child_handle) == mother_handle.as_ref()
                        {
                            let text = self.family_text(&family_handle)?;
                            self.note(Problem::ChildIsParent(text), ObjKey::Person, &child_handle)?;
                            family.remove_child_ref(&child_ref);
                            commit(self.db, &mut self.trans, &mut family);
                            self.broken_links
                                .push((child_handle, family_handle.clone()));
                            continue;
                        }
                        if child.get_main_parents_family_handle() == Some(&family_handle) {
                            continue;
                        }
                        if !child.parent_family_list.contains(&family_handle) {
                            let text = self.family_text(&family_handle)?;
                            self.note(Problem::ChildUnaware(text), ObjKey::Person, &child_handle)?;
                            child.add_parent_family_handle(family_handle.clone());
                            commit(self.db, &mut self.trans, &mut child);
                        }
                    }
                }
            }
            let mut new_ref_list = Vec::new();
            let mut new_ref_handles = Vec::new();
            let mut replace = false;
            for child_ref in &family.child_ref_list {
                if new_ref_handles.contains(&child_ref.r#ref) {
                    replace = true;
                } else {
                    new_ref_list.push(child_ref.clone());
                    new_ref_handles.push(child_ref.r#ref.clone());
                }
            }
            if replace {
                self.note(Problem::ChildTwice, ObjKey::Family, &family_handle)?;
                family.child_ref_list = new_ref_list;
                commit(self.db, &mut self.trans, &mut family);
            }
        }

        for person_handle in self.handles(ObjKey::Person) {
            let mut person: Person = self.load(&person_handle)?;
            let phandle_list = person.parent_family_list.clone();
            let new_list: Vec<Handle> = phandle_list
                .iter()
                .cloned()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            if phandle_list.len() != new_list.len() {
                self.note(Problem::ParentsTwice, ObjKey::Person, &person_handle)?;
                person.parent_family_list = new_list;
                commit(self.db, &mut self.trans, &mut person);
            }
            // Gramps iterates the live list while it removes from it, which skips the item after each removal.
            let mut i = 0;
            while i < person.parent_family_list.len() {
                let par_family_handle = person.parent_family_list[i].clone();
                i += 1;
                let Some(family) = self.get::<Family>(&par_family_handle)? else {
                    self.note(Problem::FamilyMissing, ObjKey::Person, &person_handle)?;
                    person.remove_parent_family_handle(&par_family_handle);
                    commit(self.db, &mut self.trans, &mut person);
                    continue;
                };
                if !family
                    .child_ref_list
                    .iter()
                    .any(|r| r.r#ref.as_deref() == Some(person_handle.as_str()))
                {
                    let text = self.family_text(&par_family_handle)?;
                    self.note(Problem::FamilyUnaware(text), ObjKey::Person, &person_handle)?;
                    person.remove_parent_family_handle(&par_family_handle);
                    commit(self.db, &mut self.trans, &mut person);
                    // Gramps records `family_handle`, the variable of another loop, not `par_family_handle`.
                    self.broken_links
                        .push((person_handle.clone(), family_handle.clone()));
                }
            }
            let mut i = 0;
            while i < person.family_list.len() {
                family_handle = person.family_list[i].clone();
                i += 1;
                let Some(family) = self.get::<Family>(&family_handle)? else {
                    self.note(Problem::FamilyMissing, ObjKey::Person, &person_handle)?;
                    person.remove_family_handle(&family_handle);
                    commit(self.db, &mut self.trans, &mut person);
                    self.broken_links
                        .push((person_handle.clone(), family_handle.clone()));
                    continue;
                };
                if family.father_handle.as_deref() == Some(person_handle.as_str())
                    || family.mother_handle.as_deref() == Some(person_handle.as_str())
                {
                    continue;
                }
                let text = self.family_text(&family_handle)?;
                self.note(Problem::FamilyUnaware(text), ObjKey::Person, &person_handle)?;
                person.remove_family_handle(&family_handle);
                commit(self.db, &mut self.trans, &mut person);
                self.broken_links
                    .push((person_handle.clone(), family_handle.clone()));
            }
        }
        Ok(())
    }

    /// `cleanup_missing_photos` from the command line: the media whose file is missing are listed.
    pub fn cleanup_missing_photos(&mut self) -> Result<(), ToolError> {
        let save_path = self.save_path.clone();
        for objectid in self.handles(ObjKey::Media) {
            let obj: Media = self.load(&objectid)?;
            let photo_name = media_path_full(self.db, &obj.path, save_path.as_deref(), &self.env)?;
            if !photo_name.is_empty()
                && !photo_name.starts_with("http://")
                && !photo_name.starts_with("https://")
                && find_file(&photo_name).is_empty()
            {
                self.note(Problem::FileMissing, ObjKey::Media, &objectid)?;
                self.bad_photo.push(objectid);
            }
        }
        Ok(())
    }

    /// `cleanup_empty_objects`: remove the objects whose state, but for the change time, Gramps ID and handle, is that of a new object.
    pub fn cleanup_empty_objects(&mut self) -> Result<(), ToolError> {
        self.cleanup_empty::<Person>("persons")?;
        self.cleanup_empty::<Family>("families")?;
        self.cleanup_empty::<Event>("events")?;
        self.cleanup_empty::<Source>("sources")?;
        self.cleanup_empty::<Citation>("citations")?;
        self.cleanup_empty::<Place>("places")?;
        self.cleanup_empty::<Media>("media")?;
        self.cleanup_empty::<Repository>("repos")?;
        self.cleanup_empty::<Note>("notes")?;
        Ok(())
    }

    fn cleanup_empty<T: DbObject>(&mut self, the_type: &'static str) -> Result<(), ToolError> {
        let empty = T::default().get_object_state();
        let empty = empty.as_object().cloned().unwrap_or_default();
        let mut found = Vec::new();
        for row in self.db.iter_raw_data(T::KEY) {
            let (handle, data) = row?;
            let is_empty = empty
                .iter()
                .filter(|(key, _)| !["change", "saga_id", "handle"].contains(&key.as_str()))
                .all(|(key, value)| data.get(key) == Some(value));
            if is_empty {
                found.push(handle);
            }
        }
        for handle in &found {
            self.note(Problem::EmptyRecord, T::KEY, handle)?;
            self.db.remove(T::KEY, handle, &mut self.trans);
        }
        self.empty_objects.insert(the_type, found);
        Ok(())
    }

    /// `cleanup_empty_families`.
    pub fn cleanup_empty_families(&mut self) -> Result<(), ToolError> {
        for family_handle in self.handles(ObjKey::Family) {
            let family: Family = self.load(&family_handle)?;
            if family.father_handle.as_deref().is_none_or(str::is_empty)
                && family.mother_handle.as_deref().is_none_or(str::is_empty)
                && family.child_ref_list.is_empty()
                && (self.as_gramps || !self.is_family_of_an_ordinance(&family_handle)?)
            {
                self.note(Problem::EmptyFamily, ObjKey::Family, &family_handle)?;
                self.empty_family
                    .push(family.saga_id.clone().unwrap_or_default());
                self.delete_empty_family(&family_handle)?;
            }
        }
        Ok(())
    }

    /// Whether an LDS ordinance of someone names this family: `check_family_references` would make it again.
    fn is_family_of_an_ordinance(&self, family: &str) -> Result<bool, ToolError> {
        for (_, person) in self.db.find_backlink_handles(family, Some(&["Person"])) {
            let person = self.get::<Person>(&person)?;
            if person.is_some_and(|p| {
                p.lds_ord_list
                    .iter()
                    .any(|o| o.famc.as_deref() == Some(family))
            }) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `delete_empty_family`.
    fn delete_empty_family(&mut self, family_handle: &str) -> Result<(), ToolError> {
        for key in self.handles(ObjKey::Person) {
            let mut child: Person = self.load(&key)?;
            let mut changed = child.remove_parent_family_handle(family_handle);
            changed |= child.remove_family_handle(family_handle);
            if changed {
                commit(self.db, &mut self.trans, &mut child);
            }
        }
        self.db
            .remove(ObjKey::Family, family_handle, &mut self.trans);
        Ok(())
    }

    /// `check_parent_relationships`: swap the parents of a family with a female father or a male mother, unless both have the same gender.
    pub fn check_parent_relationships(&mut self) -> Result<(), ToolError> {
        for family_handle in self.handles(ObjKey::Family) {
            let mut family: Family = self.load(&family_handle)?;
            let gender = |handle: &Option<Handle>| -> Result<Option<Gender>, ToolError> {
                match handle.as_deref() {
                    Some(h) if !h.is_empty() => Ok(Some(self.load::<Person>(h)?.gender)),
                    _ => Ok(None),
                }
            };
            let fgender = gender(&family.father_handle)?;
            let mgender = gender(&family.mother_handle)?;
            if (fgender == Some(Person::FEMALE) || mgender == Some(Person::MALE))
                && fgender != mgender
            {
                self.note(Problem::ParentsSwapped, ObjKey::Family, &family_handle)?;
                std::mem::swap(&mut family.father_handle, &mut family.mother_handle);
                commit(self.db, &mut self.trans, &mut family);
                self.fam_rel.push(family_handle);
            }
        }
        Ok(())
    }

    /// `check_events`: the birth, death and other events a person or family refers to; an empty reference gets a new handle, a missing event an "Unknown" one, and a birth or death event of another type its type.
    pub fn check_events(&mut self) -> Result<(), ToolError> {
        for key in self.handles(ObjKey::Person) {
            let mut person: Person = self.load(&key)?;
            for (index, event_type, invalid) in [
                (person.birth_ref_index, EventType::BIRTH, 0),
                (person.death_ref_index, EventType::DEATH, 1),
            ] {
                let Some(index) = usize::try_from(index)
                    .ok()
                    .filter(|i| *i < person.event_ref_list.len())
                else {
                    continue;
                };
                let mut none_handle = false;
                if person.event_ref_list[index]
                    .r#ref
                    .as_deref()
                    .is_none_or(str::is_empty)
                {
                    none_handle = true;
                    person.event_ref_list[index].r#ref = Some(create_id());
                }
                let event_handle = person.event_ref_list[index]
                    .r#ref
                    .clone()
                    .unwrap_or_default();
                match self.get::<Event>(&event_handle)? {
                    None => {
                        let explanation = self.explanation_handle();
                        let args = UnknownArgs {
                            event_type: Some(EventType::from_value(event_type)),
                            source: None,
                        };
                        self.make_unknown(unknown_of("Event", &event_handle), &explanation, args)?;
                        self.missing(ObjKey::Event, ObjKey::Person, &key)?;
                        self.invalid_events.insert(key.clone());
                    }
                    Some(mut event) => {
                        if event.r#type.value() != event_type {
                            let was = event.r#type.string();
                            let problem = if invalid == 0 {
                                Problem::BirthType(was)
                            } else {
                                Problem::DeathType(was)
                            };
                            self.note(problem, ObjKey::Person, &key)?;
                            event.r#type = EventType::from_value(event_type);
                            commit(self.db, &mut self.trans, &mut event);
                            if invalid == 0 {
                                self.invalid_birth_events.insert(key.clone());
                            } else {
                                self.invalid_death_events.insert(key.clone());
                            }
                        }
                    }
                }
                if none_handle {
                    commit(self.db, &mut self.trans, &mut person);
                }
            }
            let mut none_handle = false;
            for index in 0..person.event_ref_list.len() {
                if person.event_ref_list[index]
                    .r#ref
                    .as_deref()
                    .is_none_or(str::is_empty)
                {
                    none_handle = true;
                    person.event_ref_list[index].r#ref = Some(create_id());
                }
                let event_handle = person.event_ref_list[index]
                    .r#ref
                    .clone()
                    .unwrap_or_default();
                if self.get::<Event>(&event_handle)?.is_none() {
                    self.unknown("Event", &event_handle)?;
                    self.missing(ObjKey::Event, ObjKey::Person, &key)?;
                    self.invalid_events.insert(key.clone());
                }
            }
            if none_handle {
                commit(self.db, &mut self.trans, &mut person);
            }
        }
        for key in self.handles(ObjKey::Family) {
            let mut family: Family = self.load(&key)?;
            let mut none_handle = false;
            for index in 0..family.event_ref_list.len() {
                if family.event_ref_list[index]
                    .r#ref
                    .as_deref()
                    .is_none_or(str::is_empty)
                {
                    none_handle = true;
                    family.event_ref_list[index].r#ref = Some(create_id());
                }
                let event_handle = family.event_ref_list[index]
                    .r#ref
                    .clone()
                    .unwrap_or_default();
                if self.get::<Event>(&event_handle)?.is_none() {
                    self.unknown("Event", &event_handle)?;
                    self.missing(ObjKey::Event, ObjKey::Family, &key)?;
                    self.invalid_events.insert(key.clone());
                }
            }
            if none_handle {
                commit(self.db, &mut self.trans, &mut family);
            }
        }
        Ok(())
    }

    /// `check_backlinks`: compare the references the objects hold with the reference table, both ways. Only counts; the reference map is rebuilt after the transaction.
    pub fn check_backlinks(&mut self) -> Result<(), ToolError> {
        let mut my_blinks: HashMap<(String, Handle), Vec<(String, Handle)>> = HashMap::new();
        let mut db_blinks: HashMap<(String, Handle), Vec<(String, Handle)>> = HashMap::new();
        for key in [
            ObjKey::Person,
            ObjKey::Family,
            ObjKey::Source,
            ObjKey::Citation,
            ObjKey::Event,
            ObjKey::Media,
            ObjKey::Place,
            ObjKey::Repository,
            ObjKey::Note,
            ObjKey::Tag,
        ] {
            let class = key.class_name().to_owned();
            for handle in self.db.iter_handles(key) {
                db_blinks.insert(
                    (class.clone(), handle.clone()),
                    self.db.find_backlink_handles(&handle, None),
                );
                for item in self.referenced(key, &handle)? {
                    my_blinks
                        .entry(item)
                        .or_default()
                        .push((class.clone(), handle.clone()));
                }
            }
        }
        for (key, blinks) in &my_blinks {
            for item in blinks {
                if let Some(db) = db_blinks.get(key)
                    && !db.contains(item)
                {
                    self.bad_backlinks += 1;
                }
            }
        }
        for (key, blinks) in &db_blinks {
            for item in blinks {
                if !db_blinks.contains_key(item)
                    || !my_blinks.get(key).is_some_and(|m| m.contains(item))
                {
                    self.bad_backlinks += 1;
                }
            }
        }
        Ok(())
    }

    fn referenced(&self, key: ObjKey, handle: &str) -> Result<Vec<(String, Handle)>, ToolError> {
        fn refs<T: DbObject>(
            this: &CheckIntegrity<'_>,
            handle: &str,
        ) -> Result<Vec<(String, Handle)>, ToolError> {
            Ok(this.load::<T>(handle)?.get_referenced_handles_recursively())
        }
        match key {
            ObjKey::Person => refs::<Person>(self, handle),
            ObjKey::Family => refs::<Family>(self, handle),
            ObjKey::Source => refs::<Source>(self, handle),
            ObjKey::Citation => refs::<Citation>(self, handle),
            ObjKey::Event => refs::<Event>(self, handle),
            ObjKey::Media => refs::<Media>(self, handle),
            ObjKey::Place => refs::<Place>(self, handle),
            ObjKey::Repository => refs::<Repository>(self, handle),
            ObjKey::Note => refs::<Note>(self, handle),
            ObjKey::Tag => refs::<Tag>(self, handle),
        }
    }

    /// `check_person_references`: the associations.
    pub fn check_person_references(&mut self) -> Result<(), ToolError> {
        for key in self.handles(ObjKey::Person) {
            let mut person: Person = self.load(&key)?;
            let mut none_handle = false;
            for index in 0..person.person_ref_list.len() {
                if person.person_ref_list[index]
                    .r#ref
                    .as_deref()
                    .is_none_or(str::is_empty)
                {
                    none_handle = true;
                    person.person_ref_list[index].r#ref = Some(create_id());
                }
                let handle = person.person_ref_list[index]
                    .r#ref
                    .clone()
                    .unwrap_or_default();
                if self.get::<Person>(&handle)?.is_none() {
                    self.unknown("Person", &handle)?;
                    self.missing(ObjKey::Person, ObjKey::Person, &key)?;
                    self.invalid_person_references.insert(key.clone());
                }
            }
            if none_handle {
                commit(self.db, &mut self.trans, &mut person);
            }
        }
        Ok(())
    }

    /// `check_family_references`: the families of the LDS ordinances.
    pub fn check_family_references(&mut self) -> Result<(), ToolError> {
        for key in self.handles(ObjKey::Person) {
            let person: Person = self.load(&key)?;
            for ordinance in &person.lds_ord_list {
                if let Some(family_handle) = ordinance.famc.as_deref().filter(|h| !h.is_empty())
                    && self.get::<Family>(family_handle)?.is_none()
                {
                    self.unknown("Family", family_handle)?;
                    self.missing(ObjKey::Family, ObjKey::Person, &key)?;
                    self.invalid_family_references.insert(key.clone());
                }
            }
        }
        Ok(())
    }

    /// `check_repo_references`: the repositories of the sources.
    pub fn check_repo_references(&mut self) -> Result<(), ToolError> {
        for key in self.handles(ObjKey::Source) {
            let mut source: Source = self.load(&key)?;
            let mut none_handle = false;
            for index in 0..source.reporef_list.len() {
                if source.reporef_list[index]
                    .r#ref
                    .as_deref()
                    .is_none_or(str::is_empty)
                {
                    none_handle = true;
                    source.reporef_list[index].r#ref = Some(create_id());
                }
                let handle = source.reporef_list[index].r#ref.clone().unwrap_or_default();
                if self.get::<Repository>(&handle)?.is_none() {
                    self.unknown("Repository", &handle)?;
                    self.missing(ObjKey::Repository, ObjKey::Source, &key)?;
                    self.invalid_repo_references.insert(key.clone());
                }
            }
            if none_handle {
                commit(self.db, &mut self.trans, &mut source);
            }
        }
        Ok(())
    }

    /// `check_place_references`: the enclosing places, then the places of the LDS ordinances and of the events.
    pub fn check_place_references(&mut self) -> Result<(), ToolError> {
        let plist = self.handles(ObjKey::Person);
        let flist = self.handles(ObjKey::Family);
        let elist = self.handles(ObjKey::Event);
        let llist = self.handles(ObjKey::Place);
        for key in &llist {
            let mut place: Place = self.load(key)?;
            let mut none_handle = false;
            for index in 0..place.placeref_list.len() {
                if place.placeref_list[index]
                    .r#ref
                    .as_deref()
                    .is_none_or(str::is_empty)
                {
                    none_handle = true;
                    place.placeref_list[index].r#ref = Some(create_id());
                }
                let handle = place.placeref_list[index].r#ref.clone().unwrap_or_default();
                if self.get::<Place>(&handle)?.is_none() {
                    self.unknown("Place", &handle)?;
                    self.missing(ObjKey::Place, ObjKey::Place, key)?;
                    self.invalid_place_references.insert(key.clone());
                }
            }
            if none_handle {
                commit(self.db, &mut self.trans, &mut place);
            }
        }
        for key in &plist {
            let person: Person = self.load(key)?;
            for ordinance in &person.lds_ord_list {
                if !ordinance.place.is_empty() && self.get::<Place>(&ordinance.place)?.is_none() {
                    self.unknown("Place", &ordinance.place)?;
                    self.missing(ObjKey::Place, ObjKey::Person, key)?;
                    self.invalid_place_references.insert(key.clone());
                }
            }
        }
        for key in &flist {
            let family: Family = self.load(key)?;
            for ordinance in &family.lds_ord_list {
                if !ordinance.place.is_empty() && self.get::<Place>(&ordinance.place)?.is_none() {
                    self.unknown("Place", &ordinance.place)?;
                    self.missing(ObjKey::Place, ObjKey::Family, key)?;
                    self.invalid_place_references.insert(key.clone());
                }
            }
        }
        for key in &elist {
            let event: Event = self.load(key)?;
            if !event.place.is_empty() && self.get::<Place>(&event.place)?.is_none() {
                self.unknown("Place", &event.place)?;
                self.missing(ObjKey::Place, ObjKey::Event, key)?;
                self.invalid_place_references.insert(key.clone());
            }
        }
        Ok(())
    }

    /// The loop `check_<x>_references` runs on each class: an empty handle of the class is counted under a new handle (Gramps' `replace_<x>_references(None, …)` finds no `None` in a list of handles, so the object is stored unchanged), a handle not in `known` is counted.
    fn scan<T: DbObject>(
        &mut self,
        what: ObjKey,
        known: &HashSet<Handle>,
        invalid: &mut BTreeSet<Handle>,
    ) -> Result<(), ToolError> {
        for handle in self.handles(T::KEY) {
            let mut obj: T = self.load(&handle)?;
            for (ref_class, ref_handle) in obj.get_referenced_handles_recursively() {
                if ref_class == what.class_name() {
                    if ref_handle.is_empty() {
                        if !self.as_gramps {
                            continue;
                        }
                        let new_handle = create_id();
                        commit(self.db, &mut self.trans, &mut obj);
                        invalid.insert(new_handle);
                        self.missing(what, T::KEY, &handle)?;
                    } else if !known.contains(&ref_handle) && invalid.insert(ref_handle) {
                        // One "Unknown" object for all that refer to it: the first one is named.
                        self.missing(what, T::KEY, &handle)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// `check_citation_references`: each missing citation becomes an "Unknown" one, with an "Unknown" source.
    pub fn check_citation_references(&mut self) -> Result<(), ToolError> {
        let known: HashSet<Handle> = self.handles(ObjKey::Citation).into_iter().collect();
        let mut invalid = std::mem::take(&mut self.invalid_citation_references);
        self.scan::<Person>(ObjKey::Citation, &known, &mut invalid)?;
        self.scan::<Family>(ObjKey::Citation, &known, &mut invalid)?;
        self.scan::<Place>(ObjKey::Citation, &known, &mut invalid)?;
        self.scan::<Citation>(ObjKey::Citation, &known, &mut invalid)?;
        self.scan::<Repository>(ObjKey::Citation, &known, &mut invalid)?;
        self.scan::<Media>(ObjKey::Citation, &known, &mut invalid)?;
        self.scan::<Event>(ObjKey::Citation, &known, &mut invalid)?;
        for bad_handle in &invalid {
            let mut source = Source::default();
            source.set_handle(Some(create_id()));
            let explanation = self.explanation_handle();
            let args = UnknownArgs {
                event_type: None,
                source: Some(source),
            };
            let created =
                self.make_unknown(unknown_of("Citation", bad_handle), &explanation, args)?;
            if let Some(handle) = created.first().and_then(UnknownObject::handle) {
                self.invalid_source_references.insert(handle.clone());
            }
        }
        self.invalid_citation_references = invalid;
        Ok(())
    }

    /// `check_source_references`: the sources of the citations.
    pub fn check_source_references(&mut self) -> Result<(), ToolError> {
        for key in self.handles(ObjKey::Citation) {
            let mut citation: Citation = self.load(&key)?;
            if citation.source_handle.as_deref().is_none_or(str::is_empty) {
                citation.source_handle = Some(create_id());
                commit(self.db, &mut self.trans, &mut citation);
            }
            let source_handle = citation.source_handle.clone().unwrap_or_default();
            if self.get::<Source>(&source_handle)?.is_none() {
                self.unknown("Source", &source_handle)?;
                self.missing(ObjKey::Source, ObjKey::Citation, &key)?;
                self.invalid_source_references.insert(key.clone());
            }
        }
        Ok(())
    }

    /// `check_media_references`.
    pub fn check_media_references(&mut self) -> Result<(), ToolError> {
        let known: HashSet<Handle> = self.handles(ObjKey::Media).into_iter().collect();
        let mut invalid = std::mem::take(&mut self.invalid_media_references);
        self.scan::<Person>(ObjKey::Media, &known, &mut invalid)?;
        self.scan::<Family>(ObjKey::Media, &known, &mut invalid)?;
        self.scan::<Place>(ObjKey::Media, &known, &mut invalid)?;
        self.scan::<Event>(ObjKey::Media, &known, &mut invalid)?;
        self.scan::<Citation>(ObjKey::Media, &known, &mut invalid)?;
        self.scan::<Source>(ObjKey::Media, &known, &mut invalid)?;
        for bad_handle in &invalid {
            self.unknown("Media", bad_handle)?;
        }
        self.invalid_media_references = invalid;
        Ok(())
    }

    /// `check_note_references`: the explanation note is added once something was found missing.
    pub fn check_note_references(&mut self) -> Result<(), ToolError> {
        let missing_references = self.invalid_person_references.len()
            + self.invalid_family_references.len()
            + self.invalid_birth_events.len()
            + self.invalid_death_events.len()
            + self.invalid_events.len()
            + self.invalid_place_references.len()
            + self.invalid_citation_references.len()
            + self.invalid_source_references.len()
            + self.invalid_repo_references.len()
            + self.invalid_media_references.len();
        if missing_references > 0 {
            self.db.add(&mut self.explanation, &mut self.trans, true)?;
        }
        let known: HashSet<Handle> = self.handles(ObjKey::Note).into_iter().collect();
        let mut invalid = std::mem::take(&mut self.invalid_note_references);
        self.scan::<Person>(ObjKey::Note, &known, &mut invalid)?;
        self.scan::<Family>(ObjKey::Note, &known, &mut invalid)?;
        self.scan::<Place>(ObjKey::Note, &known, &mut invalid)?;
        self.scan::<Citation>(ObjKey::Note, &known, &mut invalid)?;
        self.scan::<Source>(ObjKey::Note, &known, &mut invalid)?;
        self.scan::<Media>(ObjKey::Note, &known, &mut invalid)?;
        self.scan::<Event>(ObjKey::Note, &known, &mut invalid)?;
        self.scan::<Repository>(ObjKey::Note, &known, &mut invalid)?;
        for bad_handle in &invalid {
            self.unknown("Note", bad_handle)?;
        }
        if !invalid.is_empty() && missing_references == 0 {
            self.db.add(&mut self.explanation, &mut self.trans, true)?;
        }
        self.invalid_note_references = invalid;
        Ok(())
    }

    /// `check_checksum`: the checksum of each media file, "" when the file cannot be read.
    pub fn check_checksum(&mut self) -> Result<(), ToolError> {
        let save_path = self.save_path.clone();
        for objectid in self.handles(ObjKey::Media) {
            let mut obj: Media = self.load(&objectid)?;
            let full_path = media_path_full(self.db, &obj.path, save_path.as_deref(), &self.env)?;
            let new_checksum = create_checksum(&full_path);
            if new_checksum != obj.checksum {
                obj.checksum = new_checksum;
                commit(self.db, &mut self.trans, &mut obj);
            }
        }
        Ok(())
    }

    /// `check_tag_references`: the "Unknown" tags get no explanation note.
    pub fn check_tag_references(&mut self) -> Result<(), ToolError> {
        let known: HashSet<Handle> = self.handles(ObjKey::Tag).into_iter().collect();
        let mut invalid = std::mem::take(&mut self.invalid_tag_references);
        self.scan::<Person>(ObjKey::Tag, &known, &mut invalid)?;
        self.scan::<Family>(ObjKey::Tag, &known, &mut invalid)?;
        self.scan::<Media>(ObjKey::Tag, &known, &mut invalid)?;
        self.scan::<Note>(ObjKey::Tag, &known, &mut invalid)?;
        self.scan::<Event>(ObjKey::Tag, &known, &mut invalid)?;
        self.scan::<Citation>(ObjKey::Tag, &known, &mut invalid)?;
        self.scan::<Source>(ObjKey::Tag, &known, &mut invalid)?;
        self.scan::<Place>(ObjKey::Tag, &known, &mut invalid)?;
        self.scan::<Repository>(ObjKey::Tag, &known, &mut invalid)?;
        for bad_handle in &invalid {
            self.make_unknown(unknown_of("Tag", bad_handle), "", UnknownArgs::default())?;
        }
        self.invalid_tag_references = invalid;
        Ok(())
    }

    /// `check_media_sourceref`: Gramps rebuilds a citation from a media reference of a source whose citation handle has six characters, a leftover of old trees, and stops on an error while it stores it (the "handle" is a string, not the tuple the code expects). Saga stores no such reference: nothing to do.
    pub fn check_media_sourceref(&mut self) {}

    /// `fix_duplicated_sagaid`: in each table, an object whose Gramps ID an earlier one has gets a new one.
    pub fn fix_duplicated_sagaid(&mut self) -> Result<(), ToolError> {
        self.fix_ids::<Citation>()?;
        self.fix_ids::<Event>()?;
        self.fix_ids::<Family>()?;
        self.fix_ids::<Media>()?;
        self.fix_ids::<Note>()?;
        self.fix_ids::<Person>()?;
        self.fix_ids::<Place>()?;
        self.fix_ids::<Repository>()?;
        self.fix_ids::<Source>()?;
        Ok(())
    }

    fn fix_ids<T: DbObject>(&mut self) -> Result<(), ToolError> {
        let objects: Vec<T> = self.db.iter_objects::<T>().collect::<Result<_, _>>()?;
        let mut gid_list: Vec<Option<String>> = Vec::new();
        for mut obj in objects {
            let mut gid = obj.db_saga_id().map(str::to_owned);
            if gid_list.contains(&gid) {
                let new_gid = self.db.find_next_saga_id(T::KEY)?;
                let handle = obj.handle().cloned().unwrap_or_default();
                self.note(Problem::SameId(new_gid.clone()), T::KEY, &handle)?;
                obj.db_set_saga_id(new_gid.clone());
                commit(self.db, &mut self.trans, &mut obj);
                self.duplicated_saga_ids += 1;
                gid = Some(new_gid);
            }
            gid_list.push(gid);
        }
        Ok(())
    }

    /// `check_note_links`: drop the links of the notes to objects that do not exist. Kept from Gramps: every note is stored again (it compares the number of tags with the list of the tags kept, which always differ). A link that does not read `class/property/value` or names no class stops Gramps with an error; Saga keeps it.
    pub fn check_note_links(&mut self) -> Result<(), ToolError> {
        let notes: Vec<Note> = self.db.iter_objects::<Note>().collect::<Result<_, _>>()?;
        for mut note in notes {
            let handle = note.handle().cloned().unwrap_or_default();
            let bad_before = self.bad_note_links;
            let mut new_tags = Vec::new();
            for tag in note.text.get_tags() {
                let mut bad_tag = false;
                if tag.name.value() == StyledTextTagType::LINK
                    && let Some(StyleValue::Str(value)) = &tag.value
                    && let Some(rest) = value.strip_prefix("gramps://")
                    && let [obj_class, prop, value] = rest.split('/').collect::<Vec<_>>()[..]
                    && let Some(key) = saga_db::dbconst::ALL_KEYS
                        .into_iter()
                        .find(|k| k.class_name().eq_ignore_ascii_case(obj_class))
                {
                    if prop == "handle" {
                        bad_tag = !self.db.has_handle(key, value);
                    } else if prop == "gramps_id" {
                        bad_tag = !self.db.has_saga_id(key, value);
                    }
                }
                if bad_tag {
                    self.bad_note_links += 1;
                    self.note(Problem::NoteLink, ObjKey::Note, &handle)?;
                } else {
                    new_tags.push(tag.clone());
                }
            }
            if self.bad_note_links == bad_before && !self.as_gramps {
                continue;
            }
            note.text.set_tags(new_tags);
            commit(self.db, &mut self.trans, &mut note);
        }
        Ok(())
    }

    /// `fix_duplicated_event_role_names`: custom event roles that bear the name of a standard role become that role.
    pub fn fix_duplicated_event_role_names(&mut self) -> Result<(), ToolError> {
        let standard = EventRoleType::get_standard_names();
        let duplicate_roles: Vec<String> = self
            .db
            .get_event_roles()
            .into_iter()
            .filter(|role| standard.contains(role))
            .collect();
        self.duplicated_event_role_names = duplicate_roles.len();
        if duplicate_roles.is_empty() {
            return Ok(());
        }
        for role in &duplicate_roles {
            self.findings.push(Finding {
                problem: Problem::RoleTwice,
                record: None,
                name: role.clone(),
                saga_id: String::new(),
            });
        }
        let people: Vec<Person> = self.db.iter_objects::<Person>().collect::<Result<_, _>>()?;
        for mut person in people {
            if self.coalesce_roles(&mut person.event_ref_list, &duplicate_roles) {
                commit(self.db, &mut self.trans, &mut person);
            }
        }
        let families: Vec<Family> = self.db.iter_objects::<Family>().collect::<Result<_, _>>()?;
        for mut family in families {
            if self.coalesce_roles(&mut family.event_ref_list, &duplicate_roles) {
                commit(self.db, &mut self.trans, &mut family);
            }
        }
        for role in &duplicate_roles {
            self.db.discard_custom_type("event_roles", role);
        }
        Ok(())
    }

    fn coalesce_roles(
        &mut self,
        event_refs: &mut [saga_model::eventref::EventRef],
        duplicate_roles: &[String],
    ) -> bool {
        let mut updated = false;
        for event_ref in event_refs {
            let role = event_ref.get_role();
            if role.value() == EventRoleType::CUSTOM && duplicate_roles.contains(&role.string()) {
                event_ref.role = EventRoleType::from_string(&role.string());
                updated = true;
                self.duplicated_event_role_references += 1;
            }
        }
        updated
    }

    fn names(
        &self,
        person_handle: &str,
        family_handle: &str,
        no_person: &str,
        no_family: &str,
    ) -> Result<(String, String), ToolError> {
        let cname = match self.get::<Person>(person_handle)? {
            Some(person) => person.get_primary_name().get_name(),
            None => tr(no_person),
        };
        let pname = match self.get::<Family>(family_handle)? {
            Some(family) => family_name(&family, &*self.db, None)?,
            None => tr(no_family),
        };
        Ok((cname, pname))
    }

    /// `build_report`: the number of errors and the text of the report.
    pub fn build_report(&self) -> Result<(usize, String), ToolError> {
        let bad_photos = self.bad_photo.len();
        let replaced_photos = self.replaced_photo.len();
        let removed_photos = self.removed_photo.len();
        let photos = bad_photos + replaced_photos + removed_photos;
        let efam = self.empty_family.len();
        let blink = self.broken_links.len();
        let plink = self.broken_parent_links.len();
        let slink = self.duplicate_links.len();
        let rel = self.fam_rel.len();
        let event_invalid = self.invalid_events.len();
        let birth_invalid = self.invalid_birth_events.len();
        let death_invalid = self.invalid_death_events.len();
        let person = birth_invalid + death_invalid;
        let person_references = self.invalid_person_references.len();
        let family_references = self.invalid_family_references.len();
        let invalid_dates = self.invalid_dates.len();
        let place_references = self.invalid_place_references.len();
        let citation_references = self.invalid_citation_references.len();
        let source_references = self.invalid_source_references.len();
        let repo_references = self.invalid_repo_references.len();
        let media_references = self.invalid_media_references.len();
        let note_references = self.invalid_note_references.len();
        let tag_references = self.invalid_tag_references.len();
        let name_format = self.removed_name_format.len();
        let replaced_sourcerefs = self.replaced_sourceref.len();
        let dup_saga_ids = self.duplicated_saga_ids;
        let empty_objs: usize = self.empty_objects.values().map(Vec::len).sum();
        let errors = photos
            + efam
            + blink
            + plink
            + slink
            + rel
            + event_invalid
            + person
            + self.place_errors
            + person_references
            + family_references
            + place_references
            + citation_references
            + repo_references
            + media_references
            + note_references
            + tag_references
            + name_format
            + empty_objs
            + invalid_dates
            + source_references
            + dup_saga_ids
            + self.bad_backlinks
            + self.bad_note_links
            + self.duplicated_event_role_names;
        let mut text = String::new();
        if errors == 0 {
            return Ok((0, text));
        }
        let links = |text: &mut String,
                     list: &[(Handle, Handle)],
                     no_person: &str,
                     no_family: &str,
                     msgid: &str|
         -> Result<(), ToolError> {
            for (person_handle, family_handle) in list {
                let (cname, pname) =
                    self.names(person_handle, family_handle, no_person, no_family)?;
                text.push('\t');
                text.push_str(
                    &tr(msgid)
                        .replace("%(person)s", &cname)
                        .replace("%(family)s", &pname),
                );
            }
            Ok(())
        };
        if blink > 0 {
            text.push_str(&ngettext(
                "{quantity} broken child/family link was fixed\n",
                "{quantity} broken child/family links were fixed\n",
                blink,
            ));
            links(
                &mut text,
                &self.broken_links,
                "Non existing child",
                "Unknown",
                "%(person)s was removed from the family of %(family)s\n",
            )?;
        }
        if plink > 0 {
            text.push_str(&ngettext(
                "{quantity} broken spouse/family link was fixed\n",
                "{quantity} broken spouse/family links were fixed\n",
                plink,
            ));
            links(
                &mut text,
                &self.broken_parent_links,
                "Non existing person",
                "Unknown",
                "%(person)s was restored to the family of %(family)s\n",
            )?;
        }
        if slink > 0 {
            text.push_str(&ngettext(
                "{quantity} duplicate spouse/family link was found\n",
                "{quantity} duplicate spouse/family links were found\n",
                slink,
            ));
            // Gramps lists the broken parent links here, not the duplicate ones.
            links(
                &mut text,
                &self.broken_parent_links,
                "Non existing person",
                "None",
                "%(person)s was restored to the family of %(family)s\n",
            )?;
        }
        if efam > 0 {
            text.push_str(&ngettext(
                "{quantity} family with no parents or children found, removed.\n",
                "{quantity} families with no parents or children found, removed.\n",
                efam,
            ));
            if efam == 1 {
                text.push_str(&format!("\t{}\n", self.empty_family[0]));
            }
        }
        let lines: [(usize, &str, &str); 23] = [
            (
                rel,
                "{quantity} corrupted family relationship fixed\n",
                "{quantity} corrupted family relationships fixed\n",
            ),
            (
                self.place_errors,
                "{quantity} place alternate name fixed\n",
                "{quantity} place alternate names fixed\n",
            ),
            (
                person_references,
                "{quantity} person was referenced but not found\n",
                "{quantity} persons were referenced, but not found\n",
            ),
            (
                family_references,
                "{quantity} family was referenced but not found\n",
                "{quantity} families were referenced, but not found\n",
            ),
            (
                invalid_dates,
                "{quantity} date was corrected\n",
                "{quantity} dates were corrected\n",
            ),
            (
                repo_references,
                "{quantity} repository was referenced but not found\n",
                "{quantity} repositories were referenced, but not found\n",
            ),
            (
                photos,
                "{quantity} media object was referenced but not found\n",
                "{quantity} media objects were referenced, but not found\n",
            ),
            (
                bad_photos,
                "Reference to {quantity} missing media object was kept\n",
                "References to {quantity} missing media objects were kept\n",
            ),
            (
                replaced_photos,
                "{quantity} missing media object was replaced\n",
                "{quantity} missing media objects were replaced\n",
            ),
            (
                removed_photos,
                "{quantity} missing media object was removed\n",
                "{quantity} missing media objects were removed\n",
            ),
            (
                event_invalid,
                "{quantity} event was referenced but not found\n",
                "{quantity} events were referenced, but not found\n",
            ),
            (
                birth_invalid,
                "{quantity} invalid birth event name was fixed\n",
                "{quantity} invalid birth event names were fixed\n",
            ),
            (
                death_invalid,
                "{quantity} invalid death event name was fixed\n",
                "{quantity} invalid death event names were fixed\n",
            ),
            (
                place_references,
                "{quantity} place was referenced but not found\n",
                "{quantity} places were referenced, but not found\n",
            ),
            (
                citation_references,
                "{quantity} citation was referenced but not found\n",
                "{quantity} citations were referenced, but not found\n",
            ),
            (
                source_references,
                "{quantity} source was referenced but not found\n",
                "{quantity} sources were referenced, but not found\n",
            ),
            (
                media_references,
                "{quantity} media object was referenced but not found\n",
                "{quantity} media objects were referenced, but not found\n",
            ),
            (
                note_references,
                "{quantity} note object was referenced but not found\n",
                "{quantity} note objects were referenced, but not found\n",
            ),
            // Gramps writes the tag line twice.
            (
                tag_references,
                "{quantity} tag object was referenced but not found\n",
                "{quantity} tag objects were referenced, but not found\n",
            ),
            (
                tag_references,
                "{quantity} tag object was referenced but not found\n",
                "{quantity} tag objects were referenced, but not found\n",
            ),
            (
                name_format,
                "{quantity} invalid name format reference was removed\n",
                "{quantity} invalid name format references were removed\n",
            ),
            (
                replaced_sourcerefs,
                "{quantity} invalid source citation was fixed\n",
                "{quantity} invalid source citations were fixed\n",
            ),
            (
                dup_saga_ids,
                "{quantity} Duplicated Gramps ID fixed\n",
                "{quantity} Duplicated Gramps IDs fixed\n",
            ),
        ];
        for (n, singular, plural) in lines {
            if n > 0 {
                text.push_str(&ngettext(singular, plural, n));
            }
        }
        if empty_objs > 0 {
            let count = |key: &str| self.empty_objects.get(key).map_or(0, Vec::len).to_string();
            text.push_str(
                &tr("%(empty_obj)d empty objects removed:\n   %(person)d person objects\n   %(family)d family objects\n   %(event)d event objects\n   %(source)d source objects\n   %(media)d media objects\n   %(place)d place objects\n   %(repo)d repository objects\n   %(note)d note objects\n")
                    .replace("%(empty_obj)d", &empty_objs.to_string())
                    .replace("%(person)d", &count("persons"))
                    .replace("%(family)d", &count("families"))
                    .replace("%(event)d", &count("events"))
                    .replace("%(source)d", &count("sources"))
                    .replace("%(media)d", &count("media"))
                    .replace("%(place)d", &count("places"))
                    .replace("%(repo)d", &count("repos"))
                    .replace("%(note)d", &count("notes")),
            );
        }
        if self.bad_backlinks > 0 {
            text.push_str(&tr("%d bad backlinks were fixed;\n").replacen(
                "%d",
                &self.bad_backlinks.to_string(),
                1,
            ));
            text.push_str(&tr("All reference maps have been rebuilt."));
            text.push('\n');
        }
        if self.bad_note_links > 0 {
            text.push_str(&tr("%d bad Note Links were fixed;\n").replacen(
                "%d",
                &self.bad_note_links.to_string(),
                1,
            ));
        }
        if self.duplicated_event_role_names > 0 {
            text.push_str(
                &tr(
                    "%(names)d duplicate event role names coalesced. %(refs)d references updated\n",
                )
                .replace("%(names)d", &self.duplicated_event_role_names.to_string())
                .replace(
                    "%(refs)d",
                    &self.duplicated_event_role_references.to_string(),
                ),
            );
        }
        Ok((errors, text))
    }
}
