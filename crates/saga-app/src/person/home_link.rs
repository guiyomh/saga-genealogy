//! "Link with the home person" on the person sheet: how the person is related to the home person of the tree, and everyone from one to the other (a Saga addition, the user's design of 2026-12-25; `port/notes.md`, M9). The words are those of Gramps' relationship calculator (gramps/gen/relationship.py). For someone who is not a direct ancestor, the list goes up to the common ancestor, then down to the home person.

use std::collections::{HashMap, VecDeque};

use saga_calc::ReadDb;
use saga_calc::relationship::{
    NORM_SIB, REL_FATHER, REL_FATHER_NOTBIRTH, REL_MOTHER, REL_MOTHER_NOTBIRTH,
    RelationshipCalculator, get_relationship_calculator, only_birth,
};
use saga_model::baseobj::Handle;
use saga_model::childreftype::ChildRefType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use crate::person::card::{PersonCard, card};
use crate::person::relcalc::ancestor_line;

/// The side of the home person's family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Father,
    Mother,
}

/// A person of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub card: PersonCard,
    /// What they are to the home person, "grandfather"; empty for the home person.
    pub relation: String,
    pub sosa: Option<u128>,
    /// The common ancestor, where the list turns.
    pub common: bool,
}

/// The link of a person with the home person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeLink {
    /// The tree has no home person.
    NoHome,
    /// The person is the home person.
    Home,
    /// No relationship is known.
    Unrelated(PersonCard),
    Related {
        /// What the person is to the home person, as `get_one_relationship` words it.
        relationship: String,
        home: PersonCard,
        /// From the grandparents up, the side of the family.
        side: Option<Side>,
        /// From the person to the home person, both included; empty for a relationship by marriage.
        steps: Vec<Step>,
    },
}

/// The people from the home person up to their ancestor of Sosa number `number`, both included, through each one's main parents' family.
fn sosa_line(db: &dyn ReadDb, home: &Person, number: u128) -> Option<Vec<Person>> {
    let mut line = vec![home.clone()];
    for bit in (0..number.ilog2()).rev() {
        let family = line.last()?.get_main_parents_family_handle()?;
        let family = db.get_family_from_handle(family).ok()?;
        let parent = if number >> bit & 1 == 0 {
            family.get_father_handle()
        } else {
            family.get_mother_handle()
        };
        line.push(db.get_person_from_handle(parent?).ok()?);
    }
    Some(line)
}

/// The lines from the home person and from the person up to their common ancestor, the one of `relationship` when several are known.
fn common_lines(
    db: &dyn ReadDb,
    calculator: &mut RelationshipCalculator,
    home: &Person,
    person: &Person,
    relationship: &str,
) -> Option<(Vec<Person>, Vec<Person>)> {
    let (relationships, commons) = calculator
        .get_all_relationships(db, Some(home), person)
        .ok()?;
    let ancestor = relationships
        .iter()
        .position(|r| r == relationship)
        .and_then(|i| commons[i].first())?;
    let people = |from: &Person| -> Option<Vec<Person>> {
        let line: Vec<Handle> = ancestor_line(db, from.handle.as_deref()?, ancestor)?;
        line.iter()
            .map(|h| db.get_person_from_handle(h).ok())
            .collect()
    };
    Some((people(home)?, people(person)?))
}

/// The path of the calculator along a line of ancestors: `f` for a father, `m` for a mother, in capitals when the child is not theirs by birth (`REL_FATHER_NOTBIRTH`, `REL_MOTHER_NOTBIRTH`).
fn path(db: &dyn ReadDb, line: &[Person]) -> String {
    line.windows(2)
        .map(|pair| {
            let (child, parent) = (&pair[0], pair[1].handle.as_ref());
            let mut step = REL_FATHER;
            for family in child.get_parent_family_handle_list() {
                let Ok(family) = db.get_family_from_handle(family) else {
                    continue;
                };
                let father = family.get_father_handle() == parent;
                if !father && family.get_mother_handle() != parent {
                    continue;
                }
                let by_birth = family
                    .get_child_ref_list()
                    .iter()
                    .find(|r| r.r#ref == child.handle)
                    .is_none_or(|r| {
                        let relation = if father {
                            r.get_father_relation()
                        } else {
                            r.get_mother_relation()
                        };
                        relation.value() == ChildRefType::BIRTH
                    });
                step = match (father, by_birth) {
                    (true, true) => REL_FATHER,
                    (true, false) => REL_FATHER_NOTBIRTH,
                    (false, true) => REL_MOTHER,
                    (false, false) => REL_MOTHER_NOTBIRTH,
                };
                if by_birth {
                    break;
                }
            }
            step
        })
        .collect()
}

/// What `other`, whose line to the common ancestor is `down`, is to the home person, whose line is `up`.
fn word(
    db: &dyn ReadDb,
    calculator: &RelationshipCalculator,
    up: &[Person],
    down: &[Person],
) -> String {
    let (home, other) = (&up[0], &down[0]);
    let (ga, gb) = (up.len() as i64 - 1, down.len() as i64 - 1);
    let language = &calculator.language;
    let words = if ga == 1 && gb == 1 {
        let kind = calculator
            .get_sibling_type(db, home, other)
            .unwrap_or(NORM_SIB);
        language.get_sibling_relationship_string(kind, home.gender, other.gender, false, false)
    } else {
        let (path_up, path_down) = (path(db, up), path(db, down));
        language.get_single_relationship_string(
            ga,
            gb,
            home.gender,
            other.gender,
            &path_up,
            &path_down,
            only_birth(&path_up) && only_birth(&path_down),
            false,
            false,
        )
    };
    words.unwrap_or_default()
}

/// The link of `person` with `home`, whose Sosa number for the person is `sosa`.
pub fn link(
    db: &dyn ReadDb,
    home: Option<&Person>,
    person: &Person,
    sosa: Option<u128>,
) -> HomeLink {
    let Some(home) = home else {
        return HomeLink::NoHome;
    };
    if home.handle == person.handle {
        return HomeLink::Home;
    }
    let mut calculator = get_relationship_calculator(false, None);
    let mut relationship = calculator
        .get_one_relationship(db, Some(home), person, None)
        .map(|(text, _, _)| text)
        .unwrap_or_default();
    let lines = match sosa.and_then(|number| sosa_line(db, home, number)) {
        Some(line) => Some((line, vec![person.clone()])),
        None => common_lines(db, &mut calculator, home, person, &relationship),
    };
    let Some((up, down)) = lines else {
        return if relationship.is_empty() {
            HomeLink::Unrelated(card(db, home))
        } else {
            HomeLink::Related {
                relationship,
                home: card(db, home),
                side: None,
                steps: Vec::new(),
            }
        };
    };
    if relationship.is_empty() {
        // Beyond the depth the calculator searches.
        relationship = word(db, &calculator, &up, &down);
    }
    let turns = up.len() > 1 && down.len() > 1;
    let mut steps = Vec::new();
    // Up from the person to the common ancestor, who is the last of both lines.
    for i in 0..down.len() {
        let common = i + 1 == down.len();
        steps.push(Step {
            card: card(db, &down[i]),
            relation: if i == 0 {
                relationship.clone()
            } else if common && up.len() == 1 {
                String::new()
            } else {
                word(db, &calculator, &up, &down[i..])
            },
            sosa: common
                .then(|| match sosa {
                    Some(number) => Some(number),
                    None => sosa_number(db, home, down[i].handle.as_deref().unwrap_or_default()),
                })
                .flatten(),
            common: common && turns,
        });
    }
    // Then down to the home person.
    for i in (0..up.len() - 1).rev() {
        let number = match sosa {
            Some(number) => Some(number >> (up.len() - 1 - i)),
            None => sosa_number(db, home, up[i].handle.as_deref().unwrap_or_default()),
        };
        steps.push(Step {
            card: card(db, &up[i]),
            relation: if i == 0 {
                String::new()
            } else {
                word(db, &calculator, &up[..=i], &up[i..=i])
            },
            sosa: number,
            common: false,
        });
    }
    let side = up.get(1).filter(|_| up.len() > 2).map(|parent| {
        if parent.gender == Person::FEMALE {
            Side::Mother
        } else {
            Side::Father
        }
    });
    HomeLink::Related {
        relationship,
        home: card(db, home),
        side,
        steps,
    }
}

/// The Sosa numbers of the ancestors of `home`, from the closest to the farthest, until `found` says to stop: 1 for `home`, 2n for the father and 2n + 1 for the mother of n, through the main parents' family; the smallest when someone occurs several times. Nothing beyond 120 generations.
fn walk(db: &dyn ReadDb, home: &Person, found: &dyn Fn(&str) -> bool) -> HashMap<Handle, u128> {
    let mut numbers = HashMap::new();
    let mut queue = VecDeque::from([(home.clone(), 1u128)]);
    while let Some((person, number)) = queue.pop_front() {
        let handle = person.handle.clone().unwrap_or_default();
        // The numbers grow along the queue: those of a second occurrence, and of the ancestors above it, are larger.
        if numbers.contains_key(&handle) {
            continue;
        }
        let stop = found(&handle);
        numbers.insert(handle, number);
        if stop {
            break;
        }
        if number >= 1u128 << 120 {
            continue;
        }
        let Some(family) = person
            .get_main_parents_family_handle()
            .and_then(|h| db.get_family_from_handle(h).ok())
        else {
            continue;
        };
        for (parent, n) in [
            (family.get_father_handle(), number * 2),
            (family.get_mother_handle(), number * 2 + 1),
        ] {
            if let Some(parent) = parent.and_then(|h| db.get_person_from_handle(h).ok()) {
                queue.push_back((parent, n));
            }
        }
    }
    numbers
}

/// The Sosa number of every ancestor of `home`, and of `home`.
pub fn sosa_numbers(db: &dyn ReadDb, home: &Person) -> HashMap<Handle, u128> {
    walk(db, home, &|_| false)
}

/// The Sosa number of `target` among the ancestors of `home`; `None` when `target` is not one of them.
pub fn sosa_number(db: &dyn ReadDb, home: &Person, target: &str) -> Option<u128> {
    walk(db, home, &|handle| handle == target)
        .get(target)
        .copied()
}
