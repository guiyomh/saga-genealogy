//! What the import of a GEDCOM file writes in a tree: the examples of `docs/specs/examples/gedcom-import.toml`, which the user reads. The specification is `docs/specs/import-gedcom.md`.

mod common;

use common::TempDir;
use common::invented::{describe, one_line, table, texts};
use saga_db::DbGeneric;
use saga_db::user::NoUser;
use saga_gedcom::importgedcom::GedcomOptions;
use saga_usecases::exchange::{Format, Imported, import_data};
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/gedcom-import.toml");

fn examples(kind: &str) -> Vec<Table> {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 4, "date, text, example and refused");
    let examples = file[kind].as_array().expect("a list");
    assert!(!examples.is_empty(), "{kind} is empty");
    let table = |value: &Value| value.as_table().expect("a table").clone();
    examples.iter().map(table).collect()
}

fn import(dir: &TempDir, db: &mut DbGeneric, text: &str) -> Imported {
    let file = dir.file("import.ged");
    std::fs::write(&file, text).unwrap();
    let options = GedcomOptions::default();
    let file = file.to_str().expect("a path");
    import_data(db, file, Format::Gedcom, None, options, Box::new(NoUser))
}

/// The lines with a header and an end around them.
fn whole(lines: &str) -> String {
    let header = "0 HEAD\n1 SOUR Test\n1 GEDC\n2 VERS 5.5.1\n2 FORM LINEAGE-LINKED\n1 CHAR UTF-8\n";
    format!("{header}{}\n0 TRLR\n", lines.trim_end())
}

/// Everyone in the tree, by their number.
fn everyone(db: &DbGeneric) -> Table {
    let people = db.iter_people().map(Result::unwrap);
    people
        .map(|person| {
            let mut about = describe(db, person.handle.as_deref().unwrap());
            // The note that Saga adds says when the import was made.
            if let Some(Value::String(note)) = about.get_mut("note")
                && note.starts_with("Objects")
                && let Some(at) = note.find(" on ")
            {
                note.truncate(at);
            }
            (person.saga_id.unwrap(), Value::Table(about))
        })
        .collect()
}

/// How the birth of a person dated so in the file is shown, and whether it is a date for Saga.
fn birth(dir: &TempDir, date: &str) -> (String, bool) {
    let mut db = DbGeneric::new();
    let lines = format!("0 @I1@ INDI\n1 NAME Jean /Martin/\n1 BIRT\n2 DATE {date}");
    let imported = import(dir, &mut db, &whole(&lines));
    let (message, _) = imported.report.expect("a report");
    assert_eq!(
        message, "GEDCOM import report: No errors detected",
        "{date}"
    );
    let event = db.iter_events().next().expect("a birth").unwrap();
    let people = everyone(&db);
    let shown = texts(table(&people, "I0001"), "birth")[0].to_owned();
    (shown, event.date.is_valid())
}

#[test]
fn each_date_is_read_as_expected() {
    let dir = TempDir::new("gedcom-dates");
    for rule in examples("date") {
        for example in rule["examples"].as_array().unwrap() {
            let example = example.as_table().unwrap();
            assert_eq!(example.len(), 2, "file and shown: {example}");
            let found = birth(&dir, texts(example, "file")[0]);
            let expected = (texts(example, "shown")[0].to_owned(), true);
            assert_eq!(found, expected, "{}: {example}", rule["name"]);
        }
    }
    for rule in examples("text") {
        for date in texts(&rule, "examples") {
            let expected = (date.to_owned(), false);
            assert_eq!(birth(&dir, date), expected, "{}", rule["name"]);
        }
    }
}

#[test]
fn each_file_gives_the_people_expected() {
    let dir = TempDir::new("gedcom-people");
    let mut wrong = Vec::new();
    for example in examples("example") {
        let known = ["name", "gedcom", "already", "errors", "report", "people"];
        for key in example.keys() {
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let name = texts(&example, "name")[0];
        let mut db = DbGeneric::new();
        for lines in texts(&example, "already") {
            assert!(import(&dir, &mut db, &whole(lines)).done);
        }
        let imported = import(&dir, &mut db, &whole(texts(&example, "gedcom")[0]));
        assert!(imported.done && imported.errors.is_empty(), "{name}");
        let (message, lines) = imported.report.expect("a report");
        let errors = match example.get("errors").and_then(Value::as_integer) {
            None => "No errors detected".to_owned(),
            Some(count) => format!("{count} errors detected"),
        };
        assert_eq!(message, format!("GEDCOM import report: {errors}"), "{name}");
        for expected in texts(&example, "report") {
            assert!(one_line(&lines).contains(expected), "{name}: {lines}");
        }
        let (found, expected) = (everyone(&db), table(&example, "people"));
        if &found != expected {
            wrong.push(format!("## {name}\n{found}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_file_that_is_refused_changes_nothing() {
    let dir = TempDir::new("gedcom-refused");
    let before = whole("0 @I1@ INDI\n1 NAME Jean /Martin/");
    for example in examples("refused") {
        let mut db = DbGeneric::new();
        assert!(import(&dir, &mut db, &before).done);
        let people = everyone(&db);
        let imported = import(&dir, &mut db, texts(&example, "file")[0]);
        assert!(!imported.done, "{}", example["name"]);
        let says = texts(&example, "says")[0];
        let said = |(_, text): &(String, String)| text.contains(says);
        assert!(imported.errors.iter().any(said), "{:?}", imported.errors);
        assert_eq!(everyone(&db), people, "{}", example["name"]);
    }
}
