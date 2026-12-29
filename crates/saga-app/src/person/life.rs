//! "Their life" on the person sheet: every event of the person and of their families on one timeline, each with the age it happened at, among the events of their close family (a Saga addition, the user's design of 2026-12-25; `port/notes.md`, M9). Gramps shows the person's and the family's events in the "Events" tab of the person editor (gramps/gui/editors/displaytabs/eventembedlist.py), with the age, and those of the relatives in its timeline reports only.

use std::collections::HashMap;

use saga_calc::ReadDb;
use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback};
use saga_date::{Calendar, Date, Modifier, Quality, year_label};
use saga_model::baseobj::Handle;
use saga_model::eventbase::EventBase;
use saga_model::family::Family;
use saga_model::person::{Gender, Person};

use crate::i18n::tr;
use crate::media::record_media::RecordMedia;
use crate::person::card::{PersonCard, card};
use crate::places::place_map::Kind as PlaceKind;
use crate::records::lines::EventLine;
use crate::ui::date_input::{Kind, written};

/// What a line of the timeline is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LifeWhat {
    /// An event of the person or of one of their families.
    Own {
        /// Its place in `PersonSheet::events`.
        event: usize,
        icon: &'static str,
        /// The family of a family event, which is edited with it.
        family: Option<Handle>,
        /// The other spouse of a family event.
        spouse: Option<PersonCard>,
        /// The images of its records, by their place in `PersonSheet::records`.
        records: Vec<usize>,
    },
    /// An event of a parent, a spouse or a child: "Father's death,", then who, and the date in words when it is not exact ("after 1921").
    Relative {
        text: String,
        person: PersonCard,
        when: Option<String>,
    },
}

/// A line of the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifeLine {
    /// The year, with the sign of what is not known of it (`saga_date::year_label`); empty for an event without a date.
    pub year: String,
    /// The person's age then ([`age_mark`]); `None` at their birth, after their death, and when it is not known.
    pub age: Option<String>,
    /// Where it stands in time (`Date::get_sort_value`); 0 without a date.
    pub sort: i64,
    pub what: LifeWhat,
}

/// A place of the person's events, with what took place there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceLine {
    pub title: String,
    /// The icon, the type and the year of each event.
    pub events: Vec<(&'static str, String, String)>,
}

type Ymd = (i64, i64, i64);

/// The first and last days a date can be, and whether it is only near them; `None` for a date open on one side, a text or no year.
pub(crate) fn bounds(date: &Date) -> Option<(Ymd, Ymd, bool)> {
    if date.is_empty() || !date.get_valid() {
        return None;
    }
    let about = match date.get_modifier() {
        Modifier::None => date.get_quality() == Quality::Estimated,
        Modifier::About => true,
        _ if date.is_compound() => false,
        _ => return None,
    };
    let (first, last) = extent(date)?;
    Some((first, last, about))
}

/// The first and last days written in a date, whatever its modifier; `None` without a year.
fn extent(date: &Date) -> Option<(Ymd, Ymd)> {
    let date = if date.get_calendar() == Calendar::Gregorian {
        date.clone()
    } else {
        date.to_calendar("gregorian").ok()?
    };
    let start = date.get_start_date();
    let stop = if date.is_compound() {
        date.get_stop_date()
    } else {
        start
    };
    if start.year == 0 || stop.year == 0 {
        return None;
    }
    let or = |value: i64, missing: i64| if value == 0 { missing } else { value };
    Some((
        (start.year, or(start.month, 1), or(start.day, 1)),
        (stop.year, or(stop.month, 12), or(stop.day, 31)),
    ))
}

/// The age at `at` of someone born at `birth`, in words: "33 years", or the two it can be when a date does not say the day, "28–29 years".
pub fn age(birth: &Date, at: &Date) -> Option<String> {
    let (least, most, about) = ages(birth, at)?;
    Some(age_words(least, most, about))
}

/// The least and the most years someone born at `birth` can have at `at`, and whether they are only near.
fn ages(birth: &Date, at: &Date) -> Option<(i64, i64, bool)> {
    let (birth_first, birth_last, birth_about) = bounds(birth)?;
    let (at_first, at_last, at_about) = bounds(at)?;
    let most = years_between(birth_first, at_last);
    if most < 0 {
        return None;
    }
    let least = years_between(birth_last, at_first).max(0);
    Some((least, most, birth_about || at_about))
}

/// The age at `at` as the timeline has it beside the year, with the same signs: "> 46 years" after a date, "< 47 years" before one, "~ 46 years" about one, "43 / 46 years" between two.
pub fn age_mark(birth: &Date, at: &Date) -> Option<String> {
    use Modifier::{After, Before, Range};
    let (born, then) = (birth.get_modifier(), at.get_modifier());
    let open = |modifier| matches!(modifier, Before | After);
    if !open(born) && !open(then) {
        let (least, most, about) = ages(birth, at)?;
        let calculated = |date: &Date| date.get_quality() == Quality::Calculated;
        let dash = if born == Range || then == Range {
            "\u{a0}/\u{a0}"
        } else {
            "–"
        };
        let text = age_text(least, most, dash);
        return Some(if about || calculated(birth) || calculated(at) {
            format!("~\u{a0}{text}")
        } else {
            text
        });
    }
    // Each date has its first and last days, or only the side it is open on.
    if born == then
        || [(born, birth), (then, at)]
            .iter()
            .any(|(modifier, date)| !open(*modifier) && bounds(date).is_none())
    {
        return None;
    }
    let (birth_first, birth_last) = extent(birth)?;
    let (at_first, at_last) = extent(at)?;
    let (sign, age) = if then == After || born == Before {
        (">", years_between(birth_last, at_first))
    } else {
        let latest = if then == Before { at_first } else { at_last };
        ("<", years_between(birth_first, latest) + 1)
    };
    (age > 0).then(|| format!("{sign}\u{a0}{}", age_text(age, age, "")))
}

/// The whole years from a day to another.
fn years_between(from: Ymd, to: Ymd) -> i64 {
    to.0 - from.0 - i64::from((to.1, to.2) < (from.1, from.2))
}

/// The ages someone born at `birth` had during what lasted from `from` to `to`: "22–26 years".
pub fn age_span(birth: &Date, from: &Date, to: &Date) -> Option<String> {
    let (birth_first, birth_last, birth_about) = bounds(birth)?;
    let (from_first, ..) = bounds(from)?;
    let (_, to_last, _) = bounds(to)?;
    let most = years_between(birth_first, to_last);
    if most < 0 {
        return None;
    }
    let least = years_between(birth_last, from_first).clamp(0, most);
    Some(age_words(least, most, birth_about))
}

fn age_words(least: i64, most: i64, about: bool) -> String {
    let text = age_text(least, most, "–");
    if about {
        tr("about %s").replace("%s", &text)
    } else {
        text
    }
}

/// "33 years", or the two ages with `dash` between them.
fn age_text(least: i64, most: i64, dash: &str) -> String {
    if most == 0 {
        tr("under 1 year")
    } else if least == most && most == 1 {
        tr("1 year")
    } else if least == most {
        tr("%d years").replace("%d", &most.to_string())
    } else {
        tr("%d years").replace("%d", &format!("{least}{dash}{most}"))
    }
}

/// A text whose translation follows the gender of the person it speaks of ("Né", "Née").
pub fn by_gender(text: &str, gender: Gender) -> String {
    let language = crate::i18n::current_language();
    let context = match gender {
        Person::MALE => "|male",
        Person::FEMALE => "|female",
        _ => "",
    };
    saga_usecases::i18n::word_in(&language, &format!("{text}{context}"))
}

/// The birth or the death in the header: "Born on 21 June 1855, Great Falls", with its age for a death. An event standing for it (a baptism, a burial) is named: "Baptism: …".
pub fn headline(
    death: bool,
    exact: bool,
    date: &Date,
    event: &EventLine,
    age: Option<&str>,
    gender: Gender,
) -> String {
    let words = if event.date_words.is_empty() {
        &event.date
    } else {
        &event.date_words
    };
    let precise = date.get_modifier() == Modifier::None
        && date.get_quality() == Quality::None
        && date.get_calendar() == Calendar::Gregorian;
    let start = date.get_start_date();
    let when = if !exact {
        [event.type_name.as_str(), words]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    } else {
        let text = match (words.is_empty(), precise, start.day != 0) {
            (true, ..) if death => "Died",
            (true, ..) => "Born",
            (_, true, true) if death => "Died on %s",
            (_, true, true) => "Born on %s",
            (_, true, false) if death => "Died in %s",
            (_, true, false) => "Born in %s",
            _ if death => "Died %s",
            _ => "Born %s",
        };
        by_gender(text, gender).replace("%s", words)
    };
    [when.as_str(), &event.place, age.unwrap_or_default()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The other spouse of a family.
pub(crate) fn spouse_of<'a>(family: &'a Family, person: &str) -> Option<&'a Handle> {
    if family.get_father_handle().map(String::as_str) == Some(person) {
        family.get_mother_handle()
    } else {
        family.get_father_handle()
    }
}

pub(crate) fn birth_of(db: &dyn ReadDb, person: &Person) -> Option<saga_model::event::Event> {
    Some(get_birth_or_fallback(db, person, None).ok()??.event)
}

pub(crate) fn death_of(db: &dyn ReadDb, person: &Person) -> Option<saga_model::event::Event> {
    Some(get_death_or_fallback(db, person, None).ok()??.event)
}

/// The dated events of the person's close family: the death of the parents and of the spouses, the birth and death of the children; with the sort value and date of each.
fn relatives(db: &dyn ReadDb, person: &Person, families: &[Family]) -> Vec<(Date, LifeWhat)> {
    let get = |handle: Option<&Handle>| {
        handle
            .filter(|h| !h.is_empty())
            .and_then(|h| db.get_person_from_handle(h).ok())
    };
    let mut found = Vec::new();
    let mut push = |event: Option<saga_model::event::Event>, text: String, who: &Person| {
        if let Some(event) = event
            && event.date.get_sort_value() != 0
        {
            let person = card(db, who);
            let exact = matches!(Kind::of(&event.date), Kind::Exact);
            let when = (!exact).then(|| written(&event.date));
            found.push((event.date, LifeWhat::Relative { text, person, when }));
        }
    };
    let parents = person
        .get_main_parents_family_handle()
        .and_then(|h| db.get_family_from_handle(h).ok());
    if let Some(parents) = &parents {
        if let Some(father) = get(parents.get_father_handle()) {
            push(death_of(db, &father), tr("Father's death,"), &father);
        }
        if let Some(mother) = get(parents.get_mother_handle()) {
            push(death_of(db, &mother), tr("Mother's death,"), &mother);
        }
    }
    let own = person.handle.as_deref().unwrap_or_default();
    let by_gender = |who: &Person, texts: [&str; 3]| match who.get_gender() {
        Person::MALE => tr(texts[0]),
        Person::FEMALE => tr(texts[1]),
        _ => tr(texts[2]),
    };
    for family in families {
        if let Some(spouse) = get(spouse_of(family, own)) {
            let text = by_gender(
                &spouse,
                ["Husband's death,", "Wife's death,", "Spouse's death,"],
            );
            push(death_of(db, &spouse), text, &spouse);
        }
        for child in family.get_child_ref_list() {
            let Some(child) = get(child.r#ref.as_ref()) else {
                continue;
            };
            let born = [
                "Birth of a son,",
                "Birth of a daughter,",
                "Birth of a child,",
            ];
            push(birth_of(db, &child), by_gender(&child, born), &child);
            let died = [
                "Death of a son,",
                "Death of a daughter,",
                "Death of a child,",
            ];
            push(death_of(db, &child), by_gender(&child, died), &child);
        }
    }
    found
}

/// The timeline of the person: their `events`, sorted as the sheet has them, with those of their close family during their life.
pub fn timeline(
    db: &dyn ReadDb,
    person: &Person,
    families: &[Family],
    events: &[EventLine],
    records: &[RecordMedia],
) -> Vec<LifeLine> {
    let own = person.handle.as_deref().unwrap_or_default();
    let birth = birth_of(db, person);
    let death = death_of(db, person);
    let death_sort = death
        .as_ref()
        .map(|d| d.date.get_sort_value())
        .filter(|sort| *sort != 0);
    let birth_sort = birth.as_ref().map_or(0, |b| b.date.get_sort_value());
    let age_at = |date: &Date| {
        let after_death = death_sort.is_some_and(|death| date.get_sort_value() > death);
        let birth = birth.as_ref().filter(|_| !after_death)?;
        age_mark(&birth.date, date)
    };
    let mut family_of: HashMap<Handle, &Family> = HashMap::new();
    for family in families {
        for event_ref in family.get_event_ref_list() {
            if let Some(handle) = &event_ref.r#ref {
                family_of.entry(handle.clone()).or_insert(family);
            }
        }
    }

    // (no date, sort value, line): the person's own events come first on a same day.
    let mut lines: Vec<(bool, i64, LifeLine)> = Vec::new();
    for (index, line) in events.iter().enumerate() {
        let Ok(event) = db.get_event_from_handle(&line.handle) else {
            continue;
        };
        let is_birth = birth.as_ref().is_some_and(|b| b.handle == event.handle);
        let family = family_of.get(&line.handle);
        let what = LifeWhat::Own {
            event: index,
            icon: PlaceKind::of(event.get_type()).icon(),
            family: family.and_then(|f| f.handle.clone()),
            spouse: family.and_then(|f| crate::person::card::card_of(db, spouse_of(f, own))),
            records: (0..records.len())
                .filter(|r| records[*r].about.0.contains(&line.handle))
                .collect(),
        };
        lines.push((
            line.sort_value == 0,
            line.sort_value,
            LifeLine {
                year: year_label(&event.date),
                age: (!is_birth).then(|| age_at(&event.date)).flatten(),
                sort: line.sort_value,
                what,
            },
        ));
    }
    for (date, what) in relatives(db, person, families) {
        let sort = date.get_sort_value();
        if sort < birth_sort || death_sort.is_some_and(|death| sort > death) {
            continue;
        }
        let line = LifeLine {
            year: year_label(&date),
            age: age_at(&date),
            sort,
            what,
        };
        lines.push((false, sort, line));
    }
    lines.sort_by_key(|(undated, sort, _)| (*undated, *sort));
    lines.into_iter().map(|(_, _, line)| line).collect()
}

/// The places of the person's own events, in the order of the timeline.
pub fn places(events: &[EventLine], life: &[LifeLine]) -> Vec<PlaceLine> {
    let mut places: Vec<PlaceLine> = Vec::new();
    for line in life {
        let LifeWhat::Own { event, icon, .. } = &line.what else {
            continue;
        };
        let event = &events[*event];
        if event.place.is_empty() {
            continue;
        }
        let entry = (*icon, event.type_name.clone(), line.year.clone());
        match places.iter_mut().find(|p| p.title == event.place) {
            Some(place) => place.events.push(entry),
            None => places.push(PlaceLine {
                title: event.place.clone(),
                events: vec![entry],
            }),
        }
    }
    places
}
