//! The events of the forms that edit a person ([`crate::person_form`]) or a union ([`crate::family_form`]) on one page: each as it is to be ([`EventForm`]), with its new sources, the people present and its notes, written in the transaction of the form.

use saga_calc::records::{first_record, is_record_mark, tidy_record_marks};
use saga_calc::tool::normalizesources::{self, Wording};
use saga_db::generic::{DbError, DbGeneric, DbObject};
use saga_db::txn::DbTxn;
use saga_model::attribute::Attribute;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::person::Gender;
use saga_model::place::Place;
use saga_model::placebase::PlaceBase;
use saga_model::placename::PlaceName;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::surnamebase::SurnameBase;

use crate::edit::{self, SaveError, empty_person};
use crate::media::{RecordFile, RecordFiles, refer_all};
use crate::media_files::with_files;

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
        gender: Gender,
    },
}

/// Someone to add to an event, with their role (a value of `EventRoleType`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewParticipant {
    pub who: Who,
    pub role: i32,
}

/// A media object to take off a source of the event: neither the source nor the media object is deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetachedMedia {
    pub citation: Handle,
    pub media: Handle,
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
    pub images: Vec<RecordFile>,
    /// The media taken off the citations the event keeps; those of the event itself leave its own list.
    pub detached: Vec<DetachedMedia>,
    /// Every plain note the form shows; one of the tree left empty is taken off the event.
    pub notes: Vec<NoteForm>,
    pub participants: Vec<NewParticipant>,
    /// The people whose reference to the event is taken off.
    pub removed_participants: Vec<Handle>,
    /// The event is to be deleted, with every reference to it.
    pub remove: bool,
}

/// Someone an event names, besides the person of the form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Participant {
    pub handle: Handle,
    pub name: String,
    pub role: EventRoleType,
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

pub(crate) fn differs<T: DbObject + BasicPrimaryObject + Default>(db: &DbGeneric, obj: &T) -> bool {
    match obj.get_handle().and_then(|h| db.get_from_handle(h).ok()) {
        Some(original) => edit::data_has_changed(db, obj, Some(&original), &T::default()),
        None => true,
    }
}

/// The notes that change: a new one with a text, or one of the tree with another text.
pub(crate) fn notes_change(db: &DbGeneric, notes: &[NoteForm]) -> bool {
    notes.iter().any(|note| match &note.handle {
        Some(handle) => db
            .get_note_from_handle(handle)
            .is_ok_and(|n| n.get() != note.text),
        None => !note.text.trim().is_empty(),
    })
}

pub(crate) fn event_changes(db: &DbGeneric, form: &EventForm) -> bool {
    form.remove
        || form.new_place.is_some()
        || !form.citations.is_empty()
        || !form.images.is_empty()
        || form.detached.iter().any(|d| is_attached(db, d))
        || !form.participants.is_empty()
        || !form.removed_participants.is_empty()
        || notes_change(db, &form.notes)
        || differs(db, &form.event)
}

/// Save the notes of an object, and put them in its list.
pub(crate) fn write_notes(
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
    let year = match saga_calc::civil_year(event.get_date_object()) {
        0 => String::new(),
        year => year.to_string(),
    };
    let parts: Vec<&str> = [place, year.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

pub(crate) fn write_citation(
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

fn is_media(reference: &MediaRef, media: &str) -> bool {
    reference.r#ref.as_deref() == Some(media)
}

/// Whether the citation still has the media object.
fn is_attached(db: &DbGeneric, detached: &DetachedMedia) -> bool {
    db.get_citation_from_handle(&detached.citation)
        .is_ok_and(|c| c.media_list.iter().any(|r| is_media(r, &detached.media)))
}

/// Take media off the citations of the event. A citation that something else uses too keeps them there: the event gets a copy of it without them.
fn detach_media(
    db: &mut DbGeneric,
    event: &mut Event,
    detached: &[DetachedMedia],
    trans: &mut DbTxn,
) -> Result<(), DbError> {
    let marks = &mut event.attribute_list;
    for handle in &mut event.citation_list {
        let off: Vec<&str> = detached
            .iter()
            .filter(|d| d.citation == *handle && is_attached(db, d))
            .map(|d| d.media.as_str())
            .collect();
        if off.is_empty() {
            continue;
        }
        let mut citation = db.get_citation_from_handle(handle)?;
        citation
            .media_list
            .retain(|r| !off.iter().any(|media| is_media(r, media)));
        let shared = db
            .find_backlink_handles(handle, None)
            .iter()
            .any(|(_, user)| Some(user) != event.handle.as_ref());
        if shared {
            citation.handle = None;
            citation.saga_id = None;
            let copy = db.add_citation(&mut citation, trans, true)?;
            for mark in marks.iter_mut().filter(|a| is_record_mark(a)) {
                let same = mark.citation_list.iter_mut().filter(|h| *h == handle);
                same.for_each(|h| h.clone_from(&copy));
            }
            *handle = copy;
        } else {
            db.commit_citation(&mut citation, trans, None);
        }
    }
    Ok(())
}

/// Attach the image files to the record, as [`RecordFiles`] takes them: the last new citation, else the event's first one that is of a record, else the event. The citation of someone else's tree is not of a record: others may have the same.
fn write_images(
    db: &mut DbGeneric,
    event: &mut Event,
    new: Option<Citation>,
    images: &[RecordFile],
    trans: &mut DbTxn,
) -> Result<(), SaveError> {
    if images.is_empty() {
        return Ok(());
    }
    let citation = match (new, first_record(db, event)) {
        (Some(citation), _) => Some(citation),
        (None, Some(handle)) => Some(db.get_citation_from_handle(&handle)?),
        (None, None) => None,
    };
    match citation {
        Some(mut citation) => {
            let media = RecordFiles::of(db, &citation, images)?.write(db, trans)?;
            if !media.is_empty() {
                refer_all(&mut citation, media);
                db.commit_citation(&mut citation, trans, None);
            }
        }
        None => {
            // The event stands for its record, which has no source yet.
            let mut record = Citation::new();
            record.set_date_object(event.get_date_object().clone());
            record.media_list.clone_from(&event.media_list);
            let media = RecordFiles::of(db, &record, images)?.write(db, trans)?;
            refer_all(event, media);
        }
    }
    Ok(())
}

/// Take the marks of the records from the tree: no form changes them, and the window of a citation, opened from the form, may have since. An event the tree does not have, new or deleted since, keeps its own; one that cannot be read stops the save, which would write the marks of the form over those of the tree.
fn keep_record_marks(db: &DbGeneric, event: &mut Event) -> Result<(), DbError> {
    let marks = |event: &Event| -> Vec<Attribute> {
        let attributes = event.attribute_list.iter();
        attributes.filter(|a| is_record_mark(a)).cloned().collect()
    };
    let handle = event.handle.as_deref().unwrap_or_default();
    let now = match db.get_event_from_handle(handle) {
        Ok(now) => marks(&now),
        Err(DbError::Handle(_)) => return Ok(()),
        Err(error) => return Err(error),
    };
    if now != marks(event) {
        event.attribute_list.retain(|a| !is_record_mark(a));
        event.attribute_list.extend(now);
    }
    Ok(())
}

/// Write an event of the form; the reference of `owner`, of the given role, follows: it is saved with the owner.
pub(crate) fn write_event(
    db: &mut DbGeneric,
    owner: &mut impl EventBase,
    role: i32,
    form: EventForm,
    wording: &Wording,
    trans: &mut DbTxn,
) -> Result<(), SaveError> {
    let mut event = form.event;
    let known = event.handle.clone().filter(|h| !h.is_empty());
    if form.remove {
        if let Some(handle) = known {
            db.remove_backlinks("Event", &handle, trans)?;
            db.remove_event(&handle, trans);
            owner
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
    keep_record_marks(db, &mut event)?;
    detach_media(db, &mut event, &form.detached, trans)?;
    tidy_record_marks(&mut event);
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
            event_ref.set_role(EventRoleType::from_value(role));
            owner.add_event_ref(event_ref);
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
                // Someone who has the event already keeps their reference, with the new role.
                let list = other.event_ref_list_mut();
                match list.iter_mut().find(|r| r.r#ref.as_ref() == Some(&handle)) {
                    Some(known) => known.set_role(EventRoleType::from_value(new.role)),
                    None => list.push(event_ref),
                }
                db.set_birth_death_index(&mut other)?;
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
                crate::edit::strip_name(&mut other.primary_name);
                other.gender = gender;
                other.add_event_ref(event_ref);
                db.add_person(&mut other, trans, true)?;
            }
        }
    }
    Ok(())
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

/// The save of the window that edits one event of a person or of a family: the event as the form gives it, with its new sources, its images, its notes and the people present, and the reference of the owner with its role, in one transaction ("Add Event", "Modify Event", as `EditEventRef.ok_clicked`). A person's birth and death indexes follow.
pub fn save_for(
    db: &mut DbGeneric,
    target: &edit::EventTarget,
    role: EventRoleType,
    form: EventForm,
    wording: &Wording,
) -> edit::Saved {
    use crate::i18n::tr;
    use saga_db::dbconst::ObjKey;
    use saga_model::baseobj::BaseObject;

    let handle = form
        .event
        .handle
        .clone()
        .filter(|h| db.has_handle(ObjKey::Event, h));
    if handle.is_none() {
        edit::check_for_duplicate_id(db, ObjKey::Event, &edit::gid(&form.event))?;
    }
    let msg = if handle.is_some() {
        tr("Modify Event")
    } else {
        tr("Add Event")
    };
    // The role of the reference to an event of the tree; `write_event` gives a new one its own.
    let set_role = |list: &mut Vec<EventRef>| {
        for event_ref in list.iter_mut().filter(|r| r.r#ref == handle) {
            if *event_ref.get_role() != role {
                event_ref.set_role(role.clone());
            }
        }
    };
    with_files(
        db,
        &msg,
        |db, trans| -> Result<Option<String>, edit::SaveError> {
            match target {
                edit::EventTarget::Person(owner) => {
                    let mut person = db.get_person_from_handle(owner)?;
                    let before = person.get_object_state();
                    write_event(db, &mut person, role.value(), form, wording, trans)?;
                    if handle.is_some() {
                        set_role(person.event_ref_list_mut());
                    }
                    db.set_birth_death_index(&mut person)?;
                    if person.get_object_state() != before {
                        db.commit_person(&mut person, trans, None);
                    }
                }
                edit::EventTarget::Family(owner) => {
                    let mut family = db.get_family_from_handle(owner)?;
                    let before = family.get_object_state();
                    write_event(db, &mut family, role.value(), form, wording, trans)?;
                    if handle.is_some() {
                        set_role(family.event_ref_list_mut());
                    }
                    if family.get_object_state() != before {
                        db.commit_family(&mut family, trans, None);
                    }
                }
            }
            Ok((!trans.records.is_empty()).then(|| msg.clone()))
        },
    )
}
