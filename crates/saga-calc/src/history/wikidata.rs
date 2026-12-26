//! The questions [`super::fetch`] asks Wikidata's query service, and the reading of its answers. No request is made here.
//!
//! The questions were tried on the service on 2026-12-26 (`port/notes.md`, M9). Each starts from what is small (the battles of a country, the places of a region) and turns the optimizer off, which otherwise starts from the dates of every item and is cut after a minute. Wikidata does not say that the First World War took place in France, but it says so of its battles: the wars of a country are those its battles are parts of.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::{Category, HistoryEvent, Ymd};

/// The classes of what a region's history keeps: conflict (wars, battles, sieges), disaster, disease outbreak, famine, revolution, rebellion, riot, massacre, strike, aerial bombing, conflagration, flood, earthquake. A road, a sports season or a nature reserve that has a date and a place is none of them.
pub const LOCAL_CLASSES: [&str; 13] = [
    "Q180684", "Q3839081", "Q3241045", "Q168247", "Q10931", "Q124734", "Q124757", "Q3199915",
    "Q645883", "Q2380335", "Q168983", "Q8068", "Q7944",
];

/// Whether `id` is the name of an item, fit to go in a query as it is.
pub fn is_item(id: &str) -> bool {
    id.strip_prefix('Q')
        .is_some_and(|n| !n.is_empty() && n.len() <= 12 && n.bytes().all(|b| b.is_ascii_digit()))
}

const HINT: &str = "hint:Query hint:optimizer \"None\".";

/// What every question asks of the items it found: how well known they are, their dates, their names, and what they are parts of.
const TAIL: &str = "?i wikibase:sitelinks ?n. \
OPTIONAL { ?i wdt:P580 ?s } OPTIONAL { ?i wdt:P585 ?p } OPTIONAL { ?i wdt:P582 ?e } \
OPTIONAL { ?i rdfs:label ?fr FILTER(LANG(?fr) = \"fr\") } \
OPTIONAL { ?i rdfs:label ?en FILTER(LANG(?en) = \"en\") } \
OPTIONAL { ?i wdt:P361+ ?up }";

/// The wars of a country: what its battles (`Q178561`) are parts of that is a war (`Q198`), with the number of those battles.
pub fn wars_query(country: &str) -> String {
    format!(
        "SELECT ?i ?m ?n ?s ?p ?e ?fr ?en ?up WHERE {{ \
{{ SELECT ?i (COUNT(DISTINCT ?b) AS ?m) WHERE {{ {HINT} \
?k wdt:P279* wd:Q178561. ?b wdt:P31 ?k. ?b wdt:P17 wd:{country}. \
?b wdt:P361+ ?i. ?i wdt:P31 ?k2. ?k2 wdt:P279* wd:Q198. }} GROUP BY ?i }} \
{TAIL} }}"
    )
}

/// The classes [`country_query`] is asked for, with what their items are: epidemic, revolution.
pub const COUNTRY_CLASSES: [(&str, Category); 2] = [
    ("Q44512", Category::Epidemic),
    ("Q10931", Category::Revolution),
];

/// What is of a class and of a country: its epidemics, its revolutions. One class at a time: with both in one question the service does not answer within its minute.
pub fn country_query(country: &str, class: &str) -> String {
    format!(
        "SELECT ?i ?n ?s ?p ?e ?fr ?en ?up WHERE {{ \
{{ SELECT DISTINCT ?i WHERE {{ {HINT} \
?k wdt:P279* wd:{class}. ?i wdt:P31 ?k. ?i wdt:P17 wd:{country}. }} }} \
{TAIL} }}"
    )
}

/// The pandemics (`Q12184`), of the whole world.
pub fn pandemics_query() -> String {
    format!(
        "SELECT ?i ?n ?s ?p ?e ?fr ?en ?up WHERE {{ \
{{ SELECT DISTINCT ?i WHERE {{ {HINT} ?k wdt:P279* wd:Q12184. ?i wdt:P31 ?k. }} }} \
{TAIL} }}"
    )
}

/// What has a date and took place in a region or in a place it encloses, with its classes (`?t`) and its place (`?pl`): [`classes_query`] then says which to keep.
pub fn region_query(region: &str) -> String {
    format!(
        "SELECT ?i ?t ?pl ?n ?s ?p ?e ?fr ?en ?up WHERE {{ \
{{ SELECT DISTINCT ?i ?pl WHERE {{ {HINT} ?pl wdt:P131* wd:{region}. \
?i wdt:P276|wdt:P131 ?pl. ?i wdt:P580|wdt:P585 ?d. }} }} \
?i wdt:P31 ?t. {TAIL} }}"
    )
}

/// Which of `classes` are, or are subclasses of, one of [`LOCAL_CLASSES`].
pub fn classes_query(classes: &[String]) -> String {
    let list = |ids: &mut dyn Iterator<Item = &str>| {
        ids.map(|id| format!("wd:{id}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!(
        "SELECT DISTINCT ?t WHERE {{ VALUES ?t {{ {} }} VALUES ?c {{ {} }} ?t wdt:P279* ?c. }}",
        list(&mut classes.iter().map(String::as_str).filter(|id| is_item(id))),
        list(&mut LOCAL_CLASSES.into_iter()),
    )
}

/// A day of an answer ("1914-07-28T00:00:00Z", "-0056-01-01T00:00:00Z"). Wikidata's plain values do not say their precision: a first of January is read as the year alone, which is what it nearly always is.
fn parse_day(text: &str) -> Option<Ymd> {
    let negative = text.starts_with('-');
    let body = text.trim_start_matches(['+', '-']);
    let mut parts = body.split('T').next()?.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if year == 0 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let year = if negative { -year } else { year };
    Some(if (month, day) == (1, 1) {
        Ymd {
            year,
            month: 0,
            day: 0,
        }
    } else {
        Ymd { year, month, day }
    })
}

fn item(uri: &str) -> Option<&str> {
    uri.rsplit('/').next().filter(|id| is_item(id))
}

/// An item of an answer, before the choice of what to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub event: HistoryEvent,
    /// Its classes (`P31`), when the question asked for them.
    pub classes: Vec<String>,
}

/// The items of an answer, in the order of their numbers. An item comes on several lines, one for each of its dates, parents, classes and places: the earliest start and the latest end are kept. One without a date that can be read is left out. `category` is that of the question.
pub fn parse_events(answer: &Value, category: Category) -> Vec<Found> {
    struct Rows {
        fr: String,
        en: String,
        starts: Vec<Ymd>,
        points: Vec<Ymd>,
        ends: Vec<Ymd>,
        sitelinks: i64,
        battles: i64,
        category: Category,
        parents: BTreeSet<String>,
        places: BTreeSet<String>,
        classes: BTreeSet<String>,
    }
    let mut items: BTreeMap<i64, (String, Rows)> = BTreeMap::new();
    let bindings = answer
        .pointer("/results/bindings")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    for binding in bindings {
        let get = |name: &str| {
            binding
                .pointer(&format!("/{name}/value"))
                .and_then(Value::as_str)
        };
        let Some(id) = get("i").and_then(item) else {
            continue;
        };
        // In the order of the numbers, not of the text: Q361 before Q8683.
        let number: i64 = id[1..].parse().unwrap_or_default();
        let (_, rows) = items.entry(number).or_insert_with(|| {
            (
                id.to_owned(),
                Rows {
                    fr: String::new(),
                    en: String::new(),
                    starts: Vec::new(),
                    points: Vec::new(),
                    ends: Vec::new(),
                    sitelinks: 0,
                    battles: 0,
                    category,
                    parents: BTreeSet::new(),
                    places: BTreeSet::new(),
                    classes: BTreeSet::new(),
                },
            )
        });
        if let Some(text) = get("fr") {
            rows.fr = text.to_owned();
        }
        if let Some(text) = get("en") {
            rows.en = text.to_owned();
        }
        let number = |name: &str| get(name).and_then(|v| v.parse::<i64>().ok());
        rows.sitelinks = rows.sitelinks.max(number("n").unwrap_or_default());
        rows.battles = rows.battles.max(number("m").unwrap_or_default());
        rows.starts.extend(get("s").and_then(parse_day));
        rows.points.extend(get("p").and_then(parse_day));
        rows.ends.extend(get("e").and_then(parse_day));
        rows.parents
            .extend(get("up").and_then(item).map(str::to_owned));
        rows.places
            .extend(get("pl").and_then(item).map(str::to_owned));
        rows.classes
            .extend(get("t").and_then(item).map(str::to_owned));
    }
    let key = |day: &Ymd| (day.year, day.month, day.day);
    items
        .into_values()
        .filter_map(|(id, rows)| {
            let earliest = |days: &[Ymd]| days.iter().copied().min_by_key(key);
            let latest = |days: &[Ymd]| days.iter().copied().max_by_key(key);
            let start = earliest(&rows.starts).or_else(|| earliest(&rows.points))?;
            // An end before its start is a mistake of precision ("1303-06-01" to "1303"): the event is then a day.
            let end = latest(&rows.ends)
                .or_else(|| latest(&rows.points))
                .filter(|end| {
                    end.year > start.year
                        || (end.year == start.year && (end.month == 0 || key(end) > key(&start)))
                })
                .filter(|end| *end != start);
            let mut parents = rows.parents;
            parents.remove(&id);
            Some(Found {
                event: HistoryEvent {
                    id,
                    label_fr: rows.fr,
                    label_en: rows.en,
                    start,
                    end,
                    sitelinks: rows.sitelinks,
                    category: rows.category,
                    parents: parents.into_iter().collect(),
                    battles: rows.battles,
                    places: rows.places.into_iter().collect(),
                },
                classes: rows.classes.into_iter().collect(),
            })
        })
        .collect()
}

/// The classes an answer of [`classes_query`] keeps.
pub fn parse_classes(answer: &Value) -> BTreeSet<String> {
    answer
        .pointer("/results/bindings")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|b| b.pointer("/t/value").and_then(Value::as_str))
        .filter_map(item)
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(pairs: &[(&str, &str)]) -> Value {
        let mut map = serde_json::Map::new();
        for (name, value) in pairs {
            let value = if matches!(*name, "i" | "up" | "t" | "pl" | "c") {
                format!("http://www.wikidata.org/entity/{value}")
            } else {
                (*value).to_owned()
            };
            map.insert((*name).to_owned(), json!({ "value": value }));
        }
        Value::Object(map)
    }

    fn answer(rows: Vec<Value>) -> Value {
        json!({ "results": { "bindings": rows } })
    }

    #[test]
    fn only_items_go_in_a_query() {
        assert!(is_item("Q142"));
        for bad in ["", "Q", "P17", "Q1 }", "Q12a", "q142", "Q1234567890123"] {
            assert!(!is_item(bad), "{bad}");
        }
        let query = classes_query(&["Q178561".to_owned(), "Q1} DROP".to_owned()]);
        assert!(query.contains("VALUES ?t { wd:Q178561 }"));
        assert!(wars_query("Q142").contains("?b wdt:P17 wd:Q142."));
        assert!(region_query("Q3093").contains("wdt:P131* wd:Q3093."));
    }

    #[test]
    fn days_are_read_with_their_precision() {
        let day = |text: &str| parse_day(text).map(|d| (d.year, d.month, d.day));
        assert_eq!(day("1914-07-28T00:00:00Z"), Some((1914, 7, 28)));
        assert_eq!(day("1918-01-01T00:00:00Z"), Some((1918, 0, 0)));
        assert_eq!(day("-0056-01-01T00:00:00Z"), Some((-56, 0, 0)));
        assert_eq!(day("http://www.wikidata.org/.well-known/genid/abc"), None);
        assert_eq!(day("1914-13-01T00:00:00Z"), None);
    }

    #[test]
    fn the_lines_of_an_item_make_one_event() {
        let found = parse_events(
            &answer(vec![
                row(&[
                    ("i", "Q361"),
                    ("m", "122"),
                    ("n", "269"),
                    ("s", "1914-07-28T00:00:00Z"),
                    ("e", "1918-11-11T00:00:00Z"),
                    ("fr", "Première Guerre mondiale"),
                    ("en", "World War I"),
                ]),
                // A second end, earlier, and a parent.
                row(&[
                    ("i", "Q361"),
                    ("m", "122"),
                    ("n", "269"),
                    ("s", "1914-07-28T00:00:00Z"),
                    ("e", "1918-11-01T00:00:00Z"),
                    ("up", "Q12345"),
                ]),
                row(&[("i", "Q361"), ("up", "Q361")]),
                // No date: left out.
                row(&[("i", "Q99"), ("n", "3"), ("fr", "sans date")]),
            ]),
            Category::War,
        );
        assert_eq!(found.len(), 1);
        let war = &found[0].event;
        assert_eq!(war.id, "Q361");
        assert_eq!(war.label("fr"), "Première Guerre mondiale");
        assert_eq!(war.label("en"), "World War I");
        assert_eq!((war.start.month, war.start.day), (7, 28));
        assert_eq!(
            war.end.map(|e| (e.year, e.month, e.day)),
            Some((1918, 11, 11))
        );
        assert_eq!((war.battles, war.sitelinks), (122, 269));
        assert_eq!(war.parents, ["Q12345"]);
        assert!(war.of_note());
    }

    #[test]
    fn a_day_has_no_end_and_a_wrong_end_is_dropped() {
        let found = parse_events(
            &answer(vec![
                row(&[
                    ("i", "Q1539453"),
                    ("t", "Q178561"),
                    ("pl", "Q213283"),
                    ("n", "19"),
                    ("p", "1914-08-29T00:00:00Z"),
                    ("fr", "bataille de Guise"),
                    ("up", "Q361"),
                ]),
                row(&[
                    ("i", "Q96405658"),
                    ("t", "Q188055"),
                    ("s", "1303-06-01T00:00:00Z"),
                    ("e", "1303-01-01T00:00:00Z"),
                    ("en", "Siege of Tournai"),
                ]),
            ]),
            Category::Local,
        );
        let guise = &found[0];
        assert_eq!(guise.event.end, None);
        assert_eq!(guise.event.places, ["Q213283"]);
        assert_eq!(guise.classes, ["Q178561"]);
        assert_eq!(guise.event.label("en"), "bataille de Guise");
        // "1303-06-01" to "1303": the year alone cannot be before June, so the end is the year.
        let siege = &found[1].event;
        assert_eq!(siege.end.map(|e| (e.year, e.month)), Some((1303, 0)));
        assert_eq!(siege.span(), ((1303, 6, 1), (1303, 12, 31)));
    }

    #[test]
    fn the_classes_kept_are_read() {
        let kept = parse_classes(&answer(vec![
            row(&[("t", "Q178561")]),
            row(&[("t", "Q188055")]),
        ]));
        assert_eq!(kept.into_iter().collect::<Vec<_>>(), ["Q178561", "Q188055"]);
    }
}
