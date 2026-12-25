//! "Correct the names": write the surnames and the given names in one way, a Saga addition (user's request, 2026-12-25; `port/notes.md`, M9). Gramps has no such tool.
//!
//! A GEDCOM file often mixes "MOREAU", "Moreau" and "moreau". [`find`] writes nothing: it gives each writing to change with what it becomes and the people who bear it. [`apply`] writes the changes kept, in one transaction, so one undo takes everything back.
//!
//! The names changed are the preferred name and the others of each person: the surnames with their prefixes, the given names, and the call name with the given names it is one of. The nicknames, titles and suffixes stay as they are.

use std::collections::{BTreeMap, HashSet};

use saga_db::DbError;
use saga_db::generic::DbGeneric;
use saga_model::name::Name;
use saga_model::person::Person;

/// How to write a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Case {
    /// "MOREAU".
    Upper,
    /// "Moreau", "Jean-Baptiste", "de La Tour".
    #[default]
    Capital,
    /// "moreau".
    Lower,
    /// As it is written.
    Keep,
}

/// The part of a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Part {
    Surname,
    Given,
}

/// How to write each part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    pub surname: Case,
    pub given: Case,
}

/// A writing to change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameChange {
    pub part: Part,
    pub before: String,
    pub after: String,
    /// The number of people who bear it.
    pub people: usize,
}

/// The changes left out: the part and the writing as it is.
pub type Excluded = HashSet<(Part, String)>;

/// The small words that stay in lowercase in a surname written in capitals: "DE LA TOUR" is "de La Tour", "MARTIN DIT PETIT" is "Martin dit Petit". "Le", "La" and "Du" take a capital: "Le Goff", "Du Bellay".
const SMALL: [&str; 11] = [
    "de", "d", "dit", "dite", "et", "ou", "von", "van", "der", "den", "zu",
];

/// The numbers after a given name: "Louis XIV".
const NUMBERS: [&str; 15] = [
    "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII", "XIII", "XIV", "XV", "XVI",
];

fn capital(word: &str) -> String {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    // The whole word goes to lowercase at once: the end of a Greek word has its own letter.
    let lower = word.to_lowercase();
    let rest = lower
        .strip_prefix(&first.to_lowercase().collect::<String>())
        .unwrap_or_default();
    first.to_uppercase().chain(rest.chars()).collect()
}

/// Whether `c` is part of a word: a letter, or an accent written after its letter.
fn in_word(c: char) -> bool {
    c.is_alphabetic() || ('\u{300}'..='\u{36f}').contains(&c)
}

/// `text` written as `case` says. With [`Case::Capital`], a word that mixes the two is left alone ("McDonald"), and so is a word in lowercase beside others that are not ("du Bellay").
pub fn write_as(text: &str, part: Part, case: Case) -> String {
    match case {
        Case::Keep => return text.to_owned(),
        Case::Upper => return text.to_uppercase(),
        Case::Lower => return text.to_lowercase(),
        Case::Capital => {}
    }
    let all_lower = !text.chars().any(char::is_uppercase);
    let mut written = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if !in_word(c) {
            written.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let end = rest.find(|c| !in_word(c)).unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        rest = after;
        let upper = word.chars().any(char::is_uppercase);
        let lower = word.chars().any(char::is_lowercase);
        let small = word.to_lowercase();
        // "d" is a small word before an apostrophe only.
        let is_small = part == Part::Surname
            && SMALL.contains(&small.as_str())
            && (small != "d" || after.starts_with(['\'', '’']));
        if (upper && lower) || (lower && !all_lower) {
            written.push_str(word);
        } else if is_small {
            written.push_str(&small);
        } else if part == Part::Given && NUMBERS.contains(&word) {
            written.push_str(word);
        } else {
            written.push_str(&capital(word));
        }
    }
    written
}

/// Call `change` on each text of a name that the tool writes, with its new writing; the call name follows the given names. Whether something changed.
fn rewrite(
    name: &mut Name,
    options: Options,
    mut change: impl FnMut(Part, &str, &str) -> bool,
) -> bool {
    let mut changed = false;
    let mut one = |part: Part, case: Case, text: &mut String| {
        let after = write_as(text, part, case);
        let done = after != *text && change(part, text, &after);
        if done {
            *text = after;
        }
        changed |= done;
        done
    };
    for surname in &mut name.surname_list {
        one(Part::Surname, options.surname, &mut surname.surname);
        // A prefix has a field of its own because it is not written as the surname: "de MOREAU".
        if options.surname != Case::Upper {
            one(Part::Surname, options.surname, &mut surname.prefix);
        }
    }
    if one(Part::Given, options.given, &mut name.first_name) {
        name.call = write_as(&name.call, Part::Given, options.given);
    }
    changed
}

/// The names of a person, the preferred one first.
fn names(person: &mut Person) -> impl Iterator<Item = &mut Name> {
    std::iter::once(&mut person.primary_name).chain(&mut person.alternate_names)
}

/// The writings to change: the surnames then the given names, each in alphabetical order.
pub fn find(db: &DbGeneric, options: Options) -> Result<Vec<NameChange>, DbError> {
    let mut found: BTreeMap<(Part, String), (String, usize)> = BTreeMap::new();
    for person in db.iter_objects::<Person>() {
        let mut person = person?;
        let mut seen: HashSet<(Part, String)> = HashSet::new();
        for name in names(&mut person) {
            rewrite(name, options, |part, before, after| {
                let key = (part, before.to_owned());
                if seen.insert(key.clone()) {
                    found.entry(key).or_insert((after.to_owned(), 0)).1 += 1;
                }
                false
            });
        }
    }
    let locale = crate::sagalocale::saga_locale();
    let mut changes: Vec<NameChange> = found
        .into_iter()
        .map(|((part, before), (after, people))| NameChange {
            part,
            before,
            after,
            people,
        })
        .collect();
    changes.sort_by_cached_key(|c| (c.part, locale.sort_key(&c.before)));
    Ok(changes)
}

/// Write the changes, but those `excluded`, in the transaction `title`: the number of people changed.
pub fn apply(
    db: &mut DbGeneric,
    options: Options,
    excluded: &Excluded,
    title: &str,
) -> Result<usize, DbError> {
    let people: Vec<Person> = db.iter_objects::<Person>().collect::<Result<_, _>>()?;
    db.with_txn(title, |db, trans| {
        let mut count = 0;
        for mut person in people {
            let mut changed = false;
            for name in names(&mut person) {
                changed |= rewrite(name, options, |part, before, _| {
                    !excluded.contains(&(part, before.to_owned()))
                });
            }
            if changed {
                db.commit(&mut person, trans, None);
                count += 1;
            }
        }
        Ok(count)
    })
}
