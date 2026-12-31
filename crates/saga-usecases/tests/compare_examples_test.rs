//! What comparing with another tree says, and what taking from it changes: the examples of `docs/specs/examples/compare.toml`, which the user reads, and trees drawn at random. The specification is `docs/specs/comparer.md`.

mod common;

use std::collections::BTreeSet;

use common::invented::{FACTS, describe, everyone, tables, texts, tree};
use common::{TempDir, drawn};
use proptest::prelude::*;
use saga_calc::tool::comparetrees::{Answers, Change, Comparison, Field, Link, Offer, Row, Side};
use saga_db::DbGeneric;
use saga_db::user::NoUser;
use saga_usecases::comparetrees::{Choice, OtherTree, add, read};
use saga_usecases::exchange::{ExportChoice, ExportFormat, export_tree};
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/compare.toml");

/// The tree as someone else sends it, in a `.gramps` file.
fn sent(dir: &TempDir, people: &[Table]) -> OtherTree {
    let choice = ExportChoice {
        format: ExportFormat::GrampsXml,
        hide_living: false,
        private: false,
        ..ExportChoice::default()
    };
    let file = export_tree(&tree(people), &dir.file("sent"), &choice, &mut NoUser);
    read(&file.unwrap().path, None, Box::new(NoUser)).unwrap()
}

fn link(link: Link) -> &'static str {
    match link {
        Link::Father => "father",
        Link::Mother => "mother",
        Link::Sibling => "brother or sister",
        Link::Spouse => "spouse",
        Link::Child => "child",
    }
}

/// "Birth, date: 1850 -> 12 March 1850, more exact, ticked"; nothing for what both trees say.
fn line(row: &Row) -> Option<String> {
    let of = |what: &str, event: &Option<String>| match event {
        Some(event) => format!("{event}, {what}"),
        None => what.to_owned(),
    };
    let what = match &row.field {
        Field::Date(_, event) => format!("{event}, date"),
        Field::Place(_, event) => format!("{event}, place"),
        Field::Event(event) => event.clone(),
        Field::Attribute(name) => format!("attribute {name}"),
        Field::OtherName => "other name".to_owned(),
        Field::Note(event) => of("note", event),
        Field::Source(event) => format!("{event}, source"),
        Field::Media(event) => of("image", event),
        Field::Relative(of, _) => link(*of).to_owned(),
    };
    let offer = match (&row.offer, row.default) {
        (Offer::Same | Offer::Linked, _) => return None,
        (Offer::Person(_), _) => "to add",
        (Offer::Taken, _) => "not offered: I have someone else",
        (Offer::ToConfirm, _) => "to confirm",
        (Offer::NoFile, _) => "without its file",
        (Offer::Take(_), true) => "ticked",
        (Offer::Take(_), false) => "not ticked",
    };
    let mine = match (row.mine.as_str(), row.change) {
        ("", _) => String::new(),
        (mine, Change::Refine) => format!("{mine} -> more exact: "),
        (mine, _) => format!("{mine} -> "),
    };
    Some(format!("{what}: {mine}{} ({offer})", row.theirs))
}

/// All that a comparison says, in its order.
fn said(found: &Comparison) -> Vec<String> {
    let mut said = Vec::new();
    let mut lines = |side: &Side| {
        for line in side.rows.iter().filter_map(line) {
            said.push(format!("{}, {line}", side.name));
        }
    };
    found.common.iter().for_each(&mut lines);
    for side in &found.absent {
        said.push(match &side.relation {
            Some((of, who)) => format!("new: {}, {} of {who}", side.name, link(*of)),
            None => format!("new: {}", side.name),
        });
    }
    for doubt in &found.doubts {
        let (mine, theirs) = &doubt.names;
        said.push(format!("the same person? {mine}, {theirs}"));
    }
    said
}

/// What is ticked at first for the people of both trees and for these new ones.
fn ticked(found: &Comparison, new: impl Fn(&Side) -> bool) -> Choice {
    let new: Vec<&Side> = found.absent.iter().filter(|side| new(side)).collect();
    let sides = found.common.iter().chain(new.iter().copied());
    let rows = sides.flat_map(|side| &side.rows).filter(|row| row.default);
    let rows = rows.filter_map(|row| match &row.offer {
        Offer::Take(id) => Some(id.clone()),
        _ => None,
    });
    Choice {
        rows: rows.collect(),
        people: new.iter().map(|side| side.theirs.clone()).collect(),
    }
}

#[test]
fn each_comparison_says_what_is_expected() {
    let dir = TempDir::new("compare-examples");
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 1, "example");
    let mut wrong = Vec::new();
    for example in tables(&file, "example") {
        for key in example.keys() {
            let known = ["name", "mine", "theirs", "in_both", "says", "add", "after"];
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let name = texts(&example, "name")[0];
        let mut db = tree(&tables(&example, "mine"));
        let theirs = sent(&dir, &tables(&example, "theirs"));
        let found = theirs.compare(&db, &Answers::default());
        let says = said(&found);
        let before = everyone(&db);
        let wanted = texts(&example, "add");
        let choice = ticked(&found, |side| wanted.contains(&side.name.as_str()));
        assert_eq!(choice.people.len(), wanted.len(), "{name}: {says:?}");
        add(&mut db, &theirs, &found, &choice, "Paul Girard").unwrap();
        let after = everyone(&db);
        let expected = match example.get("after").and_then(Value::as_str) {
            Some(text) => {
                assert_eq!(text, "the same", "{name}");
                before.clone()
            }
            None => tables(&example, "after"),
        };
        let people = found.pairs.len();
        let known = example["in_both"].as_integer();
        assert_eq!(known, i64::try_from(people).ok(), "{name}: {says:?}");
        if says != texts(&example, "says") || after != expected {
            let people: Vec<String> = match after == before {
                true => Vec::new(),
                false => after.iter().map(ToString::to_string).collect(),
            };
            let says = Value::from(says);
            wrong.push(format!(
                "## {name}\n{}said\nsays = {says}",
                people.join("--\n")
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Whatever the tree, it has nothing to learn from itself, and nobody is taken for someone else.
#[test]
fn a_tree_says_nothing_more_than_itself() {
    let dir = TempDir::new("compare-itself");
    drawn::runner(60)
        .run(&drawn::people(), |people| {
            let found = sent(&dir, &people).compare(&tree(&people), &Answers::default());
            prop_assert_eq!((found.common.len(), found.absent.len()), (0, 0));
            // Those it is not sure of are the ones of whom too little is known.
            for (theirs, mine) in &found.pairs {
                prop_assert_eq!(theirs, mine);
            }
            for doubt in &found.doubts {
                prop_assert_eq!(&doubt.names.0, &doubt.names.1);
            }
            Ok(())
        })
        .unwrap();
}

/// Each thing said of each person, as "name, key: text", without the dates and places, which may be said more exactly.
fn facts(db: &DbGeneric) -> BTreeSet<String> {
    let mut facts = BTreeSet::new();
    for about in everyone(db) {
        let name = texts(&about, "name")[0];
        for key in about.keys() {
            for text in texts(&about, key) {
                facts.insert(format!("{name}, {key}: {text}"));
            }
        }
    }
    facts
}

/// Taking all that another tree offers loses nothing of mine but a date said more exactly, shows nothing that is taken from someone they have as private, and a second comparison has nothing more to tick.
#[test]
fn taking_loses_nothing_and_leaves_nothing() {
    let dir = TempDir::new("compare-drawn");
    drawn::runner(60)
        .run(&(drawn::people(), drawn::people()), |(mine, theirs)| {
            let mut db = tree(&mine);
            // Those whom they have as private.
            let hidden: Vec<String> = theirs
                .iter()
                .filter(|about| about.contains_key("private"))
                .map(|about| format!("{}, ", texts(about, "name")[0]))
                .collect();
            let theirs = sent(&dir, &theirs);
            let before = facts(&db);
            let found = theirs.compare(&db, &Answers::default());
            // The events whose date is said more exactly: "Martin, A, birth: ".
            let mut more_exact = Vec::new();
            for side in &found.common {
                let me = describe(&db, side.mine.as_ref().unwrap());
                let rows = side.rows.iter();
                for row in rows.filter(|row| row.default && row.change == Change::Refine) {
                    let Field::Date(kind, _) = &row.field else {
                        panic!("{row:?}");
                    };
                    let fact = FACTS.iter().find(|(_, k)| k == kind).expect("a fact").0;
                    more_exact.push(format!("{}, {fact}: ", texts(&me, "name")[0]));
                }
            }
            add(
                &mut db,
                &theirs,
                &found,
                &ticked(&found, |_| true),
                "Paul Girard",
            )
            .unwrap();
            let after = facts(&db);
            for of in &hidden {
                if after.contains(&format!("{of}private: yes")) {
                    continue;
                }
                let new = after
                    .difference(&before)
                    .filter(|fact| fact.starts_with(of));
                for fact in new {
                    let key = fact[of.len()..].split(": ").next().unwrap();
                    let is_said = FACTS.iter().any(|(k, _)| *k == key) || key == "marriage";
                    prop_assert!(!is_said || fact.contains("[private]"), "{fact}");
                }
            }
            for lost in before.difference(&after) {
                let event = more_exact.iter().position(|event| lost.starts_with(event));
                prop_assert!(event.is_some(), "{lost}");
                // Each allows for one loss, and the place is still there.
                let event = more_exact.remove(event.unwrap());
                let place = lost[event.len()..].split_once(", ").map_or("", |(_, p)| p);
                let mut now = after.iter().filter(|fact| fact.starts_with(&event));
                prop_assert!(now.any(|fact| fact.ends_with(place)), "{lost}");
            }
            let again = theirs.compare(&db, &Answers::default());
            prop_assert_eq!(ticked(&again, |_| true).rows.len(), 0, "{:?}", said(&again));
            prop_assert_eq!(again.absent.len(), 0);
            Ok(())
        })
        .unwrap();
}
