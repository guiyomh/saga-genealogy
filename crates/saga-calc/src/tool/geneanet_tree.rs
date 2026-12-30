//! The people of a recording of Saga's Geneanet extension as a family tree, a Saga addition (`port/notes.md`, M9).
//!
//! The extension keeps what the page says of each person clicked: their events, and their parents, spouses and children with the dates of their birth and death. [`tree_of`] writes it in GEDCOM, the form in which Saga already reads the tree of someone else, so that "Compare with another tree" treats both alike.

use std::collections::HashMap;

use indexmap::IndexMap;
use serde_json::Value;

use super::duplicaterecords::RecordKind;
use super::geneanet::{Recording, SeenImage, list, record_kind, string};

const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

/// The longest value written on a line; the rest goes on `CONC` lines.
const LINE: usize = 200;

/// A recording as a tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenTree {
    pub gedcom: String,
    /// The identifiers of the people Geneanet says are contemporaries: they may be alive.
    pub contemporaries: Vec<String>,
    /// The identifier of each of [`Recording::people`]; `None` for one whom nothing tells from the others, or who was recorded twice.
    pub seen: Vec<Option<String>>,
}

/// An event, as GEDCOM names it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Told {
    tag: &'static str,
    /// The type of an `EVEN`.
    name: String,
    kind: Option<RecordKind>,
    date: Option<String>,
    year: i64,
    place: String,
    source: String,
    images: Vec<usize>,
}

#[derive(Debug, Clone, Default)]
struct Someone {
    given: String,
    surname: String,
    sex: Option<char>,
    contemporary: bool,
    occupation: String,
    events: Vec<Told>,
    images: Vec<usize>,
    /// The user clicked them: what the page says of them is whole.
    clicked: bool,
}

/// The father and the mother of a family, by their ranks.
type Couple = (Option<usize>, Option<usize>);

#[derive(Debug, Clone, Default)]
struct Household {
    children: Vec<usize>,
    events: Vec<Told>,
}

/// `(year, month, day)` of "1797/9/27", 0 for what is not said.
fn numbers(text: &str) -> Option<(i64, usize, i64)> {
    let mut parts = text.trim_matches('/').split('/').map(str::parse::<i64>);
    let mut next = || parts.next().and_then(Result::ok);
    let (year, month, day) = (next()?, next()?, next()?);
    let month = usize::try_from(month).ok().filter(|m| *m <= 12)?;
    ((1..=9999).contains(&year) && (0..=31).contains(&day)).then_some((year, month, day))
}

fn written((year, month, day): (i64, usize, i64)) -> String {
    match (month.checked_sub(1).map(|m| MONTHS[m]), day) {
        (None, _) => year.to_string(),
        (Some(month), 0) => format!("{month} {year}"),
        (Some(month), day) => format!("{day} {month} {year}"),
    }
}

/// A date of GeneWeb in GEDCOM, and its year: "/1797/9/27#", with "~", "?", "<" or ">" in front for about, perhaps, before and after. What is written otherwise is kept in words.
fn date(told: &Value) -> Option<(String, i64)> {
    let raw = string(told, "raw");
    let words = || {
        let text = string(told, "text");
        let text = if text.is_empty() { raw.clone() } else { text };
        let text = text.replace(['(', ')'], "");
        (!raw.is_empty()).then(|| (format!("({})", text.trim()), 0))
    };
    let Some(start) = raw.find('/') else {
        return words();
    };
    let precision = match &raw[..start] {
        "" => "",
        "~" => "ABT ",
        "?" => "EST ",
        "<" => "BEF ",
        ">" => "AFT ",
        _ => return words(),
    };
    let Some((day, "")) = raw[start..].split_once('#') else {
        return words();
    };
    match numbers(day) {
        Some(day) => Some((format!("{precision}{}", written(day)), day.0)),
        None => words(),
    }
}

/// An event of the page; `None` when it says nothing, unless `bare` says that it took place.
fn event(tag: &'static str, name: String, value: &Value, bare: bool) -> Option<Told> {
    let kind = match tag {
        "BIRT" | "BAPM" => Some(RecordKind::Birth),
        "DEAT" | "BURI" | "CREM" => Some(RecordKind::Death),
        "MARR" => Some(RecordKind::Marriage),
        _ => None,
    };
    let date = date(value);
    let told = Told {
        tag,
        name,
        kind,
        year: date.as_ref().map_or(0, |(_, year)| *year),
        date: date.map(|(text, _)| text),
        place: string(value, "place"),
        source: string(value, "source"),
        images: Vec::new(),
    };
    let says = told.date.is_some() || !told.place.is_empty() || !told.source.is_empty();
    (says || bare).then_some(told)
}

/// The event of a person's list: `PersonalEventName` of Geneanet's page. A marriage and a divorce, 100 to 104, are read from the families.
fn own_event(value: &Value) -> Option<Told> {
    let tag = match value["type"].as_i64()? {
        0 => "BIRT",
        1 => "BAPM",
        2 => "DEAT",
        3 => "BURI",
        4 => "CREM",
        100..=102 | 104 => return None,
        _ => "EVEN",
    };
    let name = string(value, "name");
    // Someone is dead even when nothing says when.
    let bare = tag == "DEAT" || (tag == "EVEN" && !name.is_empty());
    event(tag, name, value, bare)
}

/// A name part, empty for GeneWeb's "?".
fn name_part(value: &Value, name: &str) -> String {
    let text = string(value, name).replace('/', " ");
    if text == "?" { String::new() } else { text }
}

/// What tells a person from the others of their tree.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Who {
    Index(i64),
    /// "moreau|louis|2", as Geneanet writes the address of a page: all that a page "Fiche" says of a relative.
    Address(String),
}

fn address(value: &Value) -> Option<String> {
    let number = value["oc"].as_i64()?;
    let (n, p) = (string(value, "n"), string(value, "p"));
    (!n.is_empty() || !p.is_empty()).then(|| format!("{n}|{p}|{number}"))
}

#[derive(Default)]
struct Reading {
    /// The index of the people whose address is known too.
    indexes: HashMap<(String, String), i64>,
    people: IndexMap<(String, Who), Someone>,
    households: IndexMap<Couple, Household>,
}

impl Reading {
    /// The rank of a person of a tree, known by their index there.
    fn someone(&mut self, tree: &str, value: &Value) -> Option<usize> {
        let who = match value["index"].as_i64() {
            Some(index) => Who::Index(index),
            None => {
                let address = address(value)?;
                match self.indexes.get(&(tree.to_owned(), address.clone())) {
                    Some(index) => Who::Index(*index),
                    None => Who::Address(address),
                }
            }
        };
        let entry = self.people.entry((tree.to_owned(), who));
        let rank = entry.index();
        let one = entry.or_default();
        if one.clicked {
            return Some(rank);
        }
        one.given = name_part(value, "firstname");
        one.surname = name_part(value, "lastname");
        one.sex = match value["sex"].as_str() {
            Some("male") => Some('M'),
            Some("female") => Some('F'),
            _ => one.sex,
        };
        one.contemporary = value["contemporary"] == true;
        if value["birth"].is_object() || value["death"].is_object() {
            one.events = [("BIRT", "birth"), ("DEAT", "death")]
                .into_iter()
                .filter_map(|(tag, name)| event(tag, String::new(), &value[name], false))
                .collect();
        }
        Some(rank)
    }

    fn household(&mut self, couple: Couple) -> &mut Household {
        self.households.entry(couple).or_default()
    }

    /// Who is the father and who is the mother of a person's family.
    fn couple(&self, one: usize, spouse: Option<usize>) -> Couple {
        let sex = |rank: usize| self.people[rank].sex;
        let is_mother =
            sex(one) == Some('F') || (sex(one).is_none() && spouse.and_then(sex) == Some('M'));
        // Two spouses of one sex: in the same order from either.
        let same = spouse.is_some_and(|s| sex(one).is_some() && sex(s) == sex(one));
        match spouse {
            Some(spouse) if same => (Some(one.min(spouse)), Some(one.max(spouse))),
            _ if is_mother => (spouse, Some(one)),
            _ => (Some(one), spouse),
        }
    }

    fn read(&mut self, value: &Value) -> Option<usize> {
        let tree = string(value, "tree");
        let rank = self.someone(&tree, value)?;
        let one = &mut self.people[rank];
        one.clicked = true;
        one.occupation = string(value, "occupation");
        one.events = list(&value["events"])
            .iter()
            .filter_map(own_event)
            .collect();
        let father = self.someone(&tree, &value["father"]);
        let mother = self.someone(&tree, &value["mother"]);
        if father.is_some() || mother.is_some() {
            let parents = self.household((father, mother));
            if !parents.children.contains(&rank) {
                parents.children.push(rank);
            }
        }
        for family in list(&value["families"]) {
            let spouse = self.someone(&tree, &family["spouse"]);
            let children: Vec<usize> = list(&family["children"])
                .iter()
                .filter_map(|child| self.someone(&tree, child))
                .collect();
            if spouse.is_none() && children.is_empty() {
                continue;
            }
            let couple = self.couple(rank, spouse);
            let household = self.household(couple);
            for child in children {
                if !household.children.contains(&child) {
                    household.children.push(child);
                }
            }
            if household.events.is_empty() {
                let none = String::new;
                household.events = [
                    ("MARR", "marriage", "married"),
                    ("DIV", "divorce", "divorced"),
                ]
                .into_iter()
                .filter_map(|(tag, name, took_place)| {
                    event(tag, none(), &family[name], family[took_place] == true)
                })
                .collect();
            }
        }
        Some(rank)
    }

    /// Put an image on the event it is the record of, else on the person.
    fn place(&mut self, rank: usize, image: &SeenImage, media: usize) {
        let wanted = image.record.then(|| record_kind(&image.title)).flatten();
        let year = image.date.map_or(0, |(year, ..)| year);
        let fits = |event: &&mut Told| {
            wanted.is_some()
                && event.kind == wanted
                && (year == 0 || event.year == 0 || year == event.year)
        };
        let one = &mut self.people[rank];
        let of_couples = self
            .households
            .iter_mut()
            .filter(|((father, mother), _)| [*father, *mother].contains(&Some(rank)))
            .flat_map(|(_, household)| household.events.iter_mut());
        let mut events = one.events.iter_mut().chain(of_couples).filter(fits);
        let images = match events.next() {
            Some(event) => &mut event.images,
            None => &mut one.images,
        };
        // The record of a marriage is on both spouses.
        if !images.contains(&media) {
            images.push(media);
        }
    }
}

#[derive(Default)]
struct Writing {
    text: String,
    /// The sources, by their title.
    sources: IndexMap<String, ()>,
}

impl Writing {
    fn line(&mut self, level: usize, tag: &str, value: &str) {
        let value: Vec<&str> = value.split_whitespace().collect();
        // GEDCOM doubles the "@" of a text.
        let value = value.join(" ").replace('@', "@@");
        let chars: Vec<char> = value.chars().collect();
        let mut parts = Vec::new();
        let mut rest = chars.as_slice();
        while rest.len() > LINE {
            // Never beside a space, which a reader may drop, nor between two "@".
            let cut = (1..LINE)
                .rev()
                .find(|at| ![' ', '@'].contains(&rest[*at]) && ![' ', '@'].contains(&rest[at - 1]))
                .unwrap_or(LINE);
            parts.push(&rest[..cut]);
            rest = &rest[cut..];
        }
        parts.push(rest);
        for (rank, part) in parts.into_iter().enumerate() {
            let (level, tag) = if rank == 0 {
                (level, tag)
            } else {
                (level + 1, "CONC")
            };
            let part: String = part.iter().collect();
            self.raw(level, tag, &part);
        }
    }

    fn raw(&mut self, level: usize, tag: &str, value: &str) {
        self.text
            .push_str(format!("{level} {tag} {value}").trim_end());
        self.text.push('\n');
    }

    fn images(&mut self, level: usize, images: &[usize]) {
        for media in images {
            self.raw(level, "OBJE", &format!("@M{media}@"));
        }
    }

    fn event(&mut self, told: &Told) {
        let bare = told.date.is_none() && told.place.is_empty();
        self.raw(
            1,
            told.tag,
            if bare && told.tag != "EVEN" { "Y" } else { "" },
        );
        if told.tag == "EVEN" {
            self.line(2, "TYPE", &told.name);
        }
        if let Some(date) = &told.date {
            self.line(2, "DATE", date);
        }
        if !told.place.is_empty() {
            self.line(2, "PLAC", &told.place);
        }
        if !told.source.is_empty() {
            let rank = self.sources.insert_full(told.source.clone(), ()).0;
            self.raw(2, "SOUR", &format!("@S{rank}@"));
        }
        self.images(2, &told.images);
    }
}

fn person_id(rank: usize) -> String {
    format!("I{:04}", rank + 1)
}

/// The tree of a recording; `file` gives the name of an image's file, `None` for one that was not received. `None` when an extension older than 0.2.0 saved it, which kept only the images.
pub fn tree_of(
    recording: &Recording,
    file: impl Fn(&SeenImage) -> Option<String>,
) -> Option<SeenTree> {
    let told = list(&recording.about["people"]);
    if !recording.has_facts() {
        return None;
    }
    let mut reading = Reading::default();
    for value in told {
        if let (Some(index), Some(address)) = (value["index"].as_i64(), address(value)) {
            let at = (string(value, "tree"), address);
            reading.indexes.insert(at, index);
        }
    }
    let ranks: Vec<Option<usize>> = told.iter().map(|value| reading.read(value)).collect();
    let mut media: IndexMap<&str, (String, &str)> = IndexMap::new();
    for (seen, rank) in recording.people.iter().zip(&ranks) {
        let Some(rank) = rank else { continue };
        for image in &seen.images {
            let Some(file) = file(image) else { continue };
            let entry = media.entry(&image.id);
            let index = entry.index();
            entry.or_insert((file, &image.title));
            reading.place(*rank, image, index);
        }
    }

    let mut out = Writing::default();
    out.raw(0, "HEAD", "");
    out.raw(1, "SOUR", "Saga");
    out.raw(1, "SUBM", "@U1@");
    out.raw(1, "GEDC", "");
    out.raw(2, "VERS", "5.5.1");
    out.raw(2, "FORM", "LINEAGE-LINKED");
    out.raw(1, "CHAR", "UTF-8");
    let mut trees: Vec<String> = told.iter().map(|value| string(value, "tree")).collect();
    trees.sort();
    trees.dedup();
    out.raw(0, "@U1@", "SUBM");
    out.line(1, "NAME", &trees.join(", "));
    for (rank, one) in reading.people.values().enumerate() {
        out.raw(0, &format!("@{}@", person_id(rank)), "INDI");
        out.line(1, "NAME", &format!("{} /{}/", one.given, one.surname));
        if let Some(sex) = one.sex {
            out.raw(1, "SEX", &sex.to_string());
        }
        for event in &one.events {
            out.event(event);
        }
        if !one.occupation.is_empty() {
            out.line(1, "OCCU", &one.occupation);
        }
        for (family, ((father, mother), household)) in reading.households.iter().enumerate() {
            if household.children.contains(&rank) {
                out.raw(1, "FAMC", &format!("@F{family}@"));
            }
            if [*father, *mother].contains(&Some(rank)) {
                out.raw(1, "FAMS", &format!("@F{family}@"));
            }
        }
        out.images(1, &one.images);
    }
    for (family, ((father, mother), household)) in reading.households.iter().enumerate() {
        out.raw(0, &format!("@F{family}@"), "FAM");
        let parents = [("HUSB", father), ("WIFE", mother)];
        for (tag, parent) in parents.into_iter().filter_map(|(t, p)| Some((t, (*p)?))) {
            out.raw(1, tag, &format!("@{}@", person_id(parent)));
        }
        for event in &household.events {
            out.event(event);
        }
        for child in &household.children {
            out.raw(1, "CHIL", &format!("@{}@", person_id(*child)));
        }
    }
    for (rank, title) in std::mem::take(&mut out.sources).into_keys().enumerate() {
        out.raw(0, &format!("@S{rank}@"), "SOUR");
        out.line(1, "TITL", &title);
    }
    for (rank, (file, title)) in media.into_values().enumerate() {
        out.raw(0, &format!("@M{rank}@"), "OBJE");
        out.raw(1, "FILE", &file);
        if !title.is_empty() {
            out.line(2, "TITL", title);
        }
    }
    out.raw(0, "TRLR", "");
    let people = reading.people.values().enumerate();
    let seen = ranks.iter().enumerate();
    let seen = seen.map(|(at, rank)| rank.filter(|_| !ranks[..at].contains(rank)));
    Some(SeenTree {
        seen: seen.map(|rank| rank.map(person_id)).collect(),
        gedcom: out.text,
        contemporaries: people
            .filter(|(_, one)| one.contemporary)
            .map(|(rank, _)| person_id(rank))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn date_of(raw: &str, text: &str) -> Option<(String, i64)> {
        date(&json!({ "raw": raw, "text": text }))
    }

    #[test]
    fn dates_of_geneweb() {
        let read = |raw| date_of(raw, "in words").unwrap();
        assert_eq!(read("/1797/9/27#"), ("27 SEP 1797".to_owned(), 1797));
        assert_eq!(read("/1797/9/0#"), ("SEP 1797".to_owned(), 1797));
        assert_eq!(read(">/1845/0/0#"), ("AFT 1845".to_owned(), 1845));
        assert_eq!(read("</1845/0/0#"), ("BEF 1845".to_owned(), 1845));
        assert_eq!(read("~/1845/0/0#"), ("ABT 1845".to_owned(), 1845));
        assert_eq!(read("?/1845/0/0#"), ("EST 1845".to_owned(), 1845));
        // Two years, a month that is none, words.
        for raw in ["|/1845/0/0#/1846/0/0", "/1845/13/0#", "(Toussaint)"] {
            assert_eq!(read(raw), ("(in words)".to_owned(), 0));
        }
        assert_eq!(date_of("", ""), None);
    }

    #[test]
    fn a_relative_without_an_index_is_the_one_of_that_address() {
        let named = |p: &str, more: Value| {
            let mut value = json!({ "tree": "t", "n": "moreau", "p": p, "oc": 0, "firstname": p, "lastname": "MOREAU", "events": [], "families": [] });
            value
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            value
        };
        let paul = named("paul", json!({}));
        let louis = named("louis", json!({ "index": 1, "father": paul }));
        let clicked = named(
            "paul",
            json!({ "index": 2, "families": [{ "children": [named("louis", json!({})), named("rose", json!({}))] }] }),
        );
        let mut reading = Reading::default();
        reading
            .indexes
            .insert(("t".into(), "moreau|louis|0".into()), 1);
        reading
            .indexes
            .insert(("t".into(), "moreau|paul|0".into()), 2);
        for value in [&louis, &clicked] {
            reading.read(value).unwrap();
        }
        // Louis, his father Paul and Paul's daughter Rose, in one family.
        assert_eq!(reading.people.len(), 3);
        assert_eq!(reading.households.len(), 1);
        assert_eq!(reading.households[0].children, [0, 2]);
    }

    #[test]
    fn a_long_text_goes_on_lines_that_join_back() {
        let mut out = Writing::default();
        let text = "un acte @ Vertou ".repeat(40);
        out.line(1, "TITL", &text);
        let lines: Vec<&str> = out.text.lines().collect();
        assert!(lines.len() > 3 && lines.iter().all(|l| l.chars().count() < 250));
        let values = lines.iter().map(|l| l.splitn(3, ' ').nth(2).unwrap());
        assert_eq!(values.collect::<String>(), text.trim().replace('@', "@@"));
    }
}
