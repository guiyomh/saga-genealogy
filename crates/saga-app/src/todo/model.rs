//! What the "To do" screen and the panel of the person sheet list, without GPUI: a line per record to find or to finish, with its words, and the groups of the lines. The records and their score are those of `saga_calc::records`. A Saga addition, from the mock-up the user approved on 2026-12-28 (`port/notes.md`, "Records to find").

use saga_calc::ReadDb;
use saga_calc::records::score::{Ancestor, Board, Branch, Record, branch, generation, of_person};
use saga_calc::records::search::{Look, Owner, Search};
use saga_calc::records::{Act, Level, wanted};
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
    /// The records without a source.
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

    /// "To find (12)".
    pub fn label(self, count: usize) -> String {
        tr(match self {
            Tab::Find => "To find (%d)",
            Tab::Finish => "To finish (%d)",
            Tab::Searches => "My searches (%d)",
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
    /// It has a source.
    Sourced,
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
}

impl Status {
    pub fn label(self) -> String {
        match self {
            Status::Nothing => tr("Write a note"),
            Status::Notes(1) => tr("1 note"),
            Status::Notes(n) => tr("%d notes so far").replace("%d", &n.to_string()),
            Status::NotFound => tr("Not found"),
            Status::Found => tr("Found"),
        }
    }

    /// The order of the user's searches: those going on first.
    fn rank(self) -> u8 {
        match self {
            Status::Nothing | Status::Notes(_) => 0,
            Status::NotFound => 1,
            Status::Found => 2,
        }
    }
}

/// What a dialog of a search is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    pub owner: Owner,
    pub act: Option<Act>,
    /// "Death record"; empty for a new search about something else.
    pub title: String,
    /// "Louise GARNIER · not in the tree".
    pub who: String,
    /// Whether it can still be marked as not found.
    pub missing: bool,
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

/// A record to find or to finish, or something else the user looks for.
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

/// A line of the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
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
    /// The generation, or the grandparent of the branch; 0 for the parents, who are in none.
    pub key: u32,
    pub title: String,
    /// The lines, by their place in the list.
    pub rows: Vec<usize>,
}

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

/// "1875–?", empty when neither year is known.
fn years(born: i64, died: i64) -> String {
    let year = |year: i64| match year {
        0 => "?".to_owned(),
        year => year.to_string(),
    };
    match (born, died) {
        (0, 0) => String::new(),
        _ => format!("{}–{}", year(born), year(died)),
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
        .flat_map(|note| crate::records::lines::note_links(&note))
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
    let year = match record.year {
        0 => String::new(),
        year => year.to_string(),
    };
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
            known: record.search.clone(),
        },
        known,
    }
}

/// Something the user looks for that is no record of birth, marriage or death.
fn other_item(person: &Person, search: &Search) -> Item {
    let last = last_look(Some(search));
    Item {
        title: search.title.clone(),
        known: last.clone().unwrap_or_default(),
        last: None,
        dot: Dot::Absent,
        status: match (search.not_found, search.looks.len()) {
            (true, _) => Status::NotFound,
            (false, 0) => Status::Nothing,
            (false, n) => Status::Notes(n),
        },
        event: None,
        searchable: false,
        step: None,
        subject: Subject {
            owner: search.owner.clone(),
            act: None,
            title: search.title.clone(),
            who: name(person),
            missing: true,
            known: Some(search.clone()),
        },
    }
}

/// A new search about something else, on a person.
pub fn new_subject(person: &Person) -> Subject {
    Subject {
        owner: Owner::Person(person.handle.clone().unwrap_or_default()),
        act: None,
        title: String::new(),
        who: name(person),
        missing: true,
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
    /// The records that are not complete, then the other searches.
    pub items: Vec<Item>,
}

impl PersonTodo {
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
    let levels: Vec<Option<Level>> = records.iter().map(|r| r.reached.level).collect();
    let searchable = saga_calc::websearch::searchable(db, person);
    let items = records
        .iter()
        .filter(|record| record.reached.level < Some(wanted))
        .map(|record| record_item(db, person, searchable, record, wanted))
        .chain(others.iter().map(|search| other_item(person, search)))
        .collect();
    PersonTodo {
        done: levels.iter().filter(|l| **l >= Some(wanted)).count(),
        total: levels.len(),
        sourcing: Sourcing::of_levels(&levels, wanted),
        items,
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

/// The lists of the ancestors of `root`.
pub fn lists(db: &dyn ReadDb, root: &Person, board: &Board) -> Lists {
    let kinship = Kinship {
        calculator: get_relationship_calculator(false, None),
        root: root.gender,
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
                    years(a.born, a.died),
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
    let mut searches: Vec<Row> = board
        .records
        .iter()
        .filter(|record| record.search.is_some())
        .map(row)
        .chain(board.others.iter().map(|(at, search)| Row {
            item: Some(other_item(&board.ancestors[*at].person, search)),
            ..heads[*at].clone()
        }))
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
        find: board.missing().into_iter().map(row).collect(),
        finish: board.unfinished().into_iter().map(row).collect(),
        searches,
        ends,
    }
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
            Grouping::Generation => generation(row.sosa),
            Grouping::Branch => branch(row.sosa).map_or(0, u32::from),
        };
        match groups.binary_search_by_key(&key, |g| g.key) {
            Ok(at) => groups[at].rows.push(i),
            Err(at) => groups.insert(
                at,
                Group {
                    key,
                    title: match grouping {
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

/// "3 records", "1 line".
pub fn count_label(tab: Tab, count: usize) -> String {
    tr(match (tab, count) {
        (Tab::Ends, 1) => "%d line",
        (Tab::Ends, _) => "%d lines",
        (Tab::Searches, 1) => "%d search",
        (Tab::Searches, _) => "%d searches",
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
