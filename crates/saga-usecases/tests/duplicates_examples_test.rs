//! The people, the places and the records that Saga proposes as duplicates: the examples of `docs/specs/examples/duplicates.toml`, which the user reads. The specification is `docs/specs/doublons.md`.

mod common;

use std::collections::{BTreeSet, HashMap, HashSet};

use common::invented::{Invented, dated, table, texts};
use saga_calc::tool::{alikeplaces, duplicaterecords};
use saga_db::DbGeneric;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventtype::EventType;
use saga_model::note::Note;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_usecases::merge::{DuplicatePair, find_duplicates, thresholds};
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/duplicates.toml");

fn examples(kind: &str) -> Vec<Table> {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 4, "people, list, places and records");
    tables(&file, kind)
}

fn tables(table: &Table, key: &str) -> Vec<Table> {
    let list = table[key].as_array().expect("a list");
    assert!(!list.is_empty(), "{key} is empty");
    let table = |value: &Value| value.as_table().expect("a table").clone();
    list.iter().map(table).collect()
}

/// The pairs of the people of the examples, whose number starts with "I": their relatives may be proposed too.
fn pairs(db: &DbGeneric, threshold: f64) -> Vec<DuplicatePair> {
    let mut pairs = find_duplicates(db, threshold, true, &HashSet::new()).unwrap();
    pairs.retain(|p| p.first.saga_id.starts_with('I') && p.second.saga_id.starts_with('I'));
    pairs
}

#[test]
fn two_people_look_alike_as_much_as_expected() {
    let thresholds = thresholds();
    let values: Vec<f64> = thresholds.iter().map(|(value, _)| *value).collect();
    assert_eq!(values, [0.25, 1.0, 2.0]);
    let mut wrong = Vec::new();
    for rule in examples("people") {
        for example in tables(&rule, "examples") {
            assert_eq!(example.len(), 3, "a, b and score: {example}");
            let expected = &example["score"];
            let whole = |n: i64| f64::from(i32::try_from(n).unwrap());
            let expected = expected
                .as_float()
                .or_else(|| expected.as_integer().map(whole));
            let expected = expected.expect("a number");
            // Whichever of the two is met first.
            for (first, second) in [("a", "b"), ("b", "a")] {
                let mut tree = Invented::new();
                tree.person("I1", table(&example, first));
                tree.person("I2", table(&example, second));
                let db = tree.done();
                for (threshold, label) in &thresholds {
                    let found: Vec<f64> = pairs(&db, *threshold).iter().map(|p| p.score).collect();
                    let wanted: &[f64] = match expected >= *threshold {
                        true => &[expected],
                        false => &[],
                    };
                    if found != wanted {
                        wrong.push(format!(
                            "{}\n  {example} at {label}: {found:?}",
                            rule["name"]
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn several_people_give_the_expected_pairs() {
    for example in examples("list") {
        let mut tree = Invented::new();
        for (rank, name) in (1..).zip(texts(&example, "records")) {
            let about = Table::from_iter([("name".to_owned(), Value::from(name))]);
            tree.person(&format!("I{rank}"), &about);
        }
        let db = tree.done();
        let found: BTreeSet<String> = pairs(&db, 0.25)
            .iter()
            .map(|p| {
                let mut ranks = [&p.first, &p.second].map(|c| c.saga_id.replace('I', ""));
                ranks.sort();
                ranks.join(" and ")
            })
            .collect();
        let expected = texts(&example, "pairs");
        let expected = expected.into_iter().map(str::to_owned).collect();
        assert_eq!(found, expected, "{}", example["name"]);
    }
}

#[test]
fn the_places_are_grouped_as_expected() {
    for example in examples("places") {
        let mut db = DbGeneric::new();
        let mut names = HashMap::new();
        for name in texts(&example, "records") {
            let mut place = Place {
                name: PlaceName {
                    value: name.to_owned(),
                    ..PlaceName::new()
                },
                ..Place::new()
            };
            let handle = db.with_txn("place", |db, trans| db.add(&mut place, trans, true));
            names.insert(handle.unwrap(), name);
        }
        let found: BTreeSet<BTreeSet<&str>> = alikeplaces::find(&db, &[])
            .unwrap()
            .iter()
            .map(|alike| alike.handles.iter().map(|h| names[h]).collect())
            .collect();
        let expected = example["groups"].as_array().expect("a list of groups");
        let expected = expected
            .iter()
            .map(|group| {
                let group = group.as_array().expect("a group");
                group.iter().map(|n| n.as_str().expect("a name")).collect()
            })
            .collect();
        assert_eq!(found, expected, "{}", example["name"]);
    }
}

/// A tree with one source, cited as the example says.
fn records(citations: &[Table]) -> DbGeneric {
    let mut db = DbGeneric::new();
    let mut events: HashMap<&str, Event> = HashMap::new();
    let mut trans = db.transaction_begin("", true);
    let mut source = Source::new();
    source.title = "Registre".to_owned();
    let source = db.add_source(&mut source, &mut trans, true).unwrap();
    for about in citations {
        for key in about.keys() {
            assert!(["page", "proves", "link"].contains(&key.as_str()), "{key}");
        }
        let mut citation = Citation::new();
        citation.page = texts(about, "page")[0].to_owned();
        citation.source_handle = Some(source.clone());
        for link in texts(about, "link") {
            let note = db.add_note(&mut Note::new(link), &mut trans, true);
            citation.note_list.push(note.unwrap());
        }
        let citation = db.add_citation(&mut citation, &mut trans, true).unwrap();
        let proved = texts(about, "proves")[0];
        let event = events.entry(proved).or_insert_with(|| {
            let (kind, rest) = proved.split_once(' ').expect("a kind");
            let (year, _) = rest.split_once(" of ").expect("a year and someone");
            let mut event = Event::new();
            event.r#type = EventType::from_value(match kind {
                "birth" => EventType::BIRTH,
                "baptism" => EventType::BAPTISM,
                "marriage" => EventType::MARRIAGE,
                "death" => EventType::DEATH,
                other => panic!("unknown kind {other}"),
            });
            event.date = dated(year);
            event
        });
        event.citation_list.push(citation);
    }
    for event in events.values_mut() {
        db.add_event(event, &mut trans, true).unwrap();
    }
    db.transaction_commit(&mut trans).unwrap();
    db
}

#[test]
fn the_records_are_proposed_for_the_expected_reason() {
    use duplicaterecords::GroupKind;
    for example in examples("records") {
        let citations = tables(&example, "citations");
        let groups = duplicaterecords::find(&records(&citations));
        let found: Vec<(GroupKind, usize)> =
            groups.iter().map(|g| (g.kind, g.citations.len())).collect();
        let kind = match texts(&example, "expected")[0] {
            "nothing" => None,
            "same record" => Some(GroupKind::Same),
            "same link" => Some(GroupKind::SameLink),
            "one record over several pages" => Some(GroupKind::Pages),
            "doubtful" => Some(GroupKind::Doubtful),
            "missing number" => Some(GroupKind::NoNumber),
            other => panic!("unknown answer {other}"),
        };
        let expected = Vec::from_iter(kind.map(|kind| (kind, citations.len())));
        assert_eq!(found, expected, "{}", example["name"]);
    }
}
