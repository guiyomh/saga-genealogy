//! Port of gramps/plugins/tool/finddupes.py
//!
//! "Find Possible Duplicate People": score each pair of people of the same gender and (soundex of the) surname, and keep those whose score reaches the threshold. Gramps keeps one match only for each person, the one of the lowest score, and so misses the best pairs. The windows (the options dialog, the list of matches, the merge it opens) are left to the interface.

use std::collections::HashSet;

use indexmap::IndexMap;
use saga_date::date::{Date, Dmy};
use saga_db::DbError;
use saga_model::baseobj::Handle;
use saga_model::event::Event;
use saga_model::name::Name;
use saga_model::person::Person;
use saga_model::surnamebase::SurnameBase;

use crate::dbread::ReadDb;
use crate::soundex;

/// `_val2label`: the thresholds the options dialog offers.
pub const THRESHOLDS: [(f64, &str); 3] = [(0.25, "Low"), (1.0, "Medium"), (2.0, "High")];

/// `is_initial`: 1 for an upper case letter followed by a dot, the upper case test of a single letter, 0 (or Python's `None`) otherwise.
fn is_initial(name: &str) -> bool {
    let chars: Vec<char> = name.chars().collect();
    let is_upper = |c: char| c.to_uppercase().eq(std::iter::once(c));
    match chars.len() {
        n if n > 2 => false,
        2 => is_upper(chars[0]) && chars[1] == '.',
        _ => chars.first().is_some_and(|c| is_upper(*c)),
    }
}

fn first_char(s: &str) -> Option<char> {
    s.chars().next()
}

/// `get_surnames`: the surnames of a name, joined by spaces.
pub fn get_surnames(name: &Name) -> String {
    name.get_surname_list()
        .iter()
        .map(|surname| surname.surname.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `start_date[0:3]` and `stop_date[0:3]`: `(day, month, year)`, compared as Python compares tuples.
fn dmy3(dmy: Dmy) -> (i64, i64, i64) {
    (dmy.day, dmy.month, dmy.year)
}

/// `date_match`: the score of two dates, `None` when they exclude each other.
fn date_match(date1: &Date, date2: &Date) -> Option<f64> {
    if date1.is_empty() || date2.is_empty() {
        return Some(0.0);
    }
    if date1.is_equal(date2) {
        return Some(1.0);
    }
    if date1.is_compound() || date2.is_compound() {
        return range_compare(date1, date2);
    }
    let same_month = date1.get_month() == date2.get_month()
        || !date1.get_month_valid()
        || !date2.get_month_valid();
    (date1.get_year() == date2.get_year() && same_month).then_some(0.75)
}

/// `range_compare`.
fn range_compare(date1: &Date, date2: &Date) -> Option<f64> {
    let start_date_1 = dmy3(date1.get_start_date());
    let start_date_2 = dmy3(date2.get_start_date());
    let stop_date_1 = dmy3(date1.get_stop_date());
    let stop_date_2 = dmy3(date2.get_stop_date());
    let between = |a, b, c| a <= b && b <= c;
    let overlap = if date1.is_compound() && date2.is_compound() {
        between(start_date_2, start_date_1, stop_date_2)
            || between(start_date_1, start_date_2, stop_date_1)
            || between(start_date_2, stop_date_1, stop_date_2)
            || between(start_date_1, stop_date_2, stop_date_1)
    } else if date2.is_compound() {
        between(start_date_2, start_date_1, stop_date_2)
    } else {
        between(start_date_1, start_date_2, stop_date_1)
    };
    overlap.then_some(0.5)
}

/// What the words or first names found in common are worth, 1 at most: `None` when there are none.
fn in_common(value: f64) -> Option<f64> {
    (value != 0.0).then(|| value.min(1.0))
}

/// The computation of `DuplicatePeopleTool`.
pub struct DuplicatePeople<'a> {
    db: &'a dyn ReadDb,
    /// `use_soundex`: compare surnames by their soundex code.
    pub use_soundex: bool,
    /// `(score, person, match)`: every pair whose score reaches the threshold, each once.
    pub pairs: Vec<(f64, Handle, Handle)>,
}

impl<'a> DuplicatePeople<'a> {
    /// With the options' defaults: soundex on.
    pub fn new(db: &'a dyn ReadDb) -> Self {
        DuplicatePeople {
            db,
            use_soundex: true,
            pairs: Vec::new(),
        }
    }

    /// `ancestors_of`: a person and their ancestors through the main parent families.
    fn ancestors_of(&self, person: Option<&Handle>) -> Result<HashSet<Handle>, DbError> {
        let mut ancestors = HashSet::new();
        let mut to_visit: Vec<Handle> = person.cloned().into_iter().collect();
        while let Some(handle) = to_visit.pop() {
            if handle.is_empty() || ancestors.contains(&handle) {
                continue;
            }
            let person = self.db.get_person_from_handle(&handle)?;
            ancestors.insert(handle);
            if let Some(family) = person.get_main_parents_family_handle() {
                let family = self.db.get_family_from_handle(family)?;
                // The father is read first: the last one in is the first one out.
                to_visit.extend(family.get_mother_handle().cloned());
                to_visit.extend(family.get_father_handle().cloned());
            }
        }
        Ok(ancestors)
    }

    /// `find_potentials`: fill `pairs` for a threshold.
    pub fn find_potentials(&mut self, thresh: f64) -> Result<(), DbError> {
        let mut males: IndexMap<String, Vec<Handle>> = IndexMap::new();
        let mut females: IndexMap<String, Vec<Handle>> = IndexMap::new();
        self.pairs.clear();
        let handles: Vec<Handle> = self.db.iter_person_handles().collect();
        for p1_id in &handles {
            let p1 = self.db.get_person_from_handle(p1_id)?;
            let key = self.gen_key(&get_surnames(p1.get_primary_name()));
            let side = if p1.gender == Person::MALE {
                &mut males
            } else {
                &mut females
            };
            side.entry(key).or_default().push(p1_id.clone());
        }
        for people in males.values().chain(females.values()) {
            for (i, p1_id) in people.iter().enumerate() {
                let p1 = self.db.get_person_from_handle(p1_id)?;
                for p2_id in &people[i + 1..] {
                    let p2 = self.db.get_person_from_handle(p2_id)?;
                    if let Some(score) = self.compare_people(&p1, &p2)?
                        && score >= thresh
                    {
                        self.pairs.push((score, p1_id.clone(), p2_id.clone()));
                    }
                }
            }
        }
        Ok(())
    }

    /// `gen_key`.
    fn gen_key(&self, val: &str) -> String {
        if self.use_soundex {
            soundex::soundex(val)
        } else {
            val.to_owned()
        }
    }

    fn event_of(&self, handle: Option<&Handle>) -> Result<Event, DbError> {
        match handle {
            Some(handle) => self.db.get_event_from_handle(handle),
            None => Ok(Event::default()),
        }
    }

    fn person_of(&self, handle: Option<&Handle>) -> Result<Option<Person>, DbError> {
        match handle {
            Some(handle) if !handle.is_empty() => Ok(Some(self.db.get_person_from_handle(handle)?)),
            _ => Ok(None),
        }
    }

    /// `compare_people`: the score of a pair, `None` when they cannot be the same person.
    fn compare_people(&self, p1: &Person, p2: &Person) -> Result<Option<f64>, DbError> {
        let Some(mut total) =
            self.name_match(Some(p1.get_primary_name()), Some(p2.get_primary_name()))
        else {
            return Ok(None);
        };
        let birth1 = self.event_of(p1.get_birth_ref().and_then(|r| r.r#ref.as_ref()))?;
        let death1 = self.event_of(p1.get_death_ref().and_then(|r| r.r#ref.as_ref()))?;
        let birth2 = self.event_of(p2.get_birth_ref().and_then(|r| r.r#ref.as_ref()))?;
        let death2 = self.event_of(p2.get_death_ref().and_then(|r| r.r#ref.as_ref()))?;

        for score in [
            date_match(&birth1.date, &birth2.date),
            date_match(&death1.date, &death2.date),
            self.place_match(&birth1.place, &birth2.place)?,
            self.place_match(&death1.place, &death2.place)?,
        ] {
            let Some(score) = score else { return Ok(None) };
            total += score;
        }

        if self.is_ancestor_or_self(p2, p1)? || self.is_ancestor_or_self(p1, p2)? {
            return Ok(None);
        }

        let Some(score) = self.parents_match(p1, p2)? else {
            return Ok(None);
        };
        Ok(Some(total + score + self.spouses_score(p1, p2)?))
    }

    /// Whether `person` is `descendant`, or one of their ancestors.
    fn is_ancestor_or_self(&self, person: &Person, descendant: &Person) -> Result<bool, DbError> {
        let ancestors = self.ancestors_of(descendant.handle.as_ref())?;
        Ok(person
            .handle
            .as_ref()
            .is_some_and(|h| ancestors.contains(h)))
    }

    /// The score of the parents of two people, `None` when their names exclude each other. Without parents on both sides, it says nothing: 0.
    fn parents_match(&self, p1: &Person, p2: &Person) -> Result<Option<f64>, DbError> {
        let (Some(f1_id), Some(f2_id)) = (
            p1.get_main_parents_family_handle(),
            p2.get_main_parents_family_handle(),
        ) else {
            return Ok(Some(0.0));
        };
        let f1 = self.db.get_family_from_handle(f1_id)?;
        let f2 = self.db.get_family_from_handle(f2_id)?;
        let mut total = 0.0;
        for (parent1, parent2) in [
            (f1.get_father_handle(), f2.get_father_handle()),
            (f1.get_mother_handle(), f2.get_mother_handle()),
        ] {
            let parent1 = self.person_of(parent1)?;
            let parent2 = self.person_of(parent2)?;
            let names = (
                parent1.as_ref().map(Person::get_primary_name),
                parent2.as_ref().map(Person::get_primary_name),
            );
            let Some(score) = self.name_match(names.0, names.1) else {
                return Ok(None);
            };
            total += score;
        }
        Ok(Some(total))
    }

    /// The score of the spouses of two people. Spouses who differ exclude nothing: one can marry twice.
    fn spouses_score(&self, p1: &Person, p2: &Person) -> Result<f64, DbError> {
        let mut total = 0.0;
        for f1_id in p1.get_family_handle_list() {
            let f1 = self.db.get_family_from_handle(f1_id)?;
            for f2_id in p2.get_family_handle_list() {
                let f2 = self.db.get_family_from_handle(f2_id)?;
                let (spouse1, spouse2) = if p1.gender == Person::FEMALE {
                    (f1.get_father_handle(), f2.get_father_handle())
                } else {
                    (f1.get_mother_handle(), f2.get_mother_handle())
                };
                let (Some(spouse1), Some(spouse2)) = (spouse1, spouse2) else {
                    continue;
                };
                if spouse1.is_empty() || spouse2.is_empty() {
                    continue;
                }
                if spouse1 == spouse2 {
                    total += 1.0;
                    continue;
                }
                let spouse1 = self.db.get_person_from_handle(spouse1)?;
                let spouse2 = self.db.get_person_from_handle(spouse2)?;
                total += self
                    .name_match(
                        Some(spouse1.get_primary_name()),
                        Some(spouse2.get_primary_name()),
                    )
                    .unwrap_or(0.0);
            }
        }
        Ok(total)
    }

    /// `name_compare`.
    fn name_compare(&self, s1: &str, s2: &str) -> bool {
        if self.use_soundex {
            soundex::compare(s1, s2)
        } else {
            s1 == s2
        }
    }

    /// `name_match`: the score of two names, `None` when they exclude each other.
    fn name_match(&self, name: Option<&Name>, name1: Option<&Name>) -> Option<f64> {
        let (Some(name), Some(name1)) = (name, name1) else {
            return Some(0.0);
        };
        let srn1 = get_surnames(name);
        let sfx1 = name.get_suffix();
        let srn2 = get_surnames(name1);
        let sfx2 = name1.get_suffix();
        if !self.name_compare(&srn1, &srn2) {
            return None;
        }
        if sfx1 != sfx2 && !sfx1.is_empty() && !sfx2.is_empty() {
            return None;
        }
        if name.get_first_name() == name1.get_first_name() {
            return Some(1.0);
        }
        let list1: Vec<&str> = name.get_first_name().split_whitespace().collect();
        let list2: Vec<&str> = name1.get_first_name().split_whitespace().collect();
        if list1.len() < list2.len() {
            self.list_reduce(&list1, &list2)
        } else {
            self.list_reduce(&list2, &list1)
        }
    }

    /// `place_match`: by handle, then by the words of the titles, `None` when they have none in common.
    fn place_match(&self, p1_id: &str, p2_id: &str) -> Result<Option<f64>, DbError> {
        if p1_id == p2_id {
            return Ok(Some(1.0));
        }
        let title = |id: &str| -> Result<String, DbError> {
            if id.is_empty() {
                Ok(String::new())
            } else {
                Ok(self.db.get_place_from_handle(id)?.get_title().to_owned())
            }
        };
        let name1 = title(p1_id)?;
        let name2 = title(p2_id)?;
        if name1.is_empty() || name2.is_empty() {
            return Ok(Some(0.0));
        }
        if name1 == name2 {
            return Ok(Some(1.0));
        }
        let list1 = name1.replace(',', " ");
        let list2 = name2.replace(',', " ");
        let mut value = 0.0;
        for name in list1.split_whitespace() {
            for name2 in list2.split_whitespace() {
                if name == name2 {
                    value += 0.5;
                } else if first_char(name) == first_char(name2) && self.name_compare(name, name2) {
                    value += 0.25;
                }
            }
        }
        Ok(in_common(value))
    }

    /// `list_reduce`: the score of two lists of first names, `None` when they have none in common.
    fn list_reduce(&self, list1: &[&str], list2: &[&str]) -> Option<f64> {
        let mut value = 0.0;
        for name in list1 {
            for name2 in list2 {
                let same_first = first_char(name) == first_char(name2);
                if (is_initial(name) || is_initial(name2)) && same_first {
                    value += 0.25;
                } else if name == name2 {
                    value += 0.5;
                } else if same_first && self.name_compare(name, name2) {
                    value += 0.25;
                }
            }
        }
        in_common(value)
    }
}
