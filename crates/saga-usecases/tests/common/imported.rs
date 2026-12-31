//! A file imported in a tree, and what the tree then says, for the examples of the imports.

use saga_db::DbGeneric;
use saga_db::user::NoUser;
use saga_usecases::exchange::{ImportFailure, ImportReport, import_file};
use toml::{Table, Value};

use super::TempDir;
use super::invented::{describe, table, tables, texts};

/// Import a file of this name and content.
pub(crate) fn import(
    dir: &TempDir,
    db: &mut DbGeneric,
    name: &str,
    content: &[u8],
) -> Result<ImportReport, ImportFailure> {
    let file = dir.file(name);
    std::fs::write(&file, content).unwrap();
    import_file(db, &file, None, Box::new(NoUser))
}

/// Everyone in the tree, by their number.
pub(crate) fn by_number(db: &DbGeneric) -> Table {
    let people = db.iter_people().map(Result::unwrap);
    let numbered: Vec<(String, Value)> = people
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
        .collect();
    let count = numbered.len();
    let numbered: Table = numbered.into_iter().collect();
    assert_eq!(numbered.len(), count, "a number for each person");
    numbered
}

/// The messages of a report or of a refusal, in one text.
pub(crate) fn said(result: &Result<ImportReport, ImportFailure>) -> String {
    let messages = match result {
        Ok(report) => report.messages.clone(),
        Err(failure) => failure.messages(),
    };
    let texts = messages
        .iter()
        .map(|m| format!("{}: {}", m.title, m.detail));
    texts.collect::<Vec<_>>().join("\n")
}

/// The dates of the examples: `birth` gives how Saga shows the birth of a person dated so in a file, and whether it is a date for Saga.
pub(crate) fn check_dates(examples: &Table, birth: impl Fn(&str) -> (String, bool)) {
    for (kind, is_date) in [("date", true), ("text", false)] {
        let rules = tables(examples, kind);
        assert!(!rules.is_empty(), "{kind} is empty");
        for rule in rules {
            for example in tables(&rule, "examples") {
                assert_eq!(example.len(), 2, "file and shown: {example}");
                let found = birth(texts(&example, "file")[0]);
                let expected = (texts(&example, "shown")[0].to_owned(), is_date);
                assert_eq!(found, expected, "{}: {example}", rule["name"]);
            }
        }
    }
}

/// The birth of the only person of the tree who has one.
pub(crate) fn only_birth(db: &DbGeneric) -> (String, bool) {
    let mut events = db.iter_events().map(Result::unwrap);
    let event = events.next().expect("a birth");
    assert!(events.next().is_none());
    let people = by_number(db);
    let births = people
        .keys()
        .flat_map(|id| texts(table(&people, id), "birth"));
    let births: Vec<&str> = births.collect();
    assert_eq!(births.len(), 1);
    (births[0].to_owned(), event.date.is_valid())
}

/// What the tree says of everyone against what the example expects: nothing, or what is found, in the words of the example.
pub(crate) fn unexpected(example: &Table, db: &DbGeneric) -> Option<String> {
    let found = by_number(db);
    if Some(&found) == example.get("people").and_then(Value::as_table) {
        return None;
    }
    let lines = found.iter().map(|(id, about)| format!("{id} = {about}\n"));
    let lines: String = lines.collect();
    Some(format!("## {}\n[example.people]\n{lines}", example["name"]))
}

/// The files in which Saga finds nobody, and says nothing of it.
pub(crate) fn check_nobody(examples: &Table, dir: &TempDir, name: &str) {
    for example in tables(examples, "nobody") {
        for content in texts(&example, "files") {
            let mut db = DbGeneric::new();
            let result = import(dir, &mut db, name, content.as_bytes());
            assert!(result.is_ok(), "{content}");
            assert_eq!(said(&result), "", "{content}");
            assert_eq!(db.get_number_of_people(), 0, "{content}");
        }
    }
}
