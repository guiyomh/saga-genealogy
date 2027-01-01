//! What is left to do, for an assistant: `list_todo`, the lists of the "To do" screen (`saga_calc::records::list`, `docs/specs/assistant-ia-a-faire.md`), and what the changes of a task and of a search are shown with.
//!
//! The person a tree starts from is most often alive, so hidden. The ancestors are then numbered, and the score counted, on the whole tree, as the application does; each line is told from what the assistant may see, and a line about anything else is only counted.

use std::collections::{BTreeMap, HashMap};

use saga_calc::records::list::{self, Line, List, What};
use saga_calc::records::score::{
    self, Board, Branch, Elsewhere, Record, board, elsewhere, percent,
};
use saga_calc::records::search::{self, Look, Search};
use saga_calc::records::{Act, Level, wanted};
use saga_model::baseobj::Handle;
use saga_model::datebase::get_date;
use saga_model::person::Person;
use saga_model::surnamebase::SurnameBase;
use saga_usecases::labels::place_of;
use saga_usecases::records::{NoSearch, to_find};
use serde_json::{Map, Value, json};

use super::tools::{Answer, Refusal, Tree, id_of, object, page};

pub(super) const DESCRIPTION: &str = "What is left to do in the tree, as the “To do” screen of Saga says: the records (birth, marriage, death) still to be found for the ancestors of the home person, the nearest first, and the tasks the user noted; with the score of the tree and of its four branches, one for each grandparent. Use it, and not list_relatives, to say what is missing: it knows what the user said is not the record, or cannot be found.";

const LISTS: [(&str, List); 4] = [
    ("to_do", List::Find),
    ("to_finish", List::Finish),
    ("notes", List::Noted),
    ("line_ends", List::Ends),
];

pub(super) fn properties() -> Value {
    json!({
        "list": {"type": "string", "enum": LISTS.map(|(name, _)| name), "default": "to_do", "description": "to_do: the records without their source, and the tasks that are not done; to_finish: the records that have their source and not yet the image, transcription or people the user wants; notes: all that was noted, with the tasks done; line_ends: the ancestors of whom a parent is not known"},
        "branch": {"type": "integer", "minimum": 4, "maximum": 7, "description": "Only the branch of a grandparent, by Sosa number: 4 and 5 are the father's father and mother, 6 and 7 the mother's. “branches” in the answer gives their names"},
        "generation": {"type": "integer", "minimum": 1, "description": "Only a generation: 1 is the home person, 2 the parents, 3 the grandparents, 4 the great-grandparents…"},
        "others": {"type": "boolean", "description": "true: only the people who are not ancestors of the home person"},
        "person": {"type": "string", "description": "Only this person, ancestor or not: their ID, such as I0044"},
    })
}

/// The part of the tree asked for.
#[derive(Debug, Clone, Copy, Default)]
struct Part {
    branch: Option<u8>,
    generation: Option<u32>,
    others: bool,
}

impl Part {
    fn has(self, line: &Line<'_>) -> bool {
        if self.others {
            return line.sosa == 0;
        }
        (self.branch.is_none() || line.branch() == self.branch)
            && (self.generation.is_none() || line.generation() == self.generation)
    }
}

/// The records and the tasks of people, as the assistant sees them: each person is read once.
type Seen = HashMap<Handle, (Vec<Record>, Vec<Search>)>;

pub(super) fn act_key(act: Act) -> &'static str {
    match act {
        Act::Birth => "birth",
        Act::Marriage => "marriage",
        Act::Death => "death",
    }
}

fn looks(looks: &[Look]) -> Value {
    looks
        .iter()
        .map(|look| object([("date", json!(look.date)), ("text", json!(look.text))]))
        .collect()
}

/// A whole number of `arguments`, refused when it is something else.
fn number<T: TryFrom<u64>>(arguments: &Value, key: &str) -> Result<Option<T>, Refusal> {
    match &arguments[key] {
        Value::Null => Ok(None),
        value => value
            .as_u64()
            .and_then(|n| T::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| Refusal(format!("“{key}” is a whole number."))),
    }
}

/// The part of the tree `arguments` name; one the tree does not have is refused with those it has.
fn part(arguments: &Value, board: &Board) -> Result<Part, Refusal> {
    let part = Part {
        branch: number(arguments, "branch")?,
        generation: number(arguments, "generation")?,
        others: arguments["others"].as_bool().unwrap_or(false),
    };
    if part.others && (part.branch.is_some() || part.generation.is_some()) {
        return Err(Refusal(
            "The others are in no branch and no generation: give “others” alone.".to_owned(),
        ));
    }
    let branches: Vec<u8> = board.branches.iter().map(|b| b.sosa).collect();
    if let Some(branch) = part.branch
        && !branches.contains(&branch)
    {
        return Err(Refusal(format!(
            "The tree has no branch {branch}. It has: {branches:?}."
        )));
    }
    let last = board
        .ancestors
        .last()
        .map_or(1, |a| score::generation(a.sosa));
    if let Some(generation) = part.generation
        && !(1..=last).contains(&generation)
    {
        return Err(Refusal(format!(
            "The tree has no generation {generation}: it goes from 1 to {last}."
        )));
    }
    Ok(part)
}

impl Tree<'_> {
    pub(super) fn todo(&self, arguments: &Value) -> Answer {
        let which = match &arguments["list"] {
            Value::Null => List::Find,
            name => LISTS
                .iter()
                .find(|(key, _)| name == key)
                .map(|(_, list)| *list)
                .ok_or_else(|| {
                    let names = LISTS.map(|(name, _)| name);
                    Refusal(format!("“list” is one of: {}.", names.join(", ")))
                })?,
        };
        let root = self.whole.get_default_person()?;
        let root = root.and_then(|root| root.handle);
        let board = match &root {
            Some(root) => board(self.whole, root),
            None => Board {
                wanted: wanted(self.whole),
                ..Board::default()
            },
        };
        let others;
        let (lines, part) = match &arguments["person"] {
            Value::Null => {
                others = elsewhere(self.whole, &board);
                let part = part(arguments, &board)?;
                (list::lines(which, &board, &others, root.as_ref()), part)
            }
            id => {
                for key in ["branch", "generation", "others"] {
                    if !arguments[key].is_null() {
                        return Err(Refusal(format!("Give “person” or “{key}”, not both.")));
                    }
                }
                others = vec![self.one(id.as_str().unwrap_or_default().trim())?];
                (
                    self.of_one(which, &board, &others[0], root.as_ref()),
                    Part::default(),
                )
            }
        };

        let mut seen = Seen::new();
        let (mut shown, mut hidden) = (Vec::new(), 0);
        let mut by_branch: BTreeMap<u8, usize> = BTreeMap::new();
        let mut by_generation: BTreeMap<u32, usize> = BTreeMap::new();
        let mut of_others = 0;
        for line in &lines {
            let in_part = part.has(line);
            let Some(item) = self.line(line, &mut seen)? else {
                hidden += usize::from(in_part);
                continue;
            };
            match line.generation() {
                Some(generation) => *by_generation.entry(generation).or_default() += 1,
                None => of_others += 1,
            }
            if let Some(branch) = line.branch() {
                *by_branch.entry(branch).or_default() += 1;
            }
            if in_part {
                shown.push(item);
            }
        }

        let mut answer = object([
            ("home_person", self.home(root.as_ref())?),
            ("complete_when", json!(rule(board.wanted))),
            (
                "score",
                json!({
                    "records": board.records.len(),
                    "with_source": board.count(Level::Sourced),
                    "complete": board.count(board.wanted),
                    "percent": percent(board.count(board.wanted), board.records.len()),
                }),
            ),
            (
                "branches",
                board
                    .branches
                    .iter()
                    .map(|branch| self.branch(&board, branch, &by_branch))
                    .collect(),
            ),
            (
                "generations",
                by_generation
                    .iter()
                    .map(|(generation, lines)| json!({"generation": generation, "lines": lines}))
                    .collect(),
            ),
            ("others", json!({"lines": of_others})),
        ]);
        let mut found = page(&shown, arguments, |item| Ok(item.clone()))?;
        if hidden > 0 {
            found["hidden"] = json!(format!(
                "{hidden} more, about living people or private records: the user sees them in Saga."
            ));
        }
        let (answer_fields, found) = (answer.as_object_mut(), found.as_object_mut());
        if let (Some(answer), Some(found)) = (answer_fields, found) {
            answer.append(found);
        }
        Ok(answer)
    }

    /// Whose ancestors these are.
    fn home(&self, root: Option<&Handle>) -> Answer {
        Ok(match root {
            Some(root) if self.db.has_person_handle(root) => self.who_is(root)?,
            Some(_) => json!("hidden: a living person, or private"),
            None => json!(
                "none: without one, there is no ancestor to follow, and only what is noted is given. The user chooses it in Saga."
            ),
        })
    }

    /// A branch: its score on the whole tree, and its name when the grandparent is not hidden.
    fn branch(&self, board: &Board, branch: &Branch, lines: &BTreeMap<u8, usize>) -> Value {
        let head = board
            .ancestors
            .iter()
            .find(|a| a.sosa == u128::from(branch.sosa))
            .and_then(|a| a.person.handle.as_deref())
            .and_then(|head| self.db.get_person_from_handle(head).ok());
        object([
            ("branch", json!(branch.sosa)),
            (
                "name",
                json!(head.as_ref().map(|p| p.primary_name.get_surname())),
            ),
            ("grandparent", head.map_or(Value::Null, |p| self.who(&p))),
            (
                "side",
                json!(if branch.sosa < 6 { "father" } else { "mother" }),
            ),
            ("records", json!(branch.total)),
            ("with_source", json!(branch.sourced)),
            ("complete", json!(branch.complete)),
            ("percent", json!(percent(branch.complete, branch.total))),
            (
                "lines",
                json!(lines.get(&branch.sosa).copied().unwrap_or_default()),
            ),
        ])
    }

    /// All the records and the tasks of one person the assistant sees.
    fn one(&self, id: &str) -> Result<Elsewhere, Refusal> {
        let person = self.db.get_person_from_saga_id(id)?;
        let handle = person.and_then(|person| person.handle);
        let handle = handle.ok_or_else(|| self.nothing("person", id))?;
        let person = self.whole.get_person_from_handle(&handle)?;
        let (records, tasks) = score::of_person(self.whole, &person);
        Ok(Elsewhere {
            person,
            searchable: false,
            records,
            tasks,
        })
    }

    /// The lines of one person, as the panel of their sheet has them, with their place among the ancestors.
    fn of_one<'a>(
        &self,
        which: List,
        board: &'a Board,
        one: &'a Elsewhere,
        root: Option<&Handle>,
    ) -> Vec<Line<'a>> {
        let ancestor = board
            .ancestors
            .iter()
            .find(|a| a.person.handle == one.person.handle);
        if which == List::Ends {
            let mut ends = list::lines(which, board, &[], root);
            ends.retain(|line| line.person.handle == one.person.handle);
            return ends;
        }
        let lines = list::of_person(one, root).map(|line| Line {
            sosa: ancestor.map_or(line.sosa, |a| a.sosa),
            ..line
        });
        list::pick(which, lines.collect(), board.wanted)
    }

    /// A line, from what the assistant may see; `None` when it is about something hidden.
    fn line(&self, line: &Line<'_>, seen: &mut Seen) -> Result<Option<Value>, Refusal> {
        let handle = line.person.handle.clone().unwrap_or_default();
        if !self.db.has_person_handle(&handle) {
            return Ok(None);
        }
        let person = self.db.get_person_from_handle(&handle)?;
        let (records, tasks) = seen
            .entry(handle)
            .or_insert_with(|| score::of_person(self.db, &person));
        let item = match line.what {
            What::Record(whole) => {
                let same = |r: &&Record| r.act == whole.act && r.family == whole.family;
                match records.iter().find(same) {
                    Some(record) if self.sees(whole, record) => {
                        Some(self.record(&person, record, whole.reached.level)?)
                    }
                    _ => None,
                }
            }
            What::Task(whole) => {
                let task = tasks.iter().find(|task| task.note == whole.note);
                match task.filter(|task| self.sees_task(whole, task)) {
                    Some(task) => Some(self.task_fields(task)?),
                    None => None,
                }
            }
            What::End(ancestor) => Some(object([(
                "unknown",
                json!(match (ancestor.no_father, ancestor.no_mother) {
                    (true, true) => "both parents",
                    (true, false) => "father",
                    (false, _) => "mother",
                }),
            )])),
        };
        let Some(item) = item else { return Ok(None) };
        let mut all = object([
            ("person", self.who(&person)),
            ("sosa", self.sosa(line.sosa)),
            ("generation", json!(line.generation())),
            ("branch", json!(line.branch())),
        ]);
        if let (Some(all), Value::Object(mut item)) = (all.as_object_mut(), item) {
            all.append(&mut item);
        }
        Ok(Some(all))
    }

    /// A number of Sosa: far back, it no longer fits a number of JSON, and is a text.
    fn sosa(&self, sosa: u128) -> Value {
        match u64::try_from(sosa) {
            Ok(0) => Value::Null,
            Ok(sosa) => json!(sosa),
            Err(_) => json!(sosa.to_string()),
        }
    }

    /// Whether all that a record is about is seen: its couple, its event, its citation, and what was noted.
    fn sees(&self, whole: &Record, seen: &Record) -> bool {
        let note = |record: &Record| record.search.as_ref().map(|s| s.note.clone());
        self.sees_couple(whole.family.as_deref())
            && whole.event == seen.event
            && whole.reached.citation == seen.reached.citation
            && note(whole) == note(seen)
    }

    /// Whether all that a task is about is seen: its couple, its event, and the couple of an event of a family.
    fn sees_task(&self, whole: &Search, seen: &Search) -> bool {
        let family = match &whole.owner {
            search::Owner::Family(family) => Some(family.as_str()),
            search::Owner::Person(_) => None,
        };
        let mut of_event = whole.event.iter().flat_map(|event| {
            self.whole
                .find_backlink_handles(event, Some(&["Family"]))
                .into_iter()
                .map(|(_, family)| family)
        });
        self.sees_couple(family)
            && whole.event == seen.event
            && of_event.all(|f| self.sees_couple(Some(&f)))
    }

    fn sees_couple(&self, family: Option<&str>) -> bool {
        let Some(family) = family else { return true };
        self.whole.get_family_from_handle(family).is_ok_and(|f| {
            self.db.has_family_handle(family)
                && f.father_handle
                    .iter()
                    .chain(&f.mother_handle)
                    .all(|h| self.db.has_person_handle(h))
        })
    }

    /// An event in short.
    fn short_event(&self, handle: Option<&Handle>) -> Answer {
        let Some(handle) = handle else {
            return Ok(Value::Null);
        };
        let event = self.db.get_event_from_handle(handle)?;
        Ok(object([
            ("id", json!(id_of(event.saga_id.as_ref()))),
            ("type", json!(event.r#type.to_string())),
            ("date", json!(get_date(&event))),
            ("place", json!(place_of(self.db, &event))),
        ]))
    }

    /// A record as it is seen; `level` is how far it got in the whole tree, which a private image can have brought further.
    fn record(&self, person: &Person, record: &Record, level: Option<Level>) -> Answer {
        let state = match (level, &record.event) {
            _ if level != record.reached.level => {
                "has its source; the rest is private: the user sees it in Saga"
            }
            (None, None) => "not in the tree",
            (None, Some(_)) if record.reached.other => {
                "has another source: the record is still to be found"
            }
            (None, Some(_)) => "in the tree, without a source",
            (Some(Level::Sourced), _) => "has its source, no image kept",
            (Some(Level::Image), _) => "has its image, no transcription",
            (Some(Level::Transcribed), _) => "transcribed, its people not said to be identified",
            (Some(Level::People), _) => "complete",
        };
        let citation = match &record.reached.citation {
            Some(citation) => self.db.get_citation_from_handle(citation)?.saga_id,
            None => None,
        };
        let mut fields = object([
            ("record", json!(act_key(record.act))),
            ("state", json!(state)),
            ("event", self.short_event(record.event.as_ref())?),
            ("citation", json!(citation)),
        ]);
        if let Some(family) = &record.family {
            let family = self.db.get_family_from_handle(family)?;
            let mut couple = family.father_handle.iter().chain(&family.mother_handle);
            let partner = couple.find(|h| Some(*h) != person.handle.as_ref());
            fields["family"] = json!(family.saga_id);
            if let Some(partner) = partner {
                fields["partner"] = self.who_is(partner)?;
            }
        }
        if let Some(search) = &record.search {
            if !search.looks.is_empty() {
                fields["looked"] = looks(&search.looks);
            }
            if search.not_found && level.is_none() {
                fields["cannot_be_found"] = json!(true);
            }
        }
        Ok(fields)
    }

    fn task_fields(&self, task: &Search) -> Answer {
        let note = self.db.get_note_from_handle(&task.note)?;
        let mut fields = object([
            ("task", json!(task.title)),
            ("id", json!(note.saga_id)),
            ("done", json!(task.done)),
            ("event", self.short_event(task.event.as_ref())?),
            ("noted", looks(&task.looks)),
        ]);
        if task.not_found {
            fields["cannot_be_found"] = json!(true);
        }
        Ok(fields)
    }

    /// A task by the ID of its note, with who it is about: what a change of it is shown with.
    pub(super) fn task(&self, id: &str) -> Answer {
        let note = self.db.get_note_from_saga_id(id)?;
        let task = note
            .and_then(|note| note.handle)
            .and_then(|note| search::of_note(self.db, &note))
            .ok_or_else(|| self.nothing("task", id))?;
        let whole = search::of_note(self.whole, &task.note);
        if !whole.is_some_and(|whole| self.sees_task(&whole, &task)) {
            return Err(unseen("task"));
        }
        let about = match &task.owner {
            search::Owner::Person(person) => self.who_is(person)?,
            search::Owner::Family(family) => {
                let family = self.db.get_family_from_handle(family)?;
                let couple = family.father_handle.iter().chain(&family.mother_handle);
                couple.map(|h| self.who_is(h)).collect::<Result<_, _>>()?
            }
        };
        let mut all = Map::from_iter([("about".to_owned(), about)]);
        if let Value::Object(mut fields) = self.task_fields(&task)? {
            all.append(&mut fields);
        }
        Ok(Value::Object(all))
    }

    /// A record to find, and where it was looked for: what a search is shown with. Refused when it is not to be found, or is about something hidden.
    pub(super) fn searched(&self, id: &str, act: Act, family: Option<&str>) -> Answer {
        let person = self
            .db
            .get_person_from_saga_id(id)?
            .ok_or_else(|| self.nothing("person", id))?;
        let given = match family {
            Some(family) => {
                let found = self.db.get_family_from_saga_id(family)?;
                let found = found.and_then(|found| found.handle);
                Some(found.ok_or_else(|| self.nothing("family", family))?)
            }
            None => None,
        };
        let record =
            to_find(self.db, &person, act, given.as_deref()).map_err(|why| self.no_search(&why))?;
        let handle = person.handle.as_deref().unwrap_or_default();
        let whole = self.whole.get_person_from_handle(handle)?;
        let seen = to_find(self.whole, &whole, act, record.family.as_deref())
            .is_ok_and(|whole| self.sees(&whole, &record));
        if !seen {
            return Err(unseen("record"));
        }
        let mut fields = object([
            ("record", json!(act_key(act))),
            (
                "looked",
                looks(record.search.as_ref().map_or(&[], |s| &s.looks)),
            ),
            (
                "cannot_be_found",
                json!(record.search.as_ref().is_some_and(|s| s.not_found)),
            ),
        ]);
        if let Some(family) = &record.family {
            fields["family"] = json!(self.db.get_family_from_handle(family)?.saga_id);
        }
        Ok(fields)
    }

    fn no_search(&self, why: &NoSearch) -> Refusal {
        let reason = saga_usecases::assistant::no_search(why);
        let ids: Vec<String> = match why {
            NoSearch::NotExpected => Vec::new(),
            NoSearch::Which(families) => families
                .iter()
                .filter_map(|h| self.db.get_family_from_handle(h).ok()?.saga_id)
                .collect(),
            NoSearch::Found(citation) => citation
                .iter()
                .filter_map(|h| self.db.get_citation_from_handle(h).ok()?.saga_id)
                .collect(),
        };
        Refusal(match ids.as_slice() {
            [] => reason.to_owned(),
            ids => format!("{reason} ({})", ids.join(", ")),
        })
    }
}

/// What is about something hidden is changed by the user.
fn unseen(what: &str) -> Refusal {
    Refusal(format!(
        "This {what} is about something you do not see, living or private: the user changes it in Saga."
    ))
}

/// From when a record is complete, as the user chose it in Saga.
fn rule(level: Level) -> &'static str {
    match level {
        Level::Sourced => "it has its source",
        Level::Image => "it has its source and its image",
        Level::Transcribed => "it has its source, its image and its transcription",
        Level::People => {
            "it has its source, its image and its transcription, and its people are identified"
        }
    }
}
