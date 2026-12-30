//! The short texts on a person or an event that the use cases and the interface share: the years of a life, the place of an event, the name of a gender, the number of a record and what a record is about.

use saga_calc::ReadDb;
use saga_calc::display_place;
use saga_calc::recordnumber;
use saga_calc::tool::duplicaterecords::Subject;
use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback, get_marriage_or_fallback};
use saga_model::datebase::{DateBase, get_date};
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::person::Gender;
use saga_model::person::Person;

/// The years of the birth and the death of a person, or of the events standing for them, each with the sign of what is not known of it (`saga_calc::year_label`); empty when they are not known.
pub fn birth_and_death(db: &dyn ReadDb, person: &Person) -> (String, String) {
    let year = |event: Option<Event>| {
        event.map_or(String::new(), |event| {
            saga_calc::year_label(event.get_date_object())
        })
    };
    let birth = get_birth_or_fallback(db, person, None).ok().flatten();
    let death = get_death_or_fallback(db, person, None).ok().flatten();
    (
        year(birth.map(|found| found.event)),
        year(death.map(|found| found.event)),
    )
}

/// The years of a person, "1842–1911", "1842–?", "?–1911" or "1842 – > 1921", from their birth and death or the events standing for them; empty when neither is known.
pub fn years(db: &dyn ReadDb, person: &Person) -> String {
    let (birth, death) = birth_and_death(db, person);
    saga_calc::life_label(&birth, &death)
}

/// The place of an event, as the place displayer gives it at the event's date.
pub fn place_of(db: &dyn ReadDb, event: &Event) -> String {
    display_place::displayer()
        .display_event(db, Some(event), -1)
        .unwrap_or_default()
}

/// The marriage of a family, or the event standing for it: its date and place, "1875-04-01, Paragould, Greene, AR, USA"; empty without one.
pub fn marriage_text(db: &dyn ReadDb, family: &Family) -> String {
    let Some(found) = get_marriage_or_fallback(db, family, None).ok().flatten() else {
        return String::new();
    };
    let date = get_date(&found.event);
    let place = place_of(db, &found.event);
    match (date.is_empty(), place.is_empty()) {
        (true, true) => String::new(),
        (false, true) => date,
        (true, false) => place,
        (false, false) => format!("{date}, {place}"),
    }
}

/// The name of a gender, with Gramps' msgids.
pub fn gender_name(gender: Gender) -> String {
    let msgid = match gender {
        Gender::Female => "female",
        Gender::Male => "male",
        Gender::Other => "other",
        Gender::Unknown => "unknown",
    };
    crate::i18n::gramps(msgid)
}

/// What the page of a citation says of a record's number, in the interface's language: "acte n° {n}".
fn number_wording() -> String {
    crate::i18n::tr("record no. {n}")
}

/// The number of a record, "Acte n° 3".
pub fn record_number(number: &str) -> String {
    let text = number_wording().replace("{n}", number);
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The page of a citation with the place and the number typed apart: "vue 122, acte n° 3". A page whose parts did not change stays as it was written.
pub fn record_page(page: &str, place: &str, number: &str) -> String {
    let before = recordnumber::split(page);
    if before.place == place.trim() && before.number.as_deref().unwrap_or_default() == number.trim()
    {
        return page.to_owned();
    }
    recordnumber::join(place, number, &number_wording())
}

/// The names of people, "Jean Martin and Anne Petit".
pub fn people_names(people: &[(String, String)]) -> String {
    people
        .iter()
        .map(|(_, name)| name.as_str())
        .collect::<Vec<_>>()
        .join(&format!(" {} ", crate::i18n::tr("and")))
}

/// "Birth of Jean Martin".
pub fn event_of(event: &str, people: &str) -> String {
    // French elides: "Naissance d'Anne".
    let vowel = people
        .chars()
        .next()
        .is_some_and(|c| "aàâäeéèêëiîïoôöuùûüyh".contains(c.to_lowercase().next().unwrap_or(c)));
    let elided = "%(event)s of %(people)s (before a vowel)";
    let text = crate::i18n::tr(elided);
    let text = if vowel && text != elided {
        text
    } else {
        crate::i18n::tr("%(event)s of %(people)s")
    };
    text.replace("%(event)s", event)
        .replace("%(people)s", people)
}

/// What a record is about, from what uses its citation: "Birth of Jean Martin", the people alone when no event uses it, `None` when nothing names a person. "+2" counts the other events and people it proves.
pub fn record_title(subjects: &[Subject]) -> Option<String> {
    let named: Vec<&Subject> = subjects.iter().filter(|s| !s.people.is_empty()).collect();
    let first = named.first()?;
    let people = people_names(&first.people);
    let title = match &first.event {
        Some((_, event, _)) => event_of(event, &people),
        None => people,
    };
    let more = named[1..]
        .iter()
        .filter(|s| {
            s.event.is_some()
                || s.people
                    .iter()
                    .any(|p| !first.people.iter().any(|q| q.0 == p.0))
        })
        .count();
    Some(if more == 0 {
        title
    } else {
        format!("{title} +{more}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use saga_calc::tool::duplicaterecords::RecordKind;

    fn subject(class: &str, event: Option<&str>, people: &[&str]) -> Subject {
        Subject {
            class: class.into(),
            handle: String::new(),
            event: event.map(|e| (RecordKind::Birth, e.to_owned(), 1912)),
            people: people
                .iter()
                .map(|p| ((*p).to_owned(), (*p).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn a_record_is_named_by_its_event_and_people() {
        let birth = subject("Event", Some("Birth"), &["Jean Martin"]);
        let jean = subject("Person", None, &["Jean Martin"]);
        let marriage = subject("Event", Some("Marriage"), &["Jean Martin", "Anne Petit"]);
        let title = |subjects: &[Subject]| record_title(subjects);
        assert_eq!(
            title(std::slice::from_ref(&birth)).unwrap(),
            "Birth of Jean Martin"
        );
        // The person is named already.
        assert_eq!(
            title(&[birth.clone(), jean.clone()]).unwrap(),
            "Birth of Jean Martin"
        );
        assert_eq!(
            title(&[birth, marriage.clone()]).unwrap(),
            "Birth of Jean Martin +1"
        );
        assert_eq!(
            title(&[marriage]).unwrap(),
            "Marriage of Jean Martin and Anne Petit"
        );
        assert_eq!(title(&[jean]).unwrap(), "Jean Martin");
        assert_eq!(title(&[subject("Place", None, &[])]), None);
    }

    #[test]
    fn a_page_is_rewritten_only_when_its_parts_change() {
        let page = "Vue 7 - Acte N°3";
        assert_eq!(record_page(page, "Vue 7", "3"), page);
        assert_eq!(record_page(page, "Vue 7", "4"), "Vue 7, record no. 4");
        assert_eq!(record_page(page, "Vue 7", ""), "Vue 7");
        assert_eq!(record_number("3"), "Record no. 3");
    }
}
