//! What the import of a GeneWeb file writes in a tree: the examples of `docs/specs/examples/geneweb-import.toml`, which the user reads. The specification is `docs/specs/import-geneweb.md`.

mod common;

use common::TempDir;
use common::imported::{
    by_number, check_dates, check_nobody, import, only_birth, said, unexpected,
};
use common::invented::{tables, texts, unused};
use saga_db::DbGeneric;
use toml::Table;

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/geneweb-import.toml");
const FILE: &str = "import.gw";

fn examples() -> Table {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 5, "date, text, example, refused and nobody");
    file
}

#[test]
fn each_date_is_read_as_expected() {
    let dir = TempDir::new("geneweb-dates");
    check_dates(&examples(), |date| {
        let mut db = DbGeneric::new();
        let lines = format!("fam Martin Jean {date} + Durand Rose\n");
        let result = import(&dir, &mut db, FILE, lines.as_bytes());
        assert_eq!(said(&result), "", "{date}");
        only_birth(&db)
    });
}

#[test]
fn each_file_gives_the_people_expected() {
    let dir = TempDir::new("geneweb-people");
    let mut wrong = Vec::new();
    for example in tables(&examples(), "example") {
        for key in example.keys() {
            let known = ["name", "geneweb", "already", "people", "unused"];
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let mut db = DbGeneric::new();
        for key in ["already", "geneweb"] {
            for lines in texts(&example, key) {
                let result = import(&dir, &mut db, FILE, lines.as_bytes());
                assert!(result.is_ok(), "{}", example["name"]);
                assert_eq!(said(&result), "", "{}", example["name"]);
            }
        }
        // The note on the whole tree is linked to nobody, whatever the example.
        let mut lost = unused(&db);
        lost.retain(|label| label != "note About this tree");
        assert_eq!(lost, texts(&example, "unused"), "{}", example["name"]);
        wrong.extend(unexpected(&example, &db));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_file_that_is_refused_changes_nothing() {
    let dir = TempDir::new("geneweb-refused");
    for example in tables(&examples(), "refused") {
        let mut db = DbGeneric::new();
        let before = "fam Martin Jean + Durand Rose\n";
        import(&dir, &mut db, FILE, before.as_bytes()).unwrap();
        let people = by_number(&db);
        let text = texts(&example, "latin1")[0].chars();
        let latin1: Vec<u8> = text.map(|c| u8::try_from(c).unwrap()).collect();
        let result = import(&dir, &mut db, FILE, &latin1);
        assert!(result.is_err(), "{}", example["name"]);
        let says = texts(&example, "says")[0];
        assert!(said(&result).contains(says), "{}", said(&result));
        assert_eq!(by_number(&db), people, "{}", example["name"]);
    }
}

#[test]
fn a_file_that_says_nobody_is_taken_without_a_word() {
    check_nobody(&examples(), &TempDir::new("geneweb-nobody"), FILE);
}
