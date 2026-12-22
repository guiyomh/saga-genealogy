//! Port of gramps/plugins/tool/finddupes.py
//!
//! "Find Possible Duplicate People": score each pair of people of the same gender and (soundex of the) surname, and keep for each person the lowest score that reaches the threshold. The windows (the options dialog, the list of matches, the merge it opens) are left to the interface; `DuplicatePeopleToolMatches.redraw` is `DuplicatePeople::matches`.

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

/// `get_name_obj`.
fn get_name_obj(person: Option<&Person>) -> Option<&Name> {
    person.map(Person::get_primary_name)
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

/// The computation of `DuplicatePeopleTool`.
pub struct DuplicatePeople<'a> {
    db: &'a dyn ReadDb,
    /// `use_soundex`: compare surnames by their soundex code.
    pub use_soundex: bool,
    /// `map`: for each person, the other person of its lowest score that reaches the threshold, and that score.
    pub map: IndexMap<Handle, (Handle, f64)>,
    /// `list`: the persons of `map`, sorted.
    pub list: Vec<Handle>,
}

impl<'a> DuplicatePeople<'a> {
    /// With the options' defaults: soundex on.
    pub fn new(db: &'a dyn ReadDb) -> Self {
        DuplicatePeople {
            db,
            use_soundex: true,
            map: IndexMap::new(),
            list: Vec::new(),
        }
    }

    /// `ancestors_of`: `p1_id` and its ancestors through the main parent families, depth first, father first.
    fn ancestors_of(
        &self,
        p1_id: Option<&Handle>,
        id_list: &mut Vec<Handle>,
    ) -> Result<(), DbError> {
        let Some(p1_id) = p1_id else { return Ok(()) };
        if p1_id.is_empty() || id_list.contains(p1_id) {
            return Ok(());
        }
        id_list.push(p1_id.clone());
        let p1 = self.db.get_person_from_handle(p1_id)?;
        if let Some(f1_id) = p1.get_main_parents_family_handle() {
            let f1 = self.db.get_family_from_handle(f1_id)?;
            self.ancestors_of(f1.get_father_handle(), id_list)?;
            self.ancestors_of(f1.get_mother_handle(), id_list)?;
        }
        Ok(())
    }

    /// `find_potentials`: fill `map` and `list` for a threshold.
    pub fn find_potentials(&mut self, thresh: f64) -> Result<(), DbError> {
        let mut males: IndexMap<String, Vec<Handle>> = IndexMap::new();
        let mut females: IndexMap<String, Vec<Handle>> = IndexMap::new();
        self.map = IndexMap::new();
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
        for p1key in &handles {
            let p1 = self.db.get_person_from_handle(p1key)?;
            let key = self.gen_key(&get_surnames(p1.get_primary_name()));
            let remaining = if p1.gender == Person::MALE {
                &males[&key]
            } else {
                &females[&key]
            };
            for p2key in remaining {
                if p1key == p2key {
                    continue;
                }
                let p2 = self.db.get_person_from_handle(p2key)?;
                if let Some((v, _)) = self.map.get(p2key)
                    && v == p1key
                {
                    continue;
                }
                let chance = self.compare_people(&p1, &p2)?;
                if chance >= thresh {
                    match self.map.get(p1key) {
                        Some(val) if val.1 > chance => {
                            self.map.insert(p1key.clone(), (p2key.clone(), chance));
                        }
                        Some(_) => {}
                        None => {
                            self.map.insert(p1key.clone(), (p2key.clone(), chance));
                        }
                    }
                }
            }
        }
        let mut list: Vec<Handle> = self.map.keys().cloned().collect();
        list.sort();
        self.list = list;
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

    fn name_of_handle(&self, handle: Option<&Handle>) -> Result<Option<Person>, DbError> {
        match handle {
            Some(handle) if !handle.is_empty() => Ok(Some(self.db.get_person_from_handle(handle)?)),
            _ => Ok(None),
        }
    }

    /// `compare_people`: the score of a pair, -1 when they cannot be the same person.
    pub fn compare_people(&self, p1: &Person, p2: &Person) -> Result<f64, DbError> {
        let mut chance = self.name_match(Some(p1.get_primary_name()), Some(p2.get_primary_name()));
        if chance == -1.0 {
            return Ok(-1.0);
        }
        let birth1 = self.event_of(p1.get_birth_ref().and_then(|r| r.r#ref.as_ref()))?;
        let death1 = self.event_of(p1.get_death_ref().and_then(|r| r.r#ref.as_ref()))?;
        let birth2 = self.event_of(p2.get_birth_ref().and_then(|r| r.r#ref.as_ref()))?;
        let death2 = self.event_of(p2.get_death_ref().and_then(|r| r.r#ref.as_ref()))?;

        for value in [
            self.date_match(&birth1.date, &birth2.date),
            self.date_match(&death1.date, &death2.date),
            self.place_match(&birth1.place, &birth2.place)?,
            self.place_match(&death1.place, &death2.place)?,
        ] {
            if value == -1.0 {
                return Ok(-1.0);
            }
            chance += value;
        }

        let mut ancestors = Vec::new();
        self.ancestors_of(p1.handle.as_ref(), &mut ancestors)?;
        if p2.handle.as_ref().is_some_and(|h| ancestors.contains(h)) {
            return Ok(-1.0);
        }
        let mut ancestors = Vec::new();
        self.ancestors_of(p2.handle.as_ref(), &mut ancestors)?;
        if p1.handle.as_ref().is_some_and(|h| ancestors.contains(h)) {
            return Ok(-1.0);
        }

        if let (Some(f1_id), Some(f2_id)) = (
            p1.get_main_parents_family_handle(),
            p2.get_main_parents_family_handle(),
        ) {
            let f1 = self.db.get_family_from_handle(f1_id)?;
            let f2 = self.db.get_family_from_handle(f2_id)?;
            let dad1 = self.name_of_handle(f1.get_father_handle())?;
            let dad2 = self.name_of_handle(f2.get_father_handle())?;
            let value = self.name_match(get_name_obj(dad1.as_ref()), get_name_obj(dad2.as_ref()));
            if value == -1.0 {
                return Ok(-1.0);
            }
            chance += value;
            let mom1 = self.name_of_handle(f1.get_mother_handle())?;
            let mom2 = self.name_of_handle(f2.get_mother_handle())?;
            let value = self.name_match(get_name_obj(mom1.as_ref()), get_name_obj(mom2.as_ref()));
            if value == -1.0 {
                return Ok(-1.0);
            }
            chance += value;
        }

        for f1_id in p1.get_family_handle_list() {
            let f1 = self.db.get_family_from_handle(f1_id)?;
            for f2_id in p2.get_family_handle_list() {
                let f2 = self.db.get_family_from_handle(f2_id)?;
                let (spouse1, spouse2) = if p1.gender == Person::FEMALE {
                    (f1.get_father_handle(), f2.get_father_handle())
                } else {
                    (f1.get_mother_handle(), f2.get_mother_handle())
                };
                if let (Some(s1), Some(s2)) = (spouse1, spouse2)
                    && !s1.is_empty()
                    && !s2.is_empty()
                {
                    if s1 == s2 {
                        chance += 1.0;
                    } else {
                        let spouse1 = self.db.get_person_from_handle(s1)?;
                        let spouse2 = self.db.get_person_from_handle(s2)?;
                        let value = self.name_match(
                            Some(spouse1.get_primary_name()),
                            Some(spouse2.get_primary_name()),
                        );
                        if value != -1.0 {
                            chance += value;
                        }
                    }
                }
            }
        }
        Ok(chance)
    }

    /// `name_compare`.
    fn name_compare(&self, s1: &str, s2: &str) -> bool {
        if self.use_soundex {
            soundex::compare(s1, s2)
        } else {
            s1 == s2
        }
    }

    /// `date_match`.
    pub fn date_match(&self, date1: &Date, date2: &Date) -> f64 {
        if date1.is_empty() || date2.is_empty() {
            return 0.0;
        }
        if date1.is_equal(date2) {
            return 1.0;
        }
        if date1.is_compound() || date2.is_compound() {
            return self.range_compare(date1, date2);
        }
        if date1.get_year() == date2.get_year() {
            if date1.get_month() == date2.get_month() {
                return 0.75;
            }
            if !date1.get_month_valid() || !date2.get_month_valid() {
                return 0.75;
            }
            return -1.0;
        }
        -1.0
    }

    /// `range_compare`.
    fn range_compare(&self, date1: &Date, date2: &Date) -> f64 {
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
        if overlap { 0.5 } else { -1.0 }
    }

    /// `name_match`.
    pub fn name_match(&self, name: Option<&Name>, name1: Option<&Name>) -> f64 {
        let (Some(name), Some(name1)) = (name, name1) else {
            return 0.0;
        };
        let srn1 = get_surnames(name);
        let sfx1 = name.get_suffix();
        let srn2 = get_surnames(name1);
        let sfx2 = name1.get_suffix();
        if !self.name_compare(&srn1, &srn2) {
            return -1.0;
        }
        if sfx1 != sfx2 && !sfx1.is_empty() && !sfx2.is_empty() {
            return -1.0;
        }
        if name.get_first_name() == name1.get_first_name() {
            return 1.0;
        }
        let list1: Vec<&str> = name.get_first_name().split_whitespace().collect();
        let list2: Vec<&str> = name1.get_first_name().split_whitespace().collect();
        if list1.len() < list2.len() {
            self.list_reduce(&list1, &list2)
        } else {
            self.list_reduce(&list2, &list1)
        }
    }

    /// `place_match`: by handle, then by the words of the titles.
    fn place_match(&self, p1_id: &str, p2_id: &str) -> Result<f64, DbError> {
        if p1_id == p2_id {
            return Ok(1.0);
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
            return Ok(0.0);
        }
        if name1 == name2 {
            return Ok(1.0);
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
        Ok(if value != 0.0 {
            f64::min(value, 1.0)
        } else {
            -1.0
        })
    }

    /// `list_reduce`: the score of two lists of first names.
    fn list_reduce(&self, list1: &[&str], list2: &[&str]) -> f64 {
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
        if value != 0.0 {
            f64::min(value, 1.0)
        } else {
            -1.0
        }
    }

    /// `DuplicatePeopleToolMatches.redraw`: `(score, person, match)` for each entry of `map`, in its order, without a person matched to itself.
    pub fn matches(&self) -> Vec<(f64, Handle, Handle)> {
        self.map
            .iter()
            .filter(|(p1key, (p2key, _))| p1key != &p2key)
            .map(|(p1key, (p2key, c))| (*c, p1key.clone(), p2key.clone()))
            .collect()
    }
}
