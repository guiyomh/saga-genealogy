//! The lists of what is left to do, from a [`Board`]: the same lines in the same order for the "To do" screen and for an AI assistant (`saga mcp`), each with its own words.

use saga_model::baseobj::Handle;
use saga_model::person::Person;

use super::Level;
use super::score::{Ancestor, Board, Elsewhere, Record, branch, generation};
use super::search::Search;
use crate::ReadDb;

/// The lists of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum List {
    /// The records without a source, and the tasks.
    Find,
    /// The records that have a source, and not yet the level the tree wants.
    Finish,
    /// Everything the user has noted.
    Noted,
    /// The ancestors of whom a parent is not known.
    Ends,
}

/// What a line is about.
#[derive(Debug, Clone, Copy)]
pub enum What<'a> {
    Record(&'a Record),
    Task(&'a Search),
    End(&'a Ancestor),
}

/// A line of a list.
#[derive(Debug, Clone, Copy)]
pub struct Line<'a> {
    /// 1 for the person the tree starts from; 0 for someone who is not an ancestor.
    pub sosa: u128,
    pub person: &'a Person,
    /// As [`Ancestor::searchable`].
    pub searchable: bool,
    pub what: What<'a>,
}

impl Line<'_> {
    /// 1 for the person the tree starts from, `None` for someone who is not an ancestor.
    pub fn generation(&self) -> Option<u32> {
        (self.sosa > 0).then(|| generation(self.sosa))
    }

    pub fn branch(&self) -> Option<u8> {
        branch(self.sosa)
    }

    /// Whether it is still to be done: a record without a source, a task that is not over.
    fn is_left(&self) -> bool {
        match self.what {
            What::Record(record) => record.reached.level.is_none(),
            What::Task(task) => !task.done,
            What::End(_) => false,
        }
    }

    /// Whether the user gave up, and it is still to be done.
    fn is_lost(&self) -> bool {
        let search = match self.what {
            What::Record(record) => record.search.as_ref(),
            What::Task(task) => Some(task),
            What::End(_) => None,
        };
        self.is_left() && search.is_some_and(|search| search.not_found)
    }

    fn is_noted(&self) -> bool {
        match self.what {
            What::Record(record) => record.search.is_some(),
            What::Task(_) => true,
            What::End(_) => false,
        }
    }

    fn is_unfinished(&self, wanted: Level) -> bool {
        match self.what {
            What::Record(record) => record.reached.level.is_some_and(|level| level < wanted),
            What::Task(_) | What::End(_) => false,
        }
    }
}

/// The records and the tasks of someone who is not on the board; `root` is the person the tree starts from.
pub fn of_person<'a>(
    person: &'a Elsewhere,
    root: Option<&Handle>,
) -> impl Iterator<Item = Line<'a>> {
    let is_root = root.is_some() && root == person.person.handle.as_ref();
    let line = move |what| Line {
        sosa: u128::from(is_root),
        person: &person.person,
        searchable: person.searchable,
        what,
    };
    let records = person.records.iter().map(What::Record);
    records.chain(person.tasks.iter().map(What::Task)).map(line)
}

/// The lines of `lines` that belong to a list, in its order. None is of [`List::Ends`].
pub fn pick<'a>(list: List, lines: Vec<Line<'a>>, wanted: Level) -> Vec<Line<'a>> {
    let mut lines = lines;
    match list {
        List::Find => {
            lines.retain(Line::is_left);
            // Each person's tasks after their records, what cannot be found last.
            lines.sort_by_key(|line| {
                let place = match line.sosa {
                    0 => u128::MAX,
                    sosa => sosa,
                };
                (line.is_lost(), place)
            });
        }
        List::Finish => lines.retain(|line| line.is_unfinished(wanted)),
        List::Noted => {
            lines.retain(Line::is_noted);
            // Those going on first, then what cannot be found, then what is over.
            lines.sort_by_key(|line| (!line.is_left(), line.is_lost()));
        }
        List::Ends => lines.clear(),
    }
    lines
}

/// A list of the screen: the ancestors of the board, and what the user noted about the `others` ([`super::score::elsewhere`]).
pub fn lines<'a>(
    list: List,
    board: &'a Board,
    others: &'a [Elsewhere],
    root: Option<&Handle>,
) -> Vec<Line<'a>> {
    let line = |ancestor: &'a Ancestor, what| Line {
        sosa: ancestor.sosa,
        person: &ancestor.person,
        searchable: ancestor.searchable,
        what,
    };
    if list == List::Ends {
        let ends = board.ends().into_iter();
        return ends.map(|a| line(a, What::End(a))).collect();
    }
    let records = board
        .records
        .iter()
        .map(|record| line(board.ancestor(record), What::Record(record)));
    let tasks = board
        .others
        .iter()
        .map(|(at, task)| line(&board.ancestors[*at], What::Task(task)));
    let mut all: Vec<Line<'a>> = records.chain(tasks).collect();
    // Of the others, only what is noted is known: nothing is asked to be finished.
    if list != List::Finish {
        all.extend(others.iter().flat_map(|other| of_person(other, root)));
    }
    pick(list, all, board.wanted)
}

/// The events of a person that a task can be about: their own, then those of their families.
pub fn events_of(db: &dyn ReadDb, person: &Person) -> Vec<Handle> {
    let own = person.event_ref_list.iter().filter(|r| r.role.is_primary());
    let families: Vec<_> = person
        .family_list
        .iter()
        .filter_map(|h| db.get_family_from_handle(h).ok())
        .flat_map(|family| family.event_ref_list)
        .collect();
    own.chain(&families)
        .filter_map(|r| r.r#ref.clone())
        .collect()
}
