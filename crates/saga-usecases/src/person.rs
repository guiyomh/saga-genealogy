//! Adding a person, or changing some of their fields, in one go: what a command line gives, where the window has an editor. A Saga addition.
//!
//! [`prepare`] checks and says what would change, without writing; [`save`] then saves the person and the birth and death that changed in one transaction: all of it or nothing. The rules of the editor (`edit::check_person`) apply.

use saga_calc::ReadDb;
use saga_db::DbGeneric;
use saga_db::generic::DbError;
use saga_model::baseobj::Handle;
use saga_model::datebase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::person::Gender;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::placebase::PlaceBase;
use saga_model::sagatype::{SagaType, py_strip};
use saga_model::surnamebase::SurnameBase;

use crate::edit::{SaveError, check_person, empty_person, gid};
use crate::i18n::tr;
use crate::labels::{gender_name, place_of};

/// What to write in a birth or a death: `None` leaves the field as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VitalEdit {
    /// The date as typed, read in the user's language.
    pub date: Option<String>,
    /// The Gramps ID of a place of the tree.
    pub place: Option<String>,
}

impl VitalEdit {
    fn is_empty(&self) -> bool {
        self.date.is_none() && self.place.is_none()
    }
}

/// What to write in a person: `None` leaves the field as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonEdit {
    pub given: Option<String>,
    /// The primary surname of the primary name.
    pub surname: Option<String>,
    pub gender: Option<Gender>,
    pub birth: VitalEdit,
    pub death: VitalEdit,
}

/// A field that changes, with its texts before and after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub field: String,
    pub before: String,
    pub after: String,
}

/// A person ready to be saved ([`save`]).
#[derive(Debug, Clone)]
pub struct Prepared {
    person: Person,
    /// The births and deaths to add or to change.
    events: Vec<Event>,
    person_changed: bool,
    pub changes: Vec<Change>,
}

fn refused(title: String, text: String) -> SaveError {
    SaveError::Dialog { title, text }
}

/// The person with this Gramps ID.
pub fn find_person(db: &DbGeneric, saga_id: &str) -> Result<Person, SaveError> {
    db.get_from_saga_id::<Person>(saga_id)?.ok_or_else(|| {
        refused(
            tr("No person has the ID “%s”.").replace("%s", saga_id),
            String::new(),
        )
    })
}

/// Apply `edit` to the person `base`, or to a new person without `base`, and check the result. Nothing is written.
pub fn prepare(
    db: &DbGeneric,
    base: Option<Person>,
    edit: &PersonEdit,
) -> Result<Prepared, SaveError> {
    let mut person = base.unwrap_or_else(empty_person);
    let mut changes = Vec::new();
    let mut change = |field: String, before: String, after: String| {
        let changed = before != after;
        if changed {
            changes.push(Change {
                field,
                before,
                after,
            });
        }
        changed
    };
    let mut person_changed = false;
    if let Some(given) = edit.given.as_deref().map(py_strip) {
        let given = given.to_owned();
        let before = person.primary_name.first_name.clone();
        person_changed |= change(tr("Given name"), before, given.clone());
        person.primary_name.set_first_name(given.clone());
    }
    if let Some(surname) = edit.surname.as_deref().map(py_strip) {
        let surname = surname.to_owned();
        if person.primary_name.get_surname_list().is_empty() {
            let empty = empty_person().primary_name.get_surname_list().clone();
            person.primary_name.set_surname_list(empty);
        }
        let mut surnames = person.primary_name.get_surname_list().clone();
        let index = surnames.iter().position(|s| s.get_primary()).unwrap_or(0);
        let before = surnames[index].get_surname().to_owned();
        person_changed |= change(tr("Surname"), before, surname.clone());
        surnames[index].set_surname(surname.clone());
        person.primary_name.set_surname_list(surnames);
    }
    if let Some(gender) = edit.gender {
        person_changed |= change(
            tr("Gender"),
            gender_name(person.gender),
            gender_name(gender),
        );
        person.gender = gender;
    }
    let mut events = Vec::new();
    for (vital, kind, date_label, place_label) in [
        (
            &edit.birth,
            EventType::BIRTH,
            tr("Birth date"),
            tr("Birth place"),
        ),
        (
            &edit.death,
            EventType::DEATH,
            tr("Death date"),
            tr("Death place"),
        ),
    ] {
        if vital.is_empty() {
            continue;
        }
        let event_ref = if kind == EventType::BIRTH {
            person.get_birth_ref()
        } else {
            person.get_death_ref()
        };
        let mut event = match event_ref.and_then(|r| r.r#ref.as_deref()) {
            Some(handle) => db.get_from_handle::<Event>(handle)?,
            None => {
                let mut event = Event::new();
                event.set_type(EventType::from_value(kind));
                event
            }
        };
        let mut changed = false;
        if let Some(text) = &vital.date {
            let before = datebase::get_date(&event);
            // A new date, not the old one's quality or calendar.
            datebase::DateBase::set_date_object(&mut event, Default::default());
            datebase::set_date(&mut event, text);
            if text.trim().is_empty() || !datebase::get_date_valid(&event) {
                return Err(refused(
                    tr("The date “%s” is not understood.").replace("%s", text),
                    String::new(),
                ));
            }
            changed |= change(date_label, before, datebase::get_date(&event));
        }
        if let Some(id) = &vital.place {
            let place = db.get_from_saga_id::<Place>(id)?.ok_or_else(|| {
                refused(
                    tr("No place has the ID “%s”.").replace("%s", id),
                    String::new(),
                )
            })?;
            let before = place_of(db, &event);
            let same = Some(event.get_place_handle()) == place.handle.as_ref();
            event.set_place_handle(place.handle.clone().unwrap_or_default());
            if !same {
                changed = true;
                change(
                    place_label,
                    before,
                    format!("{} [{id}]", place_of(db, &event)),
                );
            }
        }
        if changed {
            events.push(event);
        }
    }
    check_person(db, &mut person)?;
    Ok(Prepared {
        person,
        events,
        person_changed,
        changes,
    })
}

/// Save what [`prepare`] prepared, in one transaction, and return the person as saved. Nothing is written when nothing changed.
pub fn save(db: &mut DbGeneric, prepared: Prepared) -> Result<Person, SaveError> {
    let Prepared {
        mut person,
        events,
        person_changed,
        ..
    } = prepared;
    let is_new = person.handle.as_ref().is_none_or(Handle::is_empty);
    if !is_new && !person_changed && events.is_empty() {
        return Ok(person);
    }
    let name = saga_calc::display_name::displayer()
        .display(&person)
        .unwrap_or_default();
    let msg = if is_new {
        tr("Add Person (%s)")
    } else {
        tr("Edit Person (%s)")
    }
    .replace("%s", &name);
    db.with_txn(&msg, |db, trans| -> Result<(), DbError> {
        let mut commit_person = person_changed;
        for mut event in events {
            if event.handle.as_ref().is_none_or(Handle::is_empty) {
                let handle = db.add(&mut event, trans, true)?;
                let mut event_ref = EventRef::new();
                event_ref.r#ref = Some(handle);
                person.add_event_ref(event_ref);
                commit_person = true;
            } else {
                db.commit(&mut event, trans, None);
            }
        }
        db.set_birth_death_index(&mut person)?;
        if is_new {
            db.add(&mut person, trans, true)?;
        } else if commit_person {
            if gid(&person).is_empty() {
                let id = db.find_next_saga_id(saga_db::dbconst::ObjKey::Person)?;
                person.saga_id = Some(id);
            }
            db.commit(&mut person, trans, None);
        }
        Ok(())
    })?;
    Ok(person)
}

/// The people whose names hold every word of `text`, ignoring case, sorted by name: Gramps' rule `SearchName` on each word.
pub fn search_people(
    db: &dyn ReadDb,
    text: &str,
) -> Result<Vec<Person>, saga_calc::filters::Error> {
    use saga_calc::filters::{GenericFilter, Namespace, rules::person::searchname};
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let mut filter = GenericFilter::new(Namespace::Person);
    for word in words {
        filter.add_rule(searchname::CLASS.new_rule(vec![word.to_owned()], false, false));
    }
    let mut found = Vec::new();
    for handle in filter.apply(db, None, false)? {
        let person = db.get_person_from_handle(&handle)?;
        let key = saga_calc::display_name::displayer()
            .display(&person)
            .unwrap_or_default();
        found.push(((key.to_lowercase(), gid(&person)), person));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found.into_iter().map(|(_, person)| person).collect())
}
