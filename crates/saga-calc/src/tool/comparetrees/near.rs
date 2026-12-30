//! Whom of the user's tree someone may be when nothing makes it sure: the people to offer, even under another surname, with what is alike and what is not.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use saga_model::baseobj::Handle;
use saga_model::person::Person;

use super::people::{Day, Facts, Names, People, alike, names_agree, share_a_given_name};
use super::{Likeness, Link, Surnames, name_of};
use crate::dbread::ReadDb;

/// The most people offered for one.
const OFFERED: usize = 3;
/// The years between two dates from which two people are never one.
const TOO_FAR: i64 = 15;

/// What differs between someone and the person of the user's tree they may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    /// Another surname, or the same written otherwise.
    Surname,
    /// Born another year: the one of the user's tree.
    Birth(i64),
    /// Dead another year.
    Death(i64),
}

/// Someone of the user's tree whom a person of theirs may be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Near {
    pub mine: Handle,
    pub alike: Vec<Likeness>,
    pub other: Vec<Other>,
}

/// What helps the user say who a person of theirs is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    /// Their name, as the user would write it.
    pub name: String,
    /// Whose relative they are: someone of the user's tree when there is one.
    pub relation: Option<(Link, String)>,
    /// The people of the user's tree they may be, the closest first; first of all the one they are, when it is known.
    pub near: Vec<Near>,
}

pub(super) struct Search<'a> {
    pub mine: &'a dyn ReadDb,
    pub theirs: &'a dyn ReadDb,
    pub surnames: Surnames,
    pub my_people: &'a People,
    pub their_people: &'a People,
    /// Who is who: theirs, and mine.
    pub pairs: &'a IndexMap<Handle, Handle>,
}

/// The year of the user's tree when theirs says another.
fn another_year(theirs: Option<Day>, mine: Option<Day>) -> Option<i64> {
    let (theirs, mine) = (theirs?.ymd.0, mine?.ymd.0);
    (theirs != mine).then_some(mine)
}

/// How far apart two dates are, when both are known.
fn apart(one: Option<Day>, other: Option<Day>) -> i64 {
    match (one, other) {
        (Some(one), Some(other)) => (one.ymd.0 - other.ymd.0).abs(),
        _ => 0,
    }
}

impl Search<'_> {
    pub(super) fn run(&self, about: &[Handle]) -> HashMap<Handle, About> {
        let taken: HashSet<&Handle> = self.pairs.values().collect();
        let facts = about
            .iter()
            .filter_map(|h| Some((h, self.their_people.get(h)?)));
        facts
            .map(|(theirs, facts)| {
                let about = About {
                    name: self.their_name(theirs).unwrap_or_default(),
                    relation: self.relation(facts),
                    near: self.near(theirs, facts, &taken),
                };
                (theirs.clone(), about)
            })
            .collect()
    }

    fn near(&self, theirs: &Handle, one: &Facts, taken: &HashSet<&Handle>) -> Vec<Near> {
        let own = self.pairs.get(theirs);
        let mut found: Vec<(bool, i32, Near)> = Vec::new();
        for (mine, other) in self.my_people {
            let is_own = own == Some(mine);
            if !is_own && taken.contains(mine) {
                continue;
            }
            let alike = alike(one, other, self.pairs);
            let Some(score) = closeness(one, other, &alike).or(is_own.then_some(0)) else {
                continue;
            };
            let surname = (names_agree(one, other) < Names::Near).then_some(Other::Surname);
            let birth = another_year(one.birth, other.birth).map(Other::Birth);
            let death = another_year(one.death, other.death).map(Other::Death);
            let near = Near {
                mine: mine.clone(),
                alike,
                other: [surname, birth, death].into_iter().flatten().collect(),
            };
            found.push((is_own, score, near));
        }
        found.sort_by_key(|(is_own, score, _)| Reverse((*is_own, *score)));
        found.truncate(OFFERED);
        found.into_iter().map(|(.., near)| near).collect()
    }

    fn their_name(&self, handle: &Handle) -> Option<String> {
        let mut person = self.theirs.get_person_from_handle(handle).ok()?;
        person.primary_name = self.surnames.apply(&person.primary_name);
        Some(name_of(&person))
    }

    fn relation(&self, facts: &Facts) -> Option<(Link, String)> {
        // What the person is for the relative, when the relative is `link` for them.
        let inverse = |link: Link| match link {
            Link::Father | Link::Mother => Some(Link::Child),
            Link::Child if facts.gender == Person::MALE => Some(Link::Father),
            Link::Child if facts.gender == Person::FEMALE => Some(Link::Mother),
            Link::Child => None,
            Link::Sibling | Link::Spouse => Some(link),
        };
        let my_name = |handle: &Handle| {
            let person = self.mine.get_person_from_handle(handle).ok()?;
            Some(name_of(&person))
        };
        let said = |name: Option<String>| name.filter(|name| !name.is_empty());
        let around = || facts.around().filter_map(|(l, h)| Some((inverse(l)?, h)));
        let known = around().find_map(|(link, h)| Some((link, said(my_name(self.pairs.get(h)?))?)));
        known.or_else(|| around().find_map(|(link, h)| Some((link, said(self.their_name(h))?))))
    }
}

/// How close two people are; `None` when it is not worth asking whether they are one.
fn closeness(one: &Facts, other: &Facts, alike: &[Likeness]) -> Option<i32> {
    let known = |gender| gender == Person::MALE || gender == Person::FEMALE;
    if known(one.gender) && known(other.gender) && one.gender != other.gender {
        return None;
    }
    let (birth, death) = (apart(one.birth, other.birth), apart(one.death, other.death));
    if birth > TOO_FAR || death > TOO_FAR {
        return None;
    }
    let has = |likeness| alike.contains(&likeness);
    let relatives = [Likeness::Parents, Likeness::Spouse, Likeness::Children];
    let relatives = relatives.into_iter().filter(|l| has(*l)).count();
    let (born, dead) = (has(Likeness::Birth), has(Likeness::Death));
    let same_day = born
        && one.birth.is_some_and(|day| day.ymd.2 != 0)
        && one.birth.map(|day| day.ymd) == other.birth.map(|day| day.ymd);
    let name = match names_agree(one, other) {
        Names::Same => 4,
        Names::Near => 3,
        Names::Alike if relatives > 0 || born => 2,
        // A wife under the name of her husband, a child under the one of its mother.
        _ if share_a_given_name(one, other) && (relatives > 0 || same_day || (born && dead)) => 0,
        _ => return None,
    };
    let dates = i32::from(born) * 2 + i32::from(dead) * 2 + i32::from(same_day)
        - i32::from(birth > 2) * 2
        - i32::from(death > 2) * 2;
    Some(name + dates + i32::try_from(relatives).unwrap_or_default() * 2)
}
