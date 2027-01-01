//! What a repair of the tree corrects: the examples of `docs/specs/examples/repair.toml`, which the user reads. The specification is `docs/specs/reparer.md`.
//!
//! Each example is verified, repaired and verified again: the window announces what the repair then does, and one repair is enough.

use saga_calc::tool::check::{Checked, Finding, Problem, repair, verify};
use saga_db::file::FileEnv;
use saga_db::{DbError, DbGeneric, DbObject, DbTxn};
use saga_model::childref::ChildRef;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::ldsord::LdsOrd;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::person::{Gender, Person};
use saga_model::personref::PersonRef;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
use saga_model::tag::Tag;
use std::cell::RefCell;
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/repair.toml");

/// The kinds of records of the examples. `person = "Paul"` is a person whose handle is "Paul".
const KINDS: [&str; 10] = [
    "person",
    "family",
    "event",
    "place",
    "citation",
    "source",
    "repository",
    "media",
    "note",
    "tag",
];

/// What an example says of a record, each key read once: one left over is misspelt.
struct Fields(Table);

impl Fields {
    fn text(&mut self, key: &str) -> Option<String> {
        self.0.remove(key).map(|value| match value {
            Value::String(text) => text,
            other => panic!("{key} is not a text: {other}"),
        })
    }

    /// The records a key names, one or several.
    fn links(&mut self, key: &str) -> Vec<String> {
        match self.0.remove(key) {
            None => Vec::new(),
            Some(Value::Array(links)) => links
                .iter()
                .map(|link| link.as_str().unwrap().to_owned())
                .collect(),
            Some(link) => vec![link.as_str().unwrap().to_owned()],
        }
    }

    /// The same, as references that hold them.
    fn refs<T: Default>(&mut self, key: &str, set: impl Fn(&mut T, Option<String>)) -> Vec<T> {
        let links = self.links(key).into_iter();
        links
            .map(|link| {
                let mut reference = T::default();
                set(&mut reference, Some(link));
                reference
            })
            .collect()
    }
}

/// Adds the record an example describes. Its name is its handle, and its ID unless it says another.
fn add(db: &mut DbGeneric, trans: &mut DbTxn, example: &Table) -> Result<(), DbError> {
    let mut f = Fields(example.clone());
    let kind = *KINDS
        .iter()
        .find(|kind| example.contains_key(**kind))
        .unwrap();
    let name = f.text(kind).unwrap();
    let handle = Some(name.clone());
    let saga_id = f.text("id").or_else(|| handle.clone());
    let (note_list, citation_list, tag_list) =
        (f.links("notes"), f.links("citations"), f.links("tags"));
    let media_list = f.refs("media_shown", |r: &mut MediaRef, link| r.r#ref = link);
    let event_ref_list = f.refs("events", |r: &mut EventRef, link| r.r#ref = link);
    match kind {
        "person" => {
            let at = |link: Option<String>| {
                let found = event_ref_list.iter().position(|r| r.r#ref == link);
                found.map_or(-1, |index| i64::try_from(index).unwrap())
            };
            let mut person = Person {
                handle,
                saga_id,
                birth_ref_index: f.text("birth").map_or(-1, |link| at(Some(link))),
                death_ref_index: f.text("death").map_or(-1, |link| at(Some(link))),
                event_ref_list,
                parent_family_list: f.links("child_of"),
                family_list: f.links("parent_in"),
                person_ref_list: f.refs("knows", |r: &mut PersonRef, link| r.r#ref = link),
                lds_ord_list: f.refs("sealed_to", |r: &mut LdsOrd, link| r.famc = link),
                gender: match f.text("sex").as_deref() {
                    None => Gender::Unknown,
                    Some("man") => Gender::Male,
                    Some("woman") => Gender::Female,
                    Some(other) => panic!("neither man nor woman: {other}"),
                },
                note_list,
                citation_list,
                tag_list,
                media_list,
                ..Person::default()
            };
            person.primary_name.first_name = name;
            db.add_person(&mut person, trans, true)?;
        }
        "family" => {
            let mut family = Family {
                handle,
                saga_id,
                father_handle: f.text("father"),
                mother_handle: f.text("mother"),
                child_ref_list: f.refs("children", |r: &mut ChildRef, link| r.r#ref = link),
                event_ref_list,
                note_list,
                citation_list,
                tag_list,
                media_list,
                ..Family::default()
            };
            db.add_family(&mut family, trans, true)?;
        }
        "event" => {
            let mut event = Event {
                handle,
                saga_id,
                r#type: EventType::from_string(&f.text("type").unwrap()),
                place: f.text("place").unwrap_or_default(),
                description: name,
                note_list,
                citation_list,
                ..Event::default()
            };
            db.add_event(&mut event, trans, true)?;
        }
        "place" => {
            let names = f.links("also_named").into_iter();
            let named = |value| PlaceName {
                value,
                ..PlaceName::default()
            };
            let mut place = Place {
                handle,
                saga_id,
                alt_names: names.map(named).collect(),
                name: named(name),
                placeref_list: f.refs("inside", |r: &mut PlaceRef, link| r.r#ref = link),
                ..Place::default()
            };
            db.add_place(&mut place, trans, true)?;
        }
        "citation" => {
            let mut citation = Citation {
                handle,
                saga_id,
                page: name,
                source_handle: f.text("source"),
                ..Citation::default()
            };
            db.add_citation(&mut citation, trans, true)?;
        }
        "source" => {
            let mut source = Source {
                handle,
                saga_id,
                title: name,
                reporef_list: f.refs("kept_in", |r: &mut RepoRef, link| r.r#ref = link),
                ..Source::default()
            };
            db.add_source(&mut source, trans, true)?;
        }
        "media" => {
            let mut media = Media {
                handle,
                saga_id,
                desc: name,
                path: f
                    .text("path")
                    .unwrap_or_else(|| "https://example.org/a.jpg".into()),
                ..Media::default()
            };
            db.add_media(&mut media, trans, true)?;
        }
        "note" => {
            let mut note = Note::new(&f.text("text").unwrap_or(name));
            note.handle = handle;
            note.saga_id = saga_id;
            if let Some(link) = f.text("link") {
                note.text.set_tags(vec![StyledTextTag {
                    name: StyledTextTagType::from_value(StyledTextTagType::LINK),
                    value: Some(StyleValue::Str(format!("gramps://{link}"))),
                    ranges: vec![(0, 1)],
                }]);
            }
            db.add_note(&mut note, trans, true)?;
        }
        other => panic!("no example adds a {other}"),
    }
    assert!(f.0.is_empty(), "unknown keys: {}", f.0);
    Ok(())
}

/// The records of a tree, written as an example writes them: kind after kind, by name.
struct Shown {
    db: DbGeneric,
    /// The events the repair made, as they are met: their names differ, so that a link to the wrong one shows.
    made_events: RefCell<Vec<String>>,
    records: Vec<Table>,
}

impl Shown {
    fn of(db: DbGeneric) -> (DbGeneric, Vec<Table>) {
        let mut shown = Shown {
            db,
            made_events: RefCell::default(),
            records: Vec::new(),
        };
        shown.all();
        let kind = |record: &Table| KINDS.iter().position(|kind| record.contains_key(*kind));
        shown.records.sort_by_key(|record| {
            (
                kind(record),
                record[KINDS[kind(record).unwrap()]]
                    .as_str()
                    .map(str::to_owned),
                record.to_string(),
            )
        });
        (shown.db, shown.records)
    }

    fn each<T: DbObject>(&self) -> Vec<T> {
        let mut all: Vec<T> = self.db.iter_objects::<T>().map(Result::unwrap).collect();
        all.sort_by_key(|object| object.handle().cloned());
        all
    }

    /// The name of a record: its handle in the example, or what it is, when the repair made the handle.
    fn name(&self, handle: &str) -> String {
        let made = handle.len() > 20 && handle.chars().all(|c| c.is_ascii_hexdigit());
        if !made {
            handle.to_owned()
        } else if self.db.get_note_from_handle(handle).is_ok() {
            "explanation".to_owned()
        } else if self.db.get_event_from_handle(handle).is_ok() {
            let mut made = self.made_events.borrow_mut();
            let index = made.iter().position(|other| other == handle);
            let index = index.unwrap_or_else(|| {
                made.push(handle.to_owned());
                made.len() - 1
            });
            match index {
                0 => "new".to_owned(),
                _ => format!("new {}", index + 1),
            }
        } else {
            "new".to_owned()
        }
    }

    fn add(
        &mut self,
        kind: &str,
        handle: Option<&String>,
        texts: &[(&str, String)],
        links: &[(&str, Vec<String>)],
    ) {
        let mut record = Table::new();
        record.insert(kind.into(), self.name(handle.unwrap()).into());
        for (key, text) in texts {
            if !text.is_empty() {
                record.insert((*key).into(), text.clone().into());
            }
        }
        for (key, links) in links {
            let links: Vec<Value> = links.iter().map(|link| self.name(link).into()).collect();
            match &links[..] {
                [] => {}
                [link] => drop(record.insert((*key).into(), link.clone())),
                _ => drop(record.insert((*key).into(), links.into())),
            }
        }
        self.records.push(record);
    }

    /// Every record. Those the repair made have handles drawn at random, so the order comes from what is shown.
    fn all(&mut self) {
        /// The handles that references hold.
        macro_rules! refs {
            ($list:expr) => {
                $list
                    .iter()
                    .map(|r| r.r#ref.clone().unwrap_or_default())
                    .collect()
            };
        }
        // The ID of a record, when it is not its name.
        let id = |handle: &Option<String>, id: &Option<String>| match (handle, id) {
            (Some(handle), Some(id))
                if handle != id && !handle.starts_with("gone") && handle.len() < 20 =>
            {
                id.clone()
            }
            _ => String::new(),
        };
        for o in self.each::<Person>() {
            let event = |index: i64| {
                let event = usize::try_from(index)
                    .ok()
                    .and_then(|i| o.event_ref_list.get(i));
                event
                    .and_then(|r| r.r#ref.clone())
                    .map_or(String::new(), |handle| self.name(&handle))
            };
            let sex = match o.gender {
                Gender::Male => "man",
                Gender::Female => "woman",
                _ => "",
            };
            let texts = [
                ("id", id(&o.handle, &o.saga_id)),
                ("sex", sex.to_owned()),
                ("birth", event(o.birth_ref_index)),
                ("death", event(o.death_ref_index)),
            ];
            let links = [
                ("child_of", o.parent_family_list.clone()),
                ("parent_in", o.family_list.clone()),
                ("events", refs!(o.event_ref_list)),
                ("knows", refs!(o.person_ref_list)),
                (
                    "sealed_to",
                    o.lds_ord_list
                        .iter()
                        .filter_map(|l| l.famc.clone())
                        .collect(),
                ),
                ("notes", o.note_list.clone()),
                ("citations", o.citation_list.clone()),
                ("tags", o.tag_list.clone()),
                ("media_shown", refs!(o.media_list)),
            ];
            self.add("person", o.handle.as_ref(), &texts, &links);
        }
        for o in self.each::<Family>() {
            let texts = [
                ("id", id(&o.handle, &o.saga_id)),
                ("father", o.father_handle.clone().unwrap_or_default()),
                ("mother", o.mother_handle.clone().unwrap_or_default()),
            ];
            let links = [
                ("children", refs!(o.child_ref_list)),
                ("events", refs!(o.event_ref_list)),
                ("notes", o.note_list.clone()),
                ("citations", o.citation_list.clone()),
            ];
            self.add("family", o.handle.as_ref(), &texts, &links);
        }
        for o in self.each::<Event>() {
            let texts = [("type", o.r#type.string()), ("place", o.place.clone())];
            let links = [
                ("notes", o.note_list.clone()),
                ("citations", o.citation_list.clone()),
            ];
            self.add("event", o.handle.as_ref(), &texts, &links);
        }
        for o in self.each::<Place>() {
            let names = o.alt_names.iter().map(|name| name.value.clone()).collect();
            let links = [
                ("also_named", names),
                ("inside", refs!(o.placeref_list)),
                ("notes", o.note_list.clone()),
            ];
            self.add("place", o.handle.as_ref(), &[], &links);
        }
        for o in self.each::<Citation>() {
            let links = [
                ("source", o.source_handle.iter().cloned().collect()),
                ("notes", o.note_list.clone()),
            ];
            self.add("citation", o.handle.as_ref(), &[], &links);
        }
        for o in self.each::<Source>() {
            let links = [
                ("kept_in", refs!(o.reporef_list)),
                ("notes", o.note_list.clone()),
            ];
            self.add("source", o.handle.as_ref(), &[], &links);
        }
        for o in self.each::<Repository>() {
            self.add(
                "repository",
                o.handle.as_ref(),
                &[],
                &[("notes", o.note_list.clone())],
            );
        }
        for o in self.each::<Media>() {
            let path = if o.path.starts_with("https://") {
                String::new()
            } else {
                o.path.clone()
            };
            self.add(
                "media",
                o.handle.as_ref(),
                &[("path", path)],
                &[("notes", o.note_list.clone())],
            );
        }
        for o in self.each::<Note>() {
            if self.name(o.handle.as_ref().unwrap()) == "explanation" {
                // Its text holds the time.
                self.add("note", o.handle.as_ref(), &[], &[]);
                continue;
            }
            let text = o.text.string.clone();
            let text = if Some(&text) == o.handle.as_ref() {
                String::new()
            } else {
                text
            };
            let link = o.text.get_tags().iter().find_map(|tag| match &tag.value {
                Some(StyleValue::Str(link)) => link.strip_prefix("gramps://")?.rsplit_once('/'),
                _ => None,
            });
            let texts = [
                ("text", text),
                (
                    "link",
                    link.map_or(String::new(), |(to, handle)| {
                        format!("{to}/{}", self.name(handle))
                    }),
                ),
            ];
            self.add("note", o.handle.as_ref(), &texts, &[]);
        }
        for o in self.each::<Tag>() {
            self.add("tag", o.handle.as_ref(), &[], &[]);
        }
    }
}

/// A finding in the words of the examples.
fn said(finding: &Finding) -> String {
    // Saga writes "Paul and Rose (F1)": the ID is the name of the family in the examples.
    let id = |family: &String| {
        let id = family
            .rsplit_once('(')
            .map_or(family.as_str(), |(_, id)| id);
        id.trim_end_matches(')').to_owned()
    };
    let what = match &finding.problem {
        Problem::ParentMissing => "names a parent who does not exist".to_owned(),
        Problem::ParentUnaware(family) => {
            format!("does not say they are a parent in {}", id(family))
        }
        Problem::ChildMissing => "names a child who does not exist".to_owned(),
        Problem::ChildIsParent(family) => format!("is a child and a parent in {}", id(family)),
        Problem::ChildUnaware(family) => format!("does not say they are a child of {}", id(family)),
        Problem::ChildTwice => "names a child twice".to_owned(),
        Problem::ParentsTwice => "names their parents twice".to_owned(),
        Problem::FamilyMissing => "names a family that does not exist".to_owned(),
        Problem::FamilyUnaware(family) => format!("names {}, which does not know them", id(family)),
        Problem::CoupleTwice(family) => format!("names their couple twice: {}", id(family)),
        Problem::ParentsSwapped => "has a woman as father or a man as mother".to_owned(),
        Problem::EmptyFamily => "has nobody left".to_owned(),
        Problem::EmptyRecord => "says nothing".to_owned(),
        Problem::SameId(new) => format!("has the ID of another, and gets {new}"),
        Problem::BirthType(was) => format!("is born of a {was}"),
        Problem::DeathType(was) => format!("died of a {was}"),
        Problem::RoleTwice => "is a role twice".to_owned(),
        Problem::NameFormat => "has a name format that does not exist".to_owned(),
        Problem::RecordMissing(what) => {
            format!("names a missing {}", what.class_name().to_lowercase())
        }
        Problem::NoteLink => "has a link to nothing".to_owned(),
        Problem::PlaceNames => "has an empty or repeated name".to_owned(),
        Problem::ControlCharacters => "has invisible characters".to_owned(),
        Problem::FileMissing => "has no file".to_owned(),
        Problem::FileChanged => "has another file".to_owned(),
    };
    let record = finding.record.as_ref().map_or("", |(_, handle)| handle);
    format!("{record} {what}")
}

fn found(checked: &Checked) -> Vec<String> {
    checked.findings.iter().map(said).collect()
}

#[test]
fn the_examples_of_the_specification() {
    let file: Table = EXAMPLES.parse().unwrap();
    let env = FileEnv::from_vars(std::env::vars().collect());
    let dir = std::env::temp_dir().join(format!("saga-repair-examples-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut wrong = Vec::new();
    for (number, example) in file["example"].as_array().unwrap().iter().enumerate() {
        let name = example["name"].as_str().unwrap();
        let mut db = DbGeneric::create(&dir.join(format!("{number}.saga")), "Damaged").unwrap();
        db.with_txn("add", |db, trans| {
            let mut records = example["tree"].as_array().unwrap().iter();
            records.try_for_each(|record| add(db, trans, record.as_table().unwrap()))
        })
        .unwrap();

        let (mut db, before) = Shown::of(db);
        let announced = found(&verify(&mut db, env.clone()).unwrap());
        let (mut db, verified) = Shown::of(db);
        assert_eq!(verified, before, "{name}: verifying changes the tree");
        let repaired = found(&repair(&mut db, env.clone()).unwrap().unwrap());
        // The names of what the first corrections changed may differ, not what is corrected.
        assert_eq!(repaired, announced, "{name}: repaired, then announced");
        let (mut db, after) = Shown::of(db);
        let left = found(&verify(&mut db, env.clone()).unwrap());
        db.close().unwrap();

        let strings = |key: &str| -> Vec<String> {
            let list = example.get(key).and_then(Value::as_array);
            list.into_iter()
                .flatten()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect()
        };
        let expected: Vec<Table> = match example.get("after") {
            Some(after) => after
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r.as_table().unwrap().clone())
                .collect(),
            None => before,
        };
        if repaired != strings("found") || after != expected || left != strings("left") {
            let shown: Vec<String> = after
                .iter()
                .map(|r| format!("  {},", Value::from(r.clone())))
                .collect();
            wrong.push(format!(
                "{name}\nfound = {repaired:?}\nafter = [\n{}\n]\nleft = {left:?}\n",
                shown.join("\n")
            ));
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(wrong.is_empty(), "not as expected:\n{}", wrong.join("\n"));
}
