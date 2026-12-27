//! Port of gramps/gen/lib/genderstats.py
//!
//! The gender codes are those of `Person`.

use indexmap::IndexMap;

use crate::person::{Gender, Person};

/// `Person.FEMALE`.
pub const FEMALE: Gender = Person::FEMALE;
/// `Person.MALE`.
pub const MALE: Gender = Person::MALE;
/// `Person.UNKNOWN`.
pub const UNKNOWN: Gender = Person::UNKNOWN;
/// `Person.OTHER`.
pub const OTHER: Gender = Person::OTHER;

/// The (male, female, unknown) counts of one first name.
pub type NameCounts = (i64, i64, i64);

/// `GenderStats`: how often each first name is given to men, women and people of unknown gender, to guess the gender of a new person. The dictionary keeps the order in which names were first counted, as Python's does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GenderStats {
    pub stats: IndexMap<String, NameCounts>,
}

/// `_get_key`: the key of the person's primary given name.
pub fn get_key(person: &Person) -> String {
    get_key_from_name(&person.primary_name.first_name)
}

/// `_get_key_from_name`: the first word of the name (split on a single space), without question marks.
pub fn get_key_from_name(name: &str) -> String {
    name.split(' ').next().unwrap_or("").replace('?', "")
}

impl GenderStats {
    /// `GenderStats(stats)`: empty for `None`.
    pub fn new(stats: Option<IndexMap<String, NameCounts>>) -> Self {
        Self {
            stats: stats.unwrap_or_default(),
        }
    }

    /// `save_stats`.
    pub fn save_stats(&self) -> &IndexMap<String, NameCounts> {
        &self.stats
    }

    /// `clear_stats`.
    pub fn clear_stats(&mut self) -> &IndexMap<String, NameCounts> {
        self.stats = IndexMap::new();
        &self.stats
    }

    /// `name_stats`: the counts of a key, (0, 0, 0) when it is unknown.
    pub fn name_stats(&self, name: &str) -> NameCounts {
        self.stats.get(name).copied().unwrap_or((0, 0, 0))
    }

    /// `count_name`: count one more person of `gender` named `name`.
    pub fn count_name(&mut self, name: &str, gender: Gender) {
        let keyname = get_key_from_name(name);
        if keyname.is_empty() {
            return;
        }
        self.set_stats(&keyname, gender, false);
    }

    /// `count_person`: count the person under its gender (or remove it, with `undo`). Nothing for `None` or a person without a given name key.
    pub fn count_person(&mut self, person: Option<&Person>, undo: bool) {
        let Some(person) = person else {
            return;
        };
        let keyname = get_key(person);
        if keyname.is_empty() {
            return;
        }
        self.set_stats(&keyname, person.get_gender(), undo);
    }

    /// `uncount_person`.
    pub fn uncount_person(&mut self, person: Option<&Person>) {
        self.count_person(person, true);
    }

    /// `_set_stats`: add one (or remove one, with `undo`, never below zero) to the count of `gender`; a gender outside the four codes changes nothing but still records the key.
    pub fn set_stats(&mut self, keyname: &str, gender: Gender, undo: bool) {
        let (mut male, mut female, mut unknown) = self.name_stats(keyname);
        let increment = if undo { -1 } else { 1 };
        match gender {
            Gender::Male => male = (male + increment).max(0),
            Gender::Female => female = (female + increment).max(0),
            Gender::Unknown | Gender::Other => unknown = (unknown + increment).max(0),
        }
        self.stats
            .insert(keyname.to_owned(), (male, female, unknown));
    }

    /// `guess_gender`: the gender most given to the first word of `name`.
    pub fn guess_gender(&self, name: &str) -> Gender {
        let name = get_key_from_name(name);
        let Some(&(male, female, unknown)) = self.stats.get(&name).filter(|_| !name.is_empty())
        else {
            return UNKNOWN;
        };
        if unknown == 0 {
            if male != 0 && female == 0 {
                return MALE;
            }
            if female != 0 && male == 0 {
                return FEMALE;
            }
        }
        if male > 2 * female {
            return MALE;
        }
        if female > 2 * male {
            return FEMALE;
        }
        UNKNOWN
    }
}
