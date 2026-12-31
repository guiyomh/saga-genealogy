//! What a file says is private, and the records of the same number, for what the examples of `docs/specs/examples/gedcom-import.toml` do not show. The specification is `docs/specs/import-gedcom.md`.

use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_gedcom::exportgedcom::export_data;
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

fn export(name: &str, db: &DbGeneric) -> String {
    let file = std::env::temp_dir().join(format!("saga-{name}-out-{}.ged", std::process::id()));
    assert!(export_data(db, &file.to_string_lossy()).ok);
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    text
}

/// The records of an exported file, without its header and its submitter.
fn records(text: &str) -> &str {
    let start = text.find("0 @").unwrap();
    text[start..].trim_end().strip_suffix("0 TRLR").unwrap()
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

/// A private nickname kept apart from the name is not written in the name, which anyone may read, and comes back private.
#[test]
fn a_private_nickname_is_not_said_by_the_name() {
    let lines = "0 @I1@ INDI\n1 NAME A /B/\n1 FACT Lili\n2 TYPE Nickname\n2 _PRIV Y\n";
    let (db, _) = import("nick", lines);
    let person = db.iter_people().next().unwrap().unwrap();
    assert!(person.attribute_list.len() == 1 && person.attribute_list[0].private);
    let text = export("nick", &db);
    assert!(!text.contains("NICK Lili"), "{text}");
    assert!(
        text.contains("1 FACT Lili") && text.contains("2 _PRIV Y"),
        "{text}"
    );
}

/// `_PRIV Y` after a married name or a nickname, under one name: they are private with it, and the names of another line are not.
#[test]
fn the_names_of_a_private_name_are_private() {
    let lines = "0 @I1@ INDI\n1 NAME Alice /Birth/\n2 _MARNM Married\n2 _MARNM Alice Other\n2 _AKA Lili\n2 _PRIV Y\n1 NAME Alicia /Public/\n";
    let (db, _) = import("names", lines);
    let person = db.iter_people().next().unwrap().unwrap();
    assert!(person.primary_name.private);
    let marks: Vec<bool> = person.alternate_names.iter().map(|n| n.private).collect();
    assert_eq!(marks, [true, true, false]);
    assert!(person.attribute_list.iter().all(|a| a.private));
    assert_eq!(person.attribute_list.len(), 1);
}

/// The same address, public under one residence and confidential under the other: two places, and the note of the second is on the private one.
#[test]
fn a_private_address_does_not_go_with_a_public_one() {
    for mark in [
        "2 RESN confidential\n2 ADDR 12 Example Road\n",
        "2 ADDR 12 Example Road\n3 _PRIV Y\n",
    ] {
        let public = "0 @I1@ INDI\n1 NAME A /B/\n1 RESI\n2 ADDR 12 Example Road\n";
        let private = format!("0 @I2@ INDI\n1 NAME C /D/\n1 RESI\n{mark}3 NOTE A secret\n");
        for lines in [format!("{public}{private}"), format!("{private}{public}")] {
            let (db, report) = import("address", &lines);
            let mut places: Vec<(bool, usize)> = db
                .iter_places()
                .map(|p| p.unwrap())
                .map(|p| (p.private, p.note_list.len()))
                .collect();
            places.sort_unstable();
            assert_eq!(places, [(false, 0), (true, 1)], "{lines}{report}");
        }
    }
}

/// A witness of the marriage named under it, and as private on their own record: one link, which is private.
#[test]
fn a_witness_named_twice_is_private_once_marked() {
    let lines = "0 @I1@ INDI\n1 NAME A /B/\n0 @I2@ INDI\n1 NAME W /X/\n1 ASSO @F1@\n2 TYPE FAM\n2 RELA witness\n2 _PRIV Y\n0 @F1@ FAM\n1 HUSB @I1@\n1 MARR\n2 DATE 1880\n2 ASSO @I2@\n3 TYPE INDI\n3 RELA witness\n";
    let (db, _) = import("witness", lines);
    let witness = db.get_person_from_saga_id("I2").unwrap();
    let witness = witness.or_else(|| db.get_person_from_saga_id("I0002").unwrap());
    let witness = witness.expect("the witness");
    let marks: Vec<bool> = witness.event_ref_list.iter().map(|r| r.private).collect();
    assert_eq!(marks, [true]);
}

/// A nickname anyone may read, beside a name that is private: it is not hidden with the name.
#[test]
fn a_public_nickname_is_not_hidden_with_a_private_name() {
    let lines = "0 @I1@ INDI\n1 NAME A /B/\n2 _PRIV Y\n1 FACT Lili\n2 TYPE Nickname\n";
    let (db, _) = import("public-nick", lines);
    let text = export("public-nick", &db);
    let (db, _) = import("public-nick-back", records(&text));
    let person = db.iter_people().next().unwrap().unwrap();
    assert!(person.primary_name.private && person.primary_name.nick.is_empty());
    let nicknames: Vec<(&str, bool)> = person
        .attribute_list
        .iter()
        .map(|a| (a.value.as_str(), a.private))
        .collect();
    assert_eq!(nicknames, [("Lili", false)], "{text}");
}

/// The same place name, public under one event and private under the other: two places, whatever comes first.
#[test]
fn a_private_place_does_not_hide_a_public_one() {
    let public = "0 @I1@ INDI\n1 NAME A /B/\n1 BIRT\n2 PLAC Town\n";
    let private = "0 @I2@ INDI\n1 NAME C /D/\n1 BIRT\n2 PLAC Town\n3 _PRIV Y\n";
    for lines in [format!("{public}{private}"), format!("{private}{public}")] {
        let (db, report) = import("place", &lines);
        let mut places: Vec<bool> = db.iter_places().map(|p| p.unwrap().private).collect();
        places.sort_unstable();
        assert_eq!(places, [false, true], "{lines}{report}");
    }
}

/// The telephone number of a private address of a repository, with or without the address itself, stays with it.
#[test]
fn a_private_telephone_does_not_go_to_a_public_address() {
    for (lines, street) in [
        ("1 ADDR 2 Secret Road\n", "2 Secret Road"),
        ("1 ADDR\n", ""),
    ] {
        let lines = format!(
            "0 @R1@ REPO\n1 NAME Archives\n1 ADDR 1 Public Road\n{lines}2 _PRIV Y\n1 PHON 0102\n"
        );
        let (db, _) = import("phone", &lines);
        let text = export("phone", &db);
        let (back, report) = import("phone-back", records(&text));
        for db in [&db, &back] {
            let repo = db.iter_repositories().next().unwrap().unwrap();
            let addresses: Vec<(&str, &str, bool)> = repo
                .address_list
                .iter()
                .map(|a| (a.street.as_str(), a.phone.as_str(), a.private))
                .collect();
            let expected = [("1 Public Road", "", false), (street, "0102", true)];
            assert_eq!(addresses, expected, "{text}{report}");
        }
    }
}
