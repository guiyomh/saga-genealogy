//! What the import of a GeneWeb file writes in a tree: the examples of `docs/specs/examples/geneweb-import.toml`, which the user reads. The specification is `docs/specs/import-geneweb.md`.

mod common;

use common::TempDir;
use common::imported::{check_dates, import, only_birth, said, unexpected};
use common::invented::{stored, tables, texts, unused};
use saga_calc::alive::{probably_alive, today};
use saga_db::DbGeneric;
use toml::Table;

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/geneweb-import.toml");
const FILE: &str = "import.gw";

fn examples() -> Table {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 4, "date, text, example and refused");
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
            let known = [
                "name", "geneweb", "latin1", "already", "people", "unused", "report",
            ];
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let mut db = DbGeneric::new();
        let mut report = String::new();
        for key in ["already", "geneweb", "latin1"] {
            for lines in texts(&example, key) {
                let file = match key {
                    "latin1" => lines.chars().map(|c| u8::try_from(c).unwrap()).collect(),
                    _ => lines.as_bytes().to_vec(),
                };
                let result = import(&dir, &mut db, FILE, &file);
                assert!(result.is_ok(), "{}", example["name"]);
                report.push_str(&said(&result));
            }
        }
        let report: Vec<&str> = report.lines().collect();
        if report != texts(&example, "report") {
            wrong.push(format!("## {}\nreport = {report:?}", example["name"]));
        }
        let unused = unused(&db);
        if unused != texts(&example, "unused") {
            wrong.push(format!("## {}\nunused = {unused:?}", example["name"]));
        }
        wrong.extend(unexpected(&example, &db));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_file_that_is_refused_changes_nothing() {
    let dir = TempDir::new("geneweb-refused");
    for example in tables(&examples(), "refused") {
        for content in texts(&example, "files") {
            let mut db = DbGeneric::new();
            let before = "fam Martin Jean + Durand Rose\n";
            import(&dir, &mut db, FILE, before.as_bytes()).unwrap();
            let before_it = stored(&db);
            let result = import(&dir, &mut db, FILE, content.as_bytes());
            assert!(result.is_err(), "{content}");
            let says = texts(&example, "says")[0];
            assert!(said(&result).contains(says), "{}", said(&result));
            assert_eq!(stored(&db), before_it, "{content}");
        }
    }
}

/// The export and the shared tree hide the living: someone born in 1950 whom the file says dead, whenever it was, is not one of them.
#[test]
fn someone_dead_at_an_unknown_date_is_not_living() {
    let dir = TempDir::new("geneweb-living");
    for (said, living) in [
        ("1950", true),
        ("1950 ?", true),
        ("1950 0", false),
        ("1950 od", false),
    ] {
        let mut db = DbGeneric::new();
        let file = format!("fam Martin Jean {said} + ? ?\n");
        import(&dir, &mut db, FILE, file.as_bytes()).unwrap();
        let people = db.iter_people().map(Result::unwrap);
        let jean = people
            .into_iter()
            .find(|p| p.primary_name.first_name == "Jean");
        // The clock, which the day before a death without a date is counted from.
        let today = today();
        let alive = probably_alive(&jean.unwrap(), &db, Some(&today), 0, None, None, None);
        assert_eq!(alive.unwrap().alive, living, "{said}");
    }
}
