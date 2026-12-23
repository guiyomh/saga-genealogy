//! The witnesses Gramps drops and Saga keeps (`saga_gedcom::libgedcom::witnesses`), on a synthetic file written as Geneanet writes them: `ASSO` under an event, and `ASSO` with `TYPE FAM` in the witness's record.

use std::path::PathBuf;

use saga_db::{DbGeneric, id};
use saga_gedcom::exportgedcom::export_data_with;
use saga_gedcom::importgedcom::{GedcomOptions, ImportOutcome, import_data_with};
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::grampstype::GrampsType;
use saga_model::person::Person;
use saga_model::refbase::RefBase;

fn import(options: GedcomOptions) -> (DbGeneric, ImportOutcome) {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/witnesses/witnesses.ged");
    import_file(&file, options)
}

fn import_file(file: &std::path::Path, options: GedcomOptions) -> (DbGeneric, ImportOutcome) {
    id::set_det_id(true);
    let mut db = DbGeneric::new();
    let outcome = import_data_with(&mut db, &file.to_string_lossy(), options);
    assert!(
        outcome.info.is_some(),
        "import failed: {:?}",
        outcome.notify_error
    );
    (db, outcome)
}

fn person(db: &DbGeneric, first_name: &str) -> Person {
    db.iter_people()
        .map(|p| p.expect("person"))
        .find(|p| p.get_primary_name().get_first_name() == first_name)
        .unwrap_or_else(|| panic!("no person {first_name}"))
}

/// The non-primary references of a person: (event type, role), in order.
fn witness_of(db: &DbGeneric, person: &Person) -> Vec<(String, String)> {
    person
        .event_ref_list
        .iter()
        .filter(|r| r.get_role().value() != EventRoleType::PRIMARY)
        .map(|r| {
            let handle = r.get_reference_handle().expect("event handle");
            let event = db.get_event_from_handle(handle).expect("event");
            (event.get_type().xml_str(), r.get_role().string())
        })
        .collect()
}

fn pair(event: i32, role: &str) -> (String, String) {
    (EventType::from_value(event).xml_str(), role.to_owned())
}

#[test]
fn witnesses_are_kept() {
    let (db, outcome) = import(GedcomOptions::default());
    // A witness of the birth (ASSO under BIRT) and of the marriage (ASSO under MARR, with a custom role): the ASSO with TYPE FAM says the same from the witness's record, and adds nothing.
    let gamma = person(&db, "Gamma");
    assert_eq!(
        witness_of(&db, &gamma),
        [
            pair(EventType::BIRTH, "Witness"),
            pair(EventType::MARRIAGE, "Best man")
        ]
    );
    // A custom role, read before the witness's record; a marriage witness known only from ASSO with TYPE FAM, given the marriage and not the engagement before it.
    let delta = person(&db, "Delta");
    assert_eq!(
        witness_of(&db, &delta),
        [
            pair(EventType::BIRTH, "Godfather"),
            pair(EventType::MARRIAGE, "Witness")
        ]
    );
    // No "Unknown" person for the families named by ASSO.
    assert_eq!(db.get_number_of_people(), 4);
    let errors = outcome.report.expect("report").errors;
    assert!(!errors.contains("not supported"), "{errors}");
    // F2 has no event: its witness cannot be kept, and the report says so.
    assert!(
        errors.contains("Witness of a family without event, not kept"),
        "{errors}"
    );
}

#[test]
fn gramps_mode_drops_witnesses() {
    let (db, outcome) = import(GedcomOptions::gramps());
    for name in ["Gamma", "Delta"] {
        assert!(witness_of(&db, &person(&db, name)).is_empty());
    }
    // Gramps reads @F1@ and @F2@ as people, and creates them as "Unknown".
    assert_eq!(db.get_number_of_people(), 6);
    let errors = outcome.report.expect("report").errors;
    assert!(
        errors.contains("Tag recognized but not supported"),
        "{errors}"
    );
}

/// The database exported to a temporary file, and that file's text.
fn export(db: &DbGeneric, options: GedcomOptions, name: &str) -> (PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("saga-witnesses-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let target = dir.join("export.ged");
    let outcome = export_data_with(db, &target.to_string_lossy(), options);
    assert!(outcome.ok, "{:?}", outcome.errors);
    let text = std::fs::read_to_string(&target).expect("export");
    (target, text)
}

#[test]
fn witnesses_survive_export_and_import() {
    let (db, _) = import(GedcomOptions::default());
    let (target, text) = export(&db, GedcomOptions::default(), "saga");
    assert!(text.contains("2 ASSO @"), "{text}");
    assert!(text.contains("3 RELA Godfather"), "{text}");
    let (again, outcome) = import_file(&target, GedcomOptions::default());
    let _ = std::fs::remove_dir_all(target.parent().expect("dir"));
    for name in ["Gamma", "Delta"] {
        assert_eq!(
            witness_of(&again, &person(&again, name)),
            witness_of(&db, &person(&db, name)),
            "{name}"
        );
    }
    let errors = outcome.report.expect("report").errors;
    assert!(!errors.contains("not supported"), "{errors}");
}

#[test]
fn gramps_mode_writes_no_witness() {
    let (db, _) = import(GedcomOptions::default());
    let (target, text) = export(&db, GedcomOptions::gramps(), "gramps");
    let _ = std::fs::remove_dir_all(target.parent().expect("dir"));
    assert!(!text.contains("ASSO"), "{text}");
}

/// A Saga export says so in its header; as Gramps, it names Gramps (`port/notes.md`, M9).
#[test]
fn the_header_names_saga() {
    let (db, _) = import(GedcomOptions::default());
    let version = env!("CARGO_PKG_VERSION");
    for (options, name, expected) in [
        (
            GedcomOptions::default(),
            "header-saga",
            format!("1 SOUR Saga\n2 VERS {version}\n2 NAME Saga\n"),
        ),
        (
            GedcomOptions::gramps(),
            "header-gramps",
            "1 SOUR Gramps\n2 VERS 6.0.8\n2 NAME Gramps\n".to_owned(),
        ),
    ] {
        let (target, text) = export(&db, options, name);
        let _ = std::fs::remove_dir_all(target.parent().expect("dir"));
        assert!(text.contains(&expected), "{text}");
    }
}
