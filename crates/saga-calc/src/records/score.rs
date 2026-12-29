//! The score of a tree, and what is left to find: the records expected of the ancestors of a person, by branch and by generation.

use std::collections::{HashSet, VecDeque};

use saga_model::baseobj::Handle;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;

use super::search::{self, Search};
use super::{Act, Expected, Level, Reached, expected};
use crate::ReadDb;
use crate::websearch::searchable;

/// Beyond, the numbers of Sosa no longer fit.
const MOST: u128 = 1 << 120;

/// An ancestor.
#[derive(Debug, Clone)]
pub struct Ancestor {
    /// 2 for the father, 3 for the mother, 2n and 2n + 1 for the parents of n; the smallest when they are an ancestor in several ways.
    pub sosa: u128,
    pub person: Person,
    /// The parents the tree does not have.
    pub no_father: bool,
    pub no_mother: bool,
    /// Whether they can be searched on other sites (`websearch::searchable`).
    pub searchable: bool,
    /// The years of their birth and death records' events, 0 when not known.
    pub born: i64,
    pub died: i64,
}

/// The generation of a number of Sosa: 1 for the person the tree starts from, 2 for their parents.
pub fn generation(sosa: u128) -> u32 {
    128 - sosa.leading_zeros()
}

/// The grandparent whose branch a number of Sosa is in, 4 to 7; `None` for the parents.
pub fn branch(sosa: u128) -> Option<u8> {
    let up = generation(sosa).checked_sub(3)?;
    u8::try_from(sosa >> up).ok()
}

/// A record of an ancestor.
#[derive(Debug, Clone)]
pub struct Record {
    /// Its ancestor, in [`Board::ancestors`].
    pub ancestor: usize,
    pub act: Act,
    pub family: Option<Handle>,
    pub event: Option<Handle>,
    /// Its year and place, when the tree has them.
    pub year: i64,
    pub place: Handle,
    pub reached: Reached,
    /// Where the user has looked for it.
    pub search: Option<Search>,
}

/// The records of a branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    /// 4 to 7.
    pub sosa: u8,
    pub surname: String,
    pub total: usize,
    /// How many have reached the first level, and the wanted one.
    pub sourced: usize,
    pub complete: usize,
    /// The first year known in it.
    pub since: Option<i64>,
}

/// Everything the "To do" screen shows, for the ancestors of one person.
#[derive(Debug, Clone, Default)]
pub struct Board {
    pub wanted: Level,
    /// By number of Sosa.
    pub ancestors: Vec<Ancestor>,
    /// By ancestor, then in the order of a life; a marriage once, with the first of the couple.
    pub records: Vec<Record>,
    /// The tasks, with their ancestor.
    pub others: Vec<(usize, Search)>,
    pub branches: Vec<Branch>,
}

impl Board {
    /// How many records have reached `level`.
    pub fn count(&self, level: Level) -> usize {
        self.records
            .iter()
            .filter(|record| record.reached.level >= Some(level))
            .count()
    }

    pub fn ancestor(&self, record: &Record) -> &Ancestor {
        &self.ancestors[record.ancestor]
    }

    /// The records without a source, those that cannot be found last.
    pub fn missing(&self) -> Vec<&Record> {
        let mut missing: Vec<&Record> = self
            .records
            .iter()
            .filter(|record| record.reached.level.is_none())
            .collect();
        missing.sort_by_key(|r| r.search.as_ref().is_some_and(|s| s.not_found));
        missing
    }

    /// The records that have a source and not yet the wanted level.
    pub fn unfinished(&self) -> Vec<&Record> {
        self.records
            .iter()
            .filter(|record| {
                record
                    .reached
                    .level
                    .is_some_and(|level| level < self.wanted)
            })
            .collect()
    }

    /// The ancestors of whom a parent is not known.
    pub fn ends(&self) -> Vec<&Ancestor> {
        self.ancestors
            .iter()
            .filter(|a| a.no_father || a.no_mother)
            .collect()
    }
}

/// What the user noted about someone who is not an ancestor of the board: the person the tree starts from, or anyone else.
#[derive(Debug, Clone)]
pub struct Elsewhere {
    pub person: Person,
    /// As [`Ancestor::searchable`].
    pub searchable: bool,
    /// The records they have looked for.
    pub records: Vec<Record>,
    pub tasks: Vec<Search>,
}

/// The notes about the people who are not on the board, in the order of their names; a note of a couple once.
pub fn elsewhere(db: &dyn ReadDb, board: &Board) -> Vec<Elsewhere> {
    let shown: HashSet<&Handle> = board
        .ancestors
        .iter()
        .filter_map(|a| a.person.handle.as_ref())
        .collect();
    let mut people: Vec<Handle> = Vec::new();
    let notes = db
        .iter_notes()
        .filter_map(Result::ok)
        .filter(|note| note.get_type().value() == NoteType::TODO)
        .filter_map(|note| note.handle);
    for note in notes {
        for (class, owner) in db.find_backlink_handles(&note, Some(&["Person", "Family"])) {
            if class == "Person" {
                people.push(owner);
            } else if let Ok(family) = db.get_family_from_handle(&owner) {
                let couple = [family.father_handle, family.mother_handle];
                let couple: Vec<Handle> = couple.into_iter().flatten().collect();
                if !couple.iter().any(|h| shown.contains(h)) {
                    people.extend(couple.into_iter().next());
                }
            }
        }
    }
    people.sort();
    people.dedup();
    let mut people: Vec<Person> = people
        .iter()
        .filter(|h| !shown.contains(h))
        .filter_map(|h| db.get_person_from_handle(h).ok())
        .collect();
    people.sort_by_cached_key(|person| {
        let name = person.get_primary_name();
        (name.get_surname(), name.get_first_name().to_owned())
    });
    let mut seen: HashSet<Handle> = HashSet::new();
    people
        .into_iter()
        .map(|person| {
            let (mut records, mut tasks) = of_person(db, &person);
            records.retain(|r| {
                r.search
                    .as_ref()
                    .is_some_and(|s| seen.insert(s.note.clone()))
            });
            tasks.retain(|task| seen.insert(task.note.clone()));
            Elsewhere {
                searchable: searchable(db, &person),
                person,
                records,
                tasks,
            }
        })
        .filter(|e| !e.records.is_empty() || !e.tasks.is_empty())
        .collect()
}

/// A whole percentage: 100 only when nothing is missing, 0 only when nothing is done.
pub fn percent(done: usize, total: usize) -> usize {
    match (done, total) {
        (_, 0) | (0, _) => 0,
        (done, total) if done >= total => 100,
        (done, total) => ((done * 200 + total) / (total * 2)).clamp(1, 99),
    }
}

fn year(expected: &Expected) -> i64 {
    expected
        .events
        .iter()
        .map(|event| saga_date::civil_year(&event.date))
        .find(|year| *year != 0)
        .unwrap_or(0)
}

/// The records of the ancestors of `root`, who is not counted.
pub fn board(db: &dyn ReadDb, root: &str) -> Board {
    let mut board = Board {
        wanted: super::wanted(db),
        ..Board::default()
    };
    let mut queue = VecDeque::from([(root.to_owned(), 1u128)]);
    let mut seen: HashSet<Handle> = HashSet::from([root.to_owned()]);
    let mut couples: HashSet<Handle> = HashSet::new();
    while let Some((handle, sosa)) = queue.pop_front() {
        let Ok(person) = db.get_person_from_handle(&handle) else {
            continue;
        };
        let parents = person
            .get_main_parents_family_handle()
            .and_then(|family| db.get_family_from_handle(family).ok())
            .map(|family| [family.father_handle, family.mother_handle])
            .unwrap_or_default();
        let known = parents
            .each_ref()
            .map(|h| h.as_deref().is_some_and(|h| db.has_person_handle(h)));
        if sosa < MOST {
            for (parent, number) in parents.into_iter().zip([sosa * 2, sosa * 2 + 1]) {
                if let Some(parent) = parent
                    && seen.insert(parent.clone())
                {
                    queue.push_back((parent, number));
                }
            }
        }
        if sosa > 1 {
            add(db, &mut board, &mut couples, person, sosa, known);
        }
    }
    board.branches = branches(&board);
    board
}

/// The records expected of one person, in the order of a life, with where the user has looked for them; then the tasks.
pub fn of_person(db: &dyn ReadDb, person: &Person) -> (Vec<Record>, Vec<Search>) {
    let mut searches = search::of_person(db, person);
    let records: Vec<Record> = expected(db, person)
        .into_iter()
        .map(|record| Record {
            ancestor: 0,
            act: record.act,
            year: year(&record),
            place: record
                .events
                .iter()
                .map(|event| event.place.clone())
                .find(|place| !place.is_empty())
                .unwrap_or_default(),
            // Every level, for the counts of the preferences.
            reached: record.reached(db, Level::People),
            event: record.events.first().and_then(|e| e.handle.clone()),
            search: search::about(&searches, record.act, record.family.as_deref()).cloned(),
            family: record.family,
        })
        .collect();
    searches.retain(|search| {
        !records
            .iter()
            .any(|r| r.search.as_ref().is_some_and(|s| s.note == search.note))
    });
    (records, searches)
}

fn add(
    db: &dyn ReadDb,
    board: &mut Board,
    couples: &mut HashSet<Handle>,
    person: Person,
    sosa: u128,
    [father, mother]: [bool; 2],
) {
    let at = board.ancestors.len();
    let (records, others) = of_person(db, &person);
    let year_of = |act| records.iter().find(|r| r.act == act).map_or(0, |r| r.year);
    let (born, died) = (year_of(Act::Birth), year_of(Act::Death));
    // What a couple shares is counted with the first of the two.
    let shared: HashSet<Handle> = person
        .family_list
        .iter()
        .filter(|family| !couples.insert((*family).clone()))
        .cloned()
        .collect();
    board.records.extend(
        records
            .into_iter()
            .filter(|r| r.family.as_ref().is_none_or(|f| !shared.contains(f)))
            .map(|record| Record {
                ancestor: at,
                ..record
            }),
    );
    board.others.extend(
        others
            .into_iter()
            .filter(|search| match &search.owner {
                search::Owner::Person(_) => true,
                search::Owner::Family(family) => !shared.contains(family),
            })
            .map(|search| (at, search)),
    );
    board.ancestors.push(Ancestor {
        sosa,
        searchable: searchable(db, &person),
        person,
        no_father: !father,
        no_mother: !mother,
        born,
        died,
    });
}

fn branches(board: &Board) -> Vec<Branch> {
    let of = |a: &Ancestor| branch(a.sosa);
    (4..8)
        .filter_map(|sosa| {
            let head = board
                .ancestors
                .iter()
                .find(|a| a.sosa == u128::from(sosa))?;
            let levels: Vec<Option<Level>> = board
                .records
                .iter()
                .filter(|record| of(board.ancestor(record)) == Some(sosa))
                .map(|record| record.reached.level)
                .collect();
            Some(Branch {
                sosa,
                surname: head.person.get_primary_name().get_surname(),
                total: levels.len(),
                sourced: levels.iter().filter(|level| level.is_some()).count(),
                complete: levels
                    .iter()
                    .filter(|level| **level >= Some(board.wanted))
                    .count(),
                since: board
                    .ancestors
                    .iter()
                    .filter(|a| of(a) == Some(sosa))
                    .flat_map(|a| [a.born, a.died])
                    .filter(|year| *year != 0)
                    .min(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_of_sosa_tells_its_generation_and_branch() {
        assert_eq!(
            [1, 2, 3, 4, 7, 8, 31].map(generation),
            [1, 2, 2, 3, 3, 4, 5]
        );
        assert_eq!(
            [1, 2, 3, 4, 7, 8, 11, 31].map(branch),
            [
                None,
                None,
                None,
                Some(4),
                Some(7),
                Some(4),
                Some(5),
                Some(7)
            ]
        );
    }

    #[test]
    fn a_percentage_is_whole_only_when_it_is() {
        assert_eq!(percent(0, 0), 0);
        assert_eq!(percent(0, 9), 0);
        assert_eq!(percent(1, 900), 1);
        assert_eq!(percent(899, 900), 99);
        assert_eq!(percent(29, 53), 55);
        assert_eq!(percent(9, 9), 100);
    }
}
