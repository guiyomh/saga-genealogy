//! What adding a record writes: the examples of `docs/specs/examples/add-record.toml`, which the user reads, and trees drawn at random. The specification is `docs/specs/ajouter-acte.md`.

mod common;

use std::path::PathBuf;

use common::invented::{FACTS, everyone, name_text, named, one_line, stored, tables, texts, tree};
use common::{TempDir, actions, drawn};
use proptest::prelude::*;
use saga_calc::tool::normalizesources::Wording;
use saga_db::DbGeneric;
use saga_model::citation::Citation;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::Rect;
use saga_usecases::edit::SaveError;
use saga_usecases::media::RecordFile;
use saga_usecases::record_form::{Added, FormImage, RecordEvent, RecordForm, RecordSource, add};
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/add-record.toml");

/// The image of this name: a file whose contents are its name, before the number of its copy.
fn image(dir: &TempDir, name: &str) -> PathBuf {
    let file = dir.file(&format!("{name}.jpg"));
    let what = name.split(" copy").next().unwrap();
    std::fs::write(&file, [b"\xFF\xD8\xFF", what.as_bytes()].concat()).unwrap();
    file
}

/// Fill the form as `record` says, and add it.
fn fill(db: &mut DbGeneric, dir: &TempDir, record: &Table) -> Result<Added, String> {
    for key in record.keys() {
        let known = [
            "person",
            "event",
            "new_event",
            "source",
            "link",
            "page",
            "note",
            "images",
            "frames",
        ];
        assert!(known.contains(&key.as_str()), "unknown key {key}");
    }
    let say = |key: &str| texts(record, key).concat();
    let new = say("new_event");
    let event = match FACTS.iter().find(|(fact, _)| *fact == new) {
        Some((_, kind)) => RecordEvent::New(*kind),
        None => RecordEvent::Known(actions::record(db, &format!("event {}", say("event"))).1),
    };
    let title = say("source");
    let known = db.iter_sources().map(Result::unwrap);
    let known = { known }.find(|source| source.title == title);
    let source = match known {
        Some(source) => RecordSource::Tree(source.handle.unwrap()),
        None if title.is_empty() => RecordSource::Link,
        None => RecordSource::Title(title),
    };
    let images = texts(record, "images").into_iter();
    let images = images.map(|name| FormImage::File(RecordFile::Chosen(image(dir, name))));
    let frames = record.get("frames").and_then(Value::as_array);
    let frame = |frame: &Value| -> (usize, Rect) {
        let n: Vec<i32> = frame
            .as_array()
            .unwrap()
            .iter()
            .map(|n| i32::try_from(n.as_integer().unwrap()).unwrap())
            .collect();
        (usize::try_from(n[0] - 1).unwrap(), [n[1], n[2], n[3], n[4]])
    };
    let form = RecordForm {
        person: named(db, &say("person")),
        event,
        source,
        link: record.contains_key("link").then(|| say("link")),
        page: say("page"),
        confidence: Citation::CONF_NORMAL,
        note: say("note"),
        images: images.collect(),
        frames: frames.into_iter().flatten().map(frame).collect(),
    };
    match add(db, &form, &Wording::default()) {
        Ok(added) => Ok(added.expect("the person is there")),
        Err(SaveError::Dialog { title, text }) => Err(format!("{title} {text}")),
        Err(error) => panic!("{error:?}"),
    }
}

/// What the tree says of its records: "Census, page 3; note: A note; image: a view, framed 10 20 60 50".
fn records(db: &DbGeneric) -> Vec<String> {
    let framed = |r: &saga_model::mediaref::MediaRef| {
        let path = db
            .get_media_from_handle(r.r#ref.as_ref().unwrap())
            .unwrap()
            .path;
        let file = path.rsplit('/').next().unwrap().trim_end_matches(".jpg");
        match r.rect {
            Some([a, b, c, d]) => format!("; image: {file}, framed {a} {b} {c} {d}"),
            None => format!("; image: {file}"),
        }
    };
    let mut records: Vec<String> = db
        .iter_citations()
        .map(Result::unwrap)
        .map(|citation| {
            let source = db.get_source_from_handle(citation.source_handle.as_ref().unwrap());
            let mut text = source.unwrap().title;
            if !citation.page.is_empty() {
                text = format!("{text}, {}", citation.page);
            }
            for note in &citation.note_list {
                let note = db.get_note_from_handle(note).unwrap().get();
                text.push_str(&format!("; note: {}", one_line(&note)));
            }
            text.extend(citation.media_list.iter().map(framed));
            text
        })
        .collect();
    let people = db.iter_people().map(Result::unwrap);
    records.extend(people.flat_map(|person| {
        let name = name_text(&person.primary_name);
        let media = person.get_media_list().iter();
        media
            .map(|r| format!("on the sheet of {name}{}", framed(r)))
            .collect::<Vec<_>>()
    }));
    records.sort();
    records
}

/// How many sources, images and events the tree has.
fn counts(db: &DbGeneric) -> String {
    let [sources, images, events] = [
        db.get_number_of_sources(),
        db.get_number_of_media(),
        db.get_number_of_events(),
    ];
    format!("sources: {sources}, images: {images}, events: {events}")
}

#[test]
fn each_record_is_written_as_expected() {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 1, "example");
    let mut wrong = Vec::new();
    for example in tables(&file, "example") {
        for key in example.keys() {
            let known = [
                "name", "tree", "add", "after", "records", "counts", "refused",
            ];
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let name = texts(&example, "name")[0];
        let dir = TempDir::new("record-examples");
        let mut db = tree(&tables(&example, "tree"));
        db.set_mediapath(Some(&dir.0.to_string_lossy()));
        let mut steps = vec![stored(&db)];
        let mut refused = String::new();
        for record in tables(&example, "add") {
            match fill(&mut db, &dir, &record) {
                Ok(added) => {
                    let event = db.get_event_from_handle(&added.event).unwrap();
                    assert!(event.citation_list.contains(&added.citation), "{name}");
                    steps.push(stored(&db));
                }
                Err(text) => {
                    refused = text;
                    assert_eq!(Some(&stored(&db)), steps.last(), "{name}");
                }
            }
        }
        let mut said = Table::new();
        said.insert("records".to_owned(), Value::from(records(&db)));
        said.insert("counts".to_owned(), Value::from(counts(&db)));
        if !refused.is_empty() {
            said.insert("refused".to_owned(), Value::from(refused));
        }
        let mut expected = example.clone();
        expected.retain(|key, _| ["records", "counts", "refused"].contains(&key));
        let people = everyone(&db);
        // Each record is one action to undo.
        for before in steps.iter().rev().skip(1) {
            assert!(db.undo().unwrap(), "{name}");
            assert_eq!(&stored(&db), before, "{name}");
        }
        if (&people, &said) != (&tables(&example, "after"), &expected) {
            let people: Vec<String> = people.iter().map(ToString::to_string).collect();
            wrong.push(format!("## {name}\n{}said\n{said}", people.join("--\n")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Whatever the tree, a record changes only its event, and its person when the event is new.
#[test]
fn a_record_changes_only_its_event() {
    let dir = TempDir::new("record-drawn");
    drawn::runner(60)
        .run(&(drawn::people(), any::<bool>()), |(people, new)| {
            let mut db = tree(&people);
            let mut record = Table::new();
            let who = texts(&people[0], "name")[0].to_owned();
            record.insert("person".to_owned(), who.clone().into());
            record.insert("source".to_owned(), "Register".into());
            record.insert("page".to_owned(), "page 3".into());
            let birth = texts(&people[0], "birth").first().map(|b| (*b).to_owned());
            match birth.filter(|_| !new) {
                Some(birth) => record.insert("event".to_owned(), format!("Birth: {birth}").into()),
                None => record.insert("new_event".to_owned(), "burial".into()),
            };
            let before = stored(&db);
            let new = record.contains_key("new_event");
            let added = fill(&mut db, &dir, &record).unwrap();
            let person = named(&db, &who);
            for (handle, record) in &before {
                let own = *handle == added.event || (new && *handle == person);
                prop_assert!(own || stored(&db)[handle] == *record, "{handle}");
            }
            Ok(())
        })
        .unwrap();
}
