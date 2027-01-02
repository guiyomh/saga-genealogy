//! What a GEDCOM file says of a tree where every field has a value, whether it follows the standard, and what comes back from it. The specification is `docs/specs/exporter.md`.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use common::standard551::deviations;
use common::{TempDir, example_db, standard70};
use saga_calc::records::{Act, is_record};
use saga_db::DbGeneric;
use saga_db::dbconst::{ALL_KEYS, ObjKey};
use saga_db::txn::DbTxn;
use saga_db::user::NoUser;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::refbase::RefBase;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::srcmediatype::SourceMediaType;
use saga_usecases::exchange::{
    ExportChoice, ExportFormat, GedcomVersion, ImportReport, Message, export_tree, import_file,
};
use saga_usecases::records::mark_record;
use serde_json::Value;

/// The tree of `data/every-field.gramps`.
fn every_field() -> DbGeneric {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/every-field.gramps");
    let mut db = DbGeneric::new();
    import_file(&mut db, &file, None, Box::new(NoUser)).unwrap();
    db
}

/// The GEDCOM file written for the tree.
fn written(dir: &TempDir, db: &DbGeneric, with_private: bool) -> String {
    written_in(GedcomVersion::V551, dir, db, with_private)
}

fn written_in(version: GedcomVersion, dir: &TempDir, db: &DbGeneric, with_private: bool) -> String {
    let choice = ExportChoice {
        version,
        format: ExportFormat::Gedcom,
        hide_living: false,
        private: !with_private,
        ..ExportChoice::default()
    };
    let report = export_tree(db, &dir.file("written"), &choice, &mut NoUser).unwrap();
    std::fs::read_to_string(report.path).unwrap()
}

/// The tree of a GEDCOM file, and what its import reports.
fn read(dir: &TempDir, text: &str) -> (DbGeneric, ImportReport) {
    let path = dir.file("read.ged");
    std::fs::write(&path, text).unwrap();
    let mut db = DbGeneric::new();
    let report = import_file(&mut db, &path, None, Box::new(NoUser)).unwrap();
    (db, report)
}

/// How a record is called in the others: what it says, since its number may change.
fn label(record: &Value) -> String {
    let text = |path: &str| {
        record
            .pointer(path)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let class = text("/_class");
    let name = match class.as_str() {
        "Person" => text("/primary_name/first_name"),
        "Event" => format!(
            "{} {} {}",
            record["type"]["value"],
            text("/type/string"),
            text("/description")
        ),
        "Citation" => text("/page"),
        "Source" | "Place" => text("/title"),
        "Media" => text("/desc"),
        "Note" => text("/text/string"),
        _ => text("/name"),
    };
    format!("{class} {}", name.lines().next().unwrap_or_default())
}

/// Each thing that the records say, and how many times: a value, or a whole attribute, name or link with what is in it. A citation counts once, since GEDCOM writes it wherever it is cited.
fn facts(db: &DbGeneric) -> BTreeMap<String, usize> {
    let rows = |key: ObjKey| db.iter_raw_data(key).map(|row| row.unwrap());
    let labels: BTreeMap<String, String> = ALL_KEYS
        .into_iter()
        .flat_map(|key| {
            rows(key)
                .map(|(handle, record)| (handle, label(&record)))
                .collect::<Vec<_>>()
        })
        .collect();
    let mut facts = BTreeMap::new();
    for key in ALL_KEYS {
        for (_, mut record) in rows(key) {
            let who = label(&record);
            name_links(&mut record, &labels);
            forget_date_texts(&mut record);
            let Value::Object(mut fields) = record else {
                panic!()
            };
            if let Some(Value::Object(name)) = fields.remove("primary_name") {
                fields.extend(
                    name.into_iter()
                        .map(|(part, value)| (format!("name.{part}"), value)),
                );
            }
            for (field, value) in fields {
                if ["handle", "change", "saga_id", "_class", "gramps_id"].contains(&field.as_str())
                    || is_nothing(&value)
                {
                    continue;
                }
                let values = match value {
                    Value::Array(list) => list,
                    value => vec![value],
                };
                for value in values {
                    let count: &mut usize = facts
                        .entry(format!("{who}: {field} {}", said(&value)))
                        .or_default();
                    *count = if key == ObjKey::Citation {
                        1
                    } else {
                        *count + 1
                    };
                }
            }
        }
    }
    facts
}

fn name_links(value: &mut Value, labels: &BTreeMap<String, String>) {
    match value {
        Value::String(text) => {
            if let Some(label) = labels.get(text) {
                *text = format!("<{label}>");
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|v| name_links(v, labels)),
        Value::Object(map) => map.values_mut().for_each(|v| name_links(v, labels)),
        _ => {}
    }
}

/// A date that is understood keeps the words of the file too.
fn forget_date_texts(value: &mut Value) {
    match value {
        Value::Array(list) => list.iter_mut().for_each(forget_date_texts),
        Value::Object(map) => {
            if map.get("sortval").is_some_and(|sort| *sort != 0) {
                map.remove("text");
            }
            map.values_mut().for_each(forget_date_texts);
        }
        _ => {}
    }
}

fn is_nothing(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => true,
        Value::String(text) => text.is_empty(),
        Value::Array(list) => list.iter().all(is_nothing),
        Value::Object(map) => map.iter().all(|(k, v)| k == "_class" || is_nothing(v)),
        Value::Number(_) | Value::Bool(true) => false,
    }
}

/// A value in a few words: without the fields that say nothing.
fn said(value: &Value) -> String {
    match value {
        Value::Array(list) => list.iter().map(said).collect::<Vec<_>>().join(" "),
        Value::Object(map) => {
            let fields = map.iter().filter(|(k, v)| *k != "_class" && !is_nothing(v));
            let fields: Vec<String> = fields.map(|(k, v)| format!("{k}={}", said(v))).collect();
            format!("({})", fields.join(", "))
        }
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// What is in `before` and not in `after`.
fn missing(before: &BTreeMap<String, usize>, after: &BTreeMap<String, usize>) -> Vec<String> {
    let less = before
        .iter()
        .filter(|(fact, n)| after.get(*fact).unwrap_or(&0) < n);
    less.map(|(fact, _)| fact.clone()).collect()
}

#[test]
fn every_line_follows_the_standard() {
    let dir = TempDir::new("gedcom-standard");
    for db in [every_field(), example_db()] {
        let wrong = deviations(&written(&dir, &db, true));
        assert!(
            wrong.is_empty(),
            "{} lines\n{}",
            wrong.len(),
            wrong[..wrong.len().min(60)].join("\n")
        );
    }
}

#[test]
fn every_line_follows_the_standard_in_seven() {
    let dir = TempDir::new("gedcom-standard-seven");
    for (name, db) in [("every", every_field()), ("example", example_db())] {
        let text = written_in(GedcomVersion::V70, &dir, &db, true);
        if let Ok(folder) = std::env::var("SAGA_KEEP_GEDCOM") {
            std::fs::write(format!("{folder}/{name}.ged"), &text).unwrap();
        }
        // Each word of Saga has its heading in the page that the header names.
        let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/gedcom.md");
        let page = std::fs::read_to_string(page).unwrap();
        for line in text.lines().filter_map(|line| line.strip_prefix("2 TAG ")) {
            let (tag, address) = line.split_once(' ').unwrap();
            assert!(page.contains(&format!("\n## {tag}\n")), "{tag}");
            assert!(address.ends_with(&format!("docs/gedcom.md#{}", tag.to_lowercase())));
        }
        let wrong = standard70::deviations(&text);
        assert!(
            wrong.is_empty(),
            "{} lines\n{}",
            wrong.len(),
            wrong[..wrong.len().min(60)].join("\n")
        );
    }
}

#[test]
fn seven_loses_no_more() {
    let dir = TempDir::new("gedcom-back-seven");
    for db in [every_field(), example_db()] {
        let facts_of = |version| {
            let (back, report) = read(&dir, &written_in(version, &dir, &db, true));
            let said: Vec<String> = reported(&report).into_iter().map(str::to_owned).collect();
            let mut facts = facts(&back);
            // They have the lines of the file.
            facts.retain(|fact, _| !fact.starts_with("Note Records not imported"));
            (facts, said)
        };
        let (old, said_before) = facts_of(GedcomVersion::V551);
        let (new, said) = facts_of(GedcomVersion::V70);
        assert_eq!(missing(&old, &new), [""; 0], "lost in 7.0");
        assert_eq!(missing(&new, &old), [""; 0], "come in 7.0");
        assert_eq!(said, said_before);
    }
}

/// A file in 7.0 as other programs write it, with what 5.5.1 does not have.
const SEVEN: &str = "\u{FEFF}0 HEAD
1 GEDC
2 VERS 7.0.14
1 SCHMA
2 TAG _SKYPEID http://xmlns.com/foaf/0.1/skypeID
1 SOUR https://a.example/
1 LANG fr-FR
0 @I1@ INDI
1 NAME Jean /Martin/
2 TYPE OTHER
3 PHRASE name of the farm
1 SEX M
1 UID bbcc0025-34cb-4542-8cfb-45ba201c9c2c
1 EXID 123
2 TYPE https://other.example/tree
1 EXID 9876
2 TYPE https://gedcom.io/terms/v7/AFN
1 BIRT Y
2 DATE FROM JULIAN 5 MAR 1712 TO 1713
2 SDATE 1 JAN 1712
2 RESN CONFIDENTIAL, LOCKED
2 ASSO @I2@
3 ROLE GODP
2 ASSO @VOID@
3 PHRASE Mr Stockdale
3 ROLE OTHER
4 PHRASE Teacher
2 SOUR @S1@
3 PAGE p. 12
3 EVEN BIRT
4 PHRASE Birth registration
4 ROLE CHIL
1 DEAT
2 DATE
3 PHRASE Winter of the great frost
2 AGE
3 PHRASE Aged
1 NO MARR
2 DATE FROM 1700 TO 1730
1 SNOTE @N1@
1 NOTE Hello @@home and me@home.example
2 MIME text/plain
2 TRAN Bonjour
3 LANG fr
1 OBJE @O1@
2 CROP
3 TOP 10
3 LEFT 0
3 HEIGHT 10
3 WIDTH 30
3 _CAPTION the bride
1 FAMC @F1@
2 PEDI OTHER
3 PHRASE raised by
0 @I2@ INDI
1 NAME Marie //
0 @F1@ FAM
1 CHIL @I1@
1 CHIL @VOID@
2 PHRASE A child who died young
1 NO DIV
1 FACT 12
2 TYPE Goats
0 @N1@ SNOTE @@shared note
1 CONT second line
1 TRAN Note partagée
2 LANG fr
0 @S1@ SOUR
1 TITL Register
1 REPO @R1@
2 CALN Box
3 MEDI BOOK
0 @R1@ REPO
1 NAME Archives
0 @O1@ OBJE
1 FILE my%20image.png
2 FORM image/png
0 TRLR
";

#[test]
fn a_file_in_seven_of_another_program_is_read() {
    let dir = TempDir::new("gedcom-another-seven");
    // The start of a PNG image of 60 by 40 pixels.
    let mut image = b"\x89PNG\r\n\x1a\n\0\0\0\x0DIHDR\0\0\0\x3C\0\0\0\x28".to_vec();
    image.extend([0; 32]);
    std::fs::write(dir.file("my image.png"), image).unwrap();
    let (db, report) = read(&dir, SEVEN);
    let facts = facts(&db);
    for fact in [
        "Citation p. 12: attribute_list (type=(value=0, string=EVEN), value=BIRT (Birth registration))",
        "Event 12  : private true",
        "Family : attribute_list (type=(value=0, string=Goats), value=12)",
        "Family : child_ref_list (ref=<Person Jean>, frel=(value=7, string=raised by), mrel=(value=7, string=raised by))",
        "Note @shared note: text (string=@shared note\nsecond line)",
        "Note Bonjour: type (value=0, string=Translation)",
        "Note Note partagée: type (value=0, string=Translation)",
        "Person Jean: attribute_list (type=(value=0, string=AFN), value=9876)",
        "Person Jean: attribute_list (type=(value=0, string=_UID), value=bbcc0025-34cb-4542-8cfb-45ba201c9c2c)",
        "Person Jean: attribute_list (type=(value=0, string=https://other.example/tree), value=123)",
        "Person Jean: event_ref_list (attribute_list=(type=(value=10), value=Aged), ref=<Event 13  >, role=(value=1))",
        "Person Jean: name.type (value=0, string=name of the farm)",
        "Person Jean: note_list <Note @shared note>",
        "Person Jean: note_list <Note Hello @@home and me@home.example>",
        "Person Jean: note_list <Note Note partagée>",
        "Person Marie: event_ref_list (ref=<Event 12  >, role=(value=10))",
        "Source Register: reporef_list (ref=<Repository Archives>, call_number=Box, media_type=(value=2))",
    ] {
        assert!(facts.contains_key(fact), "{fact}\n{facts:#?}");
    }
    let person = db.iter_people().map(Result::unwrap);
    let frames: Vec<_> = person.flat_map(|p| p.media_list).map(|m| m.rect).collect();
    assert_eq!(frames, [Some([0, 25, 50, 50])]);
    let dates = db.iter_events().map(|event| event.unwrap().date.text);
    assert_eq!(
        dates.collect::<Vec<_>>(),
        [
            "from 5 MAR 1712 <julian> to 1713",
            "Winter of the great frost"
        ]
    );
    // Without the image, its frame cannot be placed.
    std::fs::remove_file(dir.file("my image.png")).unwrap();
    let (_, without) = read(&dir, SEVEN);
    let frame = |m: &Message| m.title.ends_with("Line    46: 2 CROP");
    assert!(without.messages.iter().any(frame), "{without:#?}");
    // What Saga has no place for is in a note, with its line in the file.
    let said = report.messages.iter().map(|message| {
        let (_, line) = message.title.rsplit_once(" Line ").unwrap();
        line.trim()
    });
    assert_eq!(
        said.collect::<Vec<_>>(),
        [
            "20: 2 SDATE 1 JAN 1712",
            "24: 2 ASSO @VOID@",
            "25: 3 PHRASE Mr Stockdale",
            "26: 3 ROLE OTHER",
            "27: 4 PHRASE Teacher",
            "38: 1 NO MARR",
            "39: 2 DATE 1700-00-00 - 1730-00-00",
            "44: 2 LANG fr",
            "51: 3 _CAPTION the bride",
            "59: 1 CHIL @VOID@",
            "60: 2 PHRASE A child who died young",
            "61: 1 NO DIV",
            "67: 1 LANG fr",
        ]
    );
}

#[test]
fn a_very_long_number_is_still_a_link_in_seven() {
    let dir = TempDir::new("gedcom-long-number");
    let mut db = example_db();
    let mut trans = db.transaction_begin("Long", true);
    let mut person = db.get_person_from_saga_id("I0044").unwrap().unwrap();
    let long = "I".repeat(71);
    person.saga_id = Some(long.clone());
    db.commit_person(&mut person, &mut trans, None);
    db.transaction_commit(&mut trans).unwrap();
    let text = written_in(GedcomVersion::V70, &dir, &db, true);
    assert!(text.contains(&format!(" @{long}@\n")), "no link");
    assert_eq!(standard70::deviations(&text), Vec::<String>::new());
}

#[test]
fn the_check_of_the_standard_knows_an_age() {
    let of = |age: &str| {
        let text = format!(
            "\u{FEFF}0 HEAD\n1 GEDC\n2 VERS 7.0\n0 @I1@ INDI\n1 DEAT\n2 AGE {age}\n0 TRLR\n"
        );
        standard70::deviations(&text).len()
    };
    for age in ["25y", "< 1y", "> 25y 3m"] {
        assert_eq!(of(age), 0, "{age}");
    }
    for age in ["K_age", "<1y", "25", "3m 2y"] {
        assert_eq!(of(age), 1, "{age}");
    }
}

/// 7.0 is in UTF-8, but not every program knows.
#[test]
fn a_letter_of_windows_in_seven_is_read() {
    let dir = TempDir::new("gedcom-windows-seven");
    let path = dir.file("windows.ged");
    let text = b"0 HEAD\n1 GEDC\n2 VERS 7.0\n0 @I1@ INDI\n1 NAME Zo\xE9 /No\xC3\xABl/\n0 TRLR\n";
    std::fs::write(&path, text).unwrap();
    let mut db = DbGeneric::new();
    import_file(&mut db, &path, None, Box::new(NoUser)).unwrap();
    let person = db.iter_people().next().unwrap().unwrap();
    assert_eq!(person.primary_name.first_name, "Zoé");
    assert_eq!(person.primary_name.surname_list[0].surname, "Noël");
}

#[test]
fn what_is_private_in_seven_goes_to_a_private_note() {
    let dir = TempDir::new("gedcom-private-seven");
    let head = "0 HEAD\n1 GEDC\n2 VERS 7.0\n";
    let birth = |resn: &str| {
        format!(
            "{head}0 @I1@ INDI\n1 NAME Jean /Martin/\n1 BIRT\n{resn}2 DATE 1850\n3 PHRASE born in secret\n0 @I2@ INDI\n1 NO MARR\n0 @N1@ SNOTE a\n1 RESN CONFIDENTIAL\n1 TRAN translated\n0 TRLR\n"
        )
    };
    for (resn, is_private) in [
        ("2 RESN CONFIDENTIAL\n", true),
        ("2 RESN  CONFIDENTIAL\n", true),
        ("2 _PRIV  N\n", false),
        ("2 _PRIV y\n", true),
        ("", false),
    ] {
        let (db, _) = read(&dir, &birth(resn));
        let of = |text: &str| {
            let mut notes = notes(&db).into_iter();
            notes.find(|(_, note, _)| note.contains(text)).unwrap().2
        };
        assert_eq!(of("born in secret"), is_private);
        // The next record has its own note.
        assert!(!of("NO MARR"));
        assert!(of("translated"));
        let text = written_in(GedcomVersion::V70, &dir, &db, false);
        assert_eq!(text.contains("born in secret"), !is_private);
    }
}

#[test]
fn the_time_of_an_event_may_be_private_alone() {
    let dir = TempDir::new("gedcom-private-time");
    let text = "0 HEAD\n1 GEDC\n2 VERS 7.0\n0 @I1@ INDI\n1 NAME Jean /Martin/\n1 BIRT\n2 DATE 1900\n3 TIME 12:30\n4 _PRIV Y\n0 TRLR\n";
    let (db, _) = read(&dir, text);
    let event = db.iter_events().next().unwrap().unwrap();
    assert!(!event.private && event.attribute_list[0].private);
    let text = written_in(GedcomVersion::V70, &dir, &db, false);
    assert!(
        text.contains("2 DATE 1900\n") && !text.contains("12:30"),
        "{text}"
    );
}

#[test]
fn what_is_private_in_five_goes_to_a_private_note() {
    let dir = TempDir::new("gedcom-private-five");
    let event = |mark: &str| {
        format!(
            "0 HEAD\n1 SOUR OTHER\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n0 @I1@ INDI\n1 NAME Jean /Martin/\n1 BIRT\n2 DATE 1850\n2 _SECRET born at the convent\n{mark}0 @I2@ INDI\n1 BAPL\n2 TEMP NOWHERE\n2 RESN confidential\n1 BIRT\n2 _OTHER said to all\n0 TRLR\n"
        )
    };
    for (mark, is_private) in [
        ("2 RESN confidential\n", true),
        ("2 _PRIV Y\n", true),
        ("1 RESN privacy\n", true),
        ("2 RESN locked\n", false),
        ("", false),
    ] {
        let (db, _) = read(&dir, &event(mark));
        let of = |text: &str| {
            let mut notes = notes(&db).into_iter();
            notes.find(|(_, note, _)| note.contains(text)).unwrap().2
        };
        assert_eq!(of("born at the convent"), is_private, "{mark}");
        assert!(!of("said to all"));
        let text = written(&dir, &db, false);
        assert_eq!(text.contains("born at the convent"), !is_private, "{mark}");
    }
}

/// The facts of the list without their value: "Person Jean: tag_list".
fn short(facts: &[String]) -> Vec<String> {
    let short = facts.iter().map(|fact| {
        let (who, said) = fact.split_once(": ").unwrap();
        format!("{who}: {}", said.split(' ').next().unwrap())
    });
    short.collect::<BTreeSet<_>>().into_iter().collect()
}

/// What an import says, without the lines of the file.
fn reported(report: &ImportReport) -> Vec<&str> {
    report
        .messages
        .iter()
        .map(|m| m.title.split("   ").next().unwrap())
        .collect()
}

#[test]
fn only_the_known_losses_are_missing_when_it_comes_back() {
    let dir = TempDir::new("gedcom-back");
    let db = every_field();
    let text = written(&dir, &db, true);
    assert!(text.contains("2 _STATUS COMPLETED\n"), "{text}");
    let (back, report) = read(&dir, &text);
    let (before, after) = (facts(&db), facts(&back));
    let lost = missing(&before, &after);
    let expected = [
        "Citation K_page8_place: confidence",
        "Citation K_page8_place: date",
        "Citation K_page8_place: page",
        "Citation K_page8_place: source_handle",
        "Citation K_page: tag_list",
        "Event 12  K_ev_desc: place",
        "Event 12  K_ev_desc: tag_list",
        "Event 42  K_resi_desc: place",
        "Family : tag_list",
        "Media K_mdesc: checksum",
        "Media K_mdesc: tag_list",
        "Person Jean: address_list",
        "Person Jean: event_ref_list",
        "Person Jean: name.famnick",
        "Person Jean: name.group_as",
        "Person Jean: name.surname_list",
        "Person Jean: tag_list",
        "Place : name",
        "Place : place_type",
        "Place K_ptitle: alt_loc",
        "Place K_ptitle: alt_names",
        "Place K_ptitle: citation_list",
        "Place K_ptitle: code",
        "Place K_ptitle: lat",
        "Place K_ptitle: long",
        "Place K_ptitle: media_list",
        "Place K_ptitle: name",
        "Place K_ptitle: note_list",
        "Place K_ptitle: place_type",
        "Place K_ptitle: placeref_list",
        "Place K_ptitle: title",
        "Place K_ptitle: urls",
        "Repository K_repo: type",
        "Repository K_repo: urls",
        "Source K_stitle: tag_list",
        "Tag K_tag: color",
        "Tag K_tag: name",
        "Tag K_tag: priority",
    ];
    assert_eq!(short(&lost), expected, "{lost:#?}");
    let new = missing(&after, &before);
    let expected = [
        "Event 11  : date",
        "Event 11  : type",
        "Event 12  K_ev_desc: citation_list",
        "Event 12  K_ev_desc: media_list",
        "Event 12  K_ev_desc: note_list",
        "Event 12  K_ev_desc: place",
        "Event 42  : attribute_list",
        "Event 42  : date",
        "Event 42  : note_list",
        "Event 42  : place",
        "Event 42  : type",
        "Event 42  K_resi_desc: media_list",
        "Event 42  K_resi_desc: place",
        "Media K_mdesc: note_list",
        "Note Records not imported into INDI (individual) Gramps ID I0001:: format",
        "Note Records not imported into INDI (individual) Gramps ID I0001:: text",
        "Note Records not imported into INDI (individual) Gramps ID I0001:: type",
        "Note Records not imported into OBJE (multi-media object) Gramps ID O0001:: format",
        "Note Records not imported into OBJE (multi-media object) Gramps ID O0001:: text",
        "Note Records not imported into OBJE (multi-media object) Gramps ID O0001:: type",
        "Person Jean: event_ref_list",
        "Person Jean: name.surname_list",
        "Person Jean: note_list",
        "Person Luc: event_ref_list",
        "Place K_paltname, K_pcountry: lat",
        "Place K_paltname, K_pcountry: long",
        "Place K_paltname, K_pcountry: name",
        "Place K_paltname, K_pcountry: note_list",
        "Place K_paltname, K_pcountry: place_type",
        "Place K_paltname, K_pcountry: title",
        "Place K_street, K_locality, K_city, K_state, K_postal, K_country: alt_loc",
        "Place K_street, K_locality, K_city, K_state, K_postal, K_country: name",
        "Place K_street, K_locality, K_city, K_state, K_postal, K_country: place_type",
        "Place K_street, K_locality, K_city, K_state, K_postal, K_country: title",
        "Repository K_repo: type",
    ];
    assert_eq!(short(&new), expected, "{new:#?}");
    // The link to the birth has given its note and its source to the event, and kept the rest.
    let link = "Person Jean: event_ref_list (attribute_list=(type=(value=10), value=K_age) (type=(value=0, string=K_erattr_t), value=K_erattr_v), ref=<Event 12  K_ev_desc>, role=(value=1))";
    assert!(new.contains(&link.to_owned()), "{new:#?}");
    // Nothing about the words of Saga.
    assert_eq!(
        reported(&report),
        [
            "ADDR element ignored ' K_county'",
            "Could not import /x/K_file.png"
        ]
    );
}

#[test]
fn an_import_says_nothing_of_the_words_of_saga() {
    let dir = TempDir::new("gedcom-words");
    let (_, report) = read(&dir, &written(&dir, &example_db(), true));
    let about: Vec<&str> = reported(&report)
        .into_iter()
        .filter(|said| !said.starts_with("Could not import"))
        .collect();
    assert_eq!(about, [""; 0]);
}

/// A tree with one person, whose birth is told by the citations, each with these notes.
fn with_notes(citations: usize, notes: &[(NoteType, &str, bool)]) -> DbGeneric {
    let mut db = DbGeneric::new();
    let mut trans = DbTxn::new("test", false);
    let mut handles = Vec::new();
    for (kind, text, private) in notes {
        let mut note = Note::new(text);
        note.set_type(kind.clone());
        note.private = *private;
        db.add_note(&mut note, &mut trans, true).unwrap();
        handles.push(note.handle.unwrap());
    }
    let mut source = Source::new();
    source.set_title("Register".to_owned());
    db.add_source(&mut source, &mut trans, true).unwrap();
    let mut person = Person::new();
    person.set_primary_name(name("Jean"));
    for page in 1..=citations {
        let mut citation = Citation::new();
        citation.set_reference_handle(source.handle.clone());
        citation.set_page(format!("p. {page}"));
        citation.note_list.clone_from(&handles);
        db.add_citation(&mut citation, &mut trans, true).unwrap();
        let mut event = Event::new();
        event.set_type(EventType::from_value(EventType::CENSUS));
        event.add_citation(citation.handle.unwrap());
        db.add_event(&mut event, &mut trans, true).unwrap();
        let mut event_ref = EventRef::new();
        event_ref.set_reference_handle(event.handle);
        person.add_event_ref(event_ref);
    }
    db.add_person(&mut person, &mut trans, true).unwrap();
    db
}

fn name(first: &str) -> Name {
    let mut name = Name::new();
    name.set_first_name(first.to_owned());
    name
}

/// The type, the text and the privacy of the notes, sorted.
fn notes(db: &DbGeneric) -> Vec<(String, String, bool)> {
    let notes = db.iter_notes().map(Result::unwrap);
    let mut notes: Vec<_> = notes
        .map(|note| (note.r#type.xml_str(), note.get(), note.private))
        .collect();
    notes.sort();
    notes
}

fn note_type(value: i32) -> NoteType {
    NoteType::from_value(value)
}

#[test]
fn a_transcription_is_the_text_of_the_source_and_a_translation_a_note() {
    let dir = TempDir::new("gedcom-texts");
    let db = with_notes(
        1,
        &[
            (note_type(NoteType::SOURCE_TEXT), "First text", false),
            (
                note_type(NoteType::TRANSCRIPT),
                "L'an mil huit cent\ncinquante, @ Laon",
                true,
            ),
            (NoteType::from_xml_str("Translation"), "In the year", false),
            (note_type(NoteType::SOURCE_TEXT), "Second text", false),
        ],
    );
    let text = written(&dir, &db, true);
    let data = "3 DATA\n4 TEXT First text\n5 _TYPE Source text\n4 TEXT L'an mil huit cent\n5 CONT cinquante, @@ Laon\n5 _TYPE Transcript\n5 _PRIV Y\n4 TEXT Second text\n5 _TYPE Source text\n3 NOTE @N";
    assert!(text.contains(data), "{text}");
    assert_eq!(
        text.matches(" NOTE In the year\n1 _TYPE Translation\n")
            .count(),
        1
    );
    assert_eq!(text.matches("cinquante").count(), 1);
    let (back, report) = read(&dir, &text);
    assert_eq!(notes(&back), notes(&db));
    assert_eq!(reported(&report), [""; 0]);
}

#[test]
fn a_transcription_that_three_records_have_stays_one_note() {
    let dir = TempDir::new("gedcom-one-text");
    let long = "L'an mil huit cent cinquante, le douze mars à huit heures, est comparu @ la mairie.\n\n  Jean Martin, journalier \n".repeat(40);
    let db = with_notes(3, &[(note_type(NoteType::TRANSCRIPT), &long, false)]);
    let (back, _) = read(&dir, &written(&dir, &db, true));
    assert_eq!(notes(&back), notes(&db));
    for citation in back.iter_citations().map(Result::unwrap) {
        assert_eq!(citation.note_list.len(), 1);
    }
    assert_eq!(back.get_number_of_citations(), 3);
}

#[test]
fn a_citation_that_is_not_the_record_of_one_event_stays_so() {
    let dir = TempDir::new("gedcom-not-the-record");
    let mut db = with_notes(2, &[]);
    let citation = db.iter_citations().next().unwrap().unwrap();
    let mut trans = DbTxn::new("test", false);
    for mut event in db.iter_events().map(Result::unwrap).collect::<Vec<_>>() {
        event.set_type(EventType::from_value(EventType::BURIAL));
        event.citation_list = vec![citation.handle.clone().unwrap()];
        event.set_description("Another".to_owned());
        if event.saga_id.as_deref() == Some("E0000") {
            event.set_description("Marked".to_owned());
            // Without its source it is not written, nor what the event says of it.
            let mut lost = Citation::new();
            db.add_citation(&mut lost, &mut trans, true).unwrap();
            event.add_citation(lost.handle.clone().unwrap());
            mark_record(&db, &mut event, &citation, false);
            mark_record(&db, &mut event, &lost, false);
        }
        db.commit_event(&mut event, &mut trans, None);
    }
    let text = written(&dir, &db, true);
    assert!(deviations(&text).is_empty(), "{text}");
    let (back, report) = read(&dir, &text);
    assert_eq!(reported(&report), [""; 0]);
    assert_eq!(text.matches("_LINK Y").count(), 1);
    let mut found = BTreeMap::new();
    for event in back.iter_events().map(Result::unwrap) {
        let citation = back
            .get_citation_from_handle(&event.citation_list[0])
            .unwrap();
        assert!(citation.attribute_list.is_empty());
        let is = is_record(&back, &event, &citation, Act::Death);
        found.insert(event.description, is);
    }
    let wanted = [("Another", true), ("Marked", false)];
    assert_eq!(
        found,
        wanted.map(|(what, is)| (what.to_owned(), is)).into(),
        "{text}"
    );
}

/// The notes of an image and of its record are often one.
#[test]
fn a_transcription_that_something_else_has_stays_one_note() {
    let dir = TempDir::new("gedcom-shared-text");
    let mut db = with_notes(
        2,
        &[(note_type(NoteType::TRANSCRIPT), "In the year", false)],
    );
    let mut person = db.iter_people().next().unwrap().unwrap();
    person.note_list = vec![db.iter_notes().next().unwrap().unwrap().handle.unwrap()];
    let mut trans = DbTxn::new("test", false);
    db.commit_person(&mut person, &mut trans, None);
    let (back, _) = read(&dir, &written(&dir, &db, true));
    assert_eq!(notes(&back), notes(&db));
    let note = back.iter_notes().next().unwrap().unwrap().handle;
    for citation in back.iter_citations().map(Result::unwrap) {
        assert_eq!(citation.note_list.first(), note.as_ref());
    }
    let person = back.iter_people().next().unwrap().unwrap();
    assert_eq!(person.note_list.first(), note.as_ref());
}

/// The tree and the report of the lines of a person in the file of another program.
fn of_another(dir: &TempDir, lines: &str) -> (DbGeneric, ImportReport) {
    read(
        dir,
        &format!(
            "0 HEAD\n1 SOUR Another\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n0 @I1@ INDI\n{lines}0 @M1@ OBJE\n1 FILE https://a.example/x.jpg\n2 FORM jpg\n0 TRLR\n"
        ),
    )
}

#[test]
fn the_words_of_another_program_are_not_taken_for_those_of_saga() {
    let dir = TempDir::new("gedcom-another");
    for lines in [
        "1 OBJE @M1@\n2 _CROP 10 20 300 400\n",
        "1 OBJE\n2 FILE https://a.example/y.jpg\n2 FORM jpg\n2 _TYPE PHOTO\n",
    ] {
        let (db, report) = of_another(&dir, lines);
        assert_eq!(reported(&report).len(), 1, "{lines}");
        let person = db.iter_people().next().unwrap().unwrap();
        assert_eq!(person.media_list[0].rect, None);
    }
    let (db, _) = of_another(&dir, "1 BAPM\n2 TYPE Yearly feast\n2 _ATTR five\n");
    let event = db.iter_events().next().unwrap().unwrap();
    assert_eq!(event.description, "Yearly feast");
    assert_eq!(event.attribute_list[0].r#type.xml_str(), "");
}

#[test]
fn without_private_data_no_word_of_saga_tells_them() {
    let dir = TempDir::new("gedcom-no-private");
    let text = written(&dir, &every_field(), false);
    for private in [
        "_PRIV",
        "K_evtime",
        "K_mrin",
        "K_sattr_v",
        "K_cattr_private",
        "K_note_cit_text2",
    ] {
        assert!(
            written(&dir, &every_field(), true).contains(private),
            "{private}"
        );
        assert!(!text.contains(private), "{private}");
    }
}

#[test]
fn an_owner_without_a_name_is_unknown_and_has_no_rights() {
    let dir = TempDir::new("gedcom-owner");
    let text = written(&dir, &with_notes(1, &[]), true);
    assert!(
        text.contains("0 @SUBM@ SUBM\n1 NAME Unknown\n1 _NONE Y\n"),
        "{text}"
    );
    assert!(!text.contains("COPR"));
    let (back, _) = read(&dir, &text);
    assert_eq!(back.get_researcher().get_name(), "");
    let named = text.replace("1 _NONE Y\n", "");
    let (back, _) = read(&dir, &named);
    assert_eq!(back.get_researcher().get_name(), "Unknown");
}

#[test]
fn a_description_that_repeats_the_type_of_the_event_stays() {
    let dir = TempDir::new("gedcom-baptism");
    for description in ["", "Baptism"] {
        let mut db = with_notes(1, &[]);
        let mut trans = DbTxn::new("test", false);
        let mut event = db.iter_events().next().unwrap().unwrap();
        event.set_type(EventType::from_value(EventType::BAPTISM));
        event.set_description(description.to_owned());
        event.citation_list.clear();
        db.commit_event(&mut event, &mut trans, None);
        let text = written(&dir, &db, true);
        assert!(text.contains("2 TYPE Baptism\n"), "{text}");
        assert!(deviations(&text).is_empty(), "{text}");
        let (back, report) = read(&dir, &text);
        assert_eq!(reported(&report), [""; 0]);
        let event = back.iter_events().next().unwrap().unwrap();
        assert_eq!(event.description, description);
    }
}

#[test]
fn a_nickname_keeps_its_note_and_its_source() {
    let dir = TempDir::new("gedcom-nickname");
    let mut db = with_notes(
        1,
        &[(note_type(NoteType::GENERAL), "Told by an aunt", false)],
    );
    let mut trans = DbTxn::new("test", false);
    let mut person = db.iter_people().next().unwrap().unwrap();
    let mut nickname = Attribute::new();
    nickname.r#type = AttributeType::from_value(AttributeType::NICKNAME);
    nickname.value = "Jeannot".to_owned();
    nickname.note_list = vec![db.iter_notes().next().unwrap().unwrap().handle.unwrap()];
    nickname.add_citation(db.iter_citations().next().unwrap().unwrap().handle.unwrap());
    person.attribute_list.push(nickname);
    db.commit_person(&mut person, &mut trans, None);
    let (back, _) = read(&dir, &written(&dir, &db, true));
    let person = back.iter_people().next().unwrap().unwrap();
    assert_eq!(person.primary_name.nick, "Jeannot");
    let [nickname] = &person.attribute_list[..] else {
        panic!("{:?}", person.attribute_list);
    };
    assert_eq!(nickname.value, "Jeannot");
    assert_eq!(
        (nickname.note_list.len(), nickname.citation_list.len()),
        (1, 1)
    );
}

#[test]
fn a_medium_that_is_not_known_stays_so() {
    let dir = TempDir::new("gedcom-medium");
    for number in ["", "Box 3"] {
        let mut db = with_notes(1, &[]);
        let mut trans = DbTxn::new("test", false);
        let mut repository = Repository::new();
        repository.set_name("Archives".to_owned());
        db.add_repository(&mut repository, &mut trans, true)
            .unwrap();
        let mut link = RepoRef::new();
        link.set_reference_handle(repository.handle);
        link.set_call_number(number.to_owned());
        link.set_media_type(SourceMediaType::from_value(SourceMediaType::UNKNOWN));
        let mut source = db.iter_sources().next().unwrap().unwrap();
        source.add_repo_reference(link);
        db.commit_source(&mut source, &mut trans, None);
        let (back, _) = read(&dir, &written(&dir, &db, true));
        let source = back.iter_sources().next().unwrap().unwrap();
        let medium = &source.reporef_list[0].media_type;
        assert_eq!(medium.value(), SourceMediaType::UNKNOWN);
    }
}
