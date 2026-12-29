//! What happened to someone, told in sentences: the text of the Récit theme.
//!
//! A sentence is made of whole pieces ("%s is born", "%s in %s", "%s on %s"), so that a translation gives each its own words. An event Saga has no sentence for is named: "Residence, in Saumur."

use std::rc::Rc;

use saga_model::eventtype::EventType;

use super::kit::Cx;
use super::model::{Life, Moment};
use super::people::{Fact, Gender, Person};
use super::record::Para;
use super::words::{Words, capital};

/// A thing told, with the year it stands beside.
#[derive(Debug, Clone, Default)]
pub(super) struct Told {
    /// Its place in the order of the life.
    sort: i64,
    pub year: String,
    pub text: String,
    /// The numbers of its sources.
    pub sources: String,
    /// What the tree adds to the event: its description, its attributes and its notes.
    pub more: Vec<Para>,
    pub children: Vec<Rc<Person>>,
}

/// The name, with the page where the book tells of the person: "Rose Gautier (p. 22)".
fn named(cx: &Cx, person: &Person) -> String {
    match cx.page_of(&person.handle) {
        Some(page) => {
            let page = cx.words.with("p. %s", &(page + 1).to_string());
            format!("{} ({page})", person.name)
        }
        None => person.name.clone(),
    }
}

/// A sentence without its full stop, with the place and the date. `year` writes the year too; without it, the reader sees it in the margin.
pub(super) fn event(w: &Words, what: &str, fact: &Fact, year: bool) -> String {
    let mut text = what.to_owned();
    if !fact.place.is_empty() {
        text = w.fill("%s in %s|place", &[&text, &fact.place]);
    }
    if !fact.day.is_empty() {
        let day = if year { &fact.date } else { &fact.day };
        text = w.fill("%s on %s|day", &[&text, &w.day(day)]);
    } else if !fact.year.is_empty() && fact.date == fact.year {
        if year {
            text = w.fill("%s in %s|year", &[&text, &fact.year]);
        }
    } else if !fact.date.is_empty() && (year || fact.date != fact.year) {
        // "before 1911", "between 1780 and 1785", "March 1864".
        text = format!("{text} ({})", fact.date);
    }
    text
}

/// "He is the son of Émile Marchand and Rose Gautier", or nothing without parents.
pub(super) fn parents(w: &Words, gender: Gender, names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => {
            let ids = [
                "He is the son of %s",
                "She is the daughter of %s",
                "Child of %s",
            ];
            w.with(ids[index(gender)], one)
        }
        [one, two, ..] => {
            let ids = [
                "He is the son of %s and %s",
                "She is the daughter of %s and %s",
                "Child of %s and %s",
            ];
            w.fill(ids[index(gender)], &[one, two])
        }
    }
}

/// What happens in a birth, a death, a wedding…, said of someone; `None` for the events that are only named.
pub(super) fn verb(w: &Words, code: i32, who: &str, gender: Gender) -> Option<String> {
    let id = match code {
        EventType::BIRTH => "%s is born",
        EventType::DEATH => "%s dies",
        EventType::BAPTISM | EventType::CHRISTEN | EventType::ADULT_CHRISTEN => [
            "%s is baptised|male",
            "%s is baptised|female",
            "%s is baptised",
        ][index(gender)],
        EventType::BURIAL => {
            ["%s is buried|male", "%s is buried|female", "%s is buried"][index(gender)]
        }
        _ => return None,
    };
    Some(w.with(id, who))
}

fn index(gender: Gender) -> usize {
    match gender {
        Gender::Male => 0,
        Gender::Female => 1,
        Gender::Other => 2,
    }
}

/// "Occupation: carpenter, in Angers".
fn titled(w: &Words, moment: &Moment) -> String {
    let what = if moment.description.is_empty() {
        moment.label.clone()
    } else {
        w.fill("%s: %s|label", &[&moment.label, &moment.description])
    };
    let mut fact = moment.fact.clone();
    let mut text = what;
    if !fact.place.is_empty() {
        text = w.fill("%s, in %s|place", &[&text, &fact.place]);
        fact.place.clear();
    }
    event(w, &text, &fact, false)
}

fn small(text: &str) -> Vec<Para> {
    if text.is_empty() {
        Vec::new()
    } else {
        vec![super::model::para(text)]
    }
}

/// The life, year after year.
pub(super) fn life(cx: &Cx, life: &Life) -> Vec<Told> {
    let w = &cx.words;
    let person = &life.person;
    let gender = person.gender;
    let sorted = |fact: &Fact| if fact.sort == 0 { i64::MAX } else { fact.sort };
    let names: Vec<String> = life
        .parents
        .iter()
        .flatten()
        .map(|p| named(cx, p))
        .collect();
    let mut lineage = parents(w, gender, &names);
    // The first sentence gives every first name.
    let whole = if person.given.is_empty() {
        person.name.clone()
    } else {
        person.name.replacen(&person.first, &person.given, 1)
    };
    let mut out = Vec::new();
    for moment in &life.moments {
        let who = if moment.is(EventType::BIRTH) {
            &whole
        } else {
            &person.first
        };
        let mut told = Told {
            sort: sorted(&moment.fact),
            year: moment.fact.year.clone(),
            sources: moment.sources.clone(),
            ..Told::default()
        };
        match verb(w, moment.code(), who, gender) {
            Some(what) => {
                let mut text = event(w, &what, &moment.fact, false);
                if moment.is(EventType::DEATH)
                    && let Some(years) = life.age
                {
                    let age = w.with("at the age of %s", &years.to_string());
                    text = format!("{text}, {age}");
                }
                text.push('.');
                if moment.is(EventType::BIRTH) && !lineage.is_empty() {
                    text = format!("{text} {}.", std::mem::take(&mut lineage));
                }
                told.text = text;
                told.more = small(&moment.description);
            }
            None => told.text = titled(w, moment) + ".",
        }
        told.more.extend(moment.more.iter().cloned());
        out.push(told);
    }
    if !lineage.is_empty() {
        out.push(Told {
            sort: i64::MIN,
            text: lineage + ".",
            ..Told::default()
        });
    }
    for union in &life.unions {
        let partner = union.partner.as_ref().map(|p| named(cx, p));
        let mut said = false;
        for moment in &union.moments {
            let text = match &partner {
                Some(partner) if moment.is(EventType::MARRIAGE) => {
                    said = true;
                    let what = w.fill("%s marries %s", &[&person.first, partner]);
                    event(w, &what, &moment.fact, false)
                }
                _ => titled(w, moment),
            };
            let mut more = if moment.is(EventType::MARRIAGE) {
                small(&moment.description)
            } else {
                Vec::new()
            };
            more.extend(moment.more.iter().cloned());
            out.push(Told {
                sort: sorted(&moment.fact),
                year: moment.fact.year.clone(),
                text: text + ".",
                sources: moment.sources.clone(),
                more,
                ..Told::default()
            });
        }
        let births: Vec<&Fact> = union
            .children
            .iter()
            .filter_map(|c| c.birth.as_ref())
            .filter(|b| !b.year.is_empty())
            .collect();
        let after = out.iter().map(|t| t.sort).filter(|s| *s != i64::MAX).max();
        let sort = births.iter().map(|b| sorted(b)).min();
        let sort = sort.or(after).unwrap_or(i64::MAX);
        let count = union.children.len();
        let number = capital(&w.number(count));
        let text = match (&partner, count) {
            (Some(partner), 0) if !said => w.with("Union with %s", partner),
            (_, 0) => continue,
            (Some(partner), 1) if !said => {
                w.with("One child is born of the union with %s", partner)
            }
            (Some(partner), _) if !said => w.fill(
                "%s children are born of the union with %s",
                &[&number, partner],
            ),
            (Some(_), 1) => w.t("One child is born of this union"),
            (Some(_), _) => w.with("%s children are born of this union", &number),
            (None, 1) => w.with("One child is born to %s", &person.first),
            (None, _) => w.fill("%s children are born to %s", &[&number, &person.first]),
        };
        let first = births.iter().min_by_key(|b| b.sort);
        let last = births.iter().max_by_key(|b| b.sort);
        let year = match (first.map(|b| &b.year), last.map(|b| &b.year)) {
            (Some(a), Some(b)) if a != b => format!("{a} – {b}"),
            (Some(a), _) => a.clone(),
            _ => String::new(),
        };
        out.push(Told {
            sort,
            year,
            text: text + ".",
            children: union.children.clone(),
            ..Told::default()
        });
    }
    out.sort_by_key(|t| t.sort);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn french(_: &str, msgid: &str) -> String {
        match msgid {
            "%s is born" => "%s naît",
            "%s in %s|place" => "%s à %s",
            "%s in %s|year" => "%s en %s",
            "%s on %s|day" => "%s le %s",
            "She is the daughter of %s and %s" => "Elle est la fille de %s et de %s",
            other => other,
        }
        .to_owned()
    }

    #[test]
    fn an_event_is_told_with_what_is_known_of_it() {
        let words = Words {
            code: "fr",
            word: &french,
        };
        let born = verb(&words, EventType::BIRTH, "Rose", Gender::Female).unwrap();
        let mut fact = Fact {
            year: "1883".into(),
            date: "1 avril 1883".into(),
            day: "1 avril".into(),
            place: "Le Mans".into(),
            ..Fact::default()
        };
        let told = |fact: &Fact, year| event(&words, &born, fact, year);
        assert_eq!(told(&fact, false), "Rose naît au Mans le 1er avril");
        assert_eq!(told(&fact, true), "Rose naît au Mans le 1er avril 1883");
        fact.day.clear();
        fact.date = "1883".into();
        assert_eq!(told(&fact, false), "Rose naît au Mans");
        assert_eq!(told(&fact, true), "Rose naît au Mans en 1883");
        fact.date = "vers 1883".into();
        assert_eq!(told(&fact, false), "Rose naît au Mans (vers 1883)");
        let names = ["Émile Roy".to_owned(), "Anne Roy".to_owned()];
        assert_eq!(
            parents(&words, Gender::Female, &names),
            "Elle est la fille d’Émile Roy et d’Anne Roy"
        );
        assert!(verb(&words, EventType::OCCUPATION, "Rose", Gender::Female).is_none());
    }
}
