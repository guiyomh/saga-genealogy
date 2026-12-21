//! Port of gramps/gen/utils/db.py: what the calculations read from the tree about a person, a family or an event.
//!
//! The functions that display names or places (`get_participant_from_event`, `navigation_label`, and `family_name`, ported for the XML import in `saga_xml::utils_db`) come with the displayers. Deviations (`port/notes.md`, M6): where Gramps sets `event.date.format` on a fallback event, a markup the GUI wraps the date in, Saga returns the format next to the event ([`FallbackEvent`]); `find_parents` and `find_witnessed_people` return their handles sorted, where Gramps returns them in the order of a Python `set`, which changes from run to run; `get_age` has no `calendar` argument, which Gramps does not read.

use std::collections::BTreeSet;

use saga_date::date::Date;
use saga_date::gcalendar::Ymd;
use saga_db::DbError;
use saga_model::baseobj::Handle;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::grampstype::GrampsType;
use saga_model::name::Name;
use saga_model::nameorigintype::NameOriginType;
use saga_model::person::Person;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;

use crate::dbread::ReadDb;

/// `PRIMARY_EVENT_ROLES`.
fn is_primary_event_role(role: &EventRoleType) -> bool {
    [EventRoleType::FAMILY, EventRoleType::PRIMARY].contains(&role.value())
}

/// An event a `get_<event>_or_fallback` found, with the format Gramps sets on its date (`event.date.format`) when it is a fallback and a format was given.
#[derive(Debug, Clone, PartialEq)]
pub struct FallbackEvent {
    pub event: Event,
    pub format: Option<String>,
}

fn regular(event: Event) -> Option<FallbackEvent> {
    Some(FallbackEvent {
        event,
        format: None,
    })
}

fn fallback(event: Event, format: Option<&str>) -> Option<FallbackEvent> {
    Some(FallbackEvent {
        event,
        format: format.filter(|f| !f.is_empty()).map(str::to_owned),
    })
}

fn referenced(event_ref: &EventRef) -> &str {
    event_ref.r#ref.as_deref().unwrap_or_default()
}

/// A person's event references with the primary role, `Person.get_primary_event_ref_list`.
fn primary_refs(person: &Person) -> Vec<&EventRef> {
    person
        .get_event_ref_list()
        .iter()
        .filter(|event_ref| event_ref.get_role().value() == EventRoleType::PRIMARY)
        .collect()
}

/// `get_birth_or_fallback`: the birth, or an event around the time of birth.
pub fn get_birth_or_fallback(
    db: &dyn ReadDb,
    person: &Person,
    format: Option<&str>,
) -> Result<Option<FallbackEvent>, DbError> {
    if let Some(birth_ref) = person.get_birth_ref() {
        return Ok(regular(db.get_event_from_handle(referenced(birth_ref))?));
    }
    for event_ref in primary_refs(person) {
        let event = db.get_event_from_handle(referenced(event_ref))?;
        if event.r#type.is_birth_fallback() && event_ref.get_role().is_primary() {
            return Ok(fallback(event, format));
        }
    }
    Ok(None)
}

/// `get_death_or_fallback`: the death, or an event around the time of death.
pub fn get_death_or_fallback(
    db: &dyn ReadDb,
    person: &Person,
    format: Option<&str>,
) -> Result<Option<FallbackEvent>, DbError> {
    if let Some(death_ref) = person.get_death_ref() {
        return Ok(regular(db.get_event_from_handle(referenced(death_ref))?));
    }
    for event_ref in primary_refs(person) {
        let event = db.get_event_from_handle(referenced(event_ref))?;
        if event.r#type.is_death_fallback() && event_ref.get_role().is_primary() {
            return Ok(fallback(event, format));
        }
    }
    Ok(None)
}

/// `date.to_calendar("gregorian")`.
fn gregorian(date: &Date) -> Date {
    date.to_calendar("gregorian")
        .unwrap_or_else(|_| date.clone())
}

/// A date `get_age` and `get_timeperiod` can use.
fn usable(event: &Event) -> Option<Date> {
    let date = gregorian(&event.date);
    (date.get_valid() && !date.is_empty()).then_some(date)
}

/// `get_age`: the age at death, as (years, months, days), when birth and death have usable dates.
pub fn get_age(db: &dyn ReadDb, person: &Person, fallback: bool) -> Result<Option<Ymd>, DbError> {
    let (birth, death) = if fallback {
        (
            get_birth_or_fallback(db, person, None)?.map(|f| f.event),
            get_death_or_fallback(db, person, None)?.map(|f| f.event),
        )
    } else {
        let birth = match person.get_birth_ref() {
            Some(r) => Some(db.get_event_from_handle(referenced(r))?),
            None => None,
        };
        let death = match person.get_death_ref() {
            Some(r) => Some(db.get_event_from_handle(referenced(r))?),
            None => None,
        };
        (birth, death)
    };
    let (Some(birth_date), Some(death_date)) = (
        birth.as_ref().and_then(usable),
        death.as_ref().and_then(usable),
    ) else {
        return Ok(None);
    };
    let age = death_date.span(&birth_date);
    Ok(age.is_valid().then(|| age.tuple()))
}

/// `get_age` of a person given by handle.
pub fn get_age_from_handle(
    db: &dyn ReadDb,
    handle: &str,
    fallback: bool,
) -> Result<Option<Ymd>, DbError> {
    get_age(db, &db.get_person_from_handle(handle)?, fallback)
}

/// `get_timeperiod`: the year of birth, else the year of death less 20, else the year of another event.
pub fn get_timeperiod(db: &dyn ReadDb, person: &Person) -> Result<Option<i64>, DbError> {
    if let Some(birth) = get_birth_or_fallback(db, person, None)? {
        if let Some(date) = usable(&birth.event) {
            return Ok(Some(date.get_year()));
        }
    }
    if let Some(death) = get_death_or_fallback(db, person, None)? {
        if let Some(date) = usable(&death.event) {
            return Ok(Some(date.get_year() - 20));
        }
    }
    for event_ref in primary_refs(person) {
        let event = db.get_event_from_handle(referenced(event_ref))?;
        if let Some(date) = usable(&event) {
            return Ok(Some(date.get_year()));
        }
    }
    Ok(None)
}

/// `get_event_ref`: the reference to a primary family event of the given type.
pub fn get_event_ref<'a>(
    db: &dyn ReadDb,
    family: Option<&'a Family>,
    event_type: i32,
) -> Result<Option<&'a EventRef>, DbError> {
    let Some(family) = family else {
        return Ok(None);
    };
    for event_ref in family.get_event_ref_list() {
        let event = db.get_event_from_handle(referenced(event_ref))?;
        if event.r#type.value() == event_type && is_primary_event_role(event_ref.get_role()) {
            return Ok(Some(event_ref));
        }
    }
    Ok(None)
}

/// `get_primary_event_ref_list`: the references to the family's primary events.
pub fn get_primary_event_ref_list<'a>(
    db: &dyn ReadDb,
    family: &'a Family,
) -> Result<Vec<&'a EventRef>, DbError> {
    let mut events = Vec::new();
    for event_ref in family.get_event_ref_list() {
        db.get_event_from_handle(referenced(event_ref))?;
        if is_primary_event_role(event_ref.get_role()) {
            events.push(event_ref);
        }
    }
    Ok(events)
}

fn family_event_or_fallback(
    db: &dyn ReadDb,
    family: &Family,
    event_type: i32,
    is_fallback: fn(&EventType) -> bool,
    format: Option<&str>,
) -> Result<Option<FallbackEvent>, DbError> {
    if let Some(event_ref) = get_event_ref(db, Some(family), event_type)? {
        return Ok(regular(db.get_event_from_handle(referenced(event_ref))?));
    }
    for event_ref in get_primary_event_ref_list(db, family)? {
        let event = db.get_event_from_handle(referenced(event_ref))?;
        if is_fallback(&event.r#type) && is_primary_event_role(event_ref.get_role()) {
            return Ok(fallback(event, format));
        }
    }
    Ok(None)
}

/// `get_marriage_or_fallback`: the marriage, or an alternative event.
pub fn get_marriage_or_fallback(
    db: &dyn ReadDb,
    family: &Family,
    format: Option<&str>,
) -> Result<Option<FallbackEvent>, DbError> {
    family_event_or_fallback(
        db,
        family,
        EventType::MARRIAGE,
        EventType::is_marriage_fallback,
        format,
    )
}

/// `get_divorce_or_fallback`: the divorce, or an alternative event.
pub fn get_divorce_or_fallback(
    db: &dyn ReadDb,
    family: &Family,
    format: Option<&str>,
) -> Result<Option<FallbackEvent>, DbError> {
    family_event_or_fallback(
        db,
        family,
        EventType::DIVORCE,
        EventType::is_divorce_fallback,
        format,
    )
}

/// `find_children`: the children of all the person's families, without duplicates, in order.
pub fn find_children(db: &dyn ReadDb, person: &Person) -> Result<Vec<Handle>, DbError> {
    let mut children: Vec<Handle> = Vec::new();
    for family_handle in person.get_family_handle_list() {
        let family = db.get_family_from_handle(family_handle)?;
        for child_ref in &family.child_ref_list {
            if let Some(child) = child_ref.r#ref.as_ref() {
                if !children.contains(child) {
                    children.push(child.clone());
                }
            }
        }
    }
    Ok(children)
}

/// `find_parents`: the fathers and mothers of the person's parent families.
pub fn find_parents(db: &dyn ReadDb, person: &Person) -> Result<Vec<Handle>, DbError> {
    let mut parents = BTreeSet::new();
    for family_handle in person.get_parent_family_handle_list() {
        let family = db.get_family_from_handle(family_handle)?;
        for parent in [&family.father_handle, &family.mother_handle]
            .into_iter()
            .flatten()
        {
            if !parent.is_empty() {
                parents.insert(parent.clone());
            }
        }
    }
    Ok(parents.into_iter().collect())
}

/// `find_witnessed_people`: the people who share an event with the person, and the people the person refers to.
pub fn find_witnessed_people(db: &dyn ReadDb, person: &Person) -> Result<Vec<Handle>, DbError> {
    let person_handle = person.handle.clone().unwrap_or_default();
    let mut people: BTreeSet<Handle> = person
        .get_person_ref_list()
        .iter()
        .filter_map(|r| r.r#ref.clone())
        .filter(|h| *h != person_handle)
        .collect();
    for event_ref in person.get_event_ref_list() {
        for (class, handle) in
            db.find_backlink_handles(referenced(event_ref), Some(&["Person", "Family"]))
        {
            if class == "Person" {
                if handle != person_handle {
                    people.insert(handle);
                }
                continue;
            }
            if class == "Family" {
                let family = db.get_family_from_handle(&handle)?;
                for parent in [&family.father_handle, &family.mother_handle]
                    .into_iter()
                    .flatten()
                {
                    if !parent.is_empty() && *parent != person_handle {
                        people.insert(parent.clone());
                    }
                }
            }
        }
    }
    for family_handle in person.get_family_handle_list() {
        let family = db.get_family_from_handle(family_handle)?;
        for event_ref in family.get_event_ref_list() {
            for (_, handle) in db.find_backlink_handles(referenced(event_ref), Some(&["Person"])) {
                if handle != person_handle {
                    people.insert(handle);
                }
            }
        }
    }
    Ok(people.into_iter().collect())
}

/// `for_each_ancestor`: call `func` on the people of `start` and their ancestors, the last of `todo` first, each once; `true` as soon as `func` returns `true`.
pub fn for_each_ancestor(
    db: &dyn ReadDb,
    start: &mut Vec<Handle>,
    mut func: impl FnMut(&Handle) -> bool,
) -> Result<bool, DbError> {
    let mut done_ids = BTreeSet::new();
    while let Some(person_handle) = start.pop() {
        if done_ids.contains(&person_handle) {
            continue;
        }
        if func(&person_handle) {
            return Ok(true);
        }
        let person = db.get_person_from_handle(&person_handle)?;
        for family_handle in person.get_parent_family_handle_list() {
            let family = db.get_family_from_handle(family_handle)?;
            for parent in [&family.father_handle, &family.mother_handle]
                .into_iter()
                .flatten()
            {
                if !parent.is_empty() {
                    start.push(parent.clone());
                }
            }
        }
        done_ids.insert(person_handle);
    }
    Ok(false)
}

/// `preset_name`: give `name` the surnames of `base_person`, without the patronymics and matronymics unless `sibling`, and its family nickname, grouping and sorting.
pub fn preset_name(base_person: &Person, name: &mut Name, sibling: bool) {
    let primary_name = base_person.get_primary_name();
    let mut surnames = Vec::new();
    let mut primary = false;
    for surname in primary_name.get_surname_list() {
        let origin = surname.get_origintype().value();
        if !sibling && [NameOriginType::PATRONYMIC, NameOriginType::MATRONYMIC].contains(&origin) {
            continue;
        }
        surnames.push(surname.clone());
        if surname.primary {
            primary = true;
        }
    }
    if surnames.is_empty() {
        surnames = vec![Surname::new()];
    }
    name.set_surname_list(surnames);
    if !primary {
        name.set_primary_surname(0);
    }
    name.set_family_nick_name(primary_name.get_family_nick_name());
    name.set_group_as(primary_name.get_group_as());
    name.set_sort_as(primary_name.get_sort_as());
}

/// `get_referents`: for each class of `primary_objects`, the handles of its objects that refer to `handle`.
pub fn get_referents(handle: &str, db: &dyn ReadDb, primary_objects: &[&str]) -> Vec<Vec<Handle>> {
    let object_list = db.find_backlink_handles(handle, None);
    primary_objects
        .iter()
        .map(|primary| {
            object_list
                .iter()
                .filter(|(class, _)| class == primary)
                .map(|(_, h)| h.clone())
                .collect()
        })
        .collect()
}

/// `get_source_referents`: the citations of a source.
pub fn get_source_referents(source_handle: &str, db: &dyn ReadDb) -> Vec<Vec<Handle>> {
    get_referents(source_handle, db, &["Citation"])
}

const CITATION_REFERRERS: [&str; 7] = [
    "Person",
    "Family",
    "Event",
    "Place",
    "Source",
    "Media",
    "Repository",
];

/// `get_citation_referents`.
pub fn get_citation_referents(citation_handle: &str, db: &dyn ReadDb) -> Vec<Vec<Handle>> {
    get_referents(citation_handle, db, &CITATION_REFERRERS)
}

/// What `get_referents` returns: for each class asked, the handles of its objects.
pub type Referents = Vec<Vec<Handle>>;

/// `get_source_and_citation_referents`: the citations of a source, then each citation with the objects that refer to it.
pub fn get_source_and_citation_referents(
    source_handle: &str,
    db: &dyn ReadDb,
) -> (Referents, Vec<(Handle, Referents)>) {
    let the_lists = get_source_referents(source_handle, db);
    let citation_referents_list = the_lists[0]
        .iter()
        .map(|citation| (citation.clone(), get_citation_referents(citation, db)))
        .collect();
    (the_lists, citation_referents_list)
}

/// `get_event_person_referents`.
pub fn get_event_person_referents(event_handle: &str, db: &dyn ReadDb) -> Vec<Handle> {
    get_referents(event_handle, db, &["Person"]).concat()
}

/// `get_event_family_referents`.
pub fn get_event_family_referents(event_handle: &str, db: &dyn ReadDb) -> Vec<Handle> {
    get_referents(event_handle, db, &["Family"]).concat()
}

/// `get_media_referents`.
pub fn get_media_referents(media_handle: &str, db: &dyn ReadDb) -> Vec<Vec<Handle>> {
    get_referents(
        media_handle,
        db,
        &["Person", "Family", "Event", "Place", "Source", "Citation"],
    )
}

/// `get_note_referents`.
pub fn get_note_referents(note_handle: &str, db: &dyn ReadDb) -> Vec<Vec<Handle>> {
    get_referents(
        note_handle,
        db,
        &[
            "Person",
            "Family",
            "Event",
            "Place",
            "Source",
            "Citation",
            "Media",
            "Repository",
        ],
    )
}
