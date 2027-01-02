//! The changes an AI assistant can make to a tree (`saga mcp --write`, `port/notes.md`, M9). A Saga addition.
//!
//! A [`Change`] names the objects by their IDs, so that it can first be made on a copy of the tree ([`crate::tree::rehearsal`]), shown to the user, then made again on the tree itself. While the tree is open in the application, the copy tells what the change does ([`record`]) and the application writes that ([`write`]). Nothing is deleted, merged or detached by these changes. The refusals written here are read by the assistant: they are in English.

use std::cell::RefCell;
use std::rc::Rc;

use saga_calc::ReadDb;
use saga_calc::records::list::events_of;
use saga_calc::records::search::{self, Look, Owner};
use saga_calc::records::{Act, act_of};
use saga_db::changes::{self, Refused, Watch};
use saga_db::dbconst::ObjKey;
use saga_db::generic::{DbError, DbGeneric, DbObject};
use saga_db::id::create_id;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::{self, DateBase};
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::{MediaRef, Rect};
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::surnamebase::SurnameBase;

use crate::citation_links;
use crate::edit::{self, EventTarget, SaveError, gid};
use crate::i18n::tr;
use crate::labels::record_page;
use crate::media::{MediaPaths, media_for_file, valid_rectangle};
use crate::person::{self, PersonEdit};
use crate::record_frame::{ImageFrames, Together, save_frames, together};
use crate::records::{self, Entry, NoSearch};
use crate::transcription::{self, Holder};

/// An object of the tree: its class and its ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    pub class: ObjKey,
    pub id: String,
}

impl Object {
    pub fn new(class: ObjKey, id: &str) -> Self {
        Object {
            class,
            id: id.to_owned(),
        }
    }
}

/// An object and a citation that are attached, seen from one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub object: Object,
    /// Whether the citation is the record of the event, or only mentions it: said for each event whose record Saga looks for, and for no other object.
    pub is_the_record: Option<bool>,
}

/// What to write in an event: `None` leaves the field as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EventEdit {
    /// A type Saga or the tree knows, in English or in the user's language.
    pub kind: Option<String>,
    pub date: Option<String>,
    /// The ID of a place of the tree.
    pub place: Option<String>,
    pub description: Option<String>,
}

/// What to write in a citation: `None` leaves the field as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CitationEdit {
    pub page: Option<String>,
    /// The number of the record, kept in the page (`saga_calc::recordnumber`).
    pub record_number: Option<String>,
    pub date: Option<String>,
    pub confidence: Option<i64>,
    /// The web address of the record, added to the links it has ([`citation_links::add`]).
    pub address: Option<String>,
}

/// Who is in a family, by their IDs: `None` and an empty list leave it as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FamilyEdit {
    pub father: Option<String>,
    pub mother: Option<String>,
    pub add_children: Vec<String>,
    pub relationship: Option<String>,
}

/// What to write in a task: `None` leaves it as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskEdit {
    pub text: Option<String>,
    /// The ID of an event of the person.
    pub event: Option<String>,
    pub done: Option<bool>,
    /// What was done about it, added to what is noted.
    pub look: Option<Look>,
}

/// A name to add to a person.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NameEdit {
    pub given: Option<String>,
    pub surname: Option<String>,
    /// A type Saga or the tree knows, in English or in the user's language; an alias without it.
    pub kind: Option<String>,
    pub date: Option<String>,
    /// The IDs of the citations of the records that give the name.
    pub citations: Vec<String>,
}

/// One change of a tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    AddPerson(PersonEdit),
    EditPerson {
        person: String,
        edit: PersonEdit,
    },
    AddFamily(FamilyEdit),
    EditFamily {
        family: String,
        edit: FamilyEdit,
    },
    /// An event of a person or a family.
    AddEvent {
        owner: Object,
        role: Option<String>,
        edit: EventEdit,
        citations: Vec<Link>,
    },
    EditEvent {
        event: String,
        edit: EventEdit,
    },
    /// A person who took part in an event, a witness for example.
    AddParticipant {
        event: String,
        person: String,
        role: String,
    },
    AddSource {
        title: String,
        author: String,
        publication: String,
    },
    AddCitation {
        source: String,
        edit: CitationEdit,
        /// The people, families and events it proves.
        supports: Vec<Link>,
    },
    EditCitation {
        citation: String,
        edit: CitationEdit,
    },
    EditMedia {
        media: String,
        title: Option<String>,
        date: Option<String>,
    },
    /// The text of a record, by its citation, or of an image: of its record then, or of the image itself when it has none.
    SaveTranscription {
        of: Object,
        text: String,
        /// Its translation, when the record is in another language; the one there is stays without it.
        translation: Option<String>,
    },
    /// All the frames of a record on one of its images, in the order they are read.
    FrameRecord {
        citation: String,
        media: String,
        /// In percent of the file as it is stored, not turned as its header says: as the window draws them.
        frames: Vec<Rect>,
        /// What the user was told takes the first frame too ([`framed_with`]).
        with: Vec<Object>,
    },
    /// A file of this computer, added to a person, a family, an event or a citation.
    AddMedia {
        file: String,
        title: Option<String>,
        to: Object,
    },
    /// A citation or a media object of the tree, added to another object.
    Attach {
        what: Object,
        to: Object,
        is_the_record: Option<bool>,
    },
    /// Whether a citation an event has is its record, or only mentions it.
    MarkRecord {
        citation: String,
        event: String,
        is_the_record: bool,
    },
    /// Something to do about a person, and the event it is about.
    AddTask {
        person: String,
        text: String,
        event: Option<String>,
    },
    /// A task, by the ID of its note.
    EditTask {
        task: String,
        edit: TaskEdit,
    },
    /// A note on a person or an event.
    AddNote {
        to: Object,
        text: String,
    },
    /// Another name of a person, beside the one they have.
    AddName {
        person: String,
        name: NameEdit,
    },
    /// Where the user looked for a record of a person that is still to be found.
    NoteSearch {
        person: String,
        act: Act,
        /// The family of a marriage; not needed when the person has one.
        family: Option<String>,
        look: Option<Look>,
        not_found: Option<bool>,
    },
}

impl Change {
    /// The object it changes; `None` when it adds one.
    pub fn target(&self) -> Option<Object> {
        Some(match self {
            Change::EditPerson { person, .. } => Object::new(ObjKey::Person, person),
            Change::EditFamily { family, .. } => Object::new(ObjKey::Family, family),
            Change::EditEvent { event, .. }
            | Change::AddParticipant { event, .. }
            | Change::MarkRecord { event, .. } => Object::new(ObjKey::Event, event),
            Change::EditCitation { citation, .. } | Change::FrameRecord { citation, .. } => {
                Object::new(ObjKey::Citation, citation)
            }
            Change::EditMedia { media, .. } => Object::new(ObjKey::Media, media),
            Change::SaveTranscription { of, .. } => of.clone(),
            Change::Attach { to, .. } | Change::AddNote { to, .. } => to.clone(),
            Change::AddName { person, .. } => Object::new(ObjKey::Person, person),
            Change::EditTask { task, .. } => Object::new(ObjKey::Note, task),
            Change::NoteSearch { person, .. } => Object::new(ObjKey::Person, person),
            _ => return None,
        })
    }

    /// The other objects of the tree it names.
    pub fn others(&self) -> Vec<Object> {
        let people = |edit: &PersonEdit| {
            let places = [&edit.birth.place, &edit.death.place];
            let places = places.into_iter().flatten();
            places
                .map(|id| Object::new(ObjKey::Place, id))
                .collect::<Vec<_>>()
        };
        let family = |edit: &FamilyEdit| {
            let people = edit.father.iter().chain(&edit.mother);
            people
                .chain(&edit.add_children)
                .map(|id| Object::new(ObjKey::Person, id))
                .collect::<Vec<_>>()
        };
        let place = |edit: &EventEdit| {
            let place = edit.place.iter();
            place
                .map(|id| Object::new(ObjKey::Place, id))
                .collect::<Vec<_>>()
        };
        match self {
            Change::AddPerson(edit) | Change::EditPerson { edit, .. } => people(edit),
            Change::AddFamily(edit) | Change::EditFamily { edit, .. } => family(edit),
            Change::AddEvent {
                owner,
                edit,
                citations,
                ..
            } => {
                let mut others = vec![owner.clone()];
                others.extend(place(edit));
                others.extend(citations.iter().map(|link| link.object.clone()));
                others
            }
            Change::EditEvent { edit, .. } => place(edit),
            Change::AddParticipant { person, .. } => vec![Object::new(ObjKey::Person, person)],
            Change::AddCitation {
                source, supports, ..
            } => {
                let mut others = vec![Object::new(ObjKey::Source, source)];
                others.extend(supports.iter().map(|link| link.object.clone()));
                others
            }
            Change::AddMedia { to, .. } => vec![to.clone()],
            Change::FrameRecord { media, .. } => vec![Object::new(ObjKey::Media, media)],
            Change::Attach { what, .. } => vec![what.clone()],
            Change::MarkRecord { citation, .. } => vec![Object::new(ObjKey::Citation, citation)],
            Change::AddTask { person, event, .. } => {
                let mut others = vec![Object::new(ObjKey::Person, person)];
                others.extend(event.iter().map(|id| Object::new(ObjKey::Event, id)));
                others
            }
            Change::EditTask { edit, .. } => {
                let event = edit.event.iter();
                event.map(|id| Object::new(ObjKey::Event, id)).collect()
            }
            Change::NoteSearch { family, .. } => {
                let family = family.iter();
                family.map(|id| Object::new(ObjKey::Family, id)).collect()
            }
            Change::AddName { name, .. } => {
                let citations = name.citations.iter();
                citations
                    .map(|id| Object::new(ObjKey::Citation, id))
                    .collect()
            }
            Change::AddSource { .. }
            | Change::AddNote { .. }
            | Change::EditCitation { .. }
            | Change::EditMedia { .. }
            | Change::SaveTranscription { .. } => Vec::new(),
        }
    }
}

fn refused(message: String) -> SaveError {
    SaveError::Dialog {
        title: message,
        text: String::new(),
    }
}

/// The object with this ID.
fn find<T: DbObject>(db: &DbGeneric, id: &str) -> Result<T, SaveError> {
    db.get_from_saga_id(id)?
        .ok_or_else(|| refused(format!("No {:?} with the ID “{id}”.", T::KEY)))
}

fn handle_of<T: DbObject>(db: &DbGeneric, id: &str) -> Result<Handle, SaveError> {
    Ok(find::<T>(db, id)?.handle().cloned().unwrap_or_default())
}

/// A type by its name, in English or in the user's language, in any case; a name neither Saga nor the tree (`known`) has is refused, for a misspelt type would quietly become a new one.
fn type_named<T: SagaType>(name: &str, known: &[String]) -> Result<T, SaveError> {
    let same = |other: &str| other.to_lowercase() == name.trim().to_lowercase();
    if let Some(xml) = T::get_standard_xml().into_iter().find(|xml| same(xml)) {
        return Ok(T::from_xml_str(xml));
    }
    let names = T::get_standard_names();
    if let Some(name) = names.iter().chain(known).find(|name| same(name)) {
        return Ok(T::from_string(name));
    }
    Err(refused(format!(
        "“{name}” is not a type Saga knows: {}.",
        T::get_standard_xml().join(", ")
    )))
}

/// Write a date as typed, in place of the old one with its quality and calendar.
fn write_date(object: &mut dyn DateBase, text: &str) -> Result<(), SaveError> {
    object.set_date_object(Default::default());
    datebase::set_date(object, text);
    if text.trim().is_empty() || !datebase::get_date_valid(object) {
        return Err(refused(format!("The date “{text}” is not understood.")));
    }
    Ok(())
}

fn write_event(db: &DbGeneric, event: &mut Event, edit: &EventEdit) -> Result<(), SaveError> {
    if let Some(kind) = &edit.kind {
        event.set_type(type_named(kind, &db.get_event_types())?);
    }
    if let Some(date) = &edit.date {
        write_date(event, date)?;
    }
    if let Some(place) = &edit.place {
        event.place = handle_of::<Place>(db, place)?;
    }
    if let Some(description) = &edit.description {
        event.description = description.trim().to_owned();
    }
    Ok(())
}

fn write_citation(citation: &mut Citation, edit: &CitationEdit) -> Result<(), SaveError> {
    if let Some(page) = &edit.page {
        citation.page = page.trim().to_owned();
    }
    if let Some(number) = &edit.record_number {
        let place = saga_calc::recordnumber::split(&citation.page).place;
        citation.page = record_page(&citation.page, &place, number);
    }
    if let Some(date) = &edit.date {
        write_date(citation, date)?;
    }
    if let Some(confidence) = edit.confidence {
        citation.confidence = confidence;
    }
    if let Some(address) = &edit.address
        && !citation_links::is_address(address)
    {
        return Err(refused(format!(
            "“{address}” is not a web address: give it whole, from https:// on, and nothing else. A link is not taken away here: the user does it in Saga."
        )));
    }
    Ok(())
}

fn write_family(db: &DbGeneric, family: &mut Family, edit: &FamilyEdit) -> Result<(), SaveError> {
    for (id, place, name) in [
        (&edit.father, &mut family.father_handle, "father"),
        (&edit.mother, &mut family.mother_handle, "mother"),
    ] {
        let Some(id) = id else { continue };
        if place.as_ref().is_some_and(|h| !h.is_empty()) {
            return Err(refused(format!(
                "The family has a {name} already: to put someone else, the user does it in Saga."
            )));
        }
        *place = Some(handle_of::<Person>(db, id)?);
    }
    for id in &edit.add_children {
        let handle = handle_of::<Person>(db, id)?;
        let there = |c: &ChildRef| c.r#ref.as_ref() == Some(&handle);
        if family.child_ref_list.iter().any(there) {
            return Err(refused(format!("{id} is a child of the family already.")));
        }
        let mut child = ChildRef::new();
        child.r#ref = Some(handle);
        family.child_ref_list.push(child);
    }
    if let Some(relationship) = &edit.relationship {
        family.set_relationship(type_named::<FamilyRelType>(
            relationship,
            &db.get_family_relation_types(),
        )?);
    }
    Ok(())
}

/// Load the object, let `work` change it, and commit it.
fn with_object<T: DbObject>(
    db: &mut DbGeneric,
    trans: &mut saga_db::DbTxn,
    handle: &str,
    work: impl FnOnce(&mut T),
) -> Result<(), DbError> {
    let mut object: T = db.get_from_handle(handle)?;
    work(&mut object);
    db.commit(&mut object, trans, None);
    Ok(())
}

/// The handle of an object that can hold what [`refer`] adds, checked before the transaction.
fn holder(db: &DbGeneric, object: &Object, what: ObjKey) -> Result<Handle, SaveError> {
    match (object.class, what) {
        (ObjKey::Person, _) => handle_of::<Person>(db, &object.id),
        (ObjKey::Family, _) => handle_of::<Family>(db, &object.id),
        (ObjKey::Event, _) => handle_of::<Event>(db, &object.id),
        (ObjKey::Citation, ObjKey::Media) => handle_of::<Citation>(db, &object.id),
        (ObjKey::Media, ObjKey::Citation) => handle_of::<Media>(db, &object.id),
        _ => Err(refused(format!(
            "A {what:?} cannot be added to a {:?}.",
            object.class
        ))),
    }
}

/// Add to an object ([`holder`]) a reference to a citation or a media object, unless it has one.
fn refer(
    db: &mut DbGeneric,
    trans: &mut saga_db::DbTxn,
    class: ObjKey,
    owner: &str,
    what: ObjKey,
    handle: &Handle,
) -> Result<(), DbError> {
    fn picture(object: &mut dyn MediaBase, handle: &Handle) {
        if !object.has_media_reference(handle) {
            let mut media_ref = MediaRef::new();
            media_ref.r#ref = Some(handle.clone());
            object.add_media_reference(media_ref);
        }
    }
    let cite = |object: &mut dyn CitationBase| {
        object.add_citation(handle.clone());
    };
    match (class, what) {
        (ObjKey::Person, ObjKey::Citation) => with_object::<Person>(db, trans, owner, |o| cite(o)),
        (ObjKey::Person, _) => with_object::<Person>(db, trans, owner, |o| picture(o, handle)),
        (ObjKey::Family, ObjKey::Citation) => with_object::<Family>(db, trans, owner, |o| cite(o)),
        (ObjKey::Family, _) => with_object::<Family>(db, trans, owner, |o| picture(o, handle)),
        (ObjKey::Event, ObjKey::Citation) => with_object::<Event>(db, trans, owner, |o| cite(o)),
        (ObjKey::Event, _) => with_object::<Event>(db, trans, owner, |o| picture(o, handle)),
        (ObjKey::Media, _) => with_object::<Media>(db, trans, owner, |o| cite(o)),
        (_, _) => with_object::<Citation>(db, trans, owner, |o| picture(o, handle)),
    }
}

/// Refuse a citation attached without the answer that an event whose record Saga looks for needs, or with one that means nothing there.
fn check_record(event: Option<&Event>, id: &str, said: Option<bool>) -> Result<(), SaveError> {
    let act = event.and_then(|event| act_of(&event.r#type));
    match (act, said) {
        (Some(_), None) => Err(refused(format!(
            "Say with “is_the_record” whether the citation is the record of this {} ({id}): true when it was drawn up for this very event, false when it only mentions it. The record then stays to be found.",
            event.map(|e| e.r#type.to_string()).unwrap_or_default(),
        ))),
        (None, Some(_)) => Err(refused(format!(
            "Leave “is_the_record” out for {id}: Saga looks for the record of a birth, a baptism, a marriage, a death or a burial, and of nothing else."
        ))),
        _ => Ok(()),
    }
}

/// [`check_record`] for an object of the tree.
fn check_link(db: &DbGeneric, to: &Object, said: Option<bool>) -> Result<(), SaveError> {
    let event = match to.class {
        ObjKey::Event => Some(find::<Event>(db, &to.id)?),
        _ => None,
    };
    check_record(event.as_ref(), &to.id, said)
}

/// Write on an event of the tree whether a citation is its record.
fn mark(
    db: &mut DbGeneric,
    trans: &mut saga_db::DbTxn,
    event: &str,
    citation: &Citation,
    is: bool,
) -> Result<(), DbError> {
    let mut event = db.get_event_from_handle(event)?;
    records::mark_record(db, &mut event, citation, is);
    db.commit(&mut event, trans, None);
    Ok(())
}

/// A text on one line, without the spaces around it.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The refusal of a note or a name that `db` has already, on the person or the event of the change. [`make`] leaves out the private ones, which the assistant may not see: it would learn that they exist. Who knows what it sees asks with `private` on that view.
pub fn there_already(
    db: &dyn ReadDb,
    change: &Change,
    private: bool,
) -> Result<Option<String>, DbError> {
    let counts = |is_private: bool| private || !is_private;
    Ok(match change {
        Change::AddNote { to, text } => {
            let notes = match to.class {
                ObjKey::Person => db.get_person_from_saga_id(&to.id)?.map(|o| o.note_list),
                ObjKey::Event => db.get_event_from_saga_id(&to.id)?.map(|o| o.note_list),
                _ => None,
            };
            let same = |handle: &Handle| {
                db.get_note_from_handle(handle)
                    .is_ok_and(|note| counts(note.private) && note.get().trim() == text.trim())
            };
            let there = notes.unwrap_or_default().iter().any(same);
            there.then(|| format!("{} has this note already.", to.id))
        }
        Change::AddName { person: id, name } => {
            let words = |given: &str, surname: &str| {
                (
                    one_line(given).to_lowercase(),
                    one_line(surname).to_lowercase(),
                )
            };
            let new = words(
                name.given.as_deref().unwrap_or_default(),
                name.surname.as_deref().unwrap_or_default(),
            );
            let same = |other: &Name| {
                counts(other.private) && words(other.get_first_name(), &other.get_surname()) == new
            };
            let person = db.get_person_from_saga_id(id)?.unwrap_or_default();
            let there = same(&person.primary_name) || person.alternate_names.iter().any(same);
            there.then(|| format!("{id} has this name already."))
        }
        _ => None,
    })
}

/// Add a note to a person or an event.
fn add_note(db: &mut DbGeneric, to: &Object, text: &str) -> Result<(), SaveError> {
    fn add<T: DbObject + NoteBase>(
        db: &mut DbGeneric,
        id: &str,
        text: &str,
    ) -> Result<(), SaveError> {
        let mut object: T = find(db, id)?;
        let mut note = Note::default();
        note.set(text);
        db.with_txn(&tr("Add Note"), |db, trans| -> Result<(), DbError> {
            let handle = db.add(&mut note, trans, true)?;
            object.add_note(handle);
            db.commit(&mut object, trans, None);
            Ok(())
        })?;
        Ok(())
    }
    let text = text.trim();
    if text.is_empty() {
        return Err(refused("A note has a text.".to_owned()));
    }
    match to.class {
        ObjKey::Person => add::<Person>(db, &to.id, text),
        ObjKey::Event => add::<Event>(db, &to.id, text),
        _ => Err(refused(
            "A note is added to a person or an event.".to_owned(),
        )),
    }
}

/// Add another name to a person.
fn add_name(db: &mut DbGeneric, id: &str, edit: &NameEdit) -> Result<(), SaveError> {
    let mut person: Person = find(db, id)?;
    let written = |text: &Option<String>| one_line(text.as_deref().unwrap_or_default());
    let (given, surname) = (written(&edit.given), written(&edit.surname));
    if given.is_empty() && surname.is_empty() {
        return Err(refused(
            "A name has a given name or a surname: give one, or both.".to_owned(),
        ));
    }
    let mut name = edit::other_name();
    if let Some(kind) = &edit.kind {
        name.set_type(type_named(kind, &db.get_name_types())?);
    }
    name.set_first_name(given);
    let mut surnames = name.get_surname_list().clone();
    surnames[0].set_surname(surname);
    name.set_surname_list(surnames);
    if let Some(date) = &edit.date {
        write_date(&mut name, date)?;
    }
    for citation in &edit.citations {
        name.add_citation(handle_of::<Citation>(db, citation)?);
    }
    person.add_alternate_name(name);
    edit::save_person(db, &mut person)?;
    Ok(())
}

/// Make a change, and return the object added or changed. All of it is made, or nothing.
pub fn make(db: &mut DbGeneric, change: &Change) -> Result<Object, SaveError> {
    let done = |class: ObjKey, id: String| Ok(Object { class, id });
    if let Some(why) = there_already(db, change, false)? {
        return Err(refused(why));
    }
    match change {
        Change::AddPerson(edit) => {
            let prepared = person::prepare(db, None, edit)?;
            done(ObjKey::Person, gid(&person::save(db, prepared)?))
        }
        Change::EditPerson { person: id, edit } => {
            let prepared = person::prepare(db, Some(find(db, id)?), edit)?;
            done(ObjKey::Person, gid(&person::save(db, prepared)?))
        }
        Change::AddFamily(edit) => {
            let mut family = Family {
                handle: Some(create_id()),
                ..Family::default()
            };
            write_family(db, &mut family, edit)?;
            let (father, mother) = (family.get_father_handle(), family.get_mother_handle());
            if let Some(warning) = edit::check_for_existing_family(db, father, mother, None, true) {
                return Err(refused(warning.text));
            }
            edit::save_family(db, &mut family)?;
            done(ObjKey::Family, gid(&family))
        }
        Change::EditFamily { family: id, edit } => {
            let mut family: Family = find(db, id)?;
            write_family(db, &mut family, edit)?;
            edit::save_family(db, &mut family)?;
            done(ObjKey::Family, gid(&family))
        }
        Change::AddEvent {
            owner,
            role,
            edit,
            citations,
        } => {
            let handle = holder(db, owner, ObjKey::Event)?;
            let (target, usual) = match owner.class {
                ObjKey::Person => (EventTarget::Person(handle), EventRoleType::PRIMARY),
                ObjKey::Family => (EventTarget::Family(handle), EventRoleType::FAMILY),
                _ => {
                    return Err(refused(
                        "An event belongs to a person or a family.".to_owned(),
                    ));
                }
            };
            let role = match role {
                Some(role) => type_named(role, &db.get_event_roles())?,
                None => EventRoleType::from_value(usual),
            };
            let mut event = Event::new();
            write_event(db, &mut event, edit)?;
            for link in citations {
                let citation: Citation = find(db, &link.object.id)?;
                check_record(Some(&event), &link.object.id, link.is_the_record)?;
                event.add_citation(citation.handle.clone().unwrap_or_default());
                if let Some(is) = link.is_the_record {
                    records::mark_record(db, &mut event, &citation, is);
                }
            }
            edit::save_event_for(db, &target, &mut event, role, None)?;
            done(ObjKey::Event, gid(&event))
        }
        Change::EditEvent { event: id, edit } => {
            let mut event: Event = find(db, id)?;
            write_event(db, &mut event, edit)?;
            edit::save_event(db, &mut event)?;
            done(ObjKey::Event, id.clone())
        }
        Change::AddParticipant {
            event,
            person,
            role,
        } => {
            let handle = handle_of::<Event>(db, event)?;
            let role: EventRoleType = type_named(role, &db.get_event_roles())?;
            let mut who: Person = find(db, person)?;
            let there = |r: &EventRef| r.r#ref.as_ref() == Some(&handle);
            if who.event_ref_list.iter().any(there) {
                return Err(refused(format!("{person} takes part in {event} already.")));
            }
            let mut event_ref = EventRef::new();
            event_ref.r#ref = Some(handle);
            event_ref.set_role(role);
            who.add_event_ref(event_ref);
            db.with_txn(&tr("Modify Event"), |db, trans| -> Result<(), DbError> {
                db.set_birth_death_index(&mut who)?;
                db.commit(&mut who, trans, None);
                Ok(())
            })?;
            done(ObjKey::Event, event.clone())
        }
        Change::AddSource {
            title,
            author,
            publication,
        } => {
            let mut source = Source::new();
            source.title = title.trim().to_owned();
            source.author = author.trim().to_owned();
            source.pubinfo = publication.trim().to_owned();
            edit::save_source(db, &mut source)?;
            done(ObjKey::Source, gid(&source))
        }
        Change::AddCitation {
            source,
            edit,
            supports,
        } => {
            let mut citation = Citation::new();
            citation.source_handle = Some(handle_of::<Source>(db, source)?);
            write_citation(&mut citation, edit)?;
            let mut holders = Vec::new();
            for Link {
                object,
                is_the_record,
            } in supports
            {
                let owner = holder(db, object, ObjKey::Citation)?;
                check_link(db, object, *is_the_record)?;
                holders.push((object.class, owner, *is_the_record));
            }
            let msg = tr("Add Citation (%s)").replace("%s", &citation.page);
            db.with_txn(&msg, |db, trans| -> Result<(), DbError> {
                if let Some(address) = &edit.address {
                    citation_links::add(db, &mut citation, address, trans)?;
                }
                let handle = db.add(&mut citation, trans, true)?;
                for (class, owner, is) in &holders {
                    refer(db, trans, *class, owner, ObjKey::Citation, &handle)?;
                    if let Some(is) = is {
                        mark(db, trans, owner, &citation, *is)?;
                    }
                }
                Ok(())
            })?;
            done(ObjKey::Citation, gid(&citation))
        }
        Change::EditCitation { citation: id, edit } => {
            let mut citation: Citation = find(db, id)?;
            write_citation(&mut citation, edit)?;
            let address = edit.address.as_deref().unwrap_or_default();
            edit::save_citation_with(db, &mut citation, "", address, &[])?;
            done(ObjKey::Citation, id.clone())
        }
        Change::EditMedia {
            media: id,
            title,
            date,
        } => {
            let mut media: Media = find(db, id)?;
            if let Some(title) = title {
                media.desc = title.trim().to_owned();
            }
            if let Some(date) = date {
                write_date(&mut media, date)?;
            }
            // Not `edit::save_media`, which refuses a media object whose file is missing.
            let msg = tr("Edit Media Object (%s)").replace("%s", &media.desc);
            db.with_txn(&msg, |db, trans| -> Result<(), DbError> {
                db.commit(&mut media, trans, None);
                Ok(())
            })?;
            done(ObjKey::Media, id.clone())
        }
        Change::SaveTranscription {
            of,
            text,
            translation,
        } => {
            let holder = if of.class == ObjKey::Citation {
                Holder::Citation(handle_of::<Citation>(db, &of.id)?)
            } else {
                let media = handle_of::<Media>(db, &of.id)?;
                transcription::holder_of(db, &media).ok_or_else(|| {
                    refused(
                        "This image shows several records: give the citation of the one the text is of."
                            .to_owned(),
                    )
                })?
            };
            match translation.as_deref().filter(|t| !t.trim().is_empty()) {
                Some(translation) => {
                    let (original, _) = saga_calc::translation::split(text);
                    transcription::correct(db, &holder, None, original, Some(translation))?
                }
                None => transcription::keep(db, &holder, text)?,
            };
            done(of.class, of.id.clone())
        }
        Change::FrameRecord {
            citation,
            media,
            frames,
            with,
        } => {
            if framed_with(db, citation, media)? != *with {
                return Err(refused(
                    "Another change gives this frame to other people or records than those the user was shown. Save the changes before it, then prepare it again."
                        .to_owned(),
                ));
            }
            frame(db, citation, media, frames)?;
            done(ObjKey::Citation, citation.clone())
        }
        Change::AddMedia { file, title, to } => {
            let mut media = new_media(db, file)?;
            if let Some(title) = title {
                media.desc = title.trim().to_owned();
            }
            let owner = holder(db, to, ObjKey::Media)?;
            let msg = tr("Add Media Object (%s)").replace("%s", &media.desc);
            db.with_txn(&msg, |db, trans| -> Result<(), DbError> {
                let handle = db.add(&mut media, trans, true)?;
                refer(db, trans, to.class, &owner, ObjKey::Media, &handle)
            })?;
            done(ObjKey::Media, gid(&media))
        }
        Change::Attach {
            what,
            to,
            is_the_record,
        } => {
            let owner = holder(db, to, what.class)?;
            let handle = match what.class {
                ObjKey::Citation => {
                    let handle = handle_of::<Citation>(db, &what.id)?;
                    check_link(db, to, *is_the_record)?;
                    handle
                }
                ObjKey::Media if is_the_record.is_some() => {
                    return Err(refused(
                        "“is_the_record” is about a citation, not an image.".to_owned(),
                    ));
                }
                ObjKey::Media => handle_of::<Media>(db, &what.id)?,
                _ => {
                    return Err(refused(
                        "Only a citation or a media object is attached.".to_owned(),
                    ));
                }
            };
            let msg = tr("Attach %s").replace("%s", &what.id);
            db.with_txn(&msg, |db, trans| {
                refer(db, trans, to.class, &owner, what.class, &handle)?;
                if let Some(is) = is_the_record {
                    let citation = db.get_citation_from_handle(&handle)?;
                    mark(db, trans, &owner, &citation, *is)?;
                }
                Ok::<_, DbError>(())
            })?;
            done(to.class, to.id.clone())
        }
        Change::MarkRecord {
            citation: id,
            event: event_id,
            is_the_record,
        } => {
            let event: Event = find(db, event_id)?;
            let citation: Citation = find(db, id)?;
            let handle = citation.handle.unwrap_or_default();
            if !event.citation_list.contains(&handle) {
                return Err(refused(format!(
                    "{id} is not attached to {event_id}: use attach, with “is_the_record”."
                )));
            }
            check_record(Some(&event), event_id, Some(*is_the_record))?;
            let event = event.handle.unwrap_or_default();
            records::set_is_record(db, &event, &handle, *is_the_record)?;
            done(ObjKey::Event, event_id.clone())
        }
        Change::AddTask {
            person,
            text,
            event,
        } => {
            let owner = Owner::Person(handle_of::<Person>(db, person)?);
            let entry = Entry {
                act: None,
                title: task_title(text)?,
                looks: Vec::new(),
                not_found: false,
                event: task_event(db, &owner, event.as_deref())?,
                done: false,
                owner,
            };
            records::save_search(db, None, &entry)?;
            let person: Person = find(db, person)?;
            let note = person.note_list.last().cloned().unwrap_or_default();
            let note = db.get_note_from_handle(&note)?;
            done(ObjKey::Note, gid(&note))
        }
        Change::AddNote { to, text } => {
            add_note(db, to, text)?;
            done(to.class, to.id.clone())
        }
        Change::AddName { person, name } => {
            add_name(db, person, name)?;
            done(ObjKey::Person, person.clone())
        }
        Change::EditTask { task: id, edit } => {
            let task = search::of_note(db, &handle_of::<Note>(db, id)?)
                .ok_or_else(|| refused(format!("The note {id} is not a task.")))?;
            if task.act.is_some() {
                return Err(refused(format!(
                    "{id} is about a record to find, not a task: it is over once the record has its source (add_citation). To say where it was looked for, use note_search."
                )));
            }
            let mut entry = Entry::of(&task);
            if let Some(text) = &edit.text {
                entry.title = task_title(text)?;
            }
            if edit.event.is_some() {
                entry.event = task_event(db, &task.owner, edit.event.as_deref())?;
            }
            entry.done = edit.done.unwrap_or(task.done);
            entry.looks.extend(edit.look.clone());
            records::save_search(db, Some(&task), &entry)?;
            done(ObjKey::Note, id.clone())
        }
        Change::NoteSearch {
            person: id,
            act,
            family,
            look,
            not_found,
        } => {
            let person: Person = find(db, id)?;
            let family = match family {
                Some(family) => Some(handle_of::<Family>(db, family)?),
                None => None,
            };
            let record = records::to_find(db, &person, *act, family.as_deref())
                .map_err(|why| refused(no_search(&why).to_owned()))?;
            let mut entry = match &record.search {
                Some(known) => Entry::of(known),
                None => Entry {
                    owner: match record.family {
                        Some(family) => Owner::Family(family),
                        None => Owner::Person(person.handle.unwrap_or_default()),
                    },
                    act: Some(*act),
                    title: String::new(),
                    looks: Vec::new(),
                    not_found: false,
                    event: None,
                    done: false,
                },
            };
            entry.looks.extend(look.clone());
            entry.not_found = not_found.unwrap_or(entry.not_found);
            records::keep_search(db, record.search.as_ref(), &entry)?;
            done(ObjKey::Person, id.clone())
        }
    }
}

/// Why a search is refused, without what the assistant may not see: a source can be private.
pub fn no_search(why: &NoSearch) -> &'static str {
    match why {
        NoSearch::NotExpected => {
            "This record is not expected of this person: they may be alive, or the tree has no such marriage."
        }
        NoSearch::Which(_) => "This person has several marriages: give “family”.",
        NoSearch::Found(_) => {
            "This record has its source already: there is nothing to look for any more."
        }
    }
}

/// The words of a task. Those that name a record would be read as a search for it.
fn task_title(text: &str) -> Result<String, SaveError> {
    let acts = [Act::Birth, Act::Marriage, Act::Death];
    let title = one_line(text);
    if acts.iter().any(|act| search::title_word(*act).is(&title)) {
        return Err(refused(format!(
            "“{title}” is the name of a record: Saga follows it without a task. Say what is to be done, or use note_search to say where it was looked for."
        )));
    }
    Ok(title)
}

/// The event of a task, which is one of its person or of their couples.
fn task_event(
    db: &DbGeneric,
    owner: &Owner,
    event: Option<&str>,
) -> Result<Option<Handle>, SaveError> {
    let Some(id) = event else { return Ok(None) };
    let event = handle_of::<Event>(db, id)?;
    let people = match owner {
        Owner::Person(person) => vec![person.clone()],
        Owner::Family(family) => {
            let family = db.get_family_from_handle(family)?;
            let couple = [family.father_handle, family.mother_handle];
            couple.into_iter().flatten().collect()
        }
    };
    for person in people {
        if events_of(db, &db.get_person_from_handle(&person)?).contains(&event) {
            return Ok(Some(event));
        }
    }
    Err(refused(format!(
        "The event {id} is not one of this person, nor of their couple."
    )))
}

/// The people and the other citations that take the first frame of a record with it ([`together`]).
pub fn framed_with(db: &DbGeneric, citation: &str, media: &str) -> Result<Vec<Object>, SaveError> {
    let record = handle_of::<Citation>(db, citation)?;
    let image = handle_of::<Media>(db, media)?;
    let Together { people, citations } = together(db, &record, &image).unwrap_or_default();
    let mut with: Vec<Object> = Vec::new();
    for (person, _) in people {
        let person = Object::new(ObjKey::Person, &gid(&db.get_person_from_handle(&person)?));
        if !with.contains(&person) {
            with.push(person);
        }
    }
    let others = citations
        .iter()
        .filter(|c| c.handle.as_ref() != Some(&record));
    with.extend(others.map(|c| Object::new(ObjKey::Citation, &gid(c))));
    Ok(with)
}

/// Write the frames of a record, or say why not.
fn frame(
    db: &mut DbGeneric,
    citation: &str,
    media: &str,
    frames: &[Rect],
) -> Result<(), SaveError> {
    let owner = handle_of::<Citation>(db, citation)?;
    let image = handle_of::<Media>(db, media)?;
    let there = ImageFrames::of(db, &image);
    let Some(record) = there.place_of(&owner) else {
        return Err(refused(format!(
            "{citation} is not a record of the image {media}: attach the image to its citation first. An online tree is a source, not a record."
        )));
    };
    if frames.iter().any(|f| valid_rectangle(Some(*f)).is_none()) {
        return Err(refused(
            "A frame is a part of the image, not the whole of it. When the record fills the image, it needs none."
                .to_owned(),
        ));
    }
    let count = there.frames_of(record).len();
    if frames.len() < count.max(1) {
        return Err(refused(format!(
            "{citation} has {count} frames on {media}: give them all, in the order they are read. None is taken away here: the user does it in Saga."
        )));
    }
    save_frames(db, &owner, &image, frames)?;
    Ok(())
}

/// Keeps what is changed.
#[derive(Debug, Default)]
struct Recorder(Rc<RefCell<Vec<changes::Change>>>);

impl Watch for Recorder {
    fn ask(&mut self, _: &changes::Change) -> Result<(), Refused> {
        Ok(())
    }

    fn done(&mut self, change: &changes::Change, written: bool) {
        if written {
            self.0.borrow_mut().push(change.clone());
        }
    }
}

/// [`make`] a change on a copy of the tree, and return with the object what it changed there, for the application that has the tree open to [`write`] it; `None` when the tree said so already.
pub fn record(
    copy: &mut DbGeneric,
    change: &Change,
) -> Result<(Object, Option<changes::Change>), SaveError> {
    let heard = Rc::default();
    copy.set_watch(Some(Box::new(Recorder(Rc::clone(&heard)))));
    let made = make(copy, change);
    copy.set_watch(None);
    Ok((made?, changes::Change::merged(heard.take())))
}

/// Write in the open tree what a change did on a copy of it ([`record`]). `DbError::Changed` when a record is not any more as the copy had it; nothing is written then. The user undoes it as what they did themselves.
pub fn write(db: &mut DbGeneric, change: &changes::Change) -> Result<(), DbError> {
    db.apply_own(change)
}

/// The media object of a file the tree does not have yet. A PDF is left to the application, which takes its scans out of it.
fn new_media(db: &DbGeneric, file: &str) -> Result<Media, SaveError> {
    let path = std::path::Path::new(file);
    if !path.is_absolute() || !path.is_file() {
        return Err(refused(format!(
            "“{file}” is not a file: give its whole path."
        )));
    }
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
    {
        return Err(refused(
            "A PDF is added in Saga, which takes the images out of it.".to_owned(),
        ));
    }
    let media = media_for_file(&MediaPaths::of(db), path)
        .ok_or_else(|| refused(format!("Saga does not take this file: “{file}”.")))?;
    let same = |m: &Media| m.path == media.path || m.checksum == media.checksum;
    if let Some(there) = db.iter_media().filter_map(Result::ok).find(same) {
        return Err(refused(format!(
            "The tree has this file already: it is {}. Attach it.",
            gid(&there)
        )));
    }
    Ok(media)
}
