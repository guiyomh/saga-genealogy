//! Port of gramps/gen/utils/unknown.py
//!
//! The importers replace an object that a file references but does not contain by an "Unknown" one, with a note that explains where it comes from.
//!
//! Gramps passes `make_unknown` a function that creates the object (`class_func(class_arg)`) and one that stores it (`commit_func`); in Rust the importer creates the object itself and passes it in an [`UnknownObject`], and `commit` stores it. For a citation, the importer also passes the source it created (`source_class_func(source_class_arg)`), stored with the same `commit`.

use std::cell::Cell;

use saga_i18n::glocale;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::grampstype::GrampsType;
use saga_model::media::Media;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::repotype::RepositoryType;
use saga_model::src::Source;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_model::tableobj::TableObject;
use saga_model::tag::Tag;

use crate::clock;
use crate::generic::{DbError, DbGeneric};
use crate::id::create_id;
use crate::txn::DbTxn;

/// `ARABIC_COMMA` of gramps/gen/const.py.
pub const ARABIC_COMMA: char = '\u{060C}';

/// An object `make_unknown` fills: what Gramps' `class_func` returned.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // short-lived, one per missing object
pub enum UnknownObject {
    Person(Person),
    Family(Family),
    Event(Event),
    Place(Place),
    Source(Source),
    Citation(Citation),
    Repository(Repository),
    Media(Media),
    Note(Note),
    Tag(Tag),
}

impl UnknownObject {
    /// The object's class name, `obj.__class__.__name__`.
    pub fn class_name(&self) -> &'static str {
        match self {
            UnknownObject::Person(_) => "Person",
            UnknownObject::Family(_) => "Family",
            UnknownObject::Event(_) => "Event",
            UnknownObject::Place(_) => "Place",
            UnknownObject::Source(_) => "Source",
            UnknownObject::Citation(_) => "Citation",
            UnknownObject::Repository(_) => "Repository",
            UnknownObject::Media(_) => "Media",
            UnknownObject::Note(_) => "Note",
            UnknownObject::Tag(_) => "Tag",
        }
    }

    /// The object's handle.
    pub fn handle(&self) -> Option<&Handle> {
        match self {
            UnknownObject::Person(o) => o.handle(),
            UnknownObject::Family(o) => o.handle(),
            UnknownObject::Event(o) => o.handle(),
            UnknownObject::Place(o) => o.handle(),
            UnknownObject::Source(o) => o.handle(),
            UnknownObject::Citation(o) => o.handle(),
            UnknownObject::Repository(o) => o.handle(),
            UnknownObject::Media(o) => o.handle(),
            UnknownObject::Note(o) => o.handle(),
            UnknownObject::Tag(o) => o.handle(),
        }
    }

    /// `obj.add_note(explanation)` when the class has notes (`hasattr(obj, "add_note")`).
    fn add_note(&mut self, handle: &str) {
        let handle = handle.to_owned();
        match self {
            UnknownObject::Person(o) => {
                o.add_note(handle);
            }
            UnknownObject::Family(o) => {
                o.add_note(handle);
            }
            UnknownObject::Event(o) => {
                o.add_note(handle);
            }
            UnknownObject::Place(o) => {
                o.add_note(handle);
            }
            UnknownObject::Source(o) => {
                o.add_note(handle);
            }
            UnknownObject::Citation(o) => {
                o.add_note(handle);
            }
            UnknownObject::Repository(o) => {
                o.add_note(handle);
            }
            UnknownObject::Media(o) => {
                o.add_note(handle);
            }
            UnknownObject::Note(_) | UnknownObject::Tag(_) => {}
        }
    }
}

/// The optional arguments of `make_unknown` (`**argv`).
#[derive(Debug, Clone, Default)]
pub struct UnknownArgs {
    /// `type`: the type of an unknown event; `EventType.UNKNOWN` when `None`.
    pub event_type: Option<EventType>,
    /// The source `source_class_func(source_class_arg)` returned, for a citation.
    pub source: Option<Source>,
}

/// What `commit_func` and `source_commit_func` do: store the object in the database, with the change time Gramps passes (`time()`).
pub type CommitFn<'a> = dyn FnMut(&mut DbGeneric, &mut DbTxn, &mut UnknownObject, f64) + 'a;

thread_local! {
    /// `make_unknown.count`, the "primitive static variable" that numbers unknown tags.
    static TAG_COUNT: Cell<i64> = const { Cell::new(1) };
}

fn translate(msgid: &str) -> String {
    glocale().sgettext(msgid, "")
}

/// `make_unknown`: fill `obj` so that it qualifies as "Unknown", note the explanation on it, store it. Returns the objects created: the source first, for a citation, then `obj`.
pub fn make_unknown(
    db: &mut DbGeneric,
    transaction: &mut DbTxn,
    mut obj: UnknownObject,
    explanation: &str,
    commit: &mut CommitFn<'_>,
    args: UnknownArgs,
) -> Result<Vec<UnknownObject>, DbError> {
    let mut retval = Vec::new();
    match &mut obj {
        UnknownObject::Person(person) => {
            let mut surname = Surname::default();
            surname.set_surname("Unknown");
            let mut name = Name::default();
            name.add_surname(surname);
            name.set_type(NameType::from_value(NameType::UNKNOWN));
            person.set_primary_name(name);
        }
        UnknownObject::Family(family) => {
            family.set_relationship(FamilyRelType::from_value(FamilyRelType::UNKNOWN));
            let handle = family.handle().cloned().unwrap_or_default();
            for (_class, person_handle) in db.find_backlink_handles(&handle, Some(&["Person"])) {
                let person = db.get_person_from_handle(&person_handle)?;
                add_personref_to_family(family, &person);
            }
        }
        UnknownObject::Event(event) => match args.event_type {
            Some(event_type) => event.set_type(event_type),
            None => event.set_type(EventType::from_value(EventType::UNKNOWN)),
        },
        UnknownObject::Place(place) => {
            place.set_title(translate("Unknown"));
            place.name.set_value(translate("Unknown"));
        }
        UnknownObject::Source(source) => source.set_title(translate("Unknown")),
        UnknownObject::Citation(citation) => {
            let mut source = UnknownObject::Source(args.source.unwrap_or_default());
            if let UnknownObject::Source(s) = &mut source {
                s.set_title(translate("Unknown"));
                s.add_note(explanation.to_owned());
            }
            commit(db, transaction, &mut source, clock::time());
            citation.set_reference_handle(source.handle().cloned());
            retval.push(source);
        }
        UnknownObject::Repository(repository) => {
            repository.set_name(translate("Unknown"));
            repository.set_type(RepositoryType::from_value(RepositoryType::UNKNOWN));
        }
        UnknownObject::Media(media) => {
            media.set_path("image-missing.png");
            media.set_mime_type("image/png".to_owned());
            media.set_description(translate("Unknown"));
        }
        UnknownObject::Note(note) => {
            note.set_type(NoteType::from_value(NoteType::UNKNOWN));
            let text = translate("Unknown, created to replace a missing note object.");
            // Find the comma position, Arabic OK; positions count characters, as Python's do.
            let chars: Vec<char> = text.chars().collect();
            let comma_pos = chars
                .iter()
                .position(|c| *c == ',')
                .or_else(|| chars.iter().position(|c| *c == ARABIC_COMMA));
            let (link_start, link_end) = match comma_pos {
                Some(pos) => (pos as i64 + 2, chars.len() as i64 - 1),
                None => (0, chars.len() as i64),
            };
            if !text.is_empty() && link_end > link_start {
                let tag = StyledTextTag::new(
                    StyledTextTagType::from_value(StyledTextTagType::LINK),
                    Some(StyleValue::Str(format!(
                        "gramps://Note/handle/{explanation}"
                    ))),
                    vec![(link_start, link_end)],
                );
                note.set_styledtext(StyledText::new(text, vec![tag]));
            }
        }
        UnknownObject::Tag(tag) => {
            let count = TAG_COUNT.with(Cell::get);
            let name = translate("Unknown, was missing %(time)s (%(count)d)")
                .replace("%(time)s", &clock::strftime_x_x())
                .replace("%(count)d", &count.to_string());
            tag.set_name(name);
            TAG_COUNT.with(|c| c.set(count + 1));
        }
    }
    obj.add_note(explanation);
    commit(db, transaction, &mut obj, clock::time());
    retval.push(obj);
    Ok(retval)
}

/// `create_explanation_note`: the note the "Unknown" objects of an import point to.
pub fn create_explanation_note(dbase: &mut DbGeneric) -> Result<Note, DbError> {
    let text = translate("Objects referenced by this note were missing in a file imported on %s.")
        .replacen("%s", &clock::strftime_x_x(), 1);
    let mut note = Note::new(&text);
    note.set_handle(Some(create_id()));
    note.gramps_id = Some(dbase.find_next_note_gramps_id()?);
    Ok(note)
}

/// `add_personref_to_family`: set the parent and child references of the family that match the person.
pub fn add_personref_to_family(family: &mut Family, person: &Person) {
    let handle = family.handle().cloned().unwrap_or_default();
    let person_handle = person.handle().cloned();
    if person.get_family_handle_list().contains(&handle) {
        if person.get_gender() == Person::FEMALE && family.mother_handle.is_none() {
            family.set_mother_handle(person_handle.clone());
        } else if family.father_handle.is_none() {
            // This includes cases of Person.UNKNOWN and Person.OTHER
            family.set_father_handle(person_handle.clone());
        } else {
            family.set_mother_handle(person_handle.clone());
        }
    }
    if person.get_parent_family_handle_list().contains(&handle) {
        let mut childref = ChildRef {
            r#ref: person_handle,
            ..ChildRef::default()
        };
        childref.set_mother_relation(ChildRefType::from_value(ChildRefType::UNKNOWN));
        childref.set_father_relation(ChildRefType::from_value(ChildRefType::UNKNOWN));
        family.add_child_ref(childref);
    }
}
