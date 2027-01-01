//! Port of gramps/plugins/tool/check.py
//!
//! "Repair the tree" (`docs/specs/reparer.md`): the passes of [`CheckIntegrity`] run in one transaction, which Undo takes back. [`verify`] announces what [`repair`] corrects, and [`check`] is the tool of the command line: it returns what Gramps prints (`report`), word for word.
//!
//! The passes about who is the child or the parent of whom are in `links`, those about records that are named and missing in `references`, and those that look at a record alone in `records`.
//!
//! Gramps walks several Python sets in an order that changes from run to run; Saga walks them in sorted order (`port/notes.md`, M6).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use saga_db::dbconst::ObjKey;
use saga_db::file::FileEnv;
use saga_db::id::create_id;
use saga_db::{DbError, DbObject, DbTxn, clock, generic::DbGeneric};
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::tableobj::TableObject;
use saga_model::tag::Tag;

use super::{ToolError, tr};
use crate::display_name::displayer;
use crate::utils_db::family_name;

/// Evaluates an expression with the type of the records of a table.
macro_rules! with_type {
    ($key:expr, $T:ident => $body:expr) => {
        with_type!(@ $key, $T => $body, Person Family Source Event Media Place Repository Note Tag Citation)
    };
    (@ $key:expr, $T:ident => $body:expr, $($class:ident)*) => {
        match $key {
            $(ObjKey::$class => {
                type $T = $class;
                $body
            })*
        }
    };
}

mod links;
mod records;
mod references;
mod report;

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
    ChangedFiles,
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
    /// The file of the media is no longer the one whose checksum the record has.
    FileChanged,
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
            Problem::FileChanged => Verification::ChangedFiles,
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
    let trans = db.transaction_begin(&tr("Check Integrity"), false);
    let mut checker = CheckIntegrity::new(db, trans, env, as_gramps);
    if let Err(err) = checker.passes() {
        // `DbTxn.__exit__` aborts the transaction on an exception.
        checker.db.transaction_abort(&mut checker.trans);
        return Err(err);
    }
    let mut trans = std::mem::replace(&mut checker.trans, DbTxn::new("", true));
    checker.db.transaction_commit(&mut trans)?;
    if checker.corrected.bad_backlinks > 0 {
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
    let mut checker = CheckIntegrity::new(&mut copy, trans, env, false);
    checker.save_path = file_of(db);
    checker.verifying = true;
    let result = checker.passes().and_then(|()| checker.checked());
    // The transaction was not committed: closing drops it.
    let _ = copy.close();
    result
}

fn file_of(db: &DbGeneric) -> Option<String> {
    db.get_save_path().map(|p| p.to_string_lossy().into_owned())
}

/// A person and a family whose link was wrong.
type Link = (Handle, Handle);

/// What was corrected, as the report of Gramps counts it.
#[derive(Default)]
struct Corrected {
    missing_files: usize,
    empty_records: BTreeMap<ObjKey, usize>,
    /// The IDs of the families left with nobody.
    empty_families: Vec<String>,
    broken_links: Vec<Link>,
    broken_parent_links: Vec<Link>,
    duplicate_links: usize,
    swapped_parents: usize,
    birth_types: usize,
    death_types: usize,
    /// For each table, what Gramps counts when a record of it is missing: the records that name one, or the missing ones.
    missing: BTreeMap<ObjKey, BTreeSet<Handle>>,
    name_formats: usize,
    place_names: usize,
    same_ids: usize,
    bad_backlinks: usize,
    bad_note_links: usize,
    duplicate_roles: usize,
    duplicate_role_references: usize,
}

impl Corrected {
    fn miss(&mut self, what: ObjKey, handle: Handle) {
        self.missing.entry(what).or_default().insert(handle);
    }
}

/// The passes over a tree.
struct CheckIntegrity<'a> {
    db: &'a mut DbGeneric,
    trans: DbTxn,
    env: FileEnv,
    /// The file of the tree, from which the media are looked for.
    save_path: Option<String>,
    /// Whether this is only a verification, on a copy of the tree.
    verifying: bool,
    /// Whether to do what Gramps does and that corrects nothing: store the notes without a problem again, make an "Unknown" object for an empty reference, remove the "Unknown" family of an ordinance to make it again.
    as_gramps: bool,
    /// The note of the "Unknown" records, which tells where they come from. It is added to the tree once there is one.
    explanation: Note,
    findings: Vec<Finding>,
    corrected: Corrected,
}

impl<'a> CheckIntegrity<'a> {
    fn new(db: &'a mut DbGeneric, trans: DbTxn, env: FileEnv, as_gramps: bool) -> Self {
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
            as_gramps,
            explanation,
            findings: Vec::new(),
            corrected: Corrected::default(),
        }
    }

    /// The passes, in the order of Gramps: each one relies on the corrections of those before.
    fn passes(&mut self) -> Result<(), ToolError> {
        self.remove_empty_records()?;
        self.correct_place_names()?;
        self.replace_control_characters()?;
        self.list_missing_files()?;
        self.correct_name_formats()?;
        // A family that goes, or a link, may leave another one to correct.
        let mut before = None;
        while before != Some(self.link_errors()) {
            before = Some(self.link_errors());
            self.correct_family_links()?;
            self.swap_parents()?;
            self.remove_empty_families()?;
            self.correct_spouses_listed_twice()?;
        }
        self.correct_same_ids()?;
        self.make_missing_records()?;
        self.update_checksums()?;
        self.remove_dead_note_links()?;
        self.count_bad_backlinks()?;
        self.correct_event_roles()
    }

    fn checked(&mut self) -> Result<Checked, ToolError> {
        Ok(Checked {
            text: self.report()?,
            findings: std::mem::take(&mut self.findings),
            bad_reference_map: self.corrected.bad_backlinks > 0,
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

    /// The record, or `None` when the tree does not have it.
    fn get<T: DbObject>(&self, handle: &str) -> Result<Option<T>, ToolError> {
        match self.db.get_from_handle(handle) {
            Ok(object) => Ok(Some(object)),
            Err(DbError::Handle(_)) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn load<T: DbObject>(&self, handle: &str) -> Result<T, ToolError> {
        Ok(self.db.get_from_handle(handle)?)
    }

    fn commit<T: DbObject>(&mut self, object: &mut T) {
        self.db.commit(object, &mut self.trans, None);
    }
}

/// The handle, or `None` when it names nothing: trees hold both forms.
fn named(handle: Option<&Handle>) -> Option<&Handle> {
    handle.filter(|handle| !handle.is_empty())
}
