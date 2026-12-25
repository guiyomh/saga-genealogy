//! Saving the form that edits a person on one page: the person, their vital events and occupations, with the sources, the people present and the notes of each, all in one transaction, so that one Undo takes everything back. A Saga addition: in Gramps, each editor opened from `EditPerson` saves on its own. The rules of `EditPerson.save` apply ([`edit::check_person`]).
//!
//! The form gives each event as it is to be ([`EventForm`]); [`find_event`] and [`participants`] read what it shows of the tree.

use saga_calc::tool::normalizesources::{self, Wording};
use saga_db::generic::{DbError, DbGeneric, DbObject};
use saga_db::txn::DbTxn;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::placebase::PlaceBase;
use saga_model::placename::PlaceName;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::surnamebase::SurnameBase;

use crate::edit::{self, SaveError, Saved, check_person, empty_person, gid};
use crate::i18n::tr;
use crate::media::{MediaPaths, media_for_file};

/// The types of a vital event of the form: the first is that of a new one, the others stand for it.
pub const BIRTH_TYPES: &[i32] = &[EventType::BIRTH];
pub const BAPTISM_TYPES: &[i32] = &[EventType::BAPTISM, EventType::CHRISTEN];
pub const DEATH_TYPES: &[i32] = &[EventType::DEATH];
pub const BURIAL_TYPES: &[i32] = &[EventType::BURIAL, EventType::CREMATION];

/// A new source of an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewCitation {
    /// The web address of the record.
    Link(String),
    /// A source of the tree, and the place in it.
    Source { handle: Handle, page: String },
    /// A new source by its title, and the place in it.
    Title { title: String, page: String },
}

/// A note of the form: one of the tree, with its text, or a new one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteForm {
    pub handle: Option<Handle>,
    pub text: String,
}

/// Someone present at an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    Tree(Handle),
    New {
        given: String,
        surname: String,
        gender: i64,
    },
}

/// Someone to add to an event, with their role (a value of `EventRoleType`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewParticipant {
    pub who: Who,
    pub role: i32,
}

/// An event of the form, as it is to be.
#[derive(Debug, Clone, Default)]
pub struct EventForm {
    /// The event with its type, date, place of the tree, description and the citations it keeps; without handle for a new one.
    pub event: Event,
    /// The name of a new place, in place of the event's.
    pub new_place: Option<String>,
    pub citations: Vec<NewCitation>,
    /// Image files of the record: they go to the last new citation, else to the event's first one, else to the event.
    pub images: Vec<std::path::PathBuf>,
    /// Every plain note the form shows; one of the tree left empty is taken off the event.
    pub notes: Vec<NoteForm>,
    pub participants: Vec<NewParticipant>,
    /// The people whose reference to the event is taken off.
    pub removed_participants: Vec<Handle>,
    /// The event is to be deleted, with every reference to it.
    pub remove: bool,
}

/// What the form saves.
#[derive(Debug, Clone)]
pub struct PersonForm {
    pub person: Person,
    pub events: Vec<EventForm>,
    pub notes: Vec<NoteForm>,
    /// The words written in the tree for a link.
    pub wording: Wording,
}

/// Someone an event names, besides the person of the form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Participant {
    pub handle: Handle,
    pub name: String,
    pub role: EventRoleType,
}

/// The primary event of `types` that the form shows for a person: the birth and the death are those the person refers to as such, the others the first of their types.
pub fn find_event(db: &DbGeneric, person: &Person, types: &[i32]) -> Option<Event> {
    let handle = |event_ref: Option<&EventRef>| event_ref.and_then(|r| r.r#ref.clone());
    if types == BIRTH_TYPES || types == DEATH_TYPES {
        let event_ref = if types == BIRTH_TYPES {
            person.get_birth_ref()
        } else {
            person.get_death_ref()
        };
        return db.get_event_from_handle(&handle(event_ref)?).ok();
    }
    events_of(db, person, types).into_iter().next()
}

/// The primary events of `types` of a person, in their order.
pub fn events_of(db: &DbGeneric, person: &Person, types: &[i32]) -> Vec<Event> {
    person
        .get_event_ref_list()
        .iter()
        .filter(|r| r.get_role().is_primary())
        .filter_map(|r| r.r#ref.as_ref())
        .filter_map(|h| db.get_event_from_handle(h).ok())
        .filter(|event| types.contains(&event.get_type().value()))
        .collect()
}

/// The people an event names, but `person`.
pub fn participants(db: &DbGeneric, event: &str, person: &str) -> Vec<Participant> {
    db.find_backlink_handles(event, Some(&["Person"]))
        .into_iter()
        .filter(|(_, handle)| handle != person)
        .filter_map(|(_, handle)| {
            let other = db.get_person_from_handle(&handle).ok()?;
            let role = other
                .get_event_ref_list()
                .iter()
                .find(|r| r.r#ref.as_deref() == Some(event))?
                .get_role()
                .clone();
            Some(Participant {
                name: saga_calc::display_name::displayer()
                    .display(&other)
                    .unwrap_or_default(),
                handle,
                role,
            })
        })
        .collect()
}

/// Whether the form edits a note in place: a text with links or styles is edited in the note editor, which keeps them.
pub fn is_plain(note: &Note) -> bool {
    note.text.tags.is_empty()
}

fn name_of(person: &Person) -> String {
    saga_calc::display_name::displayer()
        .display(person)
        .unwrap_or_default()
}

fn differs<T: DbObject + BasicPrimaryObject + Default>(db: &DbGeneric, obj: &T) -> bool {
    match obj.get_handle().and_then(|h| db.get_from_handle(h).ok()) {
        Some(original) => edit::data_has_changed(db, obj, Some(&original), &T::default()),
        None => true,
    }
}

/// The notes that change: a new one with a text, or one of the tree with another text.
fn notes_change(db: &DbGeneric, notes: &[NoteForm]) -> bool {
    notes.iter().any(|note| match &note.handle {
        Some(handle) => db
            .get_note_from_handle(handle)
            .is_ok_and(|n| n.get() != note.text),
        None => !note.text.trim().is_empty(),
    })
}

fn event_changes(db: &DbGeneric, form: &EventForm) -> bool {
    form.remove
        || form.new_place.is_some()
        || !form.citations.is_empty()
        || !form.images.is_empty()
        || !form.participants.is_empty()
        || !form.removed_participants.is_empty()
        || notes_change(db, &form.notes)
        || differs(db, &form.event)
}

/// Save the notes of an object, and put them in its list.
fn write_notes(
    db: &mut DbGeneric,
    list: &mut Vec<Handle>,
    notes: Vec<NoteForm>,
    trans: &mut DbTxn,
) -> Result<(), DbError> {
    for form in notes {
        let empty = form.text.trim().is_empty();
        match form.handle {
            Some(handle) if empty => list.retain(|h| *h != handle),
            Some(handle) => {
                let mut note = db.get_note_from_handle(&handle)?;
                if note.get() != form.text {
                    note.set(&form.text);
                    db.commit_note(&mut note, trans, None);
                }
            }
            None if empty => {}
            None => {
                let mut note = Note::default();
                note.set(form.text.trim());
                list.push(db.add_note(&mut note, trans, true)?);
            }
        }
    }
    Ok(())
}

/// What a record is about, for the title of a new register: "Laon, 1893".
fn context(db: &DbGeneric, event: &Event) -> Option<String> {
    let place = saga_calc::display_place::displayer()
        .display_event(db, Some(event), -1)
        .unwrap_or_default();
    let place = place.split(',').next().unwrap_or_default().trim();
    let year = match event.get_date_object().get_year() {
        0 => String::new(),
        year => year.to_string(),
    };
    let parts: Vec<&str> = [place, year.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn write_citation(
    db: &mut DbGeneric,
    new: NewCitation,
    event: &Event,
    wording: &Wording,
    trans: &mut DbTxn,
) -> Result<Option<Citation>, DbError> {
    let (source, page) = match new {
        NewCitation::Link(url) => {
            let context = context(db, event);
            return normalizesources::cite_link(
                db,
                &url,
                wording.clone(),
                context.as_deref(),
                trans,
            );
        }
        NewCitation::Source { handle, page } => (handle, page),
        NewCitation::Title { title, page } => {
            let mut source = Source::new();
            source.title = title;
            (db.add_source(&mut source, trans, true)?, page)
        }
    };
    let mut citation = Citation::new();
    citation.set_reference_handle(Some(source));
    citation.set_page(page);
    db.add_citation(&mut citation, trans, true)?;
    Ok(Some(citation))
}

/// Attach the image files to the record: the last new citation, else the event's first one, else the event.
fn write_images(
    db: &mut DbGeneric,
    event: &mut Event,
    new: Option<Citation>,
    images: &[std::path::PathBuf],
    trans: &mut DbTxn,
) -> Result<(), DbError> {
    let paths = MediaPaths::of(db);
    let mut refs = Vec::new();
    for file in images {
        if let Some(mut media) = media_for_file(&paths, file) {
            let mut media_ref = MediaRef::new();
            media_ref.r#ref = Some(db.add_media(&mut media, trans, true)?);
            refs.push(media_ref);
        }
    }
    if refs.is_empty() {
        return Ok(());
    }
    let citation = match (new, event.get_citation_list().first()) {
        (Some(citation), _) => Some(citation),
        (None, Some(handle)) => Some(db.get_citation_from_handle(handle)?),
        (None, None) => None,
    };
    match citation {
        Some(mut citation) => {
            citation.media_list.extend(refs);
            db.commit_citation(&mut citation, trans, None);
        }
        None => event.media_list.extend(refs),
    }
    Ok(())
}

/// Write an event of the form; the reference of `person` follows, saved with the person.
fn write_event(
    db: &mut DbGeneric,
    person: &mut Person,
    form: EventForm,
    wording: &Wording,
    trans: &mut DbTxn,
) -> Result<(), DbError> {
    let mut event = form.event;
    let known = event.handle.clone().filter(|h| !h.is_empty());
    if form.remove {
        if let Some(handle) = known {
            db.remove_backlinks("Event", &handle, trans)?;
            db.remove_event(&handle, trans);
            person
                .event_ref_list_mut()
                .retain(|r| r.r#ref.as_ref() != Some(&handle));
        }
        return Ok(());
    }
    if let Some(name) = form.new_place {
        let mut place = Place::new();
        let mut place_name = PlaceName::new();
        place_name.set_value(name);
        place.set_name(place_name);
        event.set_place_handle(db.add_place(&mut place, trans, true)?);
    }
    let mut last = None;
    for new in form.citations {
        if let Some(citation) = write_citation(db, new, &event, wording, trans)? {
            event.add_citation(citation.handle.clone().unwrap_or_default());
            last = Some(citation);
        }
    }
    write_images(db, &mut event, last, &form.images, trans)?;
    write_notes(db, &mut event.note_list, form.notes, trans)?;
    let handle = match known {
        Some(handle) => {
            if differs(db, &event) {
                db.commit_event(&mut event, trans, None);
            }
            handle
        }
        None => {
            let handle = db.add_event(&mut event, trans, true)?;
            let mut event_ref = EventRef::new();
            event_ref.r#ref = Some(handle.clone());
            person.add_event_ref(event_ref);
            handle
        }
    };
    for other in form.removed_participants {
        let mut other = db.get_person_from_handle(&other)?;
        other
            .event_ref_list_mut()
            .retain(|r| r.r#ref.as_ref() != Some(&handle));
        db.set_birth_death_index(&mut other)?;
        db.commit_person(&mut other, trans, None);
    }
    for new in form.participants {
        let mut event_ref = EventRef::new();
        event_ref.r#ref = Some(handle.clone());
        event_ref.set_role(EventRoleType::from_value(new.role));
        match new.who {
            Who::Tree(other) => {
                let mut other = db.get_person_from_handle(&other)?;
                other.add_event_ref(event_ref);
                db.commit_person(&mut other, trans, None);
            }
            Who::New {
                given,
                surname,
                gender,
            } => {
                let mut other = empty_person();
                other.primary_name.set_first_name(given);
                let mut surnames = other.primary_name.get_surname_list().clone();
                if let Some(first) = surnames.first_mut() {
                    first.set_surname(surname);
                }
                other.primary_name.set_surname_list(surnames);
                other.gender = gender;
                other.add_event_ref(event_ref);
                db.add_person(&mut other, trans, true)?;
            }
        }
    }
    Ok(())
}

/// Save the form in one transaction, "Add Person (name)" or "Edit Person (name)", and return the person's handle beside its description: `None` when nothing changed.
pub fn save(db: &mut DbGeneric, form: PersonForm) -> (Option<Handle>, Saved) {
    let PersonForm {
        mut person,
        events,
        notes,
        wording,
    } = form;
    if let Err(error) = check_person(db, &mut person) {
        return (None, Err(error));
    }
    let known = person
        .handle
        .as_deref()
        .is_some_and(|h| db.get_person_from_handle(h).is_ok());
    let events: Vec<EventForm> = events
        .into_iter()
        .filter(|form| event_changes(db, form))
        .collect();
    if known && events.is_empty() && !notes_change(db, &notes) && !differs(db, &person) {
        return (person.handle, Ok(None));
    }
    let msg = if known {
        tr("Edit Person (%s)")
    } else {
        tr("Add Person (%s)")
    }
    .replace("%s", &name_of(&person));
    let result = db.with_txn(&msg, |db, trans| -> Result<(), SaveError> {
        for form in events {
            write_event(db, &mut person, form, &wording, trans)?;
        }
        write_notes(db, &mut person.note_list, notes, trans)?;
        db.set_birth_death_index(&mut person)?;
        if !known {
            db.add_person(&mut person, trans, true)?;
        } else if differs(db, &person) {
            if gid(&person).is_empty() {
                let id = db.find_next_saga_id(saga_db::dbconst::ObjKey::Person)?;
                person.saga_id = Some(id);
            }
            db.commit_person(&mut person, trans, None);
        }
        Ok(())
    });
    match result {
        Ok(()) => (person.handle, Ok(Some(msg))),
        Err(error) => (None, Err(error)),
    }
}

/// The given name and the surname in a typed name: "Surname, Given"; else the words in capitals are the surname; else the last word is.
pub fn split_name(text: &str) -> (String, String) {
    let text = text.trim();
    if let Some((surname, given)) = text.split_once(',') {
        return (given.trim().to_owned(), surname.trim().to_owned());
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let capital = |w: &&str| w.chars().count() > 1 && w.to_uppercase() == **w;
    let (surname, given): (Vec<&str>, Vec<&str>) = words.iter().copied().partition(capital);
    if !surname.is_empty() && !given.is_empty() {
        return (given.join(" "), surname.join(" "));
    }
    match words.split_last() {
        Some((last, given)) => (given.join(" "), (*last).to_owned()),
        None => Default::default(),
    }
}
