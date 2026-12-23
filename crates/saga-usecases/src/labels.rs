//! The short texts on a person or an event that the use cases and the interface share: the years of a life, the place of an event, the name of a gender.

use saga_calc::ReadDb;
use saga_calc::display_place;
use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback};
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::person::Person;

/// The years of a person, "1842–1911", "1842–?" or "?–1911", from their birth and death or the events standing for them; empty when neither is known.
pub fn years(db: &dyn ReadDb, person: &Person) -> String {
    let year = |event: Option<Event>| {
        event
            .map(|event| event.get_date_object().get_year())
            .filter(|year| *year != 0)
    };
    let birth = year(
        get_birth_or_fallback(db, person, None)
            .ok()
            .flatten()
            .map(|found| found.event),
    );
    let death = year(
        get_death_or_fallback(db, person, None)
            .ok()
            .flatten()
            .map(|found| found.event),
    );
    match (birth, death) {
        (None, None) => String::new(),
        (Some(b), None) => format!("{b}–?"),
        (None, Some(d)) => format!("?–{d}"),
        (Some(b), Some(d)) => format!("{b}–{d}"),
    }
}

/// The place of an event, as the place displayer gives it at the event's date.
pub fn place_of(db: &dyn ReadDb, event: &Event) -> String {
    display_place::displayer()
        .display_event(db, Some(event), -1)
        .unwrap_or_default()
}

/// The name of a gender, with Gramps' msgids.
pub fn gender_name(gender: i64) -> String {
    let msgid = match gender {
        Person::FEMALE => "female",
        Person::MALE => "male",
        3 => "other",
        _ => "unknown",
    };
    crate::i18n::gramps(msgid)
}
