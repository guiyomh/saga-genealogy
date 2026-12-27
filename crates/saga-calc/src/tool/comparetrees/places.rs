//! Where the places of another tree are in the user's own: "VERTOU (44)" is their "Vertou, Loire-Atlantique".

use std::collections::{HashMap, HashSet};

use saga_model::baseobj::Handle;
use saga_model::place::Place;

use crate::dbread::ReadDb;
use crate::display_place;
use crate::tool::normalizeplaces::{is_code, key, split_title};

/// Where a place of theirs is in the user's tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceMatch {
    /// This place.
    Known(Handle),
    /// None: these are to create, the outermost first, inside `parent`.
    New {
        parent: Option<Handle>,
        names: Vec<String>,
        /// The rank of the commune in `names`; `None` when only lieux-dits are new, or when the text is kept as it is.
        commune: Option<usize>,
    },
}

struct Known {
    handle: Handle,
    /// The names of the places around it, and their codes.
    around: HashSet<String>,
    department: Option<String>,
    parents: Vec<Handle>,
}

/// The places of the user's tree, by name.
pub(super) struct Places {
    known: Vec<Known>,
    by_name: HashMap<String, Vec<usize>>,
    by_code: HashMap<String, usize>,
    by_text: HashMap<String, usize>,
    by_handle: HashMap<Handle, usize>,
}

/// The department of a code: "44" of "44215", "2A" of "2A004".
fn department(code: &str) -> Option<String> {
    (is_code(code) && matches!(code.len(), 2 | 5)).then(|| code[..2].to_owned())
}

/// Whether a name is typed in capitals.
pub(super) fn is_capitals(name: &str) -> bool {
    name.chars().filter(|c| c.is_alphabetic()).count() > 1 && !name.chars().any(char::is_lowercase)
}

/// A name typed in capitals, as the user would write it: "SAINT-MÊME-LE-TENU" is "Saint-Même-le-Tenu".
pub(super) fn tidy(name: &str) -> String {
    const SMALL: [&str; 16] = [
        "de", "du", "des", "la", "le", "les", "en", "et", "sur", "sous", "aux", "au", "à", "lès",
        "d", "l",
    ];
    if !is_capitals(name) {
        return name.to_owned();
    }
    let mut text = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, text: &mut String| {
        let lower = word.to_lowercase();
        if text.is_empty() || !SMALL.contains(&lower.as_str()) {
            let mut chars = lower.chars();
            text.extend(chars.next().into_iter().flat_map(char::to_uppercase));
            text.extend(chars);
        } else {
            text.push_str(&lower);
        }
        word.clear();
    };
    for c in name.chars() {
        if c.is_alphanumeric() {
            word.push(c);
        } else {
            flush(&mut word, &mut text);
            text.push(c);
        }
    }
    flush(&mut word, &mut text);
    text
}

/// The text of a place, as the user reads it.
pub(super) fn text_of(db: &dyn ReadDb, handle: &str) -> String {
    db.get_place_from_handle(handle)
        .ok()
        .and_then(|place| {
            display_place::displayer()
                .display(db, Some(&place), None, -1)
                .ok()
        })
        .unwrap_or_default()
}

impl Places {
    pub(super) fn of(db: &dyn ReadDb) -> Self {
        let places: HashMap<Handle, Place> = db
            .iter_places()
            .filter_map(Result::ok)
            .filter_map(|p| Some((p.handle.clone()?, p)))
            .collect();
        let mut found = Places {
            known: Vec::new(),
            by_name: HashMap::new(),
            by_code: HashMap::new(),
            by_text: HashMap::new(),
            by_handle: HashMap::new(),
        };
        let mut handles: Vec<&Handle> = places.keys().collect();
        handles.sort_by_key(|h| (&places[*h].saga_id, *h));
        for handle in handles {
            let place = &places[handle];
            let index = found.known.len();
            let mut around = HashSet::new();
            let mut codes = vec![place.code.clone()];
            let mut parents: Vec<Handle> = Vec::new();
            let mut next = vec![place];
            while let Some(inner) = next.pop() {
                for outer in &inner.placeref_list {
                    let Some(outer) = &outer.r#ref else { continue };
                    if outer == handle || parents.contains(outer) {
                        continue;
                    }
                    if let Some(place) = places.get(outer) {
                        parents.push(outer.clone());
                        around.insert(key(&place.name.value));
                        codes.push(place.code.clone());
                        next.push(place);
                    }
                }
            }
            let mut names: Vec<String> = std::iter::once(&place.name)
                .chain(&place.alt_names)
                .map(|name| key(&name.value))
                .collect();
            // A flat place holds the whole location in its name or its title.
            let flat = if place.name.value.is_empty() {
                &place.title
            } else {
                &place.name.value
            };
            if parents.is_empty()
                && let Some(parsed) = split_title(flat)
            {
                let mut inner = parsed.localities.iter().chain([&parsed.commune]);
                names.extend(inner.next().map(|name| key(name)));
                around.extend(inner.chain(&parsed.context).map(|name| key(name)));
                codes.extend(parsed.codes);
            }
            names.sort();
            names.dedup();
            for name in names.into_iter().filter(|name| !name.is_empty()) {
                found.by_name.entry(name).or_default().push(index);
            }
            if place.code.len() == 2 {
                found.by_code.entry(place.code.clone()).or_insert(index);
            }
            found
                .by_text
                .entry(key(&text_of(db, handle)))
                .or_insert(index);
            found.by_handle.insert(handle.clone(), index);
            found.known.push(Known {
                handle: handle.clone(),
                around,
                department: codes.iter().find_map(|code| department(code)),
                parents,
            });
        }
        found
    }

    /// The place of that name inside what `around` and `department` say.
    fn find(&self, name: &str, around: &HashSet<String>, code: Option<&String>) -> Option<usize> {
        let mut best: Option<(usize, usize)> = None;
        let mut tie = false;
        let all = self.by_name.get(name)?;
        for index in all {
            let known = &self.known[*index];
            if let (Some(one), Some(other)) = (code, &known.department)
                && one != other
            {
                continue;
            }
            let same_department = usize::from(code.is_some() && known.department.as_ref() == code);
            let shared = known.around.intersection(around);
            // "France" is around every commune.
            let shared = shared.filter(|name| *name != "france").count();
            let support = shared + same_department;
            if support == 0 && !known.around.is_empty() && !around.is_empty() {
                continue;
            }
            match best {
                Some((_, most)) if most > support => {}
                Some((_, most)) if most == support => tie = true,
                _ => {
                    best = Some((*index, support));
                    tie = false;
                }
            }
        }
        best.filter(|(_, support)| !tie || *support > 0)
            .map(|(index, _)| index)
    }

    /// Where a place of theirs, by its text, is in the tree.
    pub(super) fn locate(&self, text: &str) -> PlaceMatch {
        if let Some(index) = self.by_text.get(&key(text)) {
            return PlaceMatch::Known(self.known[*index].handle.clone());
        }
        let as_it_is = PlaceMatch::New {
            parent: None,
            names: vec![tidy(text.trim())],
            commune: None,
        };
        let Some(mut parsed) = split_title(text) else {
            return as_it_is;
        };
        // "Vertou (44)": a code in brackets is a code.
        let (codes, context) = parsed.context.drain(..).partition(|text| is_code(text));
        parsed.context = context;
        parsed.codes.extend::<Vec<String>>(codes);
        let code = parsed.codes.iter().find_map(|code| department(code));
        let around: HashSet<String> = parsed.context.iter().map(|name| key(name)).collect();
        // The commune first, then its lieux-dits from the outermost.
        let (mut at, mut names, mut commune) = (None, Vec::new(), None);
        match self.find(&key(&parsed.commune), &around, code.as_ref()) {
            Some(index) => at = Some(index),
            None => {
                let outer = parsed.context.iter().find_map(|name| {
                    let around: HashSet<String> = around
                        .iter()
                        .filter(|other| **other != key(name))
                        .cloned()
                        .collect();
                    (key(name) != "france").then_some(())?;
                    self.find(&key(name), &around, code.as_ref())
                });
                let outer = outer.or_else(|| self.by_code.get(code.as_ref()?).copied());
                let Some(outer) = outer else {
                    return as_it_is;
                };
                at = at.or(Some(outer));
                names.push(tidy(&parsed.commune));
                commune = Some(0);
            }
        }
        for name in parsed.localities.iter().rev() {
            let inside = names.is_empty().then_some(()).and_then(|()| {
                let all = self.by_name.get(&key(name))?.iter();
                let outer = &self.known[at?].handle;
                all.copied()
                    .find(|index| self.known[*index].parents.contains(outer))
            });
            match inside {
                Some(index) => at = Some(index),
                None => names.push(tidy(name)),
            }
        }
        let handle = at.map(|index| self.known[index].handle.clone());
        match handle {
            Some(handle) if names.is_empty() => PlaceMatch::Known(handle),
            parent => PlaceMatch::New {
                parent,
                names,
                commune,
            },
        }
    }

    /// Whether a place is inside another, or is it.
    pub(super) fn is_in(&self, inner: &Handle, outer: &Handle) -> bool {
        inner == outer
            || self
                .by_handle
                .get(inner)
                .is_some_and(|index| self.known[*index].parents.contains(outer))
    }
}
