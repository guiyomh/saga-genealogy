//! Who is who in two trees: the people that are surely the same, and those to ask the user about.

use saga_model::person::Gender;
use std::collections::{HashMap, HashSet, VecDeque};

use indexmap::IndexMap;
use saga_date::date::{Date, Modifier, Quality};
use saga_model::baseobj::Handle;
use saga_model::person::Person;

use super::Answers;
use crate::dbread::ReadDb;
use crate::soundex::soundex;
use crate::tool::geneanet::{name_key, names};
use crate::tool::normalizeplaces::{distance, key};
use crate::utils_db::{get_birth_or_fallback, get_death_or_fallback};

/// The score from which two people are the same, unless another is nearly as close.
const SURE: i32 = 5;
/// The score from which the user is asked.
const DOUBT: i32 = 3;
/// How much closer than the next one a person must be.
const MARGIN: i32 = 2;

/// How much the dates of two people agree when they have a year in common.
const SAME_YEAR: i32 = 2;

/// How close two names are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Names {
    Other,
    /// The same first given name, and surnames written nearly the same: "Lamber" and "Lambert". It tells nothing alone, only of two people who have the same place beside someone known.
    Alike,
    /// The same surname and first given name: "Jean Moreau" and "Jean Baptiste Moreau".
    Near,
    Same,
}

/// A date, for comparing: whole or not, and whether it is only about right.
#[derive(Debug, Clone, Copy)]
pub(super) struct Day {
    pub ymd: (i64, i64, i64),
    loose: bool,
}

/// Whether a date is only about right: "about 1842", "before 1820", "estimated 1815".
pub(super) fn is_loose(date: &Date) -> bool {
    date.get_modifier() != Modifier::None || date.get_quality() != Quality::None
}

/// What tells a person, read once from their tree.
#[derive(Debug, Clone, Default)]
pub(super) struct Facts {
    whole: HashSet<String>,
    /// The surname and the first given name.
    short: HashSet<String>,
    /// The first given name, and the surname.
    spelled: Vec<(String, String)>,
    /// Every given name.
    given: HashSet<String>,
    pub gender: Gender,
    pub birth: Option<Day>,
    pub death: Option<Day>,
    pub father: Option<Handle>,
    pub mother: Option<Handle>,
    pub spouses: Vec<Handle>,
    pub children: Vec<Handle>,
    pub siblings: Vec<Handle>,
}

impl Facts {
    /// The people around, the closest first.
    pub(super) fn around(&self) -> impl Iterator<Item = (super::Link, &Handle)> {
        use super::Link;
        let link = |link: Link| move |h| (link, h);
        self.father
            .iter()
            .map(link(Link::Father))
            .chain(self.mother.iter().map(link(Link::Mother)))
            .chain(self.siblings.iter().map(link(Link::Sibling)))
            .chain(self.spouses.iter().map(link(Link::Spouse)))
            .chain(self.children.iter().map(link(Link::Child)))
    }
}

/// The people of a tree.
pub(super) type People = IndexMap<Handle, Facts>;

fn facts(db: &dyn ReadDb, person: &Person) -> Facts {
    let mut facts = Facts {
        gender: person.gender,
        ..Facts::default()
    };
    for name in names(person) {
        let all = name.first_name.split([' ', '-']).map(key);
        facts.given.extend(all.filter(|given| !given.is_empty()));
        let given = name
            .first_name
            .split(|c: char| c.is_whitespace() || c == '-')
            .find(|given| !given.is_empty())
            .unwrap_or_default();
        let surname = key(&crate::tool::finddupes::get_surnames(name));
        // Half a name tells nobody.
        if key(given).is_empty() || surname.is_empty() {
            continue;
        }
        facts.whole.insert(name_key(name));
        facts.short.insert(format!("{} {surname}", key(given)));
        facts.spelled.push((key(given), surname));
    }
    let day = |found: Option<crate::utils_db::FallbackEvent>, own: Option<&Handle>| {
        let event = found?.event;
        (event.date.get_year() != 0).then(|| Day {
            ymd: event.date.get_ymd(),
            // A baptism for a birth is only about right.
            loose: is_loose(&event.date) || event.handle.as_ref() != own,
        })
    };
    let own = |r: Option<&saga_model::eventref::EventRef>| r.and_then(|r| r.r#ref.clone());
    facts.birth = day(
        get_birth_or_fallback(db, person, None).ok().flatten(),
        own(person.get_birth_ref()).as_ref(),
    );
    facts.death = day(
        get_death_or_fallback(db, person, None).ok().flatten(),
        own(person.get_death_ref()).as_ref(),
    );
    let me = person.handle.as_ref();
    let children = |family: &saga_model::family::Family| -> Vec<Handle> {
        let refs = family.child_ref_list.iter();
        refs.filter_map(|r| r.r#ref.clone())
            .filter(|h| Some(h) != me)
            .collect()
    };
    if let Some(family) = person
        .get_main_parents_family_handle()
        .and_then(|h| db.get_family_from_handle(h).ok())
    {
        facts.siblings = children(&family);
        facts.father = family.father_handle.filter(|h| !h.is_empty());
        facts.mother = family.mother_handle.filter(|h| !h.is_empty());
    }
    for family in person.get_family_handle_list() {
        let Ok(family) = db.get_family_from_handle(family) else {
            continue;
        };
        facts.children.extend(children(&family));
        let parents = [family.father_handle, family.mother_handle];
        let spouse = parents.into_iter().flatten();
        facts
            .spouses
            .extend(spouse.filter(|h| !h.is_empty() && Some(h) != me));
    }
    facts
}

pub(super) fn read(db: &dyn ReadDb) -> People {
    db.iter_people()
        .filter_map(Result::ok)
        .filter_map(|person| Some((person.handle.clone()?, facts(db, &person))))
        .collect()
}

pub(super) fn names_agree(one: &Facts, other: &Facts) -> Names {
    if !one.whole.is_disjoint(&other.whole) {
        Names::Same
    } else if !one.short.is_disjoint(&other.short) {
        Names::Near
    } else if one.spelled.iter().any(|(given, surname)| {
        let mut others = other.spelled.iter();
        others.any(|(g, s)| given == g && spelled_alike(surname, s))
    }) {
        Names::Alike
    } else {
        Names::Other
    }
}

/// Whether two people share a given name, whatever their surnames.
pub(super) fn share_a_given_name(one: &Facts, other: &Facts) -> bool {
    !one.given.is_disjoint(&other.given)
}

/// Whether two surnames may be one, written by two people: a letter apart, two for a long one, or with one soundex value ("Renaudin" and "Renaudineau").
fn spelled_alike(one: &str, other: &str) -> bool {
    let short = one.chars().count().min(other.chars().count());
    let apart = match short {
        0..4 => 0,
        4..8 => 1,
        _ => 2,
    };
    // A name in another alphabet has no soundex value.
    let sound = soundex(one);
    distance(one, other) <= apart || (sound != "Z000" && sound == soundex(other))
}

/// How much two dates agree; `None` when they are of two people.
fn days_agree(one: Option<Day>, other: Option<Day>) -> Option<i32> {
    let (Some(one), Some(other)) = (one, other) else {
        return Some(0);
    };
    let apart = (one.ymd.0 - other.ymd.0).abs();
    let loose = one.loose || other.loose;
    match apart {
        0 if loose => Some(1),
        0 if one.ymd == other.ymd && one.ymd.2 != 0 => Some(3),
        0 => Some(2),
        1 | 2 => Some(0),
        _ if loose && apart <= 10 => Some(0),
        _ => None,
    }
}

/// Whether nothing excludes that two people are one; how much their dates agree.
fn compatible(one: &Facts, other: &Facts) -> Option<i32> {
    let known = |gender| gender == Person::MALE || gender == Person::FEMALE;
    if known(one.gender) && known(other.gender) && one.gender != other.gender {
        return None;
    }
    Some(days_agree(one.birth, other.birth)? + days_agree(one.death, other.death)?)
}

/// The two trees, and who is who.
pub(super) struct Matcher<'a> {
    pub mine: &'a People,
    pub theirs: &'a People,
}

/// What a person of theirs and the one of the user's have in common, for the user to see why they are one.
pub(super) fn alike(
    one: &Facts,
    other: &Facts,
    pairs: &IndexMap<Handle, Handle>,
) -> Vec<super::Likeness> {
    use super::Likeness;
    let year = |day: Option<Day>| day.map(|d| d.ymd.0);
    let same_year = |one, other| year(one).is_some() && year(one) == year(other);
    let paired = |one: &Handle, other: &[Handle]| pairs.get(one).is_some_and(|h| other.contains(h));
    let parent = |one: &Option<Handle>, other: &Option<Handle>| {
        one.as_ref().is_some_and(|h| paired(h, other.as_slice()))
    };
    let found = [
        (Likeness::Name, names_agree(one, other) == Names::Same),
        (Likeness::Birth, same_year(one.birth, other.birth)),
        (Likeness::Death, same_year(one.death, other.death)),
        (
            Likeness::Parents,
            parent(&one.father, &other.father) || parent(&one.mother, &other.mother),
        ),
        (
            Likeness::Spouse,
            one.spouses.iter().any(|h| paired(h, &other.spouses)),
        ),
        (
            Likeness::Children,
            one.children.iter().any(|h| paired(h, &other.children)),
        ),
    ];
    let found = found.into_iter().filter(|(_, is)| *is);
    found.map(|(likeness, _)| likeness).collect()
}

/// What [`Matcher::run`] finds.
#[derive(Debug, Default)]
pub(super) struct Found {
    /// The people of both trees: theirs, and mine.
    pub pairs: IndexMap<Handle, Handle>,
    /// The people to ask about, with the closest of mine.
    pub doubts: Vec<(Handle, Handle)>,
}

impl Matcher<'_> {
    fn score(&self, theirs: &Handle, mine: &Handle) -> Option<i32> {
        let (one, other) = (self.theirs.get(theirs)?, self.mine.get(mine)?);
        let mut score = match names_agree(one, other) {
            Names::Same => 2,
            Names::Near => 1,
            Names::Alike | Names::Other => return None,
        };
        score += compatible(one, other)?;
        let near = |one: &Handle, other: &Handle| match (self.theirs.get(one), self.mine.get(other))
        {
            (Some(one), Some(other)) => names_agree(one, other),
            _ => Names::Other,
        };
        for (one, other) in [(&one.father, &other.father), (&one.mother, &other.mother)] {
            if let (Some(one), Some(other)) = (one, other) {
                score += match near(one, other) {
                    Names::Same => 2,
                    Names::Near => 1,
                    Names::Alike => 0,
                    Names::Other => -2,
                };
            }
        }
        let best = |one: &[Handle], other: &[Handle]| {
            let pairs = one.iter().flat_map(|a| other.iter().map(move |b| (a, b)));
            pairs.map(|(a, b)| near(a, b)).max().unwrap_or(Names::Other)
        };
        score += match best(&one.spouses, &other.spouses) {
            Names::Same => 3,
            Names::Near => 2,
            Names::Alike | Names::Other => 0,
        };
        score += i32::from(best(&one.children, &other.children) == Names::Same);
        Some(score)
    }

    /// The relatives of two people who are the same are the same too, when their names agree and nothing excludes it. When the names are only written nearly the same, their years must agree; without them, the user is asked.
    fn spread(&self, found: &mut Found, taken: &mut HashSet<Handle>, answers: &Answers) {
        let mut queue: VecDeque<(Handle, Handle)> = found
            .pairs
            .iter()
            .map(|(a, b)| (a.clone(), b.clone()))
            .collect();
        while let Some((one, other)) = queue.pop_front() {
            let (Some(one), Some(other)) = (self.theirs.get(&one), self.mine.get(&other)) else {
                continue;
            };
            let list = |h: &Option<Handle>| h.iter().cloned().collect::<Vec<_>>();
            for (ones, others) in [
                (list(&one.father), list(&other.father)),
                (list(&one.mother), list(&other.mother)),
                (one.spouses.clone(), other.spouses.clone()),
                (one.siblings.clone(), other.siblings.clone()),
                (one.children.clone(), other.children.clone()),
            ] {
                for theirs in &ones {
                    if found.pairs.contains_key(theirs)
                        || answers.unknown.contains(theirs)
                        || answers.new.contains(theirs)
                    {
                        continue;
                    }
                    let mut near: Vec<(Names, i32, &Handle)> = others
                        .iter()
                        .filter(|mine| !taken.contains(*mine) && !answers.are_two(theirs, mine))
                        .filter_map(|mine| {
                            let (a, b) = (self.theirs.get(theirs)?, self.mine.get(mine)?);
                            let names = names_agree(a, b);
                            (names != Names::Other).then_some(())?;
                            Some((names, compatible(a, b)?, mine))
                        })
                        .collect();
                    near.sort_by_key(|(names, days, _)| std::cmp::Reverse((*names, *days)));
                    // Two children of one name: only the dates tell them apart.
                    let clear = match near.as_slice() {
                        [] => false,
                        [_] => true,
                        [a, b, ..] => (a.0, a.1) > (b.0, b.1),
                    };
                    if !clear {
                        continue;
                    }
                    let (names, days, mine) = near[0];
                    if names == Names::Alike && days < SAME_YEAR {
                        if !found.doubts.iter().any(|(asked, _)| asked == theirs) {
                            found.doubts.push((theirs.clone(), mine.clone()));
                        }
                    } else {
                        let mine = mine.clone();
                        taken.insert(mine.clone());
                        found.pairs.insert(theirs.clone(), mine.clone());
                        queue.push_back((theirs.clone(), mine));
                    }
                }
            }
        }
    }

    pub(super) fn run(&self, answers: &Answers) -> Found {
        let mut found = Found::default();
        let mut taken: HashSet<Handle> = HashSet::new();
        for (theirs, mine) in &answers.same {
            if taken.insert(mine.clone()) {
                found.pairs.insert(theirs.clone(), mine.clone());
            }
        }
        let mut by_name: HashMap<&str, Vec<&Handle>> = HashMap::new();
        for (handle, facts) in self.mine {
            for name in &facts.short {
                by_name.entry(name).or_default().push(handle);
            }
        }
        let mut scores: Vec<(i32, &Handle, &Handle)> = Vec::new();
        for (theirs, facts) in self.theirs {
            if answers.new.contains(theirs) {
                continue;
            }
            let mut near: Vec<&Handle> = facts
                .short
                .iter()
                .filter_map(|name| by_name.get(name.as_str()))
                .flatten()
                .copied()
                .collect();
            near.sort();
            near.dedup();
            for mine in near {
                if !answers.are_two(theirs, mine)
                    && let Some(score) = self.score(theirs, mine)
                {
                    scores.push((score, theirs, mine));
                }
            }
        }
        scores.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
        let mut of_theirs: HashMap<&Handle, Vec<(i32, &Handle)>> = HashMap::new();
        let mut of_mine: HashMap<&Handle, Vec<(i32, &Handle)>> = HashMap::new();
        for (score, theirs, mine) in &scores {
            of_theirs.entry(theirs).or_default().push((*score, mine));
            of_mine.entry(mine).or_default().push((*score, theirs));
        }
        for (score, theirs, mine) in &scores {
            let alone = |others: &[(i32, &Handle)]| {
                others.get(1).is_none_or(|next| next.0 + MARGIN <= *score) && others[0].0 == *score
            };
            if *score >= SURE
                && alone(&of_theirs[theirs])
                && alone(&of_mine[mine])
                && !answers.unknown.contains(*theirs)
                && !found.pairs.contains_key(*theirs)
                && taken.insert((*mine).clone())
            {
                found.pairs.insert((*theirs).clone(), (*mine).clone());
            }
        }
        self.spread(&mut found, &mut taken, answers);
        let known = &found.pairs;
        found
            .doubts
            .retain(|(theirs, mine)| !known.contains_key(theirs) && !taken.contains(mine));
        // A relative of someone found, who has the name of someone of mine, is asked about even when nothing else is known.
        let near: HashSet<&Handle> = found
            .pairs
            .keys()
            .filter_map(|h| self.theirs.get(h))
            .flat_map(|facts| facts.around().map(|(_, h)| h))
            .collect();
        let mut asked: HashSet<Handle> = found.doubts.iter().map(|(h, _)| h.clone()).collect();
        for (score, theirs, mine) in scores {
            let enough = if near.contains(theirs) { 2 } else { DOUBT };
            if score >= enough
                && !found.pairs.contains_key(theirs)
                && !taken.contains(mine)
                && !answers.unknown.contains(theirs)
                && asked.insert(theirs.clone())
            {
                found.doubts.push((theirs.clone(), mine.clone()));
            }
        }
        found
            .doubts
            .sort_by_key(|(theirs, _)| !near.contains(theirs));
        found
    }
}
