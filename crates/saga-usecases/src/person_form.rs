//! Saving the form that edits a person on one page: the person, their vital events and occupations, with the sources, the people present and the notes of each, all in one transaction, so that one Undo takes everything back. A Saga addition: in Gramps, each editor opened from `EditPerson` saves on its own. The rules of `EditPerson.save` apply ([`edit::check_person`]).
//!
//! The form gives each event as it is to be ([`EventForm`]); [`find_event`] and [`crate::event_form::participants`] read what it shows of the tree.

use saga_calc::tool::normalizesources::Wording;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use crate::edit::{SaveError, Saved, check_person, gid};
use crate::event_form::{
    EventForm, NoteForm, differs, event_changes, notes_change, write_event, write_notes,
};
use crate::i18n::tr;
use crate::media_files::with_files;
use crate::portrait::{self, PortraitChange};

/// The types of a vital event of the form: the first is that of a new one, the others stand for it.
pub const BIRTH_TYPES: &[i32] = &[EventType::BIRTH];
pub const BAPTISM_TYPES: &[i32] = &[EventType::BAPTISM, EventType::CHRISTEN];
pub const DEATH_TYPES: &[i32] = &[EventType::DEATH];
pub const BURIAL_TYPES: &[i32] = &[EventType::BURIAL, EventType::CREMATION];

/// What the form saves.
#[derive(Debug, Clone)]
pub struct PersonForm {
    pub person: Person,
    pub events: Vec<EventForm>,
    pub notes: Vec<NoteForm>,
    /// The portrait chosen, framed or taken off; `None` leaves it.
    pub portrait: Option<PortraitChange>,
    /// The words written in the tree for a link.
    pub wording: Wording,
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

fn name_of(person: &Person) -> String {
    saga_calc::display_name::displayer()
        .display(person)
        .unwrap_or_default()
}

/// Save the form in one transaction, "Add Person (name)" or "Edit Person (name)", and return the person's handle beside its description: `None` when nothing changed.
pub fn save(db: &mut DbGeneric, form: PersonForm) -> (Option<Handle>, Saved) {
    let PersonForm {
        mut person,
        events,
        notes,
        portrait,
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
    if known
        && portrait.is_none()
        && events.is_empty()
        && !notes_change(db, &notes)
        && !differs(db, &person)
    {
        return (person.handle, Ok(None));
    }
    let msg = if known {
        tr("Edit Person (%s)")
    } else {
        tr("Add Person (%s)")
    }
    .replace("%s", &name_of(&person));
    let result = with_files(db, &msg, |db, trans| -> Result<(), SaveError> {
        for form in events {
            write_event(
                db,
                &mut person,
                EventRoleType::PRIMARY,
                form,
                &wording,
                trans,
            )?;
        }
        write_notes(db, &mut person.note_list, notes, trans)?;
        if let Some(change) = portrait {
            portrait::apply(db, &mut person, &change, trans)?;
        }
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
