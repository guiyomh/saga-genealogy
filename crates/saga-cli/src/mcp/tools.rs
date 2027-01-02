//! The tools of `saga mcp`: what an assistant can ask of a tree, and the JSON it gets. Each reads [`Tree::db`], which shows only what the assistant may see.

use std::collections::{HashSet, VecDeque};
use std::path::Path;

use saga_calc::ReadDb;
use saga_calc::records::{Expected, Level, Reached, act_of, event_attributes, is_record};
use saga_calc::remotemedia::is_remote;
use saga_calc::utils_db::{
    FallbackEvent, family_name, get_birth_or_fallback, get_death_or_fallback,
    get_participant_from_event,
};
use saga_calc::{display_name, display_place, recordnumber, string};
use saga_db::DbError;
use saga_db::dbconst::ObjKey;
use saga_model::attribute::AttributeRoot;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::datebase::get_date;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::person::Person;
use saga_model::src::Source;
use saga_usecases::assistant::Object;
use saga_usecases::citation_links;
use saga_usecases::labels::{gender_name, place_of, years};
use saga_usecases::media::MediaPaths;
use saga_usecases::person::search_people;
use saga_usecases::transcription::{self, Holder};
use serde_json::{Map, Value, json};

use super::{Shown, frame, picture, todo};

/// The most items of a list in one answer, and how many unless asked.
const MOST_ITEMS: usize = 200;
const ITEMS: usize = 50;
/// The most generations and people of `list_relatives`.
const MOST_GENERATIONS: u64 = 20;
const MOST_RELATIVES: usize = 500;

/// What the tools read.
pub(super) struct Tree<'a> {
    pub db: &'a dyn ReadDb,
    /// The tree with what the assistant does not see, to count as the application does (`list_todo`): nothing read here is told.
    pub whole: &'a dyn ReadDb,
    pub paths: &'a MediaPaths,
    pub title: &'a str,
    pub shown: Shown,
    /// The people of the tree the assistant does not see.
    pub people_left_out: usize,
}

/// Why a tool has no answer: a sentence for the assistant.
pub(super) struct Refusal(pub String);

impl From<DbError> for Refusal {
    fn from(error: DbError) -> Self {
        Refusal(error.to_string())
    }
}

pub(super) type Answer = Result<Value, Refusal>;

const NAMES: [&str; 13] = [
    "tree_summary",
    "search_people",
    "get_person",
    "list_relatives",
    "get_family",
    "get_event",
    "list_citations",
    "get_citation",
    "list_media",
    "get_media",
    "search_places",
    "search_sources",
    "list_todo",
];

pub(super) fn exists(name: &str) -> bool {
    NAMES.contains(&name)
}

/// The tools that read, for `tools/list`: always in the same order.
pub(super) fn list() -> Vec<Value> {
    let id = |what: &str| json!({"type": "string", "description": what});
    let paged = |mut properties: Value| {
        properties["offset"] =
            json!({"type": "integer", "minimum": 0, "description": "How many items to skip"});
        properties["limit"] =
            json!({"type": "integer", "minimum": 1, "maximum": MOST_ITEMS, "default": ITEMS});
        properties
    };
    let tool = |name: &str,
                title: &str,
                description: &str,
                properties: Value,
                required: &[&str]| {
        json!({
            "name": name,
            "title": title,
            "description": description,
            "inputSchema": {"type": "object", "properties": properties, "required": required},
            "annotations": {"title": title, "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        })
    };
    vec![
        tool(
            NAMES[0],
            "Summary of the tree",
            "The title of the tree, how many people, families, events, sources, citations and media it has, its home person, and whether living people or private records are left out. Start here.",
            json!({}),
            &[],
        ),
        tool(
            NAMES[1],
            "Search people",
            "The people whose name holds every word of a text, in any case, with their ID and years. Accents count: try other spellings when nothing is found.",
            paged(
                json!({"text": {"type": "string", "description": "Words of the given name or the surname"}}),
            ),
            &["text"],
        ),
        tool(
            NAMES[2],
            "Read a person",
            "All the tree knows of a person: their name, their other names with the type of each, events with their citations and whether their record is found, parents, siblings, partners, children, media, citations, notes and attributes.",
            json!({"id": id("The ID of the person, such as I0044")}),
            &["id"],
        ),
        tool(
            NAMES[3],
            "List ancestors or descendants",
            "The ancestors or descendants of a person, generation by generation, with their birth and death and how many citations support each: 0 is an event without a source, null an event the tree does not have. “record” says whether its own record is among them: found, only_mentioned (other sources tell it, its record is still to be found) or no_source.",
            json!({
                "id": id("The ID of the person, such as I0044"),
                "direction": {"type": "string", "enum": ["ancestors", "descendants"]},
                "generations": {"type": "integer", "minimum": 1, "maximum": MOST_GENERATIONS, "default": 4},
            }),
            &["id", "direction"],
        ),
        tool(
            NAMES[4],
            "Read a family",
            "A family: the partners, their children, its events with their citations and whether their record is found, its media, citations and notes.",
            json!({"id": id("The ID of the family, such as F0017")}),
            &["id"],
        ),
        tool(
            NAMES[5],
            "Read an event",
            "An event: its type, date, place, participants with their roles, citations, media and notes. For a birth, a baptism, a marriage, a death or a burial, “record” says whether its own record is found, only_mentioned (the citations only mention it) or no_source, and each citation says it with is_the_record; without “record”, private records you do not see change the answer.",
            json!({"id": id("The ID of the event, such as E0012")}),
            &["id"],
        ),
        tool(
            NAMES[6],
            "List citations",
            "The citations of the tree, with their source, page, record number and how many images they have.",
            paged(json!({
                "text": {"type": "string", "description": "Only those whose source or page holds this text, in any case"},
                "only": {"type": "string", "enum": ["without_image", "without_record_number", "unused"], "description": "without_image: no media attached; without_record_number: no number of record in the page; unused: nothing refers to it"},
            })),
            &[],
        ),
        tool(
            NAMES[7],
            "Read a citation",
            "A citation: its source, page, record number, date, confidence, media with the frames of the record on each, the web links that open its record, notes, and the events and people it supports: is_the_record false is an event it only mentions.",
            json!({"id": id("The ID of the citation, such as C0012")}),
            &["id"],
        ),
        tool(
            NAMES[8],
            "List media",
            "The media of the tree: images of records, photos, documents.",
            paged(json!({
                "text": {"type": "string", "description": "Only those whose title or file name holds this text, in any case"},
                "only": {"type": "string", "enum": ["without_citation", "unused", "missing_file", "without_transcription"], "description": "without_citation: no citation has it; unused: nothing refers to it; missing_file: its file is not on the disk; without_transcription: one of the records it shows has no transcription"},
            })),
            &[],
        ),
        tool(
            NAMES[9],
            "Read a media object",
            "A media object: its title, date, what refers to it, its notes, the transcriptions of the records it shows, and where each is framed; and the image itself when asked. To read handwriting, ask for the whole image first, then for regions of it, which come larger.",
            json!({
                "id": id("The ID of the media object, such as O0003"),
                "image": {"type": "boolean", "default": false, "description": "Send the image too"},
                "region": {"type": "array", "items": {"type": "number", "minimum": 0, "maximum": 100}, "minItems": 4, "maxItems": 4, "description": "With image: the part to send, as [left, top, right, bottom] in percent of the image"},
            }),
            &["id"],
        ),
        tool(
            NAMES[10],
            "Search places",
            "The places of the tree whose full name holds a text, in any case, with their ID.",
            paged(json!({"text": {"type": "string", "description": "A part of the name"}})),
            &["text"],
        ),
        tool(
            NAMES[11],
            "Search sources",
            "The sources of the tree (registers, censuses, books…) whose title or author holds a text, in any case, with their ID; all of them without a text.",
            paged(
                json!({"text": {"type": "string", "description": "A part of the title or the author"}}),
            ),
            &[],
        ),
        tool(
            NAMES[12],
            "List what is left to do",
            todo::DESCRIPTION,
            paged(todo::properties()),
            &[],
        ),
    ]
}

/// An answer that says why there is none, which the assistant reads.
pub(super) fn failure(message: &str) -> Value {
    json!({"content": [{"type": "text", "text": message}], "isError": true})
}

/// What a tool answers, with the image it sends.
pub(super) fn success(value: &Value, picture: Option<String>) -> Value {
    let mut content = vec![json!({"type": "text", "text": value.to_string()})];
    content.extend(
        picture.map(|data| json!({"type": "image", "data": data, "mimeType": "image/jpeg"})),
    );
    json!({"content": content, "isError": false})
}

/// The result of `tools/call`.
pub(super) fn call(tree: &Tree<'_>, name: &str, arguments: &Value) -> Value {
    let mut picture = None;
    let answer = match name {
        "tree_summary" => tree.summary(),
        "search_people" => tree.search(arguments),
        "get_person" => tree.person(arguments),
        "list_relatives" => tree.relatives(arguments),
        "get_family" => tree.family(arguments),
        "get_event" => tree.event(arguments),
        "list_citations" => tree.citations(arguments),
        "get_citation" => tree.citation(arguments),
        "list_media" => tree.media_list(arguments),
        "get_media" => tree.media(arguments, &mut picture),
        "search_places" => tree.places(arguments),
        "search_sources" => tree.sources(arguments),
        "list_todo" => tree.todo(arguments),
        _ => Err(Refusal(format!("Unknown tool: {name}"))),
    };
    match answer {
        Ok(value) => success(&value, picture),
        Err(Refusal(message)) => failure(&message),
    }
}

pub(super) fn text_of(arguments: &Value, key: &str) -> Result<String, Refusal> {
    arguments[key]
        .as_str()
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
        .ok_or_else(|| Refusal(format!("Give “{key}”.")))
}

/// One of the values of `only`, `None` when it is not given.
pub(super) fn only<'a>(arguments: &'a Value, values: &[&str]) -> Result<Option<&'a str>, Refusal> {
    match &arguments["only"] {
        Value::Null => Ok(None),
        value => value
            .as_str()
            .filter(|value| values.contains(value))
            .map(Some)
            .ok_or_else(|| Refusal(format!("“only” is one of: {}.", values.join(", ")))),
    }
}

/// The items of one page of a list, with the count of all.
pub(super) fn page<T>(
    items: &[T],
    arguments: &Value,
    mut item: impl FnMut(&T) -> Answer,
) -> Answer {
    let number = |key: &str| {
        arguments[key]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
    };
    let offset = number("offset").unwrap_or(0);
    let limit = number("limit").unwrap_or(ITEMS).clamp(1, MOST_ITEMS);
    let shown = items
        .iter()
        .skip(offset)
        .take(limit)
        .map(&mut item)
        .collect::<Result<Vec<_>, _>>()?;
    let next = offset.saturating_add(shown.len());
    let mut answer = json!({"total": items.len(), "items": shown});
    if next < items.len() {
        answer["next_offset"] = json!(next);
    }
    Ok(answer)
}

/// An object without its fields that say nothing: null, "" and [].
pub(super) fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    let says = |value: &Value| match value {
        Value::Null => false,
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        _ => true,
    };
    let fields = fields.into_iter().filter(|(_, value)| says(value));
    Value::Object(
        fields
            .map(|(key, value)| (key.to_owned(), value))
            .collect::<Map<_, _>>(),
    )
}

pub(super) fn id_of(id: Option<&String>) -> &str {
    id.map(String::as_str).unwrap_or_default()
}

/// A name as the user has names written, with its given name and its surname whatever they chose: a format that leaves one out would hide it in the text of a change they accept.
fn full_name(name: &Name) -> String {
    let displayer = display_name::displayer();
    let shown = displayer.display_name(Some(name)).unwrap_or_default();
    let given = name.first_name.to_lowercase();
    let surnames = name.surname_list.iter().map(|s| s.surname.to_lowercase());
    let given_first: Vec<_> = std::iter::once(given.clone())
        .chain(surnames.clone())
        .collect();
    let surnames_first: Vec<_> = surnames.chain([given]).collect();
    // In both orders: “Ann” is also in the surname of “Mann, Ann”.
    if holds_each(&shown, &given_first) || holds_each(&shown, &surnames_first) {
        return shown;
    }
    displayer.format_str(name, "%f %l %s").unwrap_or(shown)
}

/// Whether the text has each of these words in lower case, each in a place of its own: “Martin” alone does not show both names of Martin Martin.
fn holds_each(text: &str, words: &[String]) -> bool {
    let mut rest = text.to_lowercase();
    words.iter().all(|word| {
        let found = rest.contains(word);
        // A mark stays there, so that what is around does not make a word.
        rest = rest.replacen(word, "\n", 1);
        found
    })
}

fn attributes<'a, A: AttributeRoot + 'a>(list: impl IntoIterator<Item = &'a A>) -> Value
where
    A::Type: std::fmt::Display,
{
    list.into_iter()
        .map(|a| json!({"type": a.get_type().to_string(), "value": a.get_value()}))
        .collect()
}

fn holds(text: &str, words: &str) -> bool {
    text.to_lowercase().contains(words)
}

impl Tree<'_> {
    fn summary(&self) -> Answer {
        let db = self.db;
        let home = match db.get_default_person()? {
            Some(person) => self.who(&person),
            None => Value::Null,
        };
        Ok(object([
            ("title", json!(self.title)),
            ("home_person", home),
            ("people", json!(db.get_number_of_people())),
            ("families", json!(db.get_number_of_families())),
            ("events", json!(db.get_number_of_events())),
            ("places", json!(db.get_number_of_places())),
            ("sources", json!(db.get_number_of_sources())),
            ("citations", json!(db.get_number_of_citations())),
            ("media", json!(db.get_number_of_media())),
            ("living_people_shown", json!(self.shown.living)),
            ("private_records_shown", json!(self.shown.private)),
            ("people_left_out", json!(self.people_left_out)),
        ]))
    }

    fn search(&self, arguments: &Value) -> Answer {
        let found = search_people(self.db, &text_of(arguments, "text")?)
            .map_err(|error| Refusal(error.to_string()))?;
        let handles: Vec<Handle> = found.into_iter().filter_map(|p| p.handle).collect();
        page(&handles, arguments, |h| self.who_is(h))
    }

    /// A person in short.
    pub(super) fn who(&self, person: &Person) -> Value {
        object([
            ("id", json!(id_of(person.saga_id.as_ref()))),
            ("name", json!(full_name(&person.primary_name))),
            ("years", json!(years(self.db, person))),
        ])
    }

    pub(super) fn who_is(&self, handle: &str) -> Answer {
        Ok(self.who(&self.db.get_person_from_handle(handle)?))
    }

    fn who_are<'h>(&self, handles: impl IntoIterator<Item = &'h Handle>) -> Answer {
        handles
            .into_iter()
            .filter(|h| !h.is_empty())
            .map(|h| self.who_is(h))
            .collect()
    }

    /// The notes of a list but those of a text given apart: the transcription, and its translation.
    fn other_notes(&self, notes: &[Handle], text: Option<&transcription::Text>) -> Vec<Handle> {
        let given = |note: &Handle| {
            text.is_some_and(|text| {
                text.note == *note
                    || self
                        .db
                        .get_note_from_handle(note)
                        .is_ok_and(|note| saga_calc::translation::is_translation(&note))
            })
        };
        notes.iter().filter(|note| !given(note)).cloned().collect()
    }

    fn notes(&self, handles: &[Handle]) -> Answer {
        let mut notes = Vec::new();
        for handle in handles {
            let note = self.db.get_note_from_handle(handle)?;
            notes.push(json!({"type": note.get_type().to_string(), "text": note.get()}));
        }
        Ok(Value::Array(notes))
    }

    /// A citation in short.
    fn cited(&self, handle: &str) -> Answer {
        let citation = self.db.get_citation_from_handle(handle)?;
        Ok(object([
            ("id", json!(id_of(citation.saga_id.as_ref()))),
            ("source", json!(self.source_title(&citation)?)),
            ("page", json!(citation.page)),
            (
                "record_number",
                json!(recordnumber::split(&citation.page).number),
            ),
            ("images", json!(frame::distinct(&citation.media_list).len())),
        ]))
    }

    fn cited_all(&self, handles: &[Handle]) -> Answer {
        handles.iter().map(|h| self.cited(h)).collect()
    }

    fn source_title(&self, citation: &Citation) -> Result<String, Refusal> {
        match citation.source_handle.as_deref() {
            Some(handle) if !handle.is_empty() => Ok(self.db.get_source_from_handle(handle)?.title),
            _ => Ok(String::new()),
        }
    }

    /// The media objects of references, in short.
    fn media_of(&self, references: &[MediaRef]) -> Answer {
        let handles = references.iter().filter_map(|r| r.r#ref.as_ref());
        handles.map(|h| self.pictured(h)).collect()
    }

    /// A media object in short.
    pub(super) fn pictured(&self, handle: &str) -> Answer {
        let media = self.db.get_media_from_handle(handle)?;
        Ok(object([
            ("id", json!(id_of(media.saga_id.as_ref()))),
            ("title", json!(media.desc)),
            ("type", json!(media.mime)),
            ("date", json!(get_date(&media))),
        ]))
    }

    /// Whether the record of an event is found; `None` for an event whose record Saga does not look for, and when what the assistant does not see changes the answer: it would be told something false, or that there is something hidden.
    fn found(&self, event: &Event) -> Option<&'static str> {
        let act = act_of(&event.r#type)?;
        let told = |db: &dyn ReadDb, event: Event| {
            let events = vec![event];
            let family = None;
            let found = Expected {
                act,
                family,
                events,
            };
            match found.reached(db, Level::Sourced) {
                Reached { level: Some(_), .. } => "found",
                Reached { other: true, .. } => "only_mentioned",
                Reached { .. } => "no_source",
            }
        };
        let whole = self.whole.get_event_from_handle(event.handle.as_ref()?);
        let seen = told(self.db, event.clone());
        (told(self.whole, whole.ok()?) == seen).then_some(seen)
    }

    /// Whether a citation is the record of an event, or only mentions it; `None` for a citation the event does not have itself, and, as for [`Self::found`], when a private mark changes the answer.
    fn is_the_record(&self, event: &Event, citation: &str) -> Option<bool> {
        let act = act_of(&event.r#type)?;
        let told = |db: &dyn ReadDb| {
            let event = db.get_event_from_handle(event.handle.as_ref()?).ok()?;
            let has = event.citation_list.iter().any(|h| h == citation);
            let citation = db.get_citation_from_handle(citation).ok()?;
            has.then(|| is_record(db, &event, &citation, act))
        };
        told(self.db).filter(|_| told(self.db) == told(self.whole))
    }

    /// The citations of an event, in short, each saying whether it is its record.
    fn cited_by(&self, event: &Event) -> Answer {
        let cited = |handle: &Handle| {
            let mut one = self.cited(handle)?;
            if let Some(is) = self.is_the_record(event, handle) {
                one["is_the_record"] = json!(is);
            }
            Ok(one)
        };
        event.citation_list.iter().map(cited).collect()
    }

    fn event_of(&self, event: &Event) -> Answer {
        Ok(object([
            ("id", json!(id_of(event.saga_id.as_ref()))),
            ("type", json!(event.r#type.to_string())),
            ("date", json!(get_date(event))),
            ("place", json!(place_of(self.db, event))),
            ("description", json!(event.description)),
            ("record", json!(self.found(event))),
            ("citations", self.cited_by(event)?),
            ("media", self.media_of(&event.media_list)?),
            ("notes", self.notes(&event.note_list)?),
            ("attributes", attributes(event_attributes(event))),
        ]))
    }

    fn events(&self, references: &[EventRef]) -> Answer {
        let mut events = Vec::new();
        for reference in references {
            let Some(handle) = &reference.r#ref else {
                continue;
            };
            let mut event = self.event_of(&self.db.get_event_from_handle(handle)?)?;
            event["role"] = json!(reference.role.to_string());
            events.push(event);
        }
        Ok(Value::Array(events))
    }

    /// The names of a person beside their own, each with its type.
    fn other_names(&self, person: &Person) -> Answer {
        let named = |name: &Name| {
            Ok(object([
                ("name", json!(full_name(name))),
                ("type", json!(name.get_type().to_string())),
                ("date", json!(get_date(name))),
                ("citations", self.cited_all(&name.citation_list)?),
            ]))
        };
        person.alternate_names.iter().map(named).collect()
    }

    fn person(&self, arguments: &Value) -> Answer {
        let id = text_of(arguments, "id")?;
        let person = self
            .db
            .get_person_from_saga_id(&id)?
            .ok_or_else(|| self.nothing("person", &id))?;
        let own = person.handle.clone().unwrap_or_default();
        let mut parents = Vec::new();
        for handle in &person.parent_family_list {
            let family = self.db.get_family_from_handle(handle)?;
            let children = family
                .child_ref_list
                .iter()
                .filter_map(|c| c.r#ref.as_ref());
            parents.push(object([
                ("family", json!(id_of(family.saga_id.as_ref()))),
                (
                    "parents",
                    self.who_are(family.father_handle.iter().chain(&family.mother_handle))?,
                ),
                ("siblings", self.who_are(children.filter(|c| **c != own))?),
            ]));
        }
        let mut families = Vec::new();
        for handle in &person.family_list {
            let family = self.db.get_family_from_handle(handle)?;
            let partners = family.father_handle.iter().chain(&family.mother_handle);
            families.push(object([
                ("family", json!(id_of(family.saga_id.as_ref()))),
                ("relationship", json!(family.r#type.to_string())),
                ("partner", self.who_are(partners.filter(|p| **p != own))?),
                (
                    "children",
                    self.who_are(
                        family
                            .child_ref_list
                            .iter()
                            .filter_map(|c| c.r#ref.as_ref()),
                    )?,
                ),
                ("events", self.events(&family.event_ref_list)?),
            ]));
        }
        let mut associations = Vec::new();
        for reference in &person.person_ref_list {
            let Some(handle) = &reference.r#ref else {
                continue;
            };
            associations.push(json!({"relation": reference.rel, "person": self.who_is(handle)?}));
        }
        Ok(object([
            ("id", json!(id_of(person.saga_id.as_ref()))),
            ("name", json!(full_name(&person.primary_name))),
            ("other_names", self.other_names(&person)?),
            ("nickname", json!(person.primary_name.nick)),
            ("gender", json!(gender_name(person.gender))),
            ("events", self.events(&person.event_ref_list)?),
            ("parents", Value::Array(parents)),
            ("families", Value::Array(families)),
            ("associations", Value::Array(associations)),
            ("citations", self.cited_all(&person.citation_list)?),
            ("media", self.media_of(&person.media_list)?),
            ("notes", self.notes(&person.note_list)?),
            ("attributes", attributes(&person.attribute_list)),
        ]))
    }

    pub(super) fn nothing(&self, what: &str, id: &str) -> Refusal {
        let mut message = format!("No {what} with the ID “{id}”.");
        if !(self.shown.living && self.shown.private) {
            message +=
                " It may be one of the records left out: the living people and what is private.";
        }
        Refusal(message)
    }

    /// A birth or a death, with the number of its citations and whether its record is among them; null when there is none.
    fn vital(&self, found: Option<FallbackEvent>) -> Value {
        found.map_or(Value::Null, |found| {
            let mut vital = json!({
                "type": found.event.r#type.to_string(),
                "date": get_date(&found.event),
                "place": place_of(self.db, &found.event),
                "citations": found.event.citation_list.len(),
            });
            if let Some(record) = self.found(&found.event) {
                vital["record"] = json!(record);
            }
            vital
        })
    }

    fn relatives(&self, arguments: &Value) -> Answer {
        let id = text_of(arguments, "id")?;
        let up = match arguments["direction"].as_str() {
            Some("ancestors") => true,
            Some("descendants") => false,
            _ => {
                return Err(Refusal(
                    "“direction” is ancestors or descendants.".to_owned(),
                ));
            }
        };
        let most = arguments["generations"]
            .as_u64()
            .unwrap_or(4)
            .clamp(1, MOST_GENERATIONS);
        let first = self
            .db
            .get_person_from_saga_id(&id)?
            .ok_or_else(|| self.nothing("person", &id))?;
        let mut seen: HashSet<Handle> = first.handle.iter().cloned().collect();
        let mut next = VecDeque::from([(first, 0)]);
        let mut people = Vec::new();
        let mut cut = false;
        while let Some((person, generation)) = next.pop_front() {
            if generation > 0 {
                if people.len() == MOST_RELATIVES {
                    cut = true;
                    break;
                }
                let mut one = self.who(&person);
                one["generation"] = json!(generation);
                one["birth"] = self.vital(get_birth_or_fallback(self.db, &person, None)?);
                one["death"] = self.vital(get_death_or_fallback(self.db, &person, None)?);
                people.push(one);
            }
            if generation == most {
                continue;
            }
            for handle in if up {
                &person.parent_family_list
            } else {
                &person.family_list
            } {
                let family = self.db.get_family_from_handle(handle)?;
                let related: Vec<Handle> = if up {
                    family
                        .father_handle
                        .into_iter()
                        .chain(family.mother_handle)
                        .collect()
                } else {
                    family
                        .child_ref_list
                        .into_iter()
                        .filter_map(|c| c.r#ref)
                        .collect()
                };
                for handle in related {
                    if !handle.is_empty() && seen.insert(handle.clone()) {
                        next.push_back((self.db.get_person_from_handle(&handle)?, generation + 1));
                    }
                }
            }
        }
        let mut answer = json!({"total": people.len(), "people": people});
        if cut {
            answer["incomplete"] = json!(format!(
                "Only the first {MOST_RELATIVES} are given: ask for fewer generations, or from another person."
            ));
        }
        Ok(answer)
    }

    fn family(&self, arguments: &Value) -> Answer {
        let id = text_of(arguments, "id")?;
        let family: Family = self
            .db
            .get_family_from_saga_id(&id)?
            .ok_or_else(|| self.nothing("family", &id))?;
        Ok(object([
            ("id", json!(id_of(family.saga_id.as_ref()))),
            ("relationship", json!(family.r#type.to_string())),
            ("father", self.who_are(&family.father_handle)?),
            ("mother", self.who_are(&family.mother_handle)?),
            (
                "children",
                self.who_are(
                    family
                        .child_ref_list
                        .iter()
                        .filter_map(|c| c.r#ref.as_ref()),
                )?,
            ),
            ("events", self.events(&family.event_ref_list)?),
            ("citations", self.cited_all(&family.citation_list)?),
            ("media", self.media_of(&family.media_list)?),
            ("notes", self.notes(&family.note_list)?),
            ("attributes", attributes(&family.attribute_list)),
        ]))
    }

    fn event(&self, arguments: &Value) -> Answer {
        let id = text_of(arguments, "id")?;
        let event = self
            .db
            .get_event_from_saga_id(&id)?
            .ok_or_else(|| self.nothing("event", &id))?;
        let handle = event.handle.clone().unwrap_or_default();
        let mut participants = Vec::new();
        for (class, owner) in self
            .db
            .find_backlink_handles(&handle, Some(&["Person", "Family"]))
        {
            let references = if class == "Person" {
                self.db.get_person_from_handle(&owner)?.event_ref_list
            } else {
                self.db.get_family_from_handle(&owner)?.event_ref_list
            };
            for reference in references
                .iter()
                .filter(|r| r.r#ref.as_deref() == Some(&*handle))
            {
                let mut one = self.referrer(&class, &owner)?;
                one["role"] = json!(reference.role.to_string());
                participants.push(one);
            }
        }
        let mut answer = self.event_of(&event)?;
        answer["participants"] = Value::Array(participants);
        Ok(answer)
    }

    /// An object that refers to another: its class, its ID and what it is.
    fn referrer(&self, class: &str, handle: &str) -> Answer {
        let db = self.db;
        let (id, label) = match class {
            "Person" => {
                let person = db.get_person_from_handle(handle)?;
                (person.saga_id, full_name(&person.primary_name))
            }
            "Family" => {
                let family = db.get_family_from_handle(handle)?;
                let name = family_name(&family, db, None).unwrap_or_default();
                (family.saga_id, name)
            }
            "Event" => {
                let event = db.get_event_from_handle(handle)?;
                let who = get_participant_from_event(db, handle, true).unwrap_or_default();
                let date = get_date(&event);
                let parts = [event.r#type.to_string(), who, date];
                let said: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
                (event.saga_id, said.join(", "))
            }
            "Place" => {
                let place = db.get_place_from_handle(handle)?;
                let name = display_place::displayer()
                    .display(db, Some(&place), None, -1)
                    .unwrap_or_default();
                (place.saga_id, name)
            }
            "Source" => {
                let source = db.get_source_from_handle(handle)?;
                (source.saga_id, source.title)
            }
            "Citation" => {
                let citation = db.get_citation_from_handle(handle)?;
                let source = self.source_title(&citation)?;
                (citation.saga_id, format!("{source}, {}", citation.page))
            }
            "Media" => {
                let media = db.get_media_from_handle(handle)?;
                (media.saga_id, media.desc)
            }
            "Note" => {
                let note = db.get_note_from_handle(handle)?;
                let (title, _) = saga_calc::records::search::parse(&note.get());
                (note.saga_id, title)
            }
            _ => (None, String::new()),
        };
        Ok(object([
            ("class", json!(class)),
            ("id", json!(id.unwrap_or_default())),
            ("label", json!(label)),
        ]))
    }

    fn referrers(&self, handle: &str) -> Answer {
        let found = self.db.find_backlink_handles(handle, None);
        found
            .iter()
            .map(|(class, h)| self.referrer(class, h))
            .collect()
    }

    /// What a citation proves, each event saying whether it is its record.
    fn supported(&self, citation: &str) -> Answer {
        let found = self.db.find_backlink_handles(citation, None);
        let one = |(class, handle): &(String, Handle)| {
            let mut one = self.referrer(class, handle)?;
            if class == "Event" {
                let event = self.db.get_event_from_handle(handle)?;
                if let Some(is) = self.is_the_record(&event, citation) {
                    one["is_the_record"] = json!(is);
                }
            }
            Ok(one)
        };
        found.iter().map(one).collect()
    }

    fn citations(&self, arguments: &Value) -> Answer {
        let only = only(
            arguments,
            &["without_image", "without_record_number", "unused"],
        )?;
        let text = arguments["text"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let mut found = Vec::new();
        for citation in self.db.iter_citations() {
            let citation = citation?;
            let handle = citation.handle.clone().unwrap_or_default();
            let kept = match only {
                Some("without_image") => citation.media_list.is_empty(),
                Some("without_record_number") => {
                    recordnumber::split(&citation.page).number.is_none()
                }
                Some(_) => self.db.find_backlink_handles(&handle, None).is_empty(),
                None => true,
            };
            if kept
                && (text.is_empty()
                    || holds(&citation.page, &text)
                    || holds(&self.source_title(&citation)?, &text))
            {
                found.push((citation.saga_id.unwrap_or_default(), handle));
            }
        }
        found.sort();
        let handles: Vec<Handle> = found.into_iter().map(|(_, handle)| handle).collect();
        page(&handles, arguments, |h| self.cited(h))
    }

    fn citation(&self, arguments: &Value) -> Answer {
        let id = text_of(arguments, "id")?;
        let citation = self
            .db
            .get_citation_from_saga_id(&id)?
            .ok_or_else(|| self.nothing("citation", &id))?;
        let source = match citation.source_handle.as_deref() {
            Some(handle) if !handle.is_empty() => {
                self.source(&self.db.get_source_from_handle(handle)?)?
            }
            _ => Value::Null,
        };
        let handle = citation.handle.clone().unwrap_or_default();
        let record = transcription::text(self.db, &Holder::Citation(handle.clone()));
        let notes = self.other_notes(&citation.note_list, record.as_ref());
        let confidence = string::conf_strings()
            .into_iter()
            .find(|(level, _)| *level == citation.confidence)
            .map(|(_, name)| name);
        Ok(object([
            ("id", json!(id_of(citation.saga_id.as_ref()))),
            ("source", source),
            ("page", json!(citation.page)),
            (
                "record_number",
                json!(recordnumber::split(&citation.page).number),
            ),
            ("date", json!(get_date(&citation))),
            ("confidence", json!(confidence)),
            ("supports", self.supported(&handle)?),
            ("media", frame::images(self, &citation)?),
            (
                "transcription",
                json!(record.as_ref().map(|text| &text.original)),
            ),
            (
                "translation",
                json!(record.as_ref().and_then(|text| text.translation.as_ref())),
            ),
            ("links", json!(citation_links::of(self.db, &citation))),
            ("notes", self.notes(&notes)?),
            ("attributes", attributes(&citation.attribute_list)),
        ]))
    }

    fn source(&self, source: &Source) -> Answer {
        Ok(object([
            ("id", json!(id_of(source.saga_id.as_ref()))),
            ("title", json!(source.title)),
            ("author", json!(source.author)),
            ("publication", json!(source.pubinfo)),
            ("notes", self.notes(&source.note_list)?),
        ]))
    }

    fn sources(&self, arguments: &Value) -> Answer {
        let text = arguments["text"].as_str().unwrap_or_default();
        let text = text.trim().to_lowercase();
        let mut found = Vec::new();
        for source in self.db.iter_sources() {
            let source = source?;
            if holds(&source.title, &text) || holds(&source.author, &text) {
                found.push((source.title, source.handle.unwrap_or_default()));
            }
        }
        found.sort();
        let handles: Vec<Handle> = found.into_iter().map(|(_, handle)| handle).collect();
        page(&handles, arguments, |h| {
            self.source(&self.db.get_source_from_handle(h)?)
        })
    }

    fn places(&self, arguments: &Value) -> Answer {
        let text = text_of(arguments, "text")?.to_lowercase();
        let mut found = Vec::new();
        for place in self.db.iter_places() {
            let place = place?;
            let name = display_place::displayer()
                .display(self.db, Some(&place), None, -1)
                .unwrap_or_default();
            if holds(&name, &text) {
                found.push((name, place.handle.unwrap_or_default()));
            }
        }
        found.sort();
        let handles: Vec<Handle> = found.into_iter().map(|(_, handle)| handle).collect();
        page(&handles, arguments, |h| {
            let place = self.db.get_place_from_handle(h)?;
            Ok(object([
                ("id", json!(id_of(place.saga_id.as_ref()))),
                ("type", json!(place.place_type.to_string())),
                ("name", self.referrer("Place", h)?["label"].take()),
            ]))
        })
    }

    /// All the assistant may see of an object: the answer of the tool that reads it.
    pub(super) fn show(&self, what: &Object) -> Answer {
        let arguments = json!({"id": what.id});
        match what.class {
            ObjKey::Person => self.person(&arguments),
            ObjKey::Family => self.family(&arguments),
            ObjKey::Event => self.event(&arguments),
            ObjKey::Citation => self.citation(&arguments),
            ObjKey::Media => self.media(&arguments, &mut None),
            ObjKey::Note => self.task(&what.id),
            _ => match self.db.get_source_from_saga_id(&what.id)? {
                Some(source) => self.source(&source),
                None => Err(self.nothing("source", &what.id)),
            },
        }
    }

    /// An object in short: its class, its ID and what it is; refused when the assistant does not see it.
    pub(super) fn name(&self, what: &Object) -> Answer {
        let (db, id) = (self.db, what.id.as_str());
        let (class, handle) = match what.class {
            ObjKey::Person => ("Person", db.get_person_from_saga_id(id)?.map(|o| o.handle)),
            ObjKey::Family => ("Family", db.get_family_from_saga_id(id)?.map(|o| o.handle)),
            ObjKey::Event => ("Event", db.get_event_from_saga_id(id)?.map(|o| o.handle)),
            ObjKey::Place => ("Place", db.get_place_from_saga_id(id)?.map(|o| o.handle)),
            ObjKey::Source => ("Source", db.get_source_from_saga_id(id)?.map(|o| o.handle)),
            ObjKey::Citation => (
                "Citation",
                db.get_citation_from_saga_id(id)?.map(|o| o.handle),
            ),
            ObjKey::Note => ("Note", db.get_note_from_saga_id(id)?.map(|o| o.handle)),
            _ => ("Media", db.get_media_from_saga_id(id)?.map(|o| o.handle)),
        };
        match handle.flatten() {
            Some(handle) => self.referrer(class, &handle),
            None => Err(self.nothing(&class.to_lowercase(), id)),
        }
    }

    /// The file of a media object, `None` for a web address or a file that is not there.
    pub(super) fn file(&self, media: &Media) -> Option<String> {
        let path = self.paths.full_path(&media.path).ok()?;
        (!is_remote(&path) && Path::new(&path).is_file()).then_some(path)
    }

    fn media_list(&self, arguments: &Value) -> Answer {
        let only = only(
            arguments,
            &[
                "without_citation",
                "unused",
                "missing_file",
                "without_transcription",
            ],
        )?;
        let text = arguments["text"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let mut found = Vec::new();
        for media in self.db.iter_media() {
            let media = media?;
            let handle = media.handle.clone().unwrap_or_default();
            let kept = match only {
                Some("without_citation") => {
                    media.citation_list.is_empty()
                        && self
                            .db
                            .find_backlink_handles(&handle, Some(&["Citation"]))
                            .is_empty()
                }
                Some("unused") => self.db.find_backlink_handles(&handle, None).is_empty(),
                Some("missing_file") => !is_remote(&media.path) && self.file(&media).is_none(),
                Some(_) => transcription::is_missing(self.db, &handle),
                None => true,
            };
            if kept
                && (text.is_empty() || holds(&media.desc, &text) || holds(file_name(&media), &text))
            {
                found.push((media.saga_id.unwrap_or_default(), handle));
            }
        }
        found.sort();
        let handles: Vec<Handle> = found.into_iter().map(|(_, handle)| handle).collect();
        page(&handles, arguments, |h| self.pictured(h))
    }

    fn media(&self, arguments: &Value, picture: &mut Option<String>) -> Answer {
        let id = text_of(arguments, "id")?;
        let media = self
            .db
            .get_media_from_saga_id(&id)?
            .ok_or_else(|| self.nothing("media object", &id))?;
        let handle = media.handle.clone().unwrap_or_default();
        let file = self.file(&media);
        let place = if is_remote(&media.path) {
            "on the web, not downloaded: Saga can download it, in Media"
        } else if file.is_some() {
            "on this computer"
        } else {
            "missing"
        };
        let mut image = None;
        if arguments["image"].as_bool() == Some(true) || !arguments["region"].is_null() {
            let region = region(&arguments["region"])?;
            // Why there is no image is told beside what is known.
            match file.as_deref().map(|file| picture::part(file, region)) {
                Some(Ok(data)) => *picture = Some(data),
                Some(Err(error)) => {
                    image = Some(format!("This file is not an image Saga reads: {error}"))
                }
                None => image = Some("The image is not on this computer.".to_owned()),
            }
        }
        // The text of a record is with its citation; one still on the image is of a record not known when it shows several.
        let own = transcription::text(self.db, &Holder::Media(handle.clone()));
        let mut records = Vec::new();
        for record in transcription::records_on(self.db, &handle) {
            if let Some(text) = transcription::text(self.db, &Holder::Citation(record.clone())) {
                let citation = self.db.get_citation_from_handle(&record)?;
                records.push(object([
                    ("citation", json!(id_of(citation.saga_id.as_ref()))),
                    ("page", json!(citation.page)),
                    ("text", json!(text.original)),
                    ("translation", json!(text.translation)),
                ]));
            }
        }
        let notes = self.other_notes(&media.note_list, own.as_ref());
        Ok(object([
            ("id", json!(id_of(media.saga_id.as_ref()))),
            ("title", json!(media.desc)),
            ("type", json!(media.mime)),
            ("date", json!(get_date(&media))),
            ("file_name", json!(file_name(&media))),
            ("file", json!(place)),
            ("image_error", json!(image)),
            ("used_by", self.referrers(&handle)?),
            ("citations", self.cited_all(&media.citation_list)?),
            (
                "transcription",
                json!(own.as_ref().map(|text| &text.original)),
            ),
            (
                "translation",
                json!(own.as_ref().and_then(|text| text.translation.as_ref())),
            ),
            ("record_transcriptions", Value::Array(records)),
            ("record_frames", frame::records(self, &media)?),
            ("notes", self.notes(&notes)?),
            ("attributes", attributes(&media.attribute_list)),
        ]))
    }
}

/// The name of a media's file without its folders, which would tell where the user keeps their files; a web address as it is.
fn file_name(media: &Media) -> &str {
    if is_remote(&media.path) {
        return &media.path;
    }
    media.path.rsplit(['/', '\\']).next().unwrap_or_default()
}

/// `region`: `None` for the whole image.
pub(super) fn region(value: &Value) -> Result<Option<[f64; 4]>, Refusal> {
    if value.is_null() {
        return Ok(None);
    }
    let wrong = || {
        Refusal(
            "“region” is [left, top, right, bottom], in percent of the image, from 0 to 100."
                .to_owned(),
        )
    };
    let numbers: Option<Vec<f64>> = value
        .as_array()
        .and_then(|items| items.iter().map(Value::as_f64).collect());
    let region: [f64; 4] = numbers.and_then(|n| n.try_into().ok()).ok_or_else(wrong)?;
    let [left, top, right, bottom] = region;
    let inside = region.iter().all(|n| (0.0..=100.0).contains(n));
    if inside && left < right && top < bottom {
        Ok(Some(region))
    } else {
        Err(wrong())
    }
}

#[cfg(test)]
mod tests {
    use saga_model::surname::Surname;

    use super::*;

    fn louise(surname: &str, format: i64) -> Name {
        let family = Surname {
            surname: surname.to_owned(),
            ..Default::default()
        };
        Name {
            first_name: "Louise".to_owned(),
            surname_list: vec![family],
            display_as: format,
            ..Default::default()
        }
    }

    /// A format with the given name alone hides neither the surname nor that two names differ.
    #[test]
    fn a_name_has_its_surname_whatever_the_format() {
        assert_eq!(full_name(&louise("Aubry", Name::FN)), "Louise Aubry");
        assert_eq!(full_name(&louise("Moreau", Name::FN)), "Louise Moreau");
        assert_eq!(full_name(&louise("Aubry", Name::LNFN)), "Aubry, Louise");
        assert_eq!(full_name(&louise("Louise", Name::FN)), "Louise Louise");
        assert_eq!(full_name(&louise("", Name::FN)), "Louise");
        assert_eq!(
            full_name(&louise("Delouise", Name::LNFN)),
            "Delouise, Louise"
        );
        assert_eq!(full_name(&louise("Lou", Name::FN)), "Louise Lou");
    }
}
