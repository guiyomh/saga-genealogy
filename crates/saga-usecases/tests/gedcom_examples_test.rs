//! What the import of a GEDCOM file writes in a tree: the examples of `docs/specs/examples/gedcom-import.toml`, which the user reads. The specification is `docs/specs/import-gedcom.md`.

mod common;

use common::TempDir;
use common::imported::{by_number, unexpected};
use common::invented::{one_line, stored, table, tables, texts};
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::user::NoUser;
use saga_gedcom::importgedcom::GedcomOptions;
use saga_usecases::exchange::{Format, Imported, import_data};
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/gedcom-import.toml");

fn examples(kind: &str) -> Vec<Table> {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 5, "date, text, encoding, example and refused");
    let examples = file[kind].as_array().expect("a list");
    assert!(!examples.is_empty(), "{kind} is empty");
    let table = |value: &Value| value.as_table().expect("a table").clone();
    examples.iter().map(table).collect()
}

fn import(dir: &TempDir, db: &mut DbGeneric, text: impl AsRef<[u8]>) -> Imported {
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

/// How the birth of a person dated so in the file is shown, and whether it is a date for Saga.
fn birth(dir: &TempDir, date: &str) -> (String, bool) {
    let mut db = DbGeneric::new();
    let lines = format!("0 @I1@ INDI\n1 NAME Jean /Martin/\n1 BIRT\n2 DATE {date}");
    let imported = import(dir, &mut db, whole(&lines));
    let (message, _) = imported.report.expect("a report");
    assert_eq!(
        message, "GEDCOM import report: No errors detected",
        "{date}"
    );
    let event = db.iter_events().next().expect("a birth").unwrap();
    let people = by_number(&db);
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
        for example in rule["examples"].as_array().unwrap() {
            let (file, shown) = match example.as_table() {
                Some(example) => (texts(example, "file")[0], texts(example, "shown")[0]),
                None => (example.as_str().unwrap(), example.as_str().unwrap()),
            };
            let expected = (shown.to_owned(), false);
            assert_eq!(birth(&dir, file), expected, "{}", rule["name"]);
        }
    }
}

/// The bytes of a text written so.
fn written(text: &str, encoding: &str) -> Vec<u8> {
    match encoding {
        "UTF-8" => text.as_bytes().to_vec(),
        "UTF-8 with a mark at the start" => format!("\u{feff}{text}").into_bytes(),
        "UTF-16" => {
            let units = format!("\u{feff}{text}");
            units.encode_utf16().flat_map(u16::to_le_bytes).collect()
        }
        "Latin-1" => text.chars().map(|c| u8::try_from(c).unwrap()).collect(),
        // The accent comes before its letter.
        "ANSEL" => {
            let letters = text.chars().map(|c| match c {
                'è' => vec![0xE1, b'e'],
                _ => vec![u8::try_from(c).unwrap()],
            });
            letters.flatten().collect()
        }
        _ => panic!("unknown encoding {encoding}"),
    }
}

#[test]
fn accents_are_read_as_expected() {
    let dir = TempDir::new("gedcom-encodings");
    for rule in examples("encoding") {
        for example in tables(&rule, "examples") {
            let [says, encoding, shown] =
                ["says", "written", "shown"].map(|key| texts(&example, key)[0]);
            let says = match says {
                "" => String::new(),
                says => format!("1 CHAR {says}\n"),
            };
            let file = whole("0 @I1@ INDI\n1 NAME Jean /Lefèvre/").replace("1 CHAR UTF-8\n", &says);
            let mut db = DbGeneric::new();
            let imported = import(&dir, &mut db, written(&file, encoding));
            let (message, _) = imported.report.expect("a report");
            assert_eq!(message, "GEDCOM import report: No errors detected");
            let people = by_number(&db);
            let found = texts(table(&people, "I0001"), "name");
            assert_eq!(found, [shown], "{}: {example}", rule["name"]);
        }
    }
}

#[test]
fn each_file_gives_the_people_expected() {
    let dir = TempDir::new("gedcom-people");
    let mut wrong = Vec::new();
    for example in examples("example") {
        let known = [
            "name", "gedcom", "already", "errors", "report", "places", "people",
        ];
        for key in example.keys() {
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let name = texts(&example, "name")[0];
        let mut db = DbGeneric::new();
        for lines in texts(&example, "already") {
            assert!(import(&dir, &mut db, whole(lines)).done);
        }
        let imported = import(&dir, &mut db, whole(texts(&example, "gedcom")[0]));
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
        if let Some(places) = example.get("places").and_then(Value::as_integer) {
            let found = db.get_number_of(ObjKey::Place);
            assert_eq!(i64::try_from(found).unwrap(), places, "{name}");
        }
        wrong.extend(unexpected(&example, &db));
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
        let before_it = stored(&db);
        let imported = import(&dir, &mut db, texts(&example, "file")[0]);
        assert!(!imported.done, "{}", example["name"]);
        let says = texts(&example, "says")[0];
        let said = |(_, text): &(String, String)| text.contains(says);
        assert!(imported.errors.iter().any(said), "{:?}", imported.errors);
        assert_eq!(stored(&db), before_it, "{}", example["name"]);
    }
}
