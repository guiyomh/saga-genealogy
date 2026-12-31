//! What the import of a Gramps file writes in a tree: the examples of `docs/specs/examples/gramps-import.toml`, which the user reads. The specification is `docs/specs/import-gramps.md`.

mod common;

use common::TempDir;
use common::imported::{
    by_number, check_dates, check_nobody, import, only_birth, said, unexpected,
};
use common::invented::{tables, texts, unused};
use saga_db::DbGeneric;
use toml::Table;

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/gramps-import.toml");
const FILE: &str = "import.gramps";

fn examples() -> Table {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 5, "date, text, example, refused and nobody");
    file
}

/// The records with a header and an end around them.
fn whole(records: &str) -> String {
    let database = r#"<database xmlns="http://gramps-project.org/xml/1.7.2/">"#;
    let header = r#"<header><created date="2026-12-31" version="6.0.8"/></header>"#;
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{database}\n{header}\n{records}</database>\n"
    )
}

/// Jean Martin, with these events before the people and these lines about him.
fn jean(events: &str, about: &str) -> String {
    let name = "<gender>M</gender><name><first>Jean</first><surname>Martin</surname></name>";
    let person = format!(r#"<person handle="_i1" id="I0001">{name}{about}</person>"#);
    whole(&format!("{events}<people>\n{person}\n</people>\n"))
}

#[test]
fn each_date_is_read_as_expected() {
    let dir = TempDir::new("gramps-dates");
    check_dates(&examples(), |date| {
        let mut db = DbGeneric::new();
        let birth = format!(r#"<event handle="_e1" id="E1"><type>Birth</type>{date}</event>"#);
        let events = format!("<events>{birth}</events>\n");
        let file = jean(&events, r#"<eventref hlink="_e1" role="Primary"/>"#);
        let result = import(&dir, &mut db, FILE, file.as_bytes());
        assert_eq!(said(&result), "", "{date}");
        only_birth(&db)
    });
}

#[test]
fn each_file_gives_the_people_expected() {
    let dir = TempDir::new("gramps-people");
    let mut wrong = Vec::new();
    for example in tables(&examples(), "example") {
        let name = &example["name"];
        for key in example.keys() {
            let known = ["name", "gramps", "already", "report", "home", "people"];
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let mut db = DbGeneric::new();
        for records in texts(&example, "already") {
            import(&dir, &mut db, FILE, whole(records).as_bytes()).unwrap();
        }
        let file = whole(texts(&example, "gramps")[0]);
        let result = import(&dir, &mut db, FILE, file.as_bytes());
        assert!(result.is_ok(), "{name}");
        let (said, report) = (said(&result), texts(&example, "report"));
        assert_eq!(said.is_empty(), report.is_empty(), "{name}: {said}");
        for expected in report {
            assert!(said.contains(expected), "{name}: {said}");
        }
        let home = db.get_default_person().unwrap();
        let home = home.and_then(|person| person.saga_id);
        let home: Vec<&str> = home.as_deref().into_iter().collect();
        assert_eq!(home, texts(&example, "home"), "{name}");
        assert_eq!(unused(&db), Vec::<String>::new(), "{name}");
        wrong.extend(unexpected(&example, &db));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_file_that_is_refused_changes_nothing() {
    let dir = TempDir::new("gramps-refused");
    let read = jean("", "");
    for example in tables(&examples(), "refused") {
        let name = &example["name"];
        let mut db = DbGeneric::new();
        import(&dir, &mut db, FILE, read.as_bytes()).unwrap();
        let people = by_number(&db);
        assert_eq!(people.len(), 1);
        let file = match (&*texts(&example, "cut_at"), &*texts(&example, "replace")) {
            ([at], []) => read[..read.find(at).expect("a place to cut")].to_owned(),
            ([], [from, to]) => read.replace(from, to),
            _ => panic!("{name}: cut_at or replace"),
        };
        assert_ne!(file, read, "{name}");
        let result = import(&dir, &mut db, FILE, file.as_bytes());
        assert!(result.is_err(), "{name}");
        let says = texts(&example, "says")[0];
        assert!(said(&result).contains(says), "{name}: {}", said(&result));
        assert_eq!(by_number(&db), people, "{name}");
    }
}

#[test]
fn a_file_that_says_nobody_is_taken_without_a_word() {
    check_nobody(&examples(), &TempDir::new("gramps-nobody"), FILE);
}

/// Known, left as it is (`docs/specs/import-gramps.md`): Gramps writes no such file, but another program may.
#[test]
fn two_people_of_one_number_or_of_one_handle() {
    let dir = TempDir::new("gramps-twice");
    let person = |handle: &str, id: &str, name: &str| {
        let name = format!("<name><first>{name}</first><surname>Martin</surname></name>");
        format!(r#"<person handle="{handle}" id="{id}"><gender>M</gender>{name}</person>"#)
    };
    let read = |second: String| {
        let people = [person("_i1", "I0001", "Jean"), second].concat();
        let file = whole(&format!("<people>{people}</people>\n"));
        let mut db = DbGeneric::new();
        let result = import(&dir, &mut db, FILE, file.as_bytes());
        assert_eq!(said(&result), "");
        let about = |p: saga_model::person::Person| {
            let name = p.primary_name.get_first_name().to_owned();
            format!("{} {name}", p.saga_id.unwrap())
        };
        let mut people: Vec<String> = db.iter_people().map(|p| about(p.unwrap())).collect();
        people.sort();
        people
    };
    // Both are kept, under the same number.
    let found = read(person("_i2", "I0001", "Paul"));
    assert_eq!(found, ["I0001 Jean", "I0001 Paul"]);
    // The first is lost.
    assert_eq!(read(person("_i1", "I0002", "Paul")), ["I0002 Paul"]);
}
