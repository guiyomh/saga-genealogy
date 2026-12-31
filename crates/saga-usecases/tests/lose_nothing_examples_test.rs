//! What a tree still says once saved and opened again, or exported and imported back: the examples of `docs/specs/examples/lose-nothing.toml`, which the user reads, trees drawn at random, and Gramps' example. The specification is `docs/specs/ne-rien-perdre.md`.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use common::invented::{Invented, describe, everyone, stored, tables, texts, tree};
use common::{TempDir, drawn};
use proptest::prelude::*;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::user::NoUser;
use saga_usecases::exchange::{ExportChoice, ExportFormat, export_tree, import_file};
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/lose-nothing.toml");

/// The tree exported, then imported in a new one.
fn sent(dir: &TempDir, db: &DbGeneric, format: ExportFormat) -> DbGeneric {
    let choice = ExportChoice {
        format,
        hide_living: false,
        private: false,
        ..ExportChoice::default()
    };
    let report = export_tree(db, &dir.file("sent"), &choice, &mut NoUser).unwrap();
    let mut back = DbGeneric::new();
    import_file(&mut back, &report.path, None, Box::new(NoUser)).unwrap();
    back
}

/// The tree of these people written in a file of Saga, closed, then opened again.
fn saved(path: &Path, people: &[Table]) -> DbGeneric {
    let mut tree = Invented::on(DbGeneric::create(path, "Tree").unwrap());
    tree.people(people);
    tree.done().close().unwrap();
    DbGeneric::load(path, false).unwrap()
}

/// The records, without the text a date was read from when it was understood: the date says it all, and `.gramps` does not keep it.
fn without_typed_dates(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            if map.get("_class").is_some_and(|c| c == "Date") && map["modifier"] != 6 {
                map["text"] = "".into();
            }
            map.values_mut().for_each(without_typed_dates);
        }
        serde_json::Value::Array(list) => list.iter_mut().for_each(without_typed_dates),
        _ => {}
    }
}

fn differences(
    before: &BTreeMap<String, serde_json::Value>,
    after: &BTreeMap<String, serde_json::Value>,
) -> Vec<String> {
    let handles = before
        .keys()
        .chain(after.keys().filter(|h| !before.contains_key(*h)));
    let different = handles.filter(|h| before.get(*h) != after.get(*h));
    different
        .map(|h| format!("{h}\n  {:?}\n  {:?}", before.get(h), after.get(h)))
        .collect()
}

#[test]
fn each_tree_comes_back_as_expected() {
    saga_db::clock::set_fixed(Some(1_798_675_200.0));
    let dir = TempDir::new("lose-nothing");
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 1, "example");
    let mut wrong = Vec::new();
    for (n, example) in tables(&file, "example").iter().enumerate() {
        let name = texts(example, "name")[0];
        for key in example.keys() {
            assert!(["name", "tree", "gedcom"].contains(&key.as_str()), "{key}");
        }
        let people = tables(example, "tree");
        let db = tree(&people);
        let before = everyone(&db);
        let saved = saved(&dir.file(&format!("{n}.saga")), &people);
        assert_eq!(everyone(&saved), before, "{name}");
        assert_eq!(stored(&saved), stored(&db), "{name}");
        let gramps = sent(&dir, &db, ExportFormat::GrampsXml);
        assert_eq!(everyone(&gramps), before, "{name}");
        let expected = match example.get("gedcom").and_then(Value::as_str) {
            Some(text) => {
                assert_eq!(text, "the same", "{name}");
                before
            }
            None => tables(example, "gedcom"),
        };
        let gedcom = everyone(&sent(&dir, &db, ExportFormat::Gedcom));
        if gedcom != expected {
            let found: Vec<String> = gedcom.iter().map(ToString::to_string).collect();
            wrong.push(format!("## {name}\n{}", found.join("--\n")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Gramps' example has every kind of record, 2,128 people: each comes back as it was stored.
#[test]
fn every_kind_of_record_comes_back() {
    let dir = TempDir::new("lose-nothing-example");
    let db = common::example_db();
    let before = stored(&db);
    let gramps = sent(&dir, &db, ExportFormat::GrampsXml);
    let lost = differences(&before, &stored(&gramps));
    assert!(lost.is_empty(), "{}", lost.join("\n"));
    let home = |db: &DbGeneric| db.get_default_person().unwrap().map(|p| p.handle);
    assert!(home(&db).is_some());
    assert_eq!(home(&gramps), home(&db));
}

/// The names as GEDCOM gives them back, without the particle of a second surname.
fn without_known_losses(text: &str) -> String {
    text.replace("Garner von Zieliński", "Garner Zieliński")
        .replace("Fernandez El Fernández", "Fernandez Fernández")
}

/// Whether both texts are of one event, whatever its date, which is compared apart: the same description, cause and note, and the same place, which GEDCOM gives with all the places around it.
fn same_event(before: &str, after: &str) -> bool {
    let parts = |text: &str| -> (Vec<String>, String) {
        let end = [
            " (Birth of",
            " (Death of",
            " (Burial of",
            " (Marriage of",
            " [",
        ];
        let end = end.iter().filter_map(|end| text.find(end)).min();
        let (head, rest) = text.split_at(end.unwrap_or(text.len()));
        let places = head.split(", ").skip(1).map(str::to_owned).collect();
        (places, rest.to_owned())
    };
    let ((was, rest), (is, now)) = (parts(before), parts(after));
    let mut is = is.iter();
    rest == now && was.iter().all(|place| is.any(|p| p == place))
}

/// What GEDCOM gives back of the same tree: everyone, their dates and their relatives. It loses the home person, a nickname said twice, the tags, the private marks, the particle of a second surname, and what it cannot say of a date.
#[test]
fn gedcom_gives_everyone_back_but_not_everything() {
    let dir = TempDir::new("lose-nothing-gedcom");
    let db = common::example_db();
    let back = sent(&dir, &db, ExportFormat::Gedcom);
    let mut renamed = Vec::new();
    let mut redated = Vec::new();
    let mut others = Vec::new();
    let mut private = 0;
    for person in db.iter_people().map(Result::unwrap) {
        let before = describe(&db, person.handle.as_ref().unwrap());
        let id = person.saga_id.as_ref().unwrap();
        let after = back.get_person_from_saga_id(id).unwrap().expect("someone");
        assert!(!after.private);
        private += usize::from(person.private);
        let after = describe(&back, after.handle.as_ref().unwrap());
        for key in ["birth", "death", "marriage"] {
            let dates = |about: &Table| -> Vec<String> {
                let date = |text: &str| text.split(", ").next().unwrap().to_owned();
                texts(about, key).into_iter().map(date).collect()
            };
            if dates(&before) != dates(&after) {
                redated.push([dates(&before), dates(&after)].concat().join(" -> "));
            }
        }
        let keys: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
        for key in keys {
            let [was, is] = [&before, &after].map(|about| texts(about, key));
            let was: Vec<String> = was.into_iter().map(without_known_losses).collect();
            let same = match key.as_str() {
                "private" => is.is_empty(),
                "birth" | "death" | "burial" | "baptism" | "marriage" => {
                    was.len() == is.len()
                        && was.iter().zip(&is).all(|(was, is)| same_event(was, is))
                }
                _ => was == is,
            };
            if !same {
                others.push(format!("{id}, {key}: {was:?} -> {is:?}"));
            }
        }
        if before["name"] != after["name"] {
            renamed.push(format!("{} -> {}", before["name"], after["name"]));
        }
    }
    let expected = [
        r#""Garner von Zieliński, Lewis Anderson (suffix Sr) (nickname Big Louie)" -> "Garner Zieliński, Lewis Anderson (suffix Sr) (nickname Big Louie)""#,
        r#""Fernandez El Fernández, Avis (suffix III) (nickname Av)" -> "Fernandez Fernández, Avis (suffix III) (nickname Av)""#,
    ];
    assert_eq!(renamed, expected);
    let expected = [
        "24 April 1826/7 (Julian) -> 24 April 1827 (Julian)",
        "estimated from 1800 to 1805 -> from 1800 to 1805",
        "Rabi`al-Awwal 164 (Islamic) -> March 164",
        "12 Rabi`al-Awwal 241 (Islamic) -> 12 March 241",
        "234 (Islamic) -> 234",
        "213 (Islamic) -> 213",
        "290 (Islamic) -> 290",
        "203 (Islamic) -> 203",
        "estimated about 1850 -> about 1850",
    ];
    assert_eq!(redated, expected);
    // A nickname said twice, an address and an adoption that become events, places whose names have a comma, and dates of the Islamic calendar.
    let expected = [
        r#"I0044, attribute: ["Nickname: Big Louie", "Social Security Number: 123-456-7890", "Description: 10 fingers, 10 toes."] -> ["Social Security Number: 123-456-7890", "Description: 10 fingers, 10 toes."]"#,
        r#"I0044, other_event: [] -> ["Residence: 2 January 2000, 1600 Pennsylvania Ave., Washington DC, District of Columbia, USA"]"#,
        r#"I0804, death: [", Port St. Lucie, Port St, Lucie, FL (Death of Boucher, Patrick)"] -> [", Port St, Lucie, FL, USA (Death of Boucher, Patrick)"]"#,
        r#"I0625, other_event: [] -> ["Adopted: "]"#,
        r#"I1822, death: ["7 July 1967, St. Louis, St, Louis, MO-IL (Death of Reed, Patrick)"] -> ["7 July 1967, St, Louis, St, Louis, MO-IL, USA (Death of Reed, Patrick)"]"#,
        r#"I1233, birth: [", Sault Ste. Marie, Sault Ste, Marie, MI (Birth of Webb, James McPheeters)"] -> [", Sault Ste, MI, USA (Birth of Webb, James McPheeters)"]"#,
        r#"I0624, other_event: [] -> ["Adopted: "]"#,
        r#"I0205, burial: [", St. George, St, George, UT (Burial of Thornton, James Arthur)"] -> [", St, George, UT, USA (Burial of Thornton, James Arthur)"]"#,
        r#"I1199, death: [", St. Marys, St, Marys, PA (Death of Swanson, Richard)"] -> [", St, Marys, St, Marys, PA, USA (Death of Swanson, Richard)"]"#,
        r#"I0200, burial: [", St. George, St, George, UT (Burial of Marín, Thomas Willis)"] -> [", St, George, UT, USA (Burial of Marín, Thomas Willis)"]"#,
        r#"I0555, death: ["1771, St. Petersburg, St, Petersburg, FL (Death of Злобин, Col. Joseph)"] -> ["1771, St, FL, USA (Death of Злобин, Col. Joseph)"]"#,
        r#"I2111, other_event: ["Marriage: 204 (Islamic)"] -> ["Marriage: 204"]"#,
        r#"I2112, other_event: ["Marriage: 204 (Islamic)"] -> ["Marriage: 204"]"#,
    ];
    assert_eq!(others, expected);
    assert_eq!(private, 1);
    assert!(back.get_default_person().unwrap().is_none());
    assert_eq!(
        (
            db.get_number_of(ObjKey::Tag),
            back.get_number_of(ObjKey::Tag)
        ),
        (2, 0)
    );
}

#[test]
fn whatever_the_tree_it_comes_back() {
    saga_db::clock::set_fixed(Some(1_798_675_200.0));
    let dir = TempDir::new("lose-nothing-drawn");
    let count = std::cell::Cell::new(0);
    drawn::runner(100)
        .run(&drawn::people(), |people| {
            count.set(count.get() + 1);
            let db = tree(&people);
            let mut before = everyone(&db);
            let path = dir.file(&format!("{}.saga", count.get()));
            prop_assert_eq!(stored(&saved(&path, &people)), stored(&db));
            let gramps = stored(&sent(&dir, &db, ExportFormat::GrampsXml));
            let mut records = stored(&db);
            records.values_mut().for_each(without_typed_dates);
            prop_assert_eq!(differences(&records, &gramps), Vec::<String>::new());
            // The private marks are lost.
            before.iter_mut().for_each(|about| {
                about.remove("private");
            });
            prop_assert_eq!(everyone(&sent(&dir, &db, ExportFormat::Gedcom)), before);
            Ok(())
        })
        .unwrap();
}
