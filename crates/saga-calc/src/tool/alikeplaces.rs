//! The places of a tree that look like the same one written otherwise: "VALBRUNE (Haute-Vière)" and "Valbrune, 88104, Haute-Vière, France".
//!
//! A Saga addition (`port/notes.md`, "Places that look alike"); Gramps has no such search. It only proposes: the user merges.

use std::collections::{BTreeSet, HashMap, HashSet};

use saga_db::DbError;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::place::Place;
use saga_model::placetype::PlaceType;
use saga_model::sagatype::SagaType;

use super::normalizeplaces::{is_code, item_of, key, split_title};
use crate::migrations::{Spot, distance};
use crate::tilemap::decimal;

/// Two places of the same name further apart than this, in kilometres, are two places.
const TOO_FAR: f64 = 20.;
/// The shortest name, in letters, in which one letter of difference reads as a slip: "Rouans" and "Rouen" are two towns.
const SLIP_LENGTH: usize = 7;
/// How many places enclosing one another are followed at most.
const DEEPEST: usize = 120;

/// Places that look like the same one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alike {
    pub handles: Vec<Handle>,
    /// Their names differ by one letter, beyond the capitals, the accents and the punctuation.
    pub slip: bool,
}

/// What a place says of itself, and of where it is.
#[derive(Debug, Default)]
struct Reading {
    handle: Handle,
    saga_id: String,
    /// The key of its own name, the innermost of a flat title.
    name: String,
    /// The key of all its text.
    text: String,
    /// What encloses it at once.
    nearest: BTreeSet<String>,
    /// All that encloses it.
    around: BTreeSet<String>,
    /// The codes of a commune, INSEE or postal.
    codes: BTreeSet<String>,
    departments: BTreeSet<String>,
    kind: Option<i32>,
    spot: Option<Spot>,
    item: Option<String>,
    enclosing: HashSet<Handle>,
}

impl Reading {
    fn add_code(&mut self, code: &str) {
        if !is_code(code) {
            return;
        }
        let department = match code.len() {
            5 if code.starts_with("97") || code.starts_with("98") => &code[..3],
            5 => &code[..2],
            _ => code,
        };
        self.departments.insert(department.to_owned());
        if code.len() == 5 {
            self.codes.insert(code.to_owned());
        }
    }

    /// How much it says of where it is.
    fn richness(&self) -> usize {
        self.around.len() + self.departments.len()
    }
}

/// The types that cannot be those of one place: a department and a town of the same name are two places. The settlements are one kind, as trees call a commune a city, a town or a village.
fn kind(place: &Place) -> Option<i32> {
    match place.place_type.value() {
        PlaceType::UNKNOWN | PlaceType::CUSTOM => None,
        PlaceType::TOWN | PlaceType::VILLAGE | PlaceType::MUNICIPALITY => Some(PlaceType::CITY),
        PlaceType::HAMLET | PlaceType::FARM => Some(PlaceType::LOCALITY),
        other => Some(other),
    }
}

/// The names of a text, the innermost first, and its codes.
fn names(text: &str) -> (Vec<String>, Vec<String>) {
    let Some(parsed) = split_title(text) else {
        return Default::default();
    };
    // A code in brackets, "Valbrune (88)", is read as a name by the split.
    let (bracketed, context): (Vec<String>, Vec<String>) =
        parsed.context.into_iter().partition(|text| is_code(text));
    let mut codes = parsed.codes;
    codes.extend(bracketed);
    let names = parsed
        .localities
        .iter()
        .chain([&parsed.commune])
        .chain(&context)
        .map(|name| key(name))
        .filter(|name| !name.is_empty())
        .collect();
    (names, codes)
}

fn text_of(place: &Place) -> &str {
    if place.name.value.trim().is_empty() {
        &place.title
    } else {
        &place.name.value
    }
}

/// The name of a place alone, without what follows it: "Valbrune" for "Valbrune, 88, Haute-Vière, France".
pub fn own_name(place: &Place) -> String {
    let text = text_of(place);
    split_title(text)
        .map(|parsed| {
            parsed
                .localities
                .into_iter()
                .next()
                .unwrap_or(parsed.commune)
        })
        .unwrap_or_else(|| text.to_owned())
}

fn read(place: &Place, places: &HashMap<&str, &Place>) -> Option<Reading> {
    let text = text_of(place);
    let (mut own, codes) = names(text);
    if own.is_empty() {
        return None;
    }
    let mut reading = Reading {
        handle: place.handle.clone()?,
        saga_id: place.saga_id.clone().unwrap_or_default(),
        name: own.remove(0),
        text: key(text),
        nearest: own.first().cloned().into_iter().collect(),
        around: own.into_iter().collect(),
        kind: kind(place),
        spot: decimal(&place.lat, &place.long).map(|(lat, long)| Spot {
            handle: place.handle.clone().unwrap_or_default(),
            name: String::new(),
            lat,
            long,
        }),
        item: item_of(place),
        ..Reading::default()
    };
    for code in codes.iter().chain([&place.code]) {
        reading.add_code(code);
    }
    let parents = |place: &Place| -> Vec<Handle> {
        place
            .placeref_list
            .iter()
            .filter_map(|r| r.r#ref.clone())
            .collect()
    };
    let mut todo: Vec<(Handle, bool)> = parents(place).into_iter().map(|h| (h, true)).collect();
    while let Some((handle, direct)) = todo.pop() {
        let Some(parent) = places.get(handle.as_str()) else {
            continue;
        };
        if reading.enclosing.len() >= DEEPEST || !reading.enclosing.insert(handle) {
            continue;
        }
        let (names, codes) = names(text_of(parent));
        if direct {
            reading.nearest.extend(names.first().cloned());
        }
        reading.around.extend(names);
        for code in codes.iter().chain([&parent.code]) {
            reading.add_code(code);
        }
        todo.extend(parents(parent).into_iter().map(|h| (h, false)));
    }
    Some(reading)
}

/// Whether something says that two places are two, whatever their names: their types, their departments, their coordinates, their Wikidata items, or that one is in the other.
fn are_two(a: &Reading, b: &Reading) -> bool {
    let differ = |a: &BTreeSet<String>, b: &BTreeSet<String>| {
        !a.is_empty() && !b.is_empty() && a.is_disjoint(b)
    };
    a.enclosing.contains(&b.handle)
        || b.enclosing.contains(&a.handle)
        || matches!((&a.item, &b.item), (Some(a), Some(b)) if a != b)
        || matches!((a.kind, b.kind), (Some(a), Some(b)) if a != b)
        || matches!((&a.spot, &b.spot), (Some(a), Some(b)) if distance(a, b) > TOO_FAR)
        || differ(&a.departments, &b.departments)
}

/// Whether what encloses two places agrees. "Moulin, Laon, Aisne" and "Moulin, Soissons, Aisne" do not: what encloses one at once must be around the other.
fn same_surroundings(a: &Reading, b: &Reading) -> bool {
    a.around.is_empty()
        || b.around.is_empty()
        || !a.codes.is_disjoint(&b.codes)
        || !a.nearest.is_disjoint(&b.around)
        || !b.nearest.is_disjoint(&a.around)
}

/// Whether two names one letter apart are likely a slip: long enough, with the same digits, and in places that name something in common around them.
fn can_be_slip(a: &Reading, b: &Reading) -> bool {
    let digits = |r: &Reading| -> String { r.name.chars().filter(char::is_ascii_digit).collect() };
    a.name.chars().count().min(b.name.chars().count()) >= SLIP_LENGTH
        && digits(a) == digits(b)
        && (!a.around.is_disjoint(&b.around) || !a.departments.is_disjoint(&b.departments))
}

/// Whether one letter added, taken off or changed, or two neighbours swapped, turn one name into the other.
fn one_letter_apart(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[start..], &b[start..]);
    match (a, b) {
        ([], _) | (_, []) => true,
        _ if a.len() > b.len() => a[1..] == *b,
        _ if a.len() < b.len() => *a == b[1..],
        ([x, y, a @ ..], [z, t, b @ ..]) if x == t && y == z && a == b => true,
        _ => a[1..] == b[1..],
    }
}

/// For each name, those one letter apart. Two such names have a common form once one letter is taken off each, or off the longer: only those are compared.
fn neighbours<'a>(names: &BTreeSet<&'a str>) -> HashMap<&'a str, Vec<&'a str>> {
    let mut forms: HashMap<String, Vec<&'a str>> = HashMap::new();
    for name in names.iter().filter(|n| n.chars().count() >= SLIP_LENGTH) {
        let mut without: BTreeSet<String> = name
            .char_indices()
            .map(|(at, c)| format!("{}{}", &name[..at], &name[at + c.len_utf8()..]))
            .collect();
        without.insert((*name).to_owned());
        for form in without {
            forms.entry(form).or_default().push(name);
        }
    }
    let mut found: HashMap<&'a str, Vec<&'a str>> = HashMap::new();
    for list in forms.values() {
        for a in list {
            for b in list {
                let known = found.entry(a).or_default();
                if a != b && !known.contains(b) && one_letter_apart(a, b) {
                    known.push(b);
                }
            }
        }
    }
    found
}

/// The groups of places that look like the same one: first those of the same name, then those with one letter of difference, each by name. `distinct` are the groups the user said are different places.
///
/// A place that could be in two groups ("Saint-Martin" alone, with one in Aisne and one in Ardèche) is in neither, as nothing says which one it is.
pub fn find(db: &DbGeneric, distinct: &[Vec<Handle>]) -> Result<Vec<Alike>, DbError> {
    let places: Vec<Place> = db.iter_objects::<Place>().collect::<Result<_, _>>()?;
    let by_handle: HashMap<&str, &Place> = places
        .iter()
        .filter_map(|p| Some((p.handle.as_deref()?, p)))
        .collect();
    let mut readings: Vec<Reading> = places.iter().filter_map(|p| read(p, &by_handle)).collect();
    // Those that say the most of where they are found the groups; the others then find theirs.
    readings
        .sort_by(|a, b| (b.richness().cmp(&a.richness())).then_with(|| a.saga_id.cmp(&b.saga_id)));
    let mut told: HashMap<&str, HashSet<&str>> = HashMap::new();
    for group in distinct {
        for a in group {
            told.entry(a)
                .or_default()
                .extend(group.iter().filter(|b| *b != a).map(|b| b.as_str()));
        }
    }
    let told_apart = |a: &Reading, b: &Reading| {
        told.get(a.handle.as_str())
            .is_some_and(|others| others.contains(b.handle.as_str()))
    };

    let names: BTreeSet<&str> = readings.iter().map(|r| r.name.as_str()).collect();
    let near = neighbours(&names);
    let mut groups: Vec<Vec<&Reading>> = Vec::new();
    let mut by_name: HashMap<&str, BTreeSet<usize>> = HashMap::new();
    for reading in &readings {
        let fits = |group: &usize| {
            // The first of a group says the most: "Valbrunne, France" and "Valbrune, Haute-Vière" have nothing in common but it.
            let first = groups[*group][0];
            same_surroundings(reading, first)
                && (reading.name == first.name || can_be_slip(reading, first))
                && !groups[*group]
                    .iter()
                    .any(|other| told_apart(reading, other) || are_two(reading, other))
        };
        let of_name = |name: &str| -> BTreeSet<usize> {
            by_name
                .get(name)
                .into_iter()
                .flatten()
                .copied()
                .filter(fits)
                .collect()
        };
        let mut found = of_name(&reading.name);
        if found.is_empty() {
            found = near
                .get(reading.name.as_str())
                .into_iter()
                .flatten()
                .flat_map(|name| of_name(name))
                .collect();
        }
        let chosen = if found.len() == 1 {
            found.first().copied()
        } else {
            // Written the same way as one of them.
            found
                .into_iter()
                .find(|g| groups[*g].iter().any(|r| r.text == reading.text))
        };
        let at = chosen.unwrap_or_else(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[at].push(reading);
        by_name.entry(&reading.name).or_default().insert(at);
    }

    let mut found: Vec<(bool, &str, Alike)> = groups
        .iter()
        .filter(|group| group.len() > 1)
        .map(|group| {
            let slip = group.iter().any(|r| r.name != group[0].name);
            let handles = group.iter().map(|r| r.handle.clone()).collect();
            (slip, group[0].name.as_str(), Alike { handles, slip })
        })
        .collect();
    found.sort_by_key(|(slip, name, _)| (*slip, *name));
    Ok(found.into_iter().map(|(_, _, alike)| alike).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_apart() {
        for (a, b) in [
            ("valbrune", "valbrunne"),
            ("valbrune", "valbrume"),
            ("valbrune", "vlabrune"),
            ("valbrune", "valbrun"),
        ] {
            assert!(one_letter_apart(a, b) && one_letter_apart(b, a), "{a} {b}");
            let names = BTreeSet::from([a, b]);
            assert_eq!(neighbours(&names)[a], [b], "{a} {b}");
        }
        assert!(!one_letter_apart("valbrune", "valbreux"));
        assert!(!one_letter_apart("valbrune", "corvanne"));
    }
}
