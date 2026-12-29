//! What the "To do" screen and the panel of the person sheet list, without GPUI: a line per record to find or to finish and per task, with its words, and the groups of the lines. The records and their score are those of `saga_calc::records`. A Saga addition, from the mock-up the user approved on 2026-12-28 (`port/notes.md`, "Records to find").

use saga_calc::ReadDb;
use saga_calc::records::score::{
    Ancestor, Board, Branch, Record, branch, elsewhere, generation, of_person,
};
use saga_calc::records::search::{Look, Owner, Search};
use saga_calc::records::{Act, Level, Reached, wanted};
use saga_calc::relationship::{
    REL_FATHER, REL_MOTHER, RelationshipCalculator, get_relationship_calculator,
};
use saga_calc::sourcing::Sourcing;
use saga_calc::utils_db::{find_children, get_birth_or_fallback};
use saga_model::baseobj::Handle;
use saga_model::person::{Gender, Person};
use saga_usecases::records::act_name;

use crate::i18n::{gramps, tr};

/// The lists of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Tab {
    /// The records without a source, and the tasks.
    #[default]
    Find,
    /// Those that have a source, and not yet the level the tree wants.
    Finish,
    /// Everything the user has noted.
    Searches,
    /// The ancestors of whom a parent is not known.
    Ends,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Find, Tab::Finish, Tab::Searches, Tab::Ends];

    /// "Records and tasks (12)".
    pub fn label(self, count: usize) -> String {
        tr(match self {
            Tab::Find => "Records and tasks (%d)",
            Tab::Finish => "To finish (%d)",
            Tab::Searches => "My notes (%d)",
            Tab::Ends => "Lines that stop (%d)",
        })
        .replace("%d", &count.to_string())
    }
}

/// How the lines are grouped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Grouping {
    #[default]
    Generation,
    Branch,
}

/// What the dot before a record says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dot {
    /// The tree has nothing about it.
    Absent,
    /// The tree has the event, and no source.
    Unsourced,
    /// It has a source, be it another than the record.
    Sourced,
    /// It is a task.
    Task,
}

/// What the user has written about a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Nothing,
    Notes(usize),
    /// The user gave up.
    NotFound,
    /// It has a source since.
    Found,
    /// The task is done.
    Done,
}

impl Status {
    pub fn label(self) -> String {
        match self {
            Status::Nothing => tr("Write a note"),
            Status::Notes(1) => tr("1 note"),
            Status::Notes(n) => tr("%d notes so far").replace("%d", &n.to_string()),
            Status::NotFound => tr("Not found"),
            Status::Found => tr("Found"),
            Status::Done => tr("Done"),
        }
    }

    /// The order of the user's notes: those going on first.
    fn rank(self) -> u8 {
        match self {
            Status::Nothing | Status::Notes(_) => 0,
            Status::NotFound => 1,
            Status::Found | Status::Done => 2,
        }
    }
}

/// What the dialog of a search or of a task is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    pub owner: Owner,
    pub act: Option<Act>,
    /// "Death record"; empty for a new task.
    pub title: String,
    /// "Louise GARNIER · not in the tree".
    pub who: String,
    /// Whether it can still be marked as not found.
    pub missing: bool,
    /// The events a task can be about, with their name.
    pub events: Vec<(Handle, String)>,
    pub known: Option<Search>,
}

/// The next level of a record that has a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub level: Level,
    pub event: Option<Handle>,
    pub citation: Handle,
    /// Where its image can be downloaded.
    pub link: Option<String>,
}

impl Step {
    /// What reaches it.
    pub fn label(&self) -> String {
        tr(match self.level {
            Level::Image if self.link.is_some() => "Download the image",
            Level::Image => "Add the image",
            Level::Transcribed => "Transcribe",
            Level::Sourced | Level::People => "Identify",
        })
    }
}

/// A record to find or to finish, or a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub title: String,
    /// "1875, Vervins · without a source".
    pub known: String,
    /// The last thing written about it.
    pub last: Option<String>,
    pub dot: Dot,
    pub status: Status,
    /// Its event, for the search on other sites.
    pub event: Option<Handle>,
    /// Whether it can be searched there.
    pub searchable: bool,
    pub step: Option<Step>,
    pub subject: Subject,
}

impl Item {
    pub fn is_task(&self) -> bool {
        self.subject.act.is_none()
    }
}

/// A line of the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// 1 for the person the tree starts from; 0 for someone who is not an ancestor.
    pub sosa: u128,
    pub person: Handle,
    pub name: String,
    /// "Sosa 11 · great grandmother · 1875–?".
    pub who: String,
    /// `None` when it says that a line stops, in `stop`.
    pub item: Option<Item>,
    /// "Parents unknown", and where the line stops.
    pub stop: Option<(String, String)>,
}

/// Lines under one title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// The generation, or the grandparent of the branch; 0 for the parents, who are in none, and [`OTHERS`].
    pub key: u32,
    pub title: String,
    /// The lines, by their place in the list.
    pub rows: Vec<usize>,
}

/// The key of the group of the people who are not ancestors: after all the others.
pub const OTHERS: u32 = u32::MAX;

/// The four lists of the screen.
#[derive(Debug, Clone, Default)]
pub struct Lists {
    find: Vec<Row>,
    finish: Vec<Row>,
    searches: Vec<Row>,
    ends: Vec<Row>,
}

impl Lists {
    pub fn rows(&self, tab: Tab) -> &[Row] {
        match tab {
            Tab::Find => &self.find,
            Tab::Finish => &self.finish,
            Tab::Searches => &self.searches,
            Tab::Ends => &self.ends,
        }
    }
}

/// Whether a line is in the branch shown.
pub fn in_branch(row: &Row, shown: Option<u8>) -> bool {
    shown.is_none() || branch(row.sosa) == shown
}

/// The name of a person as Saga's pages write it: "Louise GARNIER".
fn name(person: &Person) -> String {
    use saga_model::surnamebase::SurnameBase;
    let name = person.get_primary_name();
    let surname = name.get_surname().to_uppercase();
    let text = format!("{} {surname}", name.get_first_name());
    match text.trim() {
        "" => tr("Unknown"),
        text => text.to_owned(),
    }
}

/// The name of a place, short: what the user reads first in its title.
fn place(db: &dyn ReadDb, handle: &str) -> String {
    let title = db
        .get_place_from_handle(handle)
        .ok()
        .and_then(|place| {
            saga_calc::display_place::displayer()
                .display(db, Some(&place), None, -1)
                .ok()
        })
        .unwrap_or_default();
    title
        .split(',')
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// The last year in which the tree says that someone was alive.
fn last_seen(db: &dyn ReadDb, person: &Person) -> i64 {
    let own = person.event_ref_list.iter();
    let families = person
        .family_list
        .iter()
        .filter_map(|h| db.get_family_from_handle(h).ok())
        .flat_map(|family| family.event_ref_list);
    let events = own
        .cloned()
        .chain(families)
        .filter_map(|r| db.get_event_from_handle(r.r#ref.as_deref()?).ok())
        .map(|event| saga_date::civil_year(&event.date));
    let children = find_children(db, person)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|child| db.get_person_from_handle(&child).ok())
        .filter_map(|child| get_birth_or_fallback(db, &child, None).ok().flatten())
        .map(|birth| saga_date::civil_year(&birth.event.date));
    events.chain(children).max().unwrap_or(0)
}

/// The link from which the image of a citation can be downloaded.
fn image_link(db: &dyn ReadDb, citation: &str) -> Option<String> {
    let links: Vec<String> = db
        .get_citation_from_handle(citation)
        .ok()?
        .note_list
        .iter()
        .filter_map(|note| db.get_note_from_handle(note).ok())
        .flat_map(|note| saga_usecases::citation_links::note_links(&note))
        .collect();
    crate::media::record_image::download_link(&links)
}

/// The other half of a couple: "with Émile LEFÈVRE".
fn spouse(db: &dyn ReadDb, person: &Person, family: &str) -> Option<String> {
    let family = db.get_family_from_handle(family).ok()?;
    let other = [family.father_handle, family.mother_handle]
        .into_iter()
        .flatten()
        .find(|h| Some(h) != person.handle.as_ref())?;
    let other = db.get_person_from_handle(&other).ok()?;
    Some(tr("with %s").replace("%s", &name(&other)))
}

fn joined(parts: impl IntoIterator<Item = String>, by: &str) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(by)
}

/// The last thing written in a search: "3 December 2026: Vervins, 1903–1912, nothing", on one line.
fn last_look(search: Option<&Search>) -> Option<String> {
    let look: &Look = search?.looks.last()?;
    let text = look.text.lines().next().unwrap_or_default().to_owned();
    Some(match crate::ui::date_input::written_day(&look.date) {
        Some(day) => tr("%(day)s: %(text)s")
            .replace("%(day)s", &day)
            .replace("%(text)s", &text),
        None => text,
    })
}

fn record_item(
    db: &dyn ReadDb,
    person: &Person,
    searchable: bool,
    record: &Record,
    wanted: Level,
) -> Item {
    let place = place(db, &record.place);
    let year = record
        .event
        .as_ref()
        .and_then(|event| db.get_event_from_handle(event).ok())
        .map_or(String::new(), |event| saga_date::year_label(&event.date));
    let step = match (record.reached.level, &record.reached.citation) {
        (Some(level), Some(citation)) if level < wanted => level.next().map(|level| Step {
            level,
            event: record.reached.event.clone(),
            citation: citation.clone(),
            link: (level == Level::Image)
                .then(|| image_link(db, citation))
                .flatten(),
        }),
        _ => None,
    };
    let missing = record.reached.level.is_none();
    let state = match (&record.event, &step) {
        (None, _) => match record.act {
            Act::Death => match last_seen(db, person) {
                0 => tr("not in the tree"),
                year => tr("not in the tree, after %s").replace("%s", &year.to_string()),
            },
            Act::Birth | Act::Marriage => tr("not in the tree"),
        },
        (Some(_), _) if missing && record.reached.other => tr("source found, record to be found"),
        (Some(_), _) if missing => tr("without a source"),
        (_, Some(step)) => tr(match step.level {
            Level::Sourced | Level::Image => "sourced, image to add",
            Level::Transcribed => "image kept, to be transcribed",
            Level::People => "transcribed, people to be identified",
        }),
        (_, None) => tr("with a source"),
    };
    let family = record.family.as_deref();
    let known = joined(
        [
            family
                .and_then(|family| spouse(db, person, family))
                .unwrap_or_default(),
            joined([year, place], ", "),
            state,
        ],
        " · ",
    );
    let search = record.search.as_ref();
    let status = match search {
        None => Status::Nothing,
        Some(_) if !missing => Status::Found,
        Some(search) if search.not_found => Status::NotFound,
        Some(search) => Status::Notes(search.looks.len()),
    };
    let handle = person.handle.clone().unwrap_or_default();
    Item {
        title: act_name(record.act),
        last: last_look(search),
        dot: match (missing, &record.event) {
            (false, _) => Dot::Sourced,
            (true, _) if record.reached.other => Dot::Sourced,
            (true, Some(_)) => Dot::Unsourced,
            (true, None) => Dot::Absent,
        },
        status,
        event: record.event.clone(),
        searchable: searchable && missing,
        step,
        subject: Subject {
            owner: match &record.family {
                Some(family) => Owner::Family(family.clone()),
                None => Owner::Person(handle),
            },
            act: Some(record.act),
            title: act_name(record.act),
            who: format!("{} · {known}", name(person)),
            missing,
            events: Vec::new(),
            known: record.search.clone(),
        },
        known,
    }
}

/// "Death · 1927", or "Occupation": how a task names its event.
fn event_name(db: &dyn ReadDb, handle: &str) -> Option<String> {
    let event = db.get_event_from_handle(handle).ok()?;
    Some(joined(
        [
            event.get_type().to_string(),
            saga_date::year_label(&event.date),
        ],
        " · ",
    ))
}

/// The events of a person that a task can be about: their own, then those of their families.
fn events_of(db: &dyn ReadDb, person: &Person) -> Vec<(Handle, String)> {
    let own = person.event_ref_list.iter().filter(|r| r.role.is_primary());
    let families: Vec<_> = person
        .family_list
        .iter()
        .filter_map(|h| db.get_family_from_handle(h).ok())
        .flat_map(|family| family.event_ref_list)
        .collect();
    own.chain(&families)
        .filter_map(|r| r.r#ref.clone())
        .filter_map(|event| event_name(db, &event).map(|name| (event, name)))
        .collect()
}

fn task_item(db: &dyn ReadDb, person: &Person, task: &Search) -> Item {
    let mut events = events_of(db, person);
    let event = task.event.as_ref().and_then(|event| {
        let known = events.iter().find(|(h, _)| h == event);
        let name = match known {
            Some((_, name)) => name.clone(),
            None => {
                let name = event_name(db, event)?;
                events.push((event.clone(), name.clone()));
                name
            }
        };
        Some(name)
    });
    Item {
        title: task.title.clone(),
        known: joined(event.into_iter().chain(last_look(Some(task))), " · "),
        last: None,
        dot: Dot::Task,
        status: match (task.done, task.not_found, task.looks.len()) {
            (true, ..) => Status::Done,
            (_, true, _) => Status::NotFound,
            (_, _, 0) => Status::Nothing,
            (_, _, n) => Status::Notes(n),
        },
        event: task.event.clone(),
        searchable: false,
        step: None,
        subject: Subject {
            owner: task.owner.clone(),
            act: None,
            title: task.title.clone(),
            who: name(person),
            missing: task.not_found,
            events,
            known: Some(task.clone()),
        },
    }
}

/// A new task about a person.
pub fn new_task(db: &dyn ReadDb, person: &Person) -> Subject {
    Subject {
        owner: Owner::Person(person.handle.clone().unwrap_or_default()),
        act: None,
        title: String::new(),
        who: name(person),
        missing: false,
        events: events_of(db, person),
        known: None,
    }
}

/// What the sheet of a person says of their records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonTodo {
    /// The records that are complete, and those expected.
    pub done: usize,
    pub total: usize,
    pub sourcing: Sourcing,
    /// The records that are not complete, then the tasks.
    pub items: Vec<Item>,
    /// The tasks that are done.
    pub finished: Vec<Item>,
}

impl PersonTodo {
    /// Whether a note is one of the tasks.
    pub fn has_task(&self, note: &str) -> bool {
        self.items
            .iter()
            .chain(&self.finished)
            .filter(|item| item.is_task())
            .any(|item| item.subject.known.as_ref().is_some_and(|s| s.note == note))
    }

    /// "Records in progress · 1 of 3".
    pub fn label(&self) -> String {
        let state = tr(match self.sourcing {
            Sourcing::Complete => "Records complete",
            Sourcing::Partial => "Records in progress",
            Sourcing::None => "Records without a source",
        });
        let count = tr("%(done)d of %(total)d")
            .replace("%(done)d", &self.done.to_string())
            .replace("%(total)d", &self.total.to_string());
        format!("{state} · {count}")
    }
}

pub fn person_todo(db: &dyn ReadDb, person: &Person) -> PersonTodo {
    let wanted = wanted(db);
    let (records, others) = of_person(db, person);
    let reached: Vec<Reached> = records.iter().map(|r| r.reached.clone()).collect();
    let searchable = saga_calc::websearch::searchable(db, person);
    let (finished, tasks): (Vec<Item>, Vec<Item>) = others
        .iter()
        .map(|task| task_item(db, person, task))
        .partition(|item| item.status == Status::Done);
    let items = records
        .iter()
        .filter(|record| record.reached.level < Some(wanted))
        .map(|record| record_item(db, person, searchable, record, wanted))
        .chain(tasks)
        .collect();
    PersonTodo {
        done: reached.iter().filter(|r| r.level >= Some(wanted)).count(),
        total: reached.len(),
        sourcing: Sourcing::of(&reached, wanted),
        items,
        finished,
    }
}

/// What an ancestor is to the person the tree starts from, in the words of Gramps' calculator.
struct Kinship {
    calculator: RelationshipCalculator,
    root: Gender,
}

impl Kinship {
    fn word(&self, sosa: u128, gender: Gender) -> String {
        let up = generation(sosa) - 1;
        let path: String = (0..up)
            .rev()
            .map(|bit| match (sosa >> bit) & 1 {
                0 => REL_FATHER,
                _ => REL_MOTHER,
            })
            .collect();
        self.calculator
            .language
            .get_single_relationship_string(
                i64::from(up),
                0,
                self.root,
                gender,
                &path,
                "",
                true,
                false,
                false,
            )
            .unwrap_or_default()
    }
}

/// The lists of the ancestors of `root`, and what the user noted about anyone else.
pub fn lists(db: &dyn ReadDb, root: Option<&Person>, board: &Board) -> Lists {
    let kinship = Kinship {
        calculator: get_relationship_calculator(false, None),
        root: root.map_or(Person::UNKNOWN, |root| root.gender),
    };
    let heads: Vec<Row> = board
        .ancestors
        .iter()
        .map(|a| Row {
            sosa: a.sosa,
            person: a.person.handle.clone().unwrap_or_default(),
            name: name(&a.person),
            who: joined(
                [
                    format!("Sosa {}", a.sosa),
                    kinship.word(a.sosa, a.person.gender),
                    saga_usecases::labels::years(db, &a.person),
                ],
                " · ",
            ),
            item: None,
            stop: None,
        })
        .collect();
    let row = |record: &Record| {
        let ancestor = board.ancestor(record);
        Row {
            item: Some(record_item(
                db,
                &ancestor.person,
                ancestor.searchable,
                record,
                board.wanted,
            )),
            ..heads[record.ancestor].clone()
        }
    };
    let tasks: Vec<Row> = board
        .others
        .iter()
        .map(|(at, task)| Row {
            item: Some(task_item(db, &board.ancestors[*at].person, task)),
            ..heads[*at].clone()
        })
        .collect();
    let elsewhere = elsewhere_rows(db, root, board);
    let mut find: Vec<Row> = board.missing().into_iter().map(row).collect();
    find.extend(
        tasks
            .iter()
            .chain(&elsewhere)
            .filter(|row| row.item.as_ref().is_some_and(is_left))
            .cloned(),
    );
    // Each person's tasks after their records, what cannot be found last.
    find.sort_by_key(|row| {
        let lost = |item: &Item| item.status == Status::NotFound;
        let place = match row.sosa {
            0 => u128::MAX,
            sosa => sosa,
        };
        (row.item.as_ref().is_some_and(lost), place)
    });
    let mut searches: Vec<Row> = board
        .records
        .iter()
        .filter(|record| record.search.is_some())
        .map(row)
        .chain(tasks)
        .chain(elsewhere)
        .collect();
    searches.sort_by_key(|row| row.item.as_ref().map(|item| item.status.rank()));
    let ends = board
        .ancestors
        .iter()
        .zip(&heads)
        .filter(|(a, _)| a.no_father || a.no_mother)
        .map(|(a, head)| Row {
            stop: Some(stop(a)),
            ..head.clone()
        })
        .collect();
    Lists {
        find,
        finish: board.unfinished().into_iter().map(row).collect(),
        searches,
        ends,
    }
}

/// Whether what the user noted is still to be done: a task that is not over, a record without a source.
fn is_left(item: &Item) -> bool {
    !matches!(item.status, Status::Done | Status::Found)
}

/// What the user noted about the people who are not ancestors.
fn elsewhere_rows(db: &dyn ReadDb, root: Option<&Person>, board: &Board) -> Vec<Row> {
    let mut rows = Vec::new();
    for found in elsewhere(db, board) {
        let person = &found.person;
        let is_root = root.is_some_and(|root| root.handle == person.handle);
        let head = Row {
            sosa: u128::from(is_root),
            person: person.handle.clone().unwrap_or_default(),
            name: name(person),
            who: joined(
                [
                    if is_root {
                        tr("Home person")
                    } else {
                        String::new()
                    },
                    saga_usecases::labels::years(db, person),
                ],
                " · ",
            ),
            item: None,
            stop: None,
        };
        let records = found
            .records
            .iter()
            .map(|record| record_item(db, person, found.searchable, record, board.wanted));
        let tasks = found.tasks.iter().map(|task| task_item(db, person, task));
        rows.extend(records.chain(tasks).map(|item| Row {
            item: Some(item),
            ..head.clone()
        }));
    }
    rows
}

fn stop(ancestor: &Ancestor) -> (String, String) {
    let title = tr(match (ancestor.no_father, ancestor.no_mother) {
        (true, true) => "Parents unknown",
        (true, false) => "Father unknown",
        (false, _) => "Mother unknown",
    });
    let year = match (ancestor.born, ancestor.died) {
        (0, year) => year,
        (year, _) => year,
    };
    let text = match year {
        0 => String::new(),
        year => tr("The line stops in %s").replace("%s", &year.to_string()),
    };
    (title, text)
}

/// The name of a generation: "Grandparents", "Generation 6".
fn generation_name(generation: u32) -> String {
    match generation {
        OTHERS => tr("Other people"),
        1 => tr("Home person"),
        2 => gramps("Parents"),
        3 => tr("Grandparents"),
        4 => tr("Great-grandparents"),
        5 => tr("Great-great-grandparents"),
        n => tr("Generation %s").replace("%s", &n.to_string()),
    }
}

/// "MOREAU, father's side".
pub fn branch_name(branch: &Branch) -> String {
    let surname = match branch.surname.trim() {
        "" => crate::settings::get_text("preferences.no-surname-text"),
        surname => surname.to_uppercase(),
    };
    tr(if branch.sosa < 6 {
        "%s, father's side"
    } else {
        "%s, mother's side"
    })
    .replace("%s", &surname)
}

/// The lines of `rows` in the branch shown, by generation or by branch, in the order of the ancestors.
pub fn groups(
    rows: &[Row],
    branches: &[Branch],
    grouping: Grouping,
    shown: Option<u8>,
) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        if !in_branch(row, shown) {
            continue;
        }
        let key = match grouping {
            _ if row.sosa == 0 => OTHERS,
            Grouping::Generation => generation(row.sosa),
            // The person the tree starts from is of every branch.
            Grouping::Branch if row.sosa == 1 => OTHERS,
            Grouping::Branch => branch(row.sosa).map_or(0, u32::from),
        };
        match groups.binary_search_by_key(&key, |g| g.key) {
            Ok(at) => groups[at].rows.push(i),
            Err(at) => groups.insert(
                at,
                Group {
                    key,
                    title: match grouping {
                        Grouping::Branch if key == OTHERS => tr("Other people"),
                        Grouping::Generation => generation_name(key),
                        Grouping::Branch => branches
                            .iter()
                            .find(|b| u32::from(b.sosa) == key)
                            .map_or_else(|| gramps("Parents"), branch_name),
                    },
                    rows: vec![i],
                },
            ),
        }
    }
    groups
}

/// "3 records", "1 line"; "2 records · 1 task" when `tasks` of the `count` lines to find are tasks.
pub fn count_label(tab: Tab, count: usize, tasks: usize) -> String {
    if tab == Tab::Find && tasks > 0 {
        let records = match count - tasks {
            0 => String::new(),
            records => count_label(tab, records, 0),
        };
        let tasks =
            tr(if tasks == 1 { "%d task" } else { "%d tasks" }).replace("%d", &tasks.to_string());
        return joined([records, tasks], " · ");
    }
    tr(match (tab, count) {
        (Tab::Ends, 1) => "%d line",
        (Tab::Ends, _) => "%d lines",
        (Tab::Searches, 1) => "%d note",
        (Tab::Searches, _) => "%d notes",
        (_, 1) => "%d record",
        (_, _) => "%d records",
    })
    .replace("%d", &count.to_string())
}

/// What makes a record complete, in full: a choice of the preferences.
pub fn level_choice(level: Level) -> String {
    tr(match level {
        Level::Sourced => "Sourced",
        Level::Image => "Sourced, with its image downloaded",
        Level::Transcribed => "Sourced, downloaded and transcribed",
        Level::People => "All of that, and the people are identified on the records",
    })
}

/// What has reached a level: the caption of a bar.
pub fn level_reached(level: Level) -> String {
    tr(match level {
        Level::Sourced => "With a source",
        Level::Image => "Image kept",
        Level::Transcribed => "Transcribed",
        Level::People => "People identified",
    })
}

/// "Complete = sourced and downloaded".
pub fn level_rule(level: Level) -> String {
    tr(match level {
        Level::Sourced => "Complete = sourced",
        Level::Image => "Complete = sourced and downloaded",
        Level::Transcribed => "Complete = sourced, downloaded and transcribed",
        Level::People => "Complete = transcribed, people identified",
    })
}
