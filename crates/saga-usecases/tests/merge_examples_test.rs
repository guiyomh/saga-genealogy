//! What the merge of two people keeps: the examples of `docs/specs/examples/person-merge.toml`, which the user reads, and people drawn at random. The specification is `docs/specs/fusion-personnes.md`.
//!
//! The language and the draw are fixed: the answers are the same on every run.

mod common;

use std::collections::BTreeSet;

use common::invented::{Invented, describe, table, texts};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use saga_db::DbGeneric;
use saga_model::surnamebase::SurnameBase;
use saga_usecases::edit::SaveError;
use saga_usecases::merge::{ItemKind, Keep, Merged, PersonField, PersonMerge, Side};
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/person-merge.toml");

fn tree(kept: &Table, gone: &Table) -> DbGeneric {
    let mut tree = Invented::new();
    tree.person("I1", kept);
    tree.person("I2", gone);
    tree.done()
}

/// Do what the user chooses in the merge window.
fn choose(merge: &mut PersonMerge, choices: &Table) {
    for (key, value) in choices {
        let field = match key.as_str() {
            "name" => PersonField::Name,
            "sex" => PersonField::Gender,
            "birth" => PersonField::Birth,
            "death" => PersonField::Death,
            "leave_out" => {
                for what in texts(choices, "leave_out") {
                    let kind = match what {
                        "occupation" => ItemKind::Event,
                        "note" => ItemKind::Note,
                        "source" => ItemKind::Citation,
                        other => panic!("unknown item {other}"),
                    };
                    let at = merge.items().iter().position(|i| i.kind == kind);
                    merge.set_add(at.expect("an item to leave"), false);
                }
                continue;
            }
            other => panic!("unknown choice {other}"),
        };
        let keep = match value.as_str().expect("a side") {
            "gone" => Keep::One(Side::Second),
            "kept" => Keep::One(Side::First),
            "both" => Keep::Both,
            other => panic!("unknown side {other}"),
        };
        merge.choose(field, keep);
    }
}

fn merge(db: &mut DbGeneric, choices: &Table) -> Result<Merged, SaveError> {
    let mut merge = PersonMerge::new(db, "I1", "I2").unwrap();
    choose(&mut merge, choices);
    merge.execute(db)
}

fn examples(kind: &str) -> Vec<Table> {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 2, "example and refused");
    let examples = file[kind].as_array().expect("a list of examples");
    assert!(!examples.is_empty());
    let table = |example: &Value| example.as_table().expect("an example").clone();
    examples.iter().map(table).collect()
}

#[test]
fn each_merge_keeps_what_is_expected() {
    let mut wrong = Vec::new();
    for example in examples("example") {
        for key in example.keys() {
            let known = ["name", "kept", "gone", "choice", "warning", "after"];
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let (name, mut db) = (
            texts(&example, "name")[0],
            tree(table(&example, "kept"), table(&example, "gone")),
        );
        let choices = match example.get("choice") {
            Some(_) => table(&example, "choice").clone(),
            None => Table::new(),
        };
        let merged = merge(&mut db, &choices).unwrap();
        assert_eq!(merged.kept, "I1");
        let warning = merged.warning.map(|warning| warning.text);
        match example.get("warning").and_then(Value::as_str) {
            None => assert_eq!(warning, None, "{name}"),
            Some(expected) => assert!(warning.unwrap().contains(expected), "{name}"),
        }
        let (mut found, expected) = (describe(&db, "I1"), table(&example, "after"));
        // The number of the one that is gone, in every merge.
        let number = found.remove("attribute");
        assert_eq!(number, Some("Merged Gramps ID: I2".into()), "{name}");
        if &found != expected {
            wrong.push(format!("{name}\n  expected {expected}\n  found    {found}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_merge_refused_changes_nothing() {
    for example in examples("refused") {
        let about = table(&example, "person");
        let mut tree = Invented::new();
        tree.person("I1", about);
        let mut db = tree.done();
        let with = texts(&example, "with")[0];
        let other = db.iter_people().map(Result::unwrap).find(|p| {
            let name = format!(
                "{}, {}",
                p.primary_name.get_surname(),
                p.primary_name.first_name
            );
            name == with
        });
        let other = other.and_then(|p| p.handle).expect("in the tree");
        let before = db.get_number_of_people();
        for pair in [["I1", &other], [&other, "I1"]] {
            let merge = PersonMerge::new(&db, pair[0], pair[1]).unwrap();
            let refused = merge.execute(&mut db);
            assert!(
                matches!(refused, Err(SaveError::Dialog { .. })),
                "{}",
                example["name"]
            );
            assert_eq!(&describe(&db, "I1"), about, "{}", example["name"]);
            assert_eq!(db.get_number_of_people(), before);
        }
    }
}

/// The children of someone, each with the other parent.
fn children(db: &DbGeneric, person: &str) -> Vec<[Option<String>; 2]> {
    let person = db.get_person_from_handle(person).unwrap();
    let family = |handle: &String| db.get_family_from_handle(handle).unwrap();
    let families = person.family_list.iter().map(family);
    let of_family = families.flat_map(|family| {
        let mother = family.mother_handle;
        let children = family.child_ref_list.into_iter();
        children.map(move |child| [mother.clone(), child.r#ref])
    });
    of_family.collect()
}

/// Some of these texts, in their order.
fn some(texts: &'static [&'static str]) -> impl Strategy<Value = Value> {
    prop::sample::subsequence(texts, 0..=texts.len())
        .prop_map(|texts| Value::Array(texts.into_iter().map(Value::from).collect()))
}

/// A person with facts, notes, sources and relatives taken from short lists, so that two of them often have the same.
fn someone() -> impl Strategy<Value = Table> {
    let births: &[&str] = &[
        "",
        "1850",
        "about 1851",
        "12 March 1850, Laon",
        ", Soissons",
    ];
    let deaths: &[&str] = &["", "1911", "after 1910, Laon", "3 May 1911"];
    let lists = [
        (
            "occupation",
            some(&["1880, Laon", "1890", "1895, Soissons"]),
        ),
        ("occupation_source", some(&["List of voters"])),
        ("note", some(&["A note", "Another"])),
        ("source", some(&["Census", "Register"])),
        (
            "parents",
            some(&["Martin, Paul + Petit, Anne", "Roy, Luc + Roy, Zoé"]),
        ),
        (
            "spouse",
            some(&["Durand, Rose", "Durand, Rose (bis)", "Morel, Lise"]),
        ),
        (
            "children",
            some(&["Martin, Ève", "Martin, Noé", "Martin, Guy"]),
        ),
        ("marriage", some(&["1875", "1876, Laon"])),
    ];
    let (keys, lists): (Vec<_>, Vec<_>) = lists.into_iter().unzip();
    (
        prop::sample::select(vec!["Martin, Jean", "Martin, Jean Baptiste"]),
        prop::sample::select(births.to_vec()),
        prop::sample::select(deaths.to_vec()),
        lists,
    )
        .prop_map(move |(name, birth, death, lists)| {
            let mut about: Table = keys.iter().map(|k| (*k).to_owned()).zip(lists).collect();
            about.insert("name".to_owned(), name.into());
            for (key, fact) in [("birth", birth), ("death", death)] {
                if !fact.is_empty() {
                    about.insert(key.to_owned(), fact.into());
                }
            }
            about
        })
}

/// Whoever the two people are, merging them as Saga proposes loses nothing they had, but one of two births and one of two deaths; nothing refers to the one that is gone.
#[test]
fn a_merge_loses_nothing() {
    let config = Config {
        cases: 150,
        failure_persistence: None,
        ..Config::default()
    };
    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    TestRunner::new_with_rng(config, rng)
        .run(&(someone(), someone()), |(kept, gone)| {
            let mut db = tree(&kept, &gone);
            let before = [describe(&db, "I1"), describe(&db, "I2")];
            let people = db.get_number_of_people();
            let children = [children(&db, "I1"), children(&db, "I2")].concat();
            let merged = merge(&mut db, &Table::new());
            prop_assert!(merged.is_ok(), "{:?}", merged.err());
            let after = describe(&db, "I1");
            let all = |keys: [&str; 2], table: &Table| -> BTreeSet<String> {
                let texts = keys.iter().flat_map(|key| texts(table, key));
                texts.map(str::to_owned).collect()
            };
            for key in [
                "occupation",
                "occupation_source",
                "note",
                "source",
                "parents",
                "spouse",
                "children",
                "marriage",
            ] {
                let mut expected = all([key, key], &before[0]);
                expected.extend(all([key, key], &before[1]));
                prop_assert_eq!(all([key, key], &after), expected, "{}", key);
            }
            let children: BTreeSet<_> = children.into_iter().collect();
            prop_assert_eq!(
                self::children(&db, "I1")
                    .into_iter()
                    .collect::<BTreeSet<_>>(),
                children
            );
            let names = ["name", "other_name"];
            let mut expected = all(names, &before[0]);
            expected.extend(all(names, &before[1]));
            prop_assert_eq!(all(names, &after), expected);
            for key in ["birth", "death"] {
                let known = before.iter().any(|b| b.contains_key(key));
                prop_assert_eq!(texts(&after, key).len(), usize::from(known), "{}", key);
                // The date and the place are each those of one of the two, and none is missing when it was known.
                for place in [false, true] {
                    let part = |about: &Table| {
                        let fact = texts(about, key).first().copied().unwrap_or_default();
                        let (date, of) = fact.split_once(", ").unwrap_or((fact, ""));
                        if place { of } else { date }.to_owned()
                    };
                    let mut known = before.iter().map(part).collect::<Vec<_>>();
                    known.retain(|text| !text.is_empty());
                    let found = part(&after);
                    let kept = known.contains(&found) || known.is_empty() && found.is_empty();
                    prop_assert!(kept, "{key}: {found} of {known:?}");
                }
            }
            prop_assert_eq!(db.get_number_of_people(), people - 1);
            prop_assert!(db.get_person_from_handle("I2").is_err());
            prop_assert!(db.find_backlink_handles("I2", None).is_empty());
            // The number of the one that is gone is kept as an attribute of the other.
            let person = db.get_person_from_handle("I1").unwrap();
            prop_assert!(person.attribute_list.iter().any(|a| a.value == "I2"));
            Ok(())
        })
        .unwrap();
}
