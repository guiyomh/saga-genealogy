//! What a filtered export writes of trees drawn at random (`saga_usecases::exchange::export_tree`): nothing that is hidden, no reference to it, and everyone else. `export_privacy_test.rs` checks every part of a record on one tree; here the shapes of the families vary. The specification is `docs/specs/confidentialite.md`.
//!
//! Every birth is known, so that who is living needs no estimate: `personne-vivante.toml` has the examples of those. The day, the language and the draw are fixed: the trees are the same on every run.

mod common;

use std::collections::BTreeSet;

use common::TempDir;
use common::written::{dangling, words};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use saga_date::Date;
use saga_db::user::NoUser;
use saga_db::{DbGeneric, DbObject, DbTxn};
use saga_model::childref::ChildRef;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surname::Surname;
use saga_usecases::exchange::{self, ExportChoice, ExportFormat};

/// The day of the exports, 2026-12-31, and the last year of birth of those who are 110 by then.
const DAY: f64 = 1_798_675_200.0;
const LAST_DEAD_BIRTH: i64 = 1916;

#[derive(Debug, Clone)]
struct Someone {
    private: bool,
    born: i64,
    /// A death is recorded, with its year or without a date.
    death: Option<Option<i64>>,
    /// Whether their name is private, their occupation and their note.
    private_name: bool,
    private_occupation: bool,
    private_note: bool,
}

impl Someone {
    fn living(&self) -> bool {
        self.death.is_none() && self.born > LAST_DEAD_BIRTH
    }
}

/// A family of the people at these places in the list; a place too far wraps round.
#[derive(Debug, Clone)]
struct Household {
    private: bool,
    father: usize,
    mother: usize,
    children: BTreeSet<usize>,
}

#[derive(Debug, Clone)]
struct Tree {
    people: Vec<Someone>,
    families: Vec<Household>,
}

impl Tree {
    /// The father, the mother and the children of a family: one person has one place in it.
    fn members(&self, family: &Household) -> (usize, Option<usize>, BTreeSet<usize>) {
        let place = |n: usize| n % self.people.len();
        let father = place(family.father);
        let mother = Some(place(family.mother)).filter(|mother| *mother != father);
        let children = family.children.iter().map(|child| place(*child));
        let children = children.filter(|child| *child != father && Some(*child) != mother);
        (father, mother, children.collect())
    }
}

fn someone() -> impl Strategy<Value = Someone> {
    let death = prop_oneof![
        2 => Just(None),
        1 => Just(Some(None)),
        2 => (0i64..90).prop_map(|age| Some(Some(age))),
    ];
    (
        any::<bool>(),
        1700i64..2026,
        death,
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(private, born, death, private_name, private_occupation, private_note)| Someone {
                private,
                born,
                death: death.map(|age| age.map(|age: i64| (born + age).min(2025))),
                private_name,
                private_occupation,
                private_note,
            },
        )
}

fn trees() -> impl Strategy<Value = Tree> {
    let household = (
        any::<bool>(),
        0usize..8,
        0usize..8,
        proptest::collection::btree_set(0usize..8, 0..4),
    )
        .prop_map(|(private, father, mother, children)| Household {
            private,
            father,
            mother,
            children,
        });
    (
        proptest::collection::vec(someone(), 2..8),
        proptest::collection::vec(household, 0..5),
    )
        .prop_map(|(people, families)| Tree { people, families })
}

struct Builder {
    db: DbGeneric,
    txn: DbTxn,
}

impl Builder {
    fn add<T: DbObject>(&mut self, mut object: T) {
        self.db.commit(&mut object, &mut self.txn, Some(1.0));
    }

    fn event(&mut self, id: &str, r#type: i32, year: Option<i64>, private: bool) -> EventRef {
        let mut date = Date::new();
        if let Some(year) = year {
            date.set_year(year);
        }
        self.add(Event {
            handle: Some(id.to_owned()),
            saga_id: Some(id.to_owned()),
            private,
            r#type: EventType::from_value(r#type),
            date,
            description: format!("TEXT{id}"),
            ..Event::new()
        });
        EventRef {
            r#ref: Some(id.to_owned()),
            ..EventRef::default()
        }
    }

    fn note(&mut self, id: &str, private: bool) -> String {
        let mut note = Note::new(&format!("TEXT{id}"));
        note.handle = Some(id.to_owned());
        note.saga_id = Some(id.to_owned());
        note.private = private;
        self.add(note);
        id.to_owned()
    }
}

/// The tree in a database. The texts of the person `n` start with `TEXTP{n}x`, those of the family `n` with `TEXTF{n}x`.
fn database(tree: &Tree) -> DbGeneric {
    let mut db = DbGeneric::new();
    let txn = db.transaction_begin("", true);
    let mut b = Builder { db, txn };
    let mut people = Vec::new();
    for (n, who) in tree.people.iter().enumerate() {
        let id = |what: &str| format!("P{n}x{what}");
        let mut events = vec![
            b.event(&id("birth"), EventType::BIRTH, Some(who.born), false),
            b.event(
                &id("work"),
                EventType::OCCUPATION,
                None,
                who.private_occupation,
            ),
        ];
        if let Some(year) = who.death {
            events.push(b.event(&id("death"), EventType::DEATH, year, false));
        }
        people.push(Person {
            handle: Some(id("person")),
            saga_id: Some(id("person")),
            private: who.private,
            gender: Person::MALE,
            primary_name: Name {
                private: who.private_name,
                first_name: format!("TEXT{}", id("name")),
                surname_list: vec![Surname {
                    surname: format!("TEXT{}", id("surname")),
                    ..Surname::default()
                }],
                ..Name::default()
            },
            birth_ref_index: 0,
            death_ref_index: if who.death.is_some() { 2 } else { -1 },
            event_ref_list: events,
            note_list: vec![b.note(&id("note"), who.private_note)],
            ..Person::new()
        });
    }
    for (n, family) in tree.families.iter().enumerate() {
        let id = |what: &str| format!("F{n}x{what}");
        let (father, mother, children) = tree.members(family);
        for parent in std::iter::once(father).chain(mother) {
            people[parent].family_list.push(id("family"));
        }
        for child in &children {
            people[*child].parent_family_list.push(id("family"));
        }
        let wedding = b.event(&id("wedding"), EventType::MARRIAGE, None, false);
        let family = Family {
            handle: Some(id("family")),
            saga_id: Some(id("family")),
            private: family.private,
            father_handle: people[father].handle.clone(),
            mother_handle: mother.and_then(|mother| people[mother].handle.clone()),
            child_ref_list: children
                .iter()
                .map(|child| ChildRef {
                    r#ref: people[*child].handle.clone(),
                    ..ChildRef::default()
                })
                .collect(),
            event_ref_list: vec![wedding],
            note_list: vec![b.note(&id("note"), false)],
            ..Family::new()
        };
        b.add(family);
    }
    for person in people {
        b.add(person);
    }
    let Builder { mut db, mut txn } = b;
    db.transaction_commit(&mut txn).unwrap();
    db
}

/// The texts that must be in an export with `choice`, and those that must not.
fn expected(tree: &Tree, choice: &ExportChoice) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut shown, mut hidden) = (BTreeSet::new(), BTreeSet::new());
    let mut sort = |id: String, is_hidden: bool| {
        let texts = if is_hidden { &mut hidden } else { &mut shown };
        texts.insert(format!("TEXT{id}"));
    };
    let out = |who: &Someone| choice.private && who.private || choice.hide_living && who.living();
    for (n, who) in tree.people.iter().enumerate() {
        let gone = out(who);
        for name in ["name", "surname"] {
            let is_hidden = gone || choice.private && who.private_name;
            sort(format!("P{n}x{name}"), is_hidden);
        }
        sort(format!("P{n}xbirth"), gone);
        if who.death.is_some() {
            sort(format!("P{n}xdeath"), gone);
        }
        sort(
            format!("P{n}xwork"),
            gone || choice.private && who.private_occupation,
        );
        sort(
            format!("P{n}xnote"),
            gone || choice.private && who.private_note,
        );
    }
    for (n, family) in tree.families.iter().enumerate() {
        let (father, mother, children) = tree.members(family);
        let parents: Vec<_> = std::iter::once(father).chain(mother).collect();
        let who = |n: &usize| &tree.people[*n];
        let gone = choice.private && family.private
            || parents.iter().chain(&children).all(|n| out(who(n)));
        // Known, left as it is (`docs/specs/confidentialite.md`): with both filters, the private one hides a parent who is private and living, and the wedding stays.
        let living = |parent: &Someone| parent.living() && !(choice.private && parent.private);
        let of_the_living = choice.hide_living && parents.iter().any(|n| living(who(n)));
        sort(format!("F{n}xwedding"), gone || of_the_living);
        // Known too: only the events of a living person's union are left out, not its notes.
        sort(format!("F{n}xnote"), gone);
    }
    (shown, hidden)
}

#[test]
fn a_filtered_export_hides_what_it_must_and_nothing_else() {
    saga_db::clock::set_fixed(Some(DAY));
    let dir = TempDir::new("export-random");
    let mut runner = TestRunner::new_with_rng(
        Config {
            cases: 150,
            failure_persistence: None,
            ..Config::default()
        },
        TestRng::deterministic_rng(RngAlgorithm::ChaCha),
    );
    runner
        .run(&trees(), |tree| {
            let db = database(&tree);
            for (private, hide_living) in [(true, false), (false, true), (true, true)] {
                for (format, file) in [
                    (ExportFormat::GrampsXml, "out.gramps"),
                    (ExportFormat::Gedcom, "out.ged"),
                ] {
                    let choice = ExportChoice {
                        format,
                        compress: false,
                        private,
                        hide_living,
                        ..ExportChoice::default()
                    };
                    let path = dir.file(file);
                    exchange::export_tree(&db, &path, &choice, &mut NoUser)
                        .map_err(|errors| TestCaseError::fail(errors.join("\n")))?;
                    let text = std::fs::read_to_string(path).unwrap();
                    let written = words(&text, "TEXT");
                    let (shown, hidden) = expected(&tree, &choice);
                    let of = format!("{format:?}, private {private}, living {hide_living}");
                    let leaked: Vec<_> = hidden.intersection(&written).collect();
                    prop_assert!(leaked.is_empty(), "{of}: hidden but written: {leaked:?}");
                    let lost: Vec<_> = shown.difference(&written).collect();
                    prop_assert!(lost.is_empty(), "{of}: lost: {lost:?}");
                    let nowhere = dangling(&text, format);
                    prop_assert!(nowhere.is_empty(), "{of}: to nothing: {nowhere:?}");
                }
            }
            Ok(())
        })
        .unwrap();
}
