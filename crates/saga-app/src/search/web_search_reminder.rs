//! What the panel "Search on other sites…" recalls of a person, to recognise their record once on a site: the exact dates and places, the parents and the spouses. Only shown: the sites receive the fields of the panel and nothing else (`port/notes.md`).

use saga_calc::ReadDb;
use saga_calc::tool::comparetrees::Link;
use saga_calc::websearch::{Scope, Subject};
use saga_date::Date;
use saga_model::baseobj::Handle;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::person::{Gender, Person};
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;
use saga_usecases::comparetrees::of_name;

use crate::i18n::tr;
use crate::person::life::{birth_of, death_of, headline, spouse_of};
use crate::records::lines::event_line;
use crate::tools::compare::{relation_of, years_label};

/// What the tree knows of a subject of the panel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reminder {
    /// The year of the event as the tree has it: "after 1920" is searched from 1921 to 1971, but its year is 1920. Empty for the whole life.
    pub year: String,
    /// "Born on 9 May 1837, Laon", then "Son of Jean Moreau and Anne Petit".
    pub lines: Vec<String>,
}

/// The name and years of the person, "Élise Moreau, 1828–1899": the years the tree has, not those of the search.
pub fn who(db: &dyn ReadDb, person: &Person) -> String {
    let year = |event: Option<Event>| event.map_or(0, |event| year_of(&event.date));
    let years = years_label((year(birth_of(db, person)), year(death_of(db, person))));
    [full_name(person), years]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What is recalled of `person` for `subject`.
pub fn reminder(db: &dyn ReadDb, person: &Person, subject: &Subject) -> Reminder {
    let event = subject
        .event
        .as_ref()
        .and_then(|handle| db.get_event_from_handle(handle).ok());
    let families: Vec<Family> = person
        .family_list
        .iter()
        .filter_map(|handle| db.get_family_from_handle(handle).ok())
        .collect();
    let gender = person.get_gender();
    let parents = parents(db, person);
    let spouse = |family: &Family| {
        let handle = spouse_of(family, person.handle.as_deref().unwrap_or_default());
        name_of(db, handle)
    };
    let spouses = || {
        let names: Vec<String> = families.iter().filter_map(spouse).collect();
        (!names.is_empty()).then(|| relation_of(Link::Spouse, gender, &names.join(", ")))
    };
    let (events, people) = match &event {
        None => (
            [birth_of(db, person), death_of(db, person)]
                .into_iter()
                .flatten()
                .collect(),
            vec![parents, spouses()],
        ),
        Some(event) => {
            let union = families.iter().find(|family| {
                family
                    .get_event_ref_list()
                    .iter()
                    .any(|r| r.r#ref == event.handle)
            });
            let people = match (union, subject.query.scope) {
                (Some(family), _) => {
                    let with = spouse(family).map(|name| tr("With %s").replace("%s", &name));
                    vec![with, parents]
                }
                (None, Scope::Birth) => vec![parents],
                (None, _) => vec![parents, spouses()],
            };
            (vec![event.clone()], people)
        }
    };
    let people: Vec<String> = people.into_iter().flatten().collect();
    let mut lines: Vec<String> = events
        .iter()
        .filter_map(|event| told(db, person, event))
        .collect();
    if !people.is_empty() {
        lines.push(people.join(" · "));
    }
    Reminder {
        year: event
            .map(|event| year_of(&event.date))
            .filter(|year| *year != 0)
            .map(|year| year.to_string())
            .unwrap_or_default(),
        lines,
    }
}

/// The date and the place of an event, as the header of the sheet words them; `None` when the tree has neither.
fn told(db: &dyn ReadDb, person: &Person, event: &Event) -> Option<String> {
    let line = event_line(
        db,
        event,
        person.handle.as_deref().unwrap_or_default(),
        None,
    );
    if line.date_words.is_empty() && line.place.is_empty() {
        return None;
    }
    let kind = event.get_type().value();
    let exact = [EventType::BIRTH, EventType::DEATH].contains(&kind);
    let death = kind == EventType::DEATH;
    let gender = person.get_gender();
    Some(headline(death, exact, &event.date, &line, None, gender))
}

/// "Son of Jean Moreau and Anne Petit", with the parents the tree names.
fn parents(db: &dyn ReadDb, person: &Person) -> Option<String> {
    let family = person.get_main_parents_family_handle()?;
    let family = db.get_family_from_handle(family).ok()?;
    let gender = person.get_gender();
    let father = name_of(db, family.get_father_handle());
    let mother = name_of(db, family.get_mother_handle());
    match (father, mother) {
        (Some(father), Some(mother)) => Some(child_of(gender, &father, &mother)),
        (one, other) => Some(relation_of(Link::Child, gender, &one.or(other)?)),
    }
}

fn child_of(gender: Gender, father: &str, mother: &str) -> String {
    let text = tr(match gender {
        Person::MALE => "Son of %s and %s",
        Person::FEMALE => "Daughter of %s and %s",
        _ => "Child of %s and %s",
    });
    // French elides before each name: "Fils d’Émile Roy et d’Anne Petit".
    match text.split_once("%s") {
        Some((before, after)) => of_name(&format!("{before}%s"), father) + &of_name(after, mother),
        None => text,
    }
}

/// The first names and the surname; `None` for someone without either.
fn name_of(db: &dyn ReadDb, handle: Option<&Handle>) -> Option<String> {
    let person = db.get_person_from_handle(handle?).ok()?;
    Some(full_name(&person)).filter(|name| !name.is_empty())
}

fn full_name(person: &Person) -> String {
    let name = person.get_primary_name();
    format!("{} {}", name.get_first_name(), name.get_surname())
        .trim()
        .to_owned()
}

/// The year of a date in the Gregorian calendar; 0 without one.
fn year_of(date: &Date) -> i64 {
    date.to_calendar("gregorian")
        .map_or_else(|_| date.get_year(), |date| date.get_year())
}
