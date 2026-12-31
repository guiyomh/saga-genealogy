//! What a file says is private, and the records of the same number, for what the examples of `docs/specs/examples/gedcom-import.toml` do not show. The specification is `docs/specs/import-gedcom.md`.

use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_gedcom::importgedcom::{GedcomOptions, import_data_with};

fn import(name: &str, lines: &str) -> (DbGeneric, String) {
    let file = std::env::temp_dir().join(format!("saga-{name}-{}.ged", std::process::id()));
    let head = "0 HEAD\n1 SOUR Test\n1 GEDC\n2 VERS 5.5.1\n2 FORM LINEAGE-LINKED\n1 CHAR UTF-8\n";
    std::fs::write(&file, format!("{head}{lines}0 TRLR\n")).unwrap();
    let mut db = DbGeneric::new();
    let outcome = import_data_with(&mut db, &file.to_string_lossy(), GedcomOptions::default());
    std::fs::remove_file(&file).unwrap();
    (db, outcome.report.expect("a report").errors)
}

#[test]
fn a_private_reference_number_stays_private() {
    let lines = "0 @I1@ INDI\n1 NAME A /B/\n1 REFN 1\n2 TYPE kind\n2 _PRIV Y\n1 REFN 2\n0 @F1@ FAM\n1 HUSB @I1@\n1 REFN 3\n2 _PRIV Y\n1 REFN 4\n";
    let (db, _) = import("refn", lines);
    let person = db.iter_people().next().unwrap().unwrap();
    let family = db.iter_families().next().unwrap().unwrap();
    let marks = |list: &[saga_model::attribute::Attribute]| -> Vec<bool> {
        list.iter().map(|a| a.private).collect()
    };
    assert_eq!(marks(&person.attribute_list), [true, false]);
    assert_eq!(marks(&family.attribute_list), [true, false]);
    assert!(!person.private && !family.private);
}

#[test]
fn a_mark_that_says_no_is_not_private() {
    let lines = "0 @I1@ INDI\n1 NAME A /B/\n1 BIRT\n2 DATE 1880\n2 _PRIV N\n1 DEAT\n2 DATE 1950\n2 _PRIV Y\n1 RESN locked\n";
    let (db, _) = import("no", lines);
    let private: Vec<bool> = db.iter_events().map(|e| e.unwrap().private).collect();
    assert_eq!(private.iter().filter(|p| **p).count(), 1);
    assert!(!db.iter_people().next().unwrap().unwrap().private);
}

#[test]
fn records_of_the_same_number_are_all_kept() {
    let lines = "0 @I1@ INDI\n1 NAME A /B/\n0 @I1@ INDI\n1 NAME C /D/\n0 @I1 (2)@ INDI\n1 NAME E /F/\n0 @F1@ FAM\n1 HUSB @I1@\n0 @F1@ FAM\n1 WIFE @I1@\n0 @S1@ SOUR\n1 TITL One\n0 @S1@ SOUR\n1 TITL Two\n0 @N1@ NOTE One\n0 @N1@ NOTE Two\n0 @R1@ REPO\n1 NAME One\n0 @R1@ REPO\n1 NAME Two\n0 @O1@ OBJE\n1 FILE one.jpg\n0 @O1@ OBJE\n1 FILE two.jpg\n";
    let (db, report) = import("twice", lines);
    let names: Vec<String> = db
        .iter_people()
        .map(|p| p.unwrap().primary_name.first_name)
        .collect();
    assert_eq!(names.len(), 3, "{names:?}");
    for name in ["A", "C", "E"] {
        assert!(names.iter().any(|n| n == name), "{names:?}");
    }
    for key in [
        ObjKey::Family,
        ObjKey::Source,
        ObjKey::Repository,
        ObjKey::Media,
    ] {
        assert_eq!(db.get_number_of(key), 2, "{key:?}");
    }
    let notes: Vec<String> = db.iter_notes().map(|n| n.unwrap().get()).collect();
    for note in ["One", "Two"] {
        assert!(notes.iter().any(|n| n == note), "{notes:?}");
    }
    assert_eq!(report.matches("used twice").count(), 6, "{report}");
}
