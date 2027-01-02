//! The tools of `saga mcp --write`: an assistant prepares changes, and `save_changes` makes those the user accepts.
//!
//! A change is prepared on a copy in memory (`saga_usecases::tree::rehearsal`), where it is really made: what the assistant shows the user is what the tree then says, and a change the tree would refuse is refused at once. Saving is one tool apart, so that an assistant's program can ask the user about it alone. It must repeat the text of each change as Saga wrote it: the program shows the user the arguments of the call, and they accept what will be done, not a number.
//!
//! A tree open in the application is written by it alone, which would not see a change made to the file and could write over it: the changes are made on a copy, and what they did there is sent to it (`saga_net::assistant`). A closed tree is written here. Its Undo is lost when it closes, so the file is copied before the first change (`saga_usecases::tree::safety_copy`).

use std::path::{Path, PathBuf};

use saga_calc::records::Act;
use saga_calc::records::search::Look;
use saga_db::DbGeneric;
use saga_db::changes;
use saga_db::dbconst::ObjKey;
use saga_model::person::Person;
use saga_net::assistant::{self as open_saga, Saved, Unreached};
use saga_usecases::assistant::{
    self, Change, CitationEdit, EventEdit, FamilyEdit, Link, NameEdit, Object, TaskEdit,
};
use saga_usecases::edit::SaveError;
use saga_usecases::person::{PersonEdit, VitalEdit};
use saga_usecases::tree::{self, OpenError};
use serde_json::{Map, Value, json};

use super::frame::{self, FRAME};
use super::todo::act_key;
use super::tools::{Answer, Refusal, Tree, failure, success, text_of};
use super::{Shown, view};

const SAVE: &str = "save_changes";
const MARK: &str = "mark_record";
/// The most characters of one value in the text of a change; the whole value is in the answer.
const MOST_CHARACTERS: usize = 300;

/// The tools that prepare a change, in the order of the list.
const PREPARE: [&str; 21] = [
    "add_person",
    "edit_person",
    "add_family",
    "edit_family",
    "add_event",
    "edit_event",
    "add_participant",
    "add_source",
    "add_citation",
    "edit_citation",
    "edit_media",
    "save_transcription",
    FRAME,
    "add_media",
    "add_note",
    "add_name",
    "add_task",
    "edit_task",
    "note_search",
    MARK,
    "attach",
];

const TITLES: [&str; 21] = [
    "Add a person",
    "Edit a person",
    "Add a family",
    "Edit a family",
    "Add an event",
    "Edit an event",
    "Add a participant",
    "Add a source",
    "Add a citation",
    "Edit a citation",
    "Edit a media object",
    "Save a transcription",
    "Frame a record",
    "Add a media file",
    "Add a note",
    "Add another name",
    "Add a task",
    "Edit a task",
    "Note a search",
    "Say whether a citation is the record",
    "Attach",
];

pub(super) fn exists(name: &str) -> bool {
    name == SAVE || PREPARE.contains(&name)
}

/// The properties of a tool that prepares, and those it requires.
fn schema(name: &str) -> (Value, Vec<&'static str>) {
    let text = |what: &str| json!({"type": "string", "description": what});
    let id = |what: &str| text(&format!("The ID of the {what}"));
    let date = || {
        text(
            "As 1850-03-12, 1850-03 or 1850, or in words of the language the dates of the tree come in, never of another (in French: vers 1850, avant 1850, entre 1850 et 1852)",
        )
    };
    let object = |classes: &[&str]| {
        json!({
            "type": "object",
            "properties": {"class": {"type": "string", "enum": classes}, "id": {"type": "string"}},
            "required": ["class", "id"],
        })
    };
    let is_the_record = || json!({"type": "boolean", "description": IS_THE_RECORD});
    let linked = |mut object: Value| {
        object["properties"]["is_the_record"] = is_the_record();
        object
    };
    let vital = |what: &str| json!({"type": "object", "description": what, "properties": {"date": date(), "place": id("place")}});
    let person = json!({
        "given": text("The given names"),
        "surname": text("The surname"),
        "gender": {"type": "string", "enum": ["female", "male", "other", "unknown"]},
        "birth": vital("The birth: added, or changed if there is one"),
        "death": vital("The death: added, or changed if there is one"),
    });
    let family = json!({
        "father": id("father"),
        "mother": id("mother"),
        "add_children": {"type": "array", "items": {"type": "string"}, "description": "The IDs of people of the tree"},
        "relationship": text("Married, Unmarried, Civil Union or Unknown"),
    });
    let event = json!({
        "type": text("Birth, Baptism, Death, Burial, Marriage, Census, Occupation, Residence…"),
        "date": date(),
        "place": id("place, from search_places"),
        "description": text("A short text"),
    });
    let citation = json!({
        "page": text("Where it is in the source: volume, folio, view of the images"),
        "record_number": text("The number of the record; Saga writes it in the page"),
        "date": date(),
        "confidence": {"type": "string", "enum": CONFIDENCE},
        "address": text("The web address of the record on the site of the archives, whole, as the user gave it or as you opened it, never guessed. Saga opens the record with it; it is added to the links the citation has"),
    });
    let with = |first: Value, rest: Value| {
        let mut all = first;
        for (key, value) in rest.as_object().into_iter().flatten() {
            all[key] = value.clone();
        }
        all
    };
    match name {
        "add_person" => (person, vec![]),
        "edit_person" => (with(json!({"id": id("person")}), person), vec!["id"]),
        "add_family" => (family, vec![]),
        "edit_family" => (with(json!({"id": id("family")}), family), vec!["id"]),
        "add_event" => (
            with(
                json!({
                    "to": object(&["person", "family"]),
                    "role": text("The role of the person, Primary unless given"),
                    "citations": {
                        "type": "array",
                        "items": {"type": "object", "properties": {"id": id("citation"), "is_the_record": is_the_record()}, "required": ["id"], "additionalProperties": false},
                        "description": "The citations that prove it",
                    },
                }),
                event,
            ),
            vec!["to", "type"],
        ),
        "edit_event" => (with(json!({"id": id("event")}), event), vec!["id"]),
        "add_participant" => (
            json!({"event": id("event"), "person": id("person"), "role": text("Witness, Clergy, Informant, Celebrant…")}),
            vec!["event", "person", "role"],
        ),
        "add_source" => (
            json!({"title": text("The title"), "author": text("The author"), "publication": text("The publication, the call number")}),
            vec!["title"],
        ),
        "add_citation" => (
            with(
                json!({
                    "source": id("source, from search_sources"),
                    "supports": {"type": "array", "items": linked(object(&["person", "family", "event"])), "description": "What it proves: every event the record tells, each with is_the_record"},
                }),
                citation,
            ),
            vec!["source"],
        ),
        "edit_citation" => (with(json!({"id": id("citation")}), citation), vec!["id"]),
        "edit_media" => (
            json!({"id": id("media object"), "title": text("The title"), "date": date()}),
            vec!["id"],
        ),
        "save_transcription" => (
            json!({
                "citation": id("citation of the record; needed when the image shows several records"),
                "media": id("media object, when the citation is not given"),
                "text": text("The whole text of the record in its own language, in place of the transcription it has; not its translation"),
                "translation": text("The translation of the whole text, when the record is not in the language of the user. Without it, the translation the record has stays"),
            }),
            vec!["text"],
        ),
        FRAME => (
            json!({
                "citation": id("citation of the record"),
                "media": id("image; needed when the record has several"),
                "regions": {
                    "type": "array",
                    "minItems": 1,
                    "items": {"type": "array", "items": {"type": "number", "minimum": 0, "maximum": 100}, "minItems": 4, "maxItems": 4},
                    "description": "Where the record is, as [left, top, right, bottom] in percent of the whole image, as in get_media. One region, or several in the order they are read when the record goes on over the page of the same image. They take the place of the frames it has there",
                },
            }),
            vec!["citation", "regions"],
        ),
        "add_media" => (
            json!({
                "file": text("The whole path of the file on this computer; it stays where it is"),
                "title": text("Its title, the name of the file unless given"),
                "to": object(&["person", "family", "event", "citation"]),
            }),
            vec!["file", "to"],
        ),
        "add_note" => (
            json!({
                "to": object(&["person", "event"]),
                "text": text("The whole note, in the language of the user, with where what it says comes from. An empty line begins a new paragraph"),
            }),
            vec!["to", "text"],
        ),
        "add_name" => (
            json!({
                "person": id("person"),
                "given": text("The given names that go with this name"),
                "surname": text("The surname; for a married name, that of the spouse"),
                "type": text("Also Known As unless given, Married Name, Birth Name, or another type the tree has"),
                "date": date(),
                "citations": {"type": "array", "items": {"type": "string"}, "description": "The IDs of the citations of the records that give this name"},
            }),
            vec!["person"],
        ),
        "add_task" => (
            json!({
                "person": id("person it is about"),
                "text": text("What is to be done, in the language of the user, on one line"),
                "event": id("event it is about, one of the person or of their couple"),
            }),
            vec!["person", "text"],
        ),
        "edit_task" => (
            json!({
                "id": text("The ID of the task, such as N0012, from list_todo"),
                "done": {"type": "boolean", "description": "true: the task is done, and kept among the notes; false: it is to be done again"},
                "text": text("What is to be done, in place of what it says"),
                "event": id("event it is about, in place of the one it has"),
                "note": text("What was done about it; Saga adds the day"),
            }),
            vec!["id"],
        ),
        "note_search" => (
            json!({
                "person": id("person whose record it is"),
                "record": {"type": "string", "enum": ACTS.map(act_key)},
                "family": id("family, for a marriage, when the person has several"),
                "note": text("Where it was looked for and what that gave: the register or site, the years, the result. Saga adds the day"),
                "cannot_be_found": {"type": "boolean", "description": "true: the user gives up finding it, and it goes last in the list; false: it is to be found again"},
            }),
            vec!["person", "record"],
        ),
        MARK => (
            json!({"citation": id("citation"), "event": id("event, which has the citation already"), "is_the_record": is_the_record()}),
            vec!["citation", "event", "is_the_record"],
        ),
        _ => (
            json!({
                "what": object(&["citation", "media"]),
                "to": object(&["person", "family", "event", "citation", "media"]),
                "is_the_record": is_the_record(),
            }),
            vec!["what", "to"],
        ),
    }
}

const IS_THE_RECORD: &str = "For a birth, a baptism, a marriage, a death or a burial, always say it. true: the record was drawn up for this very event (the birth record, for the birth). false: it only mentions it (a marriage record that tells the birth of the spouses or the death of a parent), and the record of the event stays to be found. For anything else, leave it out";

const ACTS: [Act; 3] = [Act::Birth, Act::Marriage, Act::Death];

/// The names of `Citation.confidence`, from 0.
const CONFIDENCE: [&str; 5] = ["very_low", "low", "normal", "high", "very_high"];

fn description(name: &str) -> &'static str {
    match name {
        "add_person" => {
            "Prepare a new person. Search first whether the tree has them already. Their parents and partners are given with add_family or edit_family, once they are saved."
        }
        "edit_person" => {
            "Prepare a change of the names, the gender, the birth or the death of a person. What is not given stays."
        }
        "add_family" => {
            "Prepare a new family of people of the tree: a couple, or a parent with children."
        }
        "edit_family" => {
            "Prepare new members of a family, or another relationship. Nobody is taken out or replaced."
        }
        "add_event" => {
            "Prepare a new event of a person, or of a family (a marriage). Read them first: they may have it already."
        }
        "edit_event" => {
            "Prepare a change of the type, date, place or description of an event. What is not given stays. When it becomes a birth, a baptism, a marriage, a death or a burial, its citations count as its record: correct with mark_record those that only mention it."
        }
        "add_participant" => {
            "Prepare a person of the tree as a participant of an event, such as a witness."
        }
        "add_source" => {
            "Prepare a new source: a register, a census, a book. Search first whether the tree has it already."
        }
        "add_citation" => {
            "Prepare a new citation: a place in a source, what it proves, and the web address of the record when it is known."
        }
        "edit_citation" => {
            "Prepare a change of the page, record number, date or confidence of a citation, or add the web address of its record. What is not given stays."
        }
        "edit_media" => "Prepare a change of the title or the date of a media object.",
        "save_transcription" => {
            "Prepare the transcription of a record, one text for all its images, kept with its citation. Write [?] after each doubtful word: Saga shows these to the user one by one. The translation goes in its own field, never in the text."
        }
        "add_note" => {
            "Prepare a note on a person or an event, for what has no place of its own: a dated fact is an event, the text of a record its transcription, what is left to do a task. Read them first: they may say it already. What is about a marriage goes on the event of the marriage."
        }
        "add_name" => {
            "Prepare another name of a person, beside the one they have, which stays their name: an alias, a married name, another spelling a record gives. Read the person first, and cite the record that gives the name when there is one. To correct their own name, use edit_person."
        }
        "add_task" => {
            "Prepare a task of the user about a person, kept in the “To do” list of Saga. Read list_todo first: they may have it already. A record to find is in the list by itself and needs no task."
        }
        "edit_task" => {
            "Prepare a task as done or to be done again, or a change of what it says. What is not given stays. A record to find is not a task: it leaves the list once it has its source, with add_citation."
        }
        "note_search" => {
            "Prepare a note of where a record still to be found was looked for, or say that it cannot be found. Write only what the user or you really looked at."
        }
        MARK => {
            "Prepare to say whether a citation an event has already is the record of that event, or only mentions it: to correct what was attached without saying it, or to take it back. The other events of the citation do not change. An event that is only mentioned goes back to list_todo."
        }
        FRAME => {
            "Prepare the frame of a record on its image, which shows where it is among the others. Find it with get_media: the whole image first, then the region. The answer has the image with the frame drawn on it: look at it, and prepare it again if the frame cuts the record, its margin or its signatures, or takes in another one. Show the user only a frame you have checked."
        }
        "add_media" => "Prepare an image or a document of this computer as a new media object.",
        _ => {
            "Prepare a citation or a media object the tree has already, added to another object: a citation to what it proves, an image to its citation. To an event, say with is_the_record whether the citation is its record."
        }
    }
}

/// The tools that change the tree, for `tools/list`.
pub(super) fn list() -> Vec<Value> {
    let mut tools: Vec<Value> = PREPARE
        .iter()
        .zip(TITLES)
        .map(|(name, title)| {
            let (properties, required) = schema(name);
            json!({
                "name": name,
                "title": format!("{title} (prepare)"),
                "description": format!("{} Nothing is saved: the answer says what would change, to show the user before {SAVE}.", description(name)),
                "inputSchema": {"type": "object", "properties": properties, "required": required, "additionalProperties": false},
                "annotations": {"title": title, "readOnlyHint": true, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false},
            })
        })
        .collect();
    tools.push(json!({
        "name": SAVE,
        "title": "Save changes in the tree",
        "description": "Make prepared changes in the tree, in the order given. Call it only when the user has seen each change and accepted it. The tree may be open in Saga.",
        "inputSchema": {
            "type": "object",
            "properties": {"changes": {"type": "array", "minItems": 1, "items": {
                "type": "object",
                "properties": {
                    "number": {"type": "integer", "description": "The number the prepared change got"},
                    "change": {"type": "string", "description": "Its “change” text, copied whole and unaltered: the user accepts what they read here"},
                },
                "required": ["number", "change"],
            }}},
            "required": ["changes"],
        },
        "annotations": {"title": "Save changes in the tree", "readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": false},
        // Claude Code then asks the user each time, whatever they allowed.
        "_meta": {"anthropic/requiresUserInteraction": true},
    }));
    tools
}

/// A change waiting for the user.
struct Prepared {
    change: Change,
    /// What the change was read from, to know whether the tree has changed since.
    seen: Value,
    text: String,
}

/// The changes of one run of the server.
pub(super) struct Writer<'a> {
    path: &'a Path,
    shown: Shown,
    /// By number, from 1; `None` once saved.
    prepared: Vec<Option<Prepared>>,
    /// The copy of the tree before the first change.
    copy: Option<PathBuf>,
}

impl<'a> Writer<'a> {
    pub(super) fn new(path: &'a Path, shown: Shown) -> Self {
        Writer {
            path,
            shown,
            prepared: Vec::new(),
            copy: None,
        }
    }

    /// The result of `tools/call`.
    pub(super) fn call(&mut self, name: &str, arguments: &Value) -> Value {
        let mut picture = None;
        let answer = if name == SAVE {
            self.save(arguments)
        } else {
            self.prepare(name, arguments, &mut picture)
        };
        match answer {
            Ok(value) => success(&value, picture),
            Err(Refusal(message)) => failure(&message),
        }
    }

    fn read<R>(
        &self,
        db: &DbGeneric,
        f: impl FnOnce(&Tree<'_>) -> Result<R, Refusal>,
    ) -> Result<R, Refusal> {
        let mut f = Some(f);
        let mut answer = None;
        view(db, self.path, self.shown, &mut |tree| {
            answer = f.take().map(|f| f(tree));
        })?;
        answer.unwrap_or_else(|| Err(Refusal("The tree was not read.".to_owned())))
    }

    fn prepare(&mut self, name: &str, arguments: &Value, picture: &mut Option<String>) -> Answer {
        let open = || -> Result<DbGeneric, Refusal> {
            let mut db = tree::rehearsal(self.path).map_err(|error| Refusal(error.message()))?;
            tree::apply_preferences(&mut db);
            Ok(db)
        };
        let (mut change, mut db) = if name == FRAME {
            given(name, arguments)?;
            let db = open()?;
            let (change, drawn) = self.read(&db, |tree| frame::parse(tree, &db, arguments))?;
            *picture = Some(drawn);
            (change, db)
        } else {
            (parse(name, arguments)?, open()?)
        };
        let mut seen = self.read(&db, |tree| look(tree, &db, &change))?;
        if let Change::NoteSearch { family, .. } = &mut change {
            // The one marriage the assistant sees is told from those it does not.
            *family = seen["before"]["family"].as_str().map(str::to_owned);
            seen = self.read(&db, |tree| look(tree, &db, &change))?;
        }
        let made = assistant::make(&mut db, &change).map_err(said)?;
        let is_new = change.target().is_none();
        let after = self.read(&db, |tree| {
            // Someone the assistant may not see any more, such as a person now taken as living.
            Ok(state(tree, &change, &made).ok())
        })?;
        let title = PREPARE
            .iter()
            .position(|tool| *tool == name)
            .map_or("Change", |i| TITLES[i]);
        let label = |object: &Value| {
            let id = object["id"].as_str().unwrap_or_default();
            format!("{id} ({})", object["label"].as_str().unwrap_or_default())
        };
        let mut lines = Vec::new();
        let before = &seen["before"];
        match &after {
            // The ID a new object gets depends on what is saved before it.
            Some(after) if is_new => {
                let mut after = after.clone();
                without_id(&mut after);
                if name == "add_person" {
                    let events = after["events"].as_array_mut().into_iter().flatten();
                    events.for_each(without_id);
                }
                differences("", &Value::Null, &in_words(after), &mut lines);
            }
            Some(after) => match &change {
                Change::FrameRecord { media, .. } => lines = frame::lines(media, &seen, after),
                // Whole, however long: the user accepts what they read.
                Change::AddNote { text, .. } => {
                    lines = vec![format!("notes + “{}”", on_one_line(text))];
                }
                _ => {
                    let (before, after) = (in_words(before.clone()), in_words(after.clone()));
                    differences("", &before, &after, &mut lines);
                }
            },
            None => {}
        }
        if after.is_some() && lines.is_empty() {
            return Err(Refusal(
                "This changes nothing: the tree says so already.".to_owned(),
            ));
        }
        let mut text = title.to_owned();
        if !is_new {
            text += &format!(", {}", label(&seen["target"]));
        }
        if after.is_none() {
            // The assistant wrote these arguments: they tell it nothing.
            lines.push(plain(arguments));
        }
        text += &format!(": {}", lines.join("; "));
        let number = self.prepared.len() + 1;
        let mut answer = json!({"number": number, "change": text, "saved": false});
        if after.is_none() {
            answer["hidden"] = json!(
                "You will not see this object afterwards: it is taken as a living person, or as private. Tell the user."
            );
        }
        if let Some(after) = after {
            if !is_new {
                answer["before"] = changed(before, &after);
            }
            answer["after"] = changed(&after, before);
        }
        self.prepared.push(Some(Prepared { change, seen, text }));
        Ok(answer)
    }

    fn save(&mut self, arguments: &Value) -> Answer {
        let mut numbers: Vec<usize> = Vec::new();
        for item in arguments["changes"].as_array().into_iter().flatten() {
            let number = item["number"].as_u64().unwrap_or_default();
            let index = usize::try_from(number).ok().and_then(|n| n.checked_sub(1));
            let index = index.filter(|i| *i < self.prepared.len());
            let Some(index) = index else {
                return Err(Refusal(format!("No change has the number {number}.")));
            };
            let Some(prepared) = &self.prepared[index] else {
                return Err(Refusal(format!("The change {number} is saved already.")));
            };
            if item["change"].as_str().map(str::trim) != Some(prepared.text.trim()) {
                return Err(Refusal(format!(
                    "Nothing is saved: the text of the change {number} is not the one Saga wrote. Copy it whole: {}",
                    prepared.text
                )));
            }
            if numbers.contains(&index) {
                return Err(Refusal(format!("The change {number} is there twice.")));
            }
            numbers.push(index);
        }
        if numbers.is_empty() {
            return Err(Refusal("Give “changes”.".to_owned()));
        }
        let opened = match tree::open(self.path, false) {
            Ok(opened) => opened,
            Err(OpenError::Locked(_)) => return self.save_through_saga(&numbers),
            Err(error) => return Err(Refusal(error.message())),
        };
        let mut db = opened.db;
        let answer = if opened.readonly {
            Err(Refusal(
                "Nothing is saved: the file of the tree is read-only.".to_owned(),
            ))
        } else {
            self.save_in(&mut db, &numbers)
        };
        let closed = db.close();
        let answer = answer?;
        closed.map_err(|error| Refusal(format!("The tree did not close well: {error}")))?;
        Ok(answer)
    }

    /// Have the Saga that has the tree open make the changes. They are all made on a copy first: when one is refused, nothing is saved.
    fn save_through_saga(&mut self, numbers: &[usize]) -> Answer {
        let mut db = tree::rehearsal(self.path).map_err(|error| Refusal(error.message()))?;
        tree::apply_preferences(&mut db);
        self.refuse_outdated(&db, numbers)?;
        let mut made = Vec::new();
        for index in numbers {
            let Some(prepared) = &self.prepared[*index] else {
                continue;
            };
            let (object, change) =
                assistant::record(&mut db, &prepared.change).map_err(|error| {
                    let Refusal(message) = said(error);
                    Refusal(format!(
                        "Nothing is saved: the change {} is refused. {message}",
                        index + 1
                    ))
                })?;
            made.push((*index, object, change));
        }
        let saga = open_saga::reach(self.path).map_err(|error| {
            Refusal(
                match error {
                    Unreached::Closed => "Nothing is saved: the tree is open in Saga, which does not answer. Ask the user to close it there, then save again; if it is not open, to open it and close it.",
                    Unreached::Version => "Nothing is saved: the tree is open in another version of Saga than this one. Ask the user to close Saga and this assistant, then to start them again.",
                }
                .to_owned(),
            )
        })?;
        self.copy_first(tree::safety_copy_of_open)?;
        let sent = made.iter().filter_map(|(_, _, change)| change.as_ref());
        let sent: Vec<Value> = sent.map(changes::Change::to_json).collect();
        let Saved { written, refusal } = saga.save(&sent).map_err(|error| {
            Refusal(format!(
                "Saga did not answer ({error}): the changes may be saved or not. Read the tree again before anything else."
            ))
        })?;
        let mut saved = Vec::new();
        let mut left = written;
        let mut stopped = None;
        for (index, object, change) in &made {
            if change.is_some() {
                if left == 0 {
                    stopped = Some(index + 1);
                    break;
                }
                left -= 1;
            }
            self.prepared[*index] = None;
            saved.push(saved_as(*index, object));
        }
        match (refusal, stopped) {
            (Some(refusal), Some(number)) => {
                let why = match refusal {
                    open_saga::Refusal::Editing => "the user has a record it changes open in an editor of Saga, or left there without saving. Ask them to save or cancel it, then save again.".to_owned(),
                    open_saga::Refusal::Changed => "the tree has just changed. Save again, and prepare it again if that is refused.".to_owned(),
                    open_saga::Refusal::ReadOnly => "the tree is read-only in Saga.".to_owned(),
                    open_saga::Refusal::Busy => "Saga is busy, or the tree has just been closed there. Save again in a moment.".to_owned(),
                    open_saga::Refusal::Other(reason) => reason,
                };
                Err(Refusal(if saved.is_empty() {
                    format!("Nothing is saved: {why}")
                } else {
                    not_all_saved(number, &why, saved)
                }))
            }
            _ => {
                let mut answer = self.all_saved(saved);
                answer["undo"] = json!(
                    "The tree is open in Saga: the user sees the changes there, and Undo takes them back one by one."
                );
                Ok(answer)
            }
        }
    }

    /// Refuse the changes prepared from what the tree does not say any more. All are checked before the first is made: two of them may be about the same object.
    fn refuse_outdated(&self, db: &DbGeneric, numbers: &[usize]) -> Result<(), Refusal> {
        for index in numbers {
            let Some(prepared) = &self.prepared[*index] else {
                continue;
            };
            let now = self.read(db, |tree| look(tree, db, &prepared.change))?;
            if now != prepared.seen {
                return Err(Refusal(format!(
                    "Nothing is saved: the tree has changed since the change {} was prepared. Prepare it again.",
                    index + 1
                )));
            }
        }
        Ok(())
    }

    /// Copy the tree before the first change of this run.
    fn copy_first(&mut self, copy: fn(&Path) -> std::io::Result<PathBuf>) -> Result<(), Refusal> {
        if self.copy.is_none() {
            let copy = copy(self.path).map_err(|error| {
                Refusal(format!(
                    "Nothing is saved: the tree could not be copied first ({error})."
                ))
            })?;
            self.copy = Some(copy);
        }
        Ok(())
    }

    /// Make the changes in the tree, open here.
    fn save_in(&mut self, db: &mut DbGeneric, numbers: &[usize]) -> Answer {
        self.refuse_outdated(db, numbers)?;
        self.copy_first(tree::safety_copy)?;
        let mut saved = Vec::new();
        for index in numbers {
            let Some(prepared) = self.prepared[*index].take() else {
                continue;
            };
            match assistant::make(db, &prepared.change) {
                Ok(object) => saved.push(saved_as(*index, &object)),
                Err(error) => {
                    self.prepared[*index] = Some(prepared);
                    let Refusal(message) = said(error);
                    return Err(Refusal(not_all_saved(index + 1, &message, saved)));
                }
            }
        }
        Ok(self.all_saved(saved))
    }

    fn all_saved(&self, saved: Vec<Value>) -> Value {
        let copy = self.copy.as_ref().map(|copy| copy.display().to_string());
        json!({"saved": saved, "copy_of_the_tree_before": copy})
    }
}

/// A change made, for the assistant.
fn saved_as(index: usize, object: &Object) -> Value {
    json!({
        "number": index + 1,
        "class": format!("{:?}", object.class),
        "id": object.id,
    })
}

fn not_all_saved(number: usize, why: &str, saved: Vec<Value>) -> String {
    format!(
        "The change {number} is not saved: {why} The changes after it are not either. Saved before it: {}.",
        Value::Array(saved)
    )
}

pub(super) fn said(error: SaveError) -> Refusal {
    Refusal(match error {
        SaveError::Dialog { title, text } if text.is_empty() => title,
        SaveError::Dialog { title, text } => format!("{title} {text}"),
        SaveError::Db(error) => error.to_string(),
    })
}

/// What a change is about, as the assistant sees it: the object it changes, and the others it names. One it does not see is refused.
fn look(tree: &Tree<'_>, db: &DbGeneric, change: &Change) -> Answer {
    let mut seen = json!({"target": null, "before": null});
    if let Some(target) = change.target() {
        seen["target"] = tree.name(&target)?;
        seen["before"] = state(tree, change, &target)?;
        if let Change::NoteSearch { act, family, .. } = change {
            let name = seen["target"]["label"].as_str().unwrap_or_default();
            let family = family.as_ref().map(|family| format!(" {family}"));
            let record = act_key(*act);
            seen["target"]["label"] = json!(format!(
                "{name}, {record} record{}",
                family.unwrap_or_default()
            ));
        }
    }
    if let Some(why) = assistant::there_already(tree.db, change, true)? {
        return Err(Refusal(why));
    }
    let others: Result<Vec<Value>, Refusal> = change
        .others()
        .iter()
        .map(|object| tree.name(object))
        .collect();
    let mut others = others?;
    if let Change::FrameRecord {
        citation, media, ..
    } = change
    {
        others.extend(frame::others(tree, db, citation, media)?);
        // The frame was looked at on this file: not for the assistant, who is not told where it is.
        let image = db.get_media_from_saga_id(media)?.unwrap_or_default();
        seen["image"] = json!([image.path, image.checksum]);
    }
    seen["others"] = Value::Array(others);
    if let Change::EditPerson { person, edit } = change {
        // A birth or a death that is private would be changed unseen.
        let person = db.get_from_saga_id::<Person>(person)?.unwrap_or_default();
        for (edit, event_ref) in [
            (&edit.birth, person.get_birth_ref()),
            (&edit.death, person.get_death_ref()),
        ] {
            let handle = event_ref.and_then(|r| r.r#ref.as_deref());
            if *edit != VitalEdit::default()
                && handle.is_some_and(|h| tree.db.get_event_from_handle(h).is_err())
            {
                return Err(Refusal(
                    "This birth or death is private: the user changes it in Saga.".to_owned(),
                ));
            }
        }
    }
    Ok(seen)
}

/// What the tree says of the object a change is about: of a record to find, where it was looked for.
fn state(tree: &Tree<'_>, change: &Change, object: &Object) -> Answer {
    match change {
        Change::NoteSearch {
            person,
            act,
            family,
            ..
        } => tree.searched(person, *act, family.as_deref()),
        _ => tree.show(object),
    }
}

/// A value with the answers of `is_the_record` in words: the user accepts what they read, where “true” would say nothing.
fn in_words(mut value: Value) -> Value {
    match &mut value {
        Value::Object(fields) => {
            for (key, field) in fields.iter_mut() {
                *field = match (key.as_str(), field.as_bool()) {
                    ("is_the_record", Some(true)) => json!("is the record of this event"),
                    ("is_the_record", Some(false)) => {
                        json!("only mentions this event, is not its record")
                    }
                    _ => in_words(field.take()),
                };
            }
        }
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| *item = in_words(item.take())),
        _ => {}
    }
    value
}

fn without_id(value: &mut Value) {
    if let Some(fields) = value.as_object_mut() {
        // `remove` would put the last field in its place.
        fields.shift_remove("id");
    }
}

/// The fields of `one` that `other` does not have alike.
fn changed(one: &Value, other: &Value) -> Value {
    let fields = one.as_object().into_iter().flatten();
    Value::Object(
        fields
            .filter(|(key, value)| other.get(key.as_str()) != Some(value))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<Map<_, _>>(),
    )
}

fn on_one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A value in words: the values of an object without the names of its fields.
fn plain(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => {
            let text = on_one_line(text);
            let count = text.chars().count();
            if count <= MOST_CHARACTERS {
                return text;
            }
            let start: String = text.chars().take(MOST_CHARACTERS).collect();
            format!("{start}… ({count} characters)")
        }
        Value::Array(items) => items.iter().map(plain).collect::<Vec<_>>().join(", "),
        Value::Object(fields) => {
            let values = fields.values().map(plain);
            values
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        }
        other => other.to_string(),
    }
}

/// What differs from one value to another, one line for each field.
fn differences(name: &str, before: &Value, after: &Value, lines: &mut Vec<String>) {
    if before == after {
        return;
    }
    let inside = |key: &str| {
        if name.is_empty() {
            key.to_owned()
        } else {
            format!("{name} {key}")
        }
    };
    match (before, after) {
        (Value::Null, Value::Object(new)) if name.is_empty() => {
            for (key, value) in new {
                lines.push(format!("{key} “{}”", plain(value)));
            }
        }
        (Value::Object(old), Value::Object(new)) => {
            for (key, value) in new {
                let before = old.get(key).unwrap_or(&Value::Null);
                differences(&inside(key), before, value, lines);
            }
            for (key, value) in old.iter().filter(|(key, _)| !new.contains_key(*key)) {
                differences(&inside(key), value, &Value::Null, lines);
            }
        }
        (Value::Array(_) | Value::Null, Value::Array(_) | Value::Null)
            if before.is_array() || after.is_array() =>
        {
            let items = |value: &Value| value.as_array().cloned().unwrap_or_default();
            let (old, new) = (items(before), items(after));
            let same = |a: &Value, b: &Value| match (a.get("id"), b.get("id")) {
                (Some(x), Some(y)) => x == y && a.get("class") == b.get("class"),
                _ => a == b,
            };
            for item in &new {
                match old.iter().find(|other| same(other, item)) {
                    Some(other) => {
                        let id = item["id"].as_str().unwrap_or_default();
                        differences(&inside(id), other, item, lines);
                    }
                    None => lines.push(format!("{name} + “{}”", plain(item))),
                }
            }
            for item in old
                .iter()
                .filter(|item| !new.iter().any(|other| same(item, other)))
            {
                lines.push(format!("{name} − “{}”", plain(item)));
            }
        }
        _ => lines.push(format!("{name} “{}” → “{}”", plain(before), plain(after))),
    }
}

/// The properties of a tool, once its arguments are checked: one it does not have is refused rather than ignored, and one it requires is there.
fn given(name: &str, arguments: &Value) -> Result<Value, Refusal> {
    let (properties, required) = schema(name);
    check(arguments, &properties)?;
    match required.iter().find(|key| arguments[**key].is_null()) {
        Some(key) => Err(Refusal(format!("Give “{key}”."))),
        None => Ok(properties),
    }
}

/// The change a tool prepares, from its arguments; `frame_record` needs the tree (`frame::parse`).
fn parse(name: &str, arguments: &Value) -> Result<Change, Refusal> {
    let properties = given(name, arguments)?;
    let id = || text_of(arguments, "id");
    let given = |key: &str| text(arguments, key);
    let ids = |key: &str| -> Result<Vec<String>, Refusal> {
        items(arguments, key)?
            .iter()
            .map(|item| {
                item.as_str()
                    .map(|id| id.trim().to_owned())
                    .ok_or_else(|| Refusal(format!("“{key}” is a list of IDs.")))
            })
            .collect()
    };
    let person = || -> Result<PersonEdit, Refusal> {
        let gender = match given("gender")?.as_deref() {
            None => None,
            Some("female") => Some(Person::FEMALE),
            Some("male") => Some(Person::MALE),
            Some("other") => Some(Person::OTHER),
            Some("unknown") => Some(Person::UNKNOWN),
            Some(_) => {
                return Err(Refusal(
                    "“gender” is female, male, other or unknown.".to_owned(),
                ));
            }
        };
        let vital = |key: &str| -> Result<VitalEdit, Refusal> {
            check(&arguments[key], &properties[key]["properties"])?;
            Ok(VitalEdit {
                date: text(&arguments[key], "date")?,
                place: text(&arguments[key], "place")?,
            })
        };
        Ok(PersonEdit {
            given: given("given")?,
            surname: given("surname")?,
            gender,
            birth: vital("birth")?,
            death: vital("death")?,
        })
    };
    let family = || -> Result<FamilyEdit, Refusal> {
        Ok(FamilyEdit {
            father: given("father")?,
            mother: given("mother")?,
            add_children: ids("add_children")?,
            relationship: given("relationship")?,
        })
    };
    let event = || -> Result<EventEdit, Refusal> {
        Ok(EventEdit {
            kind: given("type")?,
            date: given("date")?,
            place: given("place")?,
            description: given("description")?,
        })
    };
    let citation = || -> Result<CitationEdit, Refusal> {
        let confidence = match given("confidence")? {
            None => None,
            Some(level) => {
                let level = CONFIDENCE.iter().zip(0..).find(|(name, _)| **name == level);
                Some(level.map(|(_, level)| level).ok_or_else(|| {
                    Refusal(format!(
                        "“confidence” is one of: {}.",
                        CONFIDENCE.join(", ")
                    ))
                })?)
            }
        };
        Ok(CitationEdit {
            page: given("page")?,
            record_number: given("record_number")?,
            date: given("date")?,
            confidence,
            address: given("address")?,
        })
    };
    Ok(match name {
        "add_person" => Change::AddPerson(person()?),
        "edit_person" => Change::EditPerson {
            person: id()?,
            edit: person()?,
        },
        "add_family" => Change::AddFamily(family()?),
        "edit_family" => Change::EditFamily {
            family: id()?,
            edit: family()?,
        },
        "add_event" => Change::AddEvent {
            owner: object(&arguments["to"])?,
            role: given("role")?,
            edit: event()?,
            citations: items(arguments, "citations")?
                .iter()
                .map(|item| cited(item, &properties["citations"]))
                .collect::<Result<_, _>>()?,
        },
        "edit_event" => Change::EditEvent {
            event: id()?,
            edit: event()?,
        },
        "add_participant" => Change::AddParticipant {
            event: text_of(arguments, "event")?,
            person: text_of(arguments, "person")?,
            role: text_of(arguments, "role")?,
        },
        "add_source" => Change::AddSource {
            title: text_of(arguments, "title")?,
            author: given("author")?.unwrap_or_default(),
            publication: given("publication")?.unwrap_or_default(),
        },
        "add_citation" => {
            let supports = items(arguments, "supports")?;
            Change::AddCitation {
                source: text_of(arguments, "source")?,
                edit: citation()?,
                supports: supports
                    .iter()
                    .map(|item| linked(item, &properties["supports"]))
                    .collect::<Result<_, _>>()?,
            }
        }
        "edit_citation" => Change::EditCitation {
            citation: id()?,
            edit: citation()?,
        },
        "edit_media" => Change::EditMedia {
            media: id()?,
            title: given("title")?,
            date: given("date")?,
        },
        "save_transcription" => Change::SaveTranscription {
            of: match given("citation")? {
                Some(citation) => Object::new(ObjKey::Citation, &citation),
                None => Object::new(ObjKey::Media, &text_of(arguments, "media")?),
            },
            text: text_of(arguments, "text")?,
            translation: given("translation")?,
        },
        "add_media" => Change::AddMedia {
            file: text_of(arguments, "file")?,
            title: given("title")?,
            to: object(&arguments["to"])?,
        },
        "add_note" => Change::AddNote {
            to: object(&arguments["to"])?,
            text: text_of(arguments, "text")?,
        },
        "add_name" => Change::AddName {
            person: text_of(arguments, "person")?,
            name: NameEdit {
                given: given("given")?,
                surname: given("surname")?,
                kind: given("type")?,
                date: given("date")?,
                citations: ids("citations")?,
            },
        },
        "add_task" => Change::AddTask {
            person: text_of(arguments, "person")?,
            text: text_of(arguments, "text")?,
            event: given("event")?,
        },
        "edit_task" => Change::EditTask {
            task: id()?,
            edit: TaskEdit {
                text: given("text")?,
                event: given("event")?,
                done: yes(arguments, "done")?,
                look: given("note")?.map(today),
            },
        },
        "note_search" => {
            let act = ACTS
                .into_iter()
                .find(|act| arguments["record"] == act_key(*act));
            Change::NoteSearch {
                person: text_of(arguments, "person")?,
                act: act.ok_or_else(|| {
                    Refusal(format!(
                        "“record” is one of: {}.",
                        ACTS.map(act_key).join(", ")
                    ))
                })?,
                family: given("family")?,
                look: given("note")?.map(today),
                not_found: yes(arguments, "cannot_be_found")?,
            }
        }
        MARK => Change::MarkRecord {
            citation: text_of(arguments, "citation")?,
            event: text_of(arguments, "event")?,
            is_the_record: yes(arguments, "is_the_record")?.unwrap_or_default(),
        },
        _ => Change::Attach {
            what: object(&arguments["what"])?,
            to: object(&arguments["to"])?,
            is_the_record: yes(arguments, "is_the_record")?,
        },
    })
}

/// The items of a list; what is not a list is refused, not ignored.
fn items<'a>(arguments: &'a Value, key: &str) -> Result<&'a [Value], Refusal> {
    match &arguments[key] {
        Value::Null => Ok(&[]),
        Value::Array(items) => Ok(items),
        _ => Err(Refusal(format!("“{key}” is a list."))),
    }
}

/// An object a citation proves, one of the items of `list`.
fn linked(item: &Value, list: &Value) -> Result<Link, Refusal> {
    let object = object(item)?;
    check(item, &list["items"]["properties"])?;
    Ok(Link {
        object,
        is_the_record: yes(item, "is_the_record")?,
    })
}

/// A citation that proves an event, one of the items of `list`.
fn cited(item: &Value, list: &Value) -> Result<Link, Refusal> {
    if !item.is_object() {
        return Err(Refusal(
            "“citations” is a list of {id, is_the_record}.".to_owned(),
        ));
    }
    check(item, &list["items"]["properties"])?;
    Ok(Link {
        object: Object::new(ObjKey::Citation, &text_of(item, "id")?),
        is_the_record: yes(item, "is_the_record")?,
    })
}

/// Refuse what the tool would ignore.
fn check(arguments: &Value, properties: &Value) -> Result<(), Refusal> {
    let known = |key: &str| properties.get(key).is_some();
    match arguments {
        Value::Null => Ok(()),
        Value::Object(fields) => match fields.keys().find(|key| !known(key)) {
            Some(key) => Err(Refusal(format!("There is no “{key}” here."))),
            None => Ok(()),
        },
        _ => Err(Refusal("The arguments are an object.".to_owned())),
    }
}

fn text(arguments: &Value, key: &str) -> Result<Option<String>, Refusal> {
    match &arguments[key] {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text.trim().to_owned())),
        _ => Err(Refusal(format!("“{key}” is a text."))),
    }
}

fn yes(arguments: &Value, key: &str) -> Result<Option<bool>, Refusal> {
    match &arguments[key] {
        Value::Null => Ok(None),
        value => value
            .as_bool()
            .map(Some)
            .ok_or_else(|| Refusal(format!("“{key}” is true or false."))),
    }
}

/// What was done or looked at today, on one line: a line that begins with a date would be read as another day.
fn today(text: String) -> Look {
    Look {
        date: saga_calc::alive::today_text(),
        text: on_one_line(&text),
    }
}

fn object(value: &Value) -> Result<Object, Refusal> {
    let class = match value["class"].as_str().unwrap_or_default() {
        "person" => ObjKey::Person,
        "family" => ObjKey::Family,
        "event" => ObjKey::Event,
        "citation" => ObjKey::Citation,
        "media" => ObjKey::Media,
        _ => {
            return Err(Refusal(
                "An object is {class, id}, with the class person, family, event, citation or media."
                    .to_owned(),
            ));
        }
    };
    Ok(Object::new(class, &text_of(value, "id")?))
}
