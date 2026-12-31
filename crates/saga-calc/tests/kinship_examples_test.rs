//! What a relationship is called: the examples of `docs/specs/examples/kinship.toml`, which the user reads, and families drawn at random. The specification is `docs/specs/parente.md`.
//!
//! The language and the draw are fixed: the answers are the same on every run.

use std::collections::{BTreeMap, HashMap};

use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use saga_calc::relationship::{RelationshipCalculator, get_relationship_calculator};
use saga_calc::sagalocale::SagaLocale;
use saga_db::DbGeneric;
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::person::{Gender, Person};
use saga_model::sagatype::SagaType;
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/kinship.toml");

/// The people of an invented tree, by name.
#[derive(Default)]
struct People(BTreeMap<String, Person>);

impl People {
    fn get(&mut self, name: &str, gender: Gender) -> &mut Person {
        let person = self.0.entry(name.to_owned()).or_insert_with(|| Person {
            handle: Some(name.to_owned()),
            saga_id: Some(name.to_owned()),
            gender,
            ..Person::new()
        });
        assert_eq!(person.gender, gender, "{name}");
        person
    }
}

fn french() -> SagaLocale {
    let var = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    SagaLocale::from_vars(&BTreeMap::from([
        var("LANG", "fr_FR.UTF-8"),
        var("LANGUAGE", "fr"),
    ]))
}

fn calculator() -> RelationshipCalculator {
    get_relationship_calculator(true, Some(&french()))
}

fn list<'a>(table: &'a Table, key: &str) -> &'a [Value] {
    table[key].as_array().expect("a list")
}

fn text<'a>(table: &'a Table, key: &str) -> &'a str {
    table[key].as_str().expect("a text")
}

fn examples() -> Table {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 3, "family, rule and several");
    file
}

/// The tree that the families of the file describe.
fn tree(file: &Table) -> DbGeneric {
    let mut db = DbGeneric::new();
    let mut txn = db.transaction_begin("", true);
    let mut people = People::default();
    for (index, family) in list(file, "family").iter().enumerate() {
        let family = family.as_table().expect("a family");
        let id = format!("F{index}");
        let (father, mother) = (text(family, "father"), text(family, "mother"));
        for (name, gender) in [(father, Gender::Male), (mother, Gender::Female)] {
            people.get(name, gender).family_list.push(id.clone());
        }
        let mut made = Family {
            handle: Some(id.clone()),
            saga_id: Some(id.clone()),
            father_handle: Some(father.to_owned()),
            mother_handle: Some(mother.to_owned()),
            ..Family::new()
        };
        for (key, value) in family {
            let (gender, link) = match key.as_str() {
                "father" | "mother" | "union" => continue,
                "sons" => (Gender::Male, ChildRefType::BIRTH),
                "daughters" => (Gender::Female, ChildRefType::BIRTH),
                "adopted_daughters" => (Gender::Female, ChildRefType::ADOPTED),
                other => panic!("unknown key {other}"),
            };
            for name in value.as_array().expect("children") {
                let name = name.as_str().expect("a name");
                people.get(name, gender).parent_family_list.push(id.clone());
                made.child_ref_list.push(ChildRef {
                    r#ref: Some(name.to_owned()),
                    frel: ChildRefType::from_value(link),
                    mrel: ChildRefType::from_value(link),
                    ..ChildRef::default()
                });
            }
        }
        let union = family.get("union").map(|u| u.as_str().expect("a union"));
        made.r#type = FamilyRelType::from_value(match union {
            None | Some("divorced") => FamilyRelType::MARRIED,
            Some("unmarried") => FamilyRelType::UNMARRIED,
            Some("civil union") => FamilyRelType::CIVIL_UNION,
            Some("unknown") => FamilyRelType::UNKNOWN,
            Some(other) => panic!("unknown union {other}"),
        });
        if union == Some("divorced") {
            let handle = format!("D{index}");
            let mut divorce = Event {
                handle: Some(handle.clone()),
                saga_id: Some(handle.clone()),
                r#type: EventType::from_value(EventType::DIVORCE),
                ..Event::new()
            };
            db.commit(&mut divorce, &mut txn, None);
            made.event_ref_list.push(EventRef {
                r#ref: Some(handle),
                ..EventRef::default()
            });
        }
        db.commit(&mut made, &mut txn, None);
    }
    for person in people.0.values_mut() {
        db.commit(person, &mut txn, None);
    }
    db.transaction_commit(&mut txn).unwrap();
    db
}

/// What each example of the tables `kind` asks: the rule, the person it is about, the one they are named for, the answer expected.
fn questions<'a>(
    file: &'a Table,
    kind: &str,
    db: &DbGeneric,
) -> Vec<(&'a str, [Person; 2], &'a Value)> {
    let mut questions = Vec::new();
    for rule in list(file, kind) {
        let rule = rule.as_table().expect("a rule");
        for example in list(rule, "examples") {
            let example = example.as_table().expect("an example");
            assert_eq!(example.len(), 3, "who, for and expected: {example}");
            let people = ["who", "for"].map(|key| {
                let name = text(example, key);
                db.get_person_from_handle(name)
                    .unwrap_or_else(|_| panic!("{name} is in no family"))
            });
            questions.push((text(rule, "name"), people, &example["expected"]));
        }
    }
    assert!(!questions.is_empty());
    questions
}

#[test]
fn each_relationship_is_named_as_expected() {
    let file = examples();
    let db = tree(&file);
    let mut calculator = calculator();
    let mut wrong = Vec::new();
    for (rule, [who, home], expected) in questions(&file, "rule", &db) {
        let (found, _, _) = calculator
            .get_one_relationship(&db, Some(&home), &who, Some(&french()))
            .unwrap();
        if Some(found.as_str()) != expected.as_str() {
            wrong.push(format!(
                "{rule}\n  {:?} for {:?}: {expected}, found {found:?}",
                who.handle, home.handle
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn several_relationships_are_all_given_the_closest_first() {
    let file = examples();
    let db = tree(&file);
    let mut calculator = calculator();
    for (rule, [who, home], expected) in questions(&file, "several", &db) {
        let (found, _) = calculator
            .get_all_relationships(&db, Some(&home), &who)
            .unwrap();
        let expected: Vec<&str> = expected
            .as_array()
            .expect("a list")
            .iter()
            .map(|v| v.as_str().expect("a text"))
            .collect();
        assert_eq!(found, expected, "{rule}: {:?}", who.handle);
        let (first, _, _) = calculator
            .get_one_relationship(&db, Some(&home), &who, Some(&french()))
            .unwrap();
        assert_eq!(first, expected[0], "{rule}: {:?}", who.handle);
    }
}

/// Generations of couples: the father and the mother of each couple, as numbers in the couples of the generation before.
type Generations = Vec<Vec<(usize, usize)>>;

/// Two to four couples a generation. A person is `<generation>-<couple>-<h or f>`; the couples of the first generation have no parents.
fn generations() -> impl Strategy<Value = Generations> {
    prop::collection::vec(
        prop::collection::vec((0..100usize, 0..100usize), 2..5),
        1..5,
    )
}

/// The tree of these generations, and the parents of each person.
fn random_tree(generations: &Generations) -> (DbGeneric, HashMap<String, [String; 2]>) {
    let mut db = DbGeneric::new();
    let mut txn = db.transaction_begin("", true);
    let mut people = People::default();
    let mut families: BTreeMap<String, Family> = BTreeMap::new();
    let mut parents = HashMap::new();
    let mut before = 0;
    for (level, couples) in generations.iter().enumerate() {
        for (index, &(his, hers)) in couples.iter().enumerate() {
            let id = format!("F{level}-{index}");
            let couple = [
                (format!("{level}-{index}-h"), Gender::Male, his),
                (format!("{level}-{index}-f"), Gender::Female, hers),
            ];
            families.insert(
                id.clone(),
                Family {
                    handle: Some(id.clone()),
                    saga_id: Some(id.clone()),
                    father_handle: Some(couple[0].0.clone()),
                    mother_handle: Some(couple[1].0.clone()),
                    ..Family::new()
                },
            );
            for (name, gender, from) in couple {
                let person = people.get(&name, gender);
                person.family_list.push(id.clone());
                if level > 0 {
                    let above = format!("{}-{}", level - 1, from % before);
                    person.parent_family_list.push(format!("F{above}"));
                    let family = families.get_mut(&format!("F{above}")).unwrap();
                    family.child_ref_list.push(ChildRef {
                        r#ref: Some(name.clone()),
                        ..ChildRef::default()
                    });
                    parents.insert(name, [format!("{above}-h"), format!("{above}-f")]);
                }
            }
        }
        before = couples.len();
    }
    for family in families.values_mut() {
        db.commit(family, &mut txn, None);
    }
    for person in people.0.values_mut() {
        db.commit(person, &mut txn, None);
    }
    db.transaction_commit(&mut txn).unwrap();
    (db, parents)
}

/// How many generations up each ancestor is, at the nearest, the person included.
fn ancestors(parents: &HashMap<String, [String; 2]>, person: &str) -> HashMap<String, i64> {
    let mut found = HashMap::from([(person.to_owned(), 0)]);
    let mut line = vec![person.to_owned()];
    while let Some(name) = line.pop() {
        let up = found[&name] + 1;
        for parent in parents.get(&name).into_iter().flatten() {
            if found.get(parent).is_none_or(|&known| up < known) {
                found.insert(parent.clone(), up);
                line.push(parent.clone());
            }
        }
    }
    found
}

/// Whatever the family, two people who are not a couple are related when they have an ancestor in common, or one is the ancestor of the other; the way Saga counts goes through the nearest one, and is the same from both sides.
#[test]
fn a_relationship_goes_through_the_nearest_common_ancestor() {
    let config = Config {
        cases: 40,
        failure_persistence: None,
        ..Config::default()
    };
    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    TestRunner::new_with_rng(config, rng)
        .run(&generations(), |generations| {
            let (db, parents) = random_tree(&generations);
            let mut calculator = calculator();
            let people: Vec<Person> = db.iter_people().map(Result::unwrap).collect();
            let lines: Vec<_> = people
                .iter()
                .map(|p| ancestors(&parents, p.handle.as_deref().unwrap()))
                .collect();
            let mut ways = HashMap::new();
            for (a, home) in people.iter().enumerate() {
                for (b, who) in people.iter().enumerate() {
                    let couple = home.family_list == who.family_list;
                    if couple {
                        continue;
                    }
                    let nearest = lines[a]
                        .iter()
                        .filter_map(|(name, up)| Some(up + lines[b].get(name)?))
                        .min();
                    let (words, up, down) = calculator
                        .get_one_relationship(&db, Some(home), who, Some(&french()))
                        .unwrap();
                    let pair = format!("{:?} for {:?}", who.handle, home.handle);
                    prop_assert_eq!(words.is_empty(), nearest.is_none(), "{}: {}", &pair, words);
                    if let Some(nearest) = nearest {
                        prop_assert_eq!(up + down, nearest, "{}: {}", &pair, words);
                    }
                    ways.insert((a, b), (up, down));
                }
            }
            for (&(a, b), &(up, down)) in &ways {
                prop_assert_eq!(ways[&(b, a)], (down, up), "both sides");
            }
            Ok(())
        })
        .unwrap();
}
