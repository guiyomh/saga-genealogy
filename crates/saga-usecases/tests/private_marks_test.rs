//! What is private is still private after a GEDCOM export and its import, whatever it is: a person, a name, the age at an event… Gramps' example, which has every kind of record, is marked one kind of thing at a time. The specification is `docs/specs/ne-rien-perdre.md`.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::TempDir;
use saga_db::dbconst::{ALL_KEYS, ObjKey};
use saga_db::user::NoUser;
use saga_db::{DbGeneric, DbTxn};
use saga_model::baseobj::FromState;
use saga_usecases::exchange::{ExportChoice, ExportFormat, export_tree, import_file};
use serde_json::Value;

/// How many things of each kind are private, and how many there are.
type Counts = BTreeMap<String, (usize, usize)>;

/// Visit each thing that can be private, with its kind: "Name", "Event/Attribute" for what is in another…
fn visit(value: &mut Value, within: &str, seen: &mut dyn FnMut(&str, &mut Value)) {
    match value {
        Value::Object(map) => {
            let class = map.get("_class").and_then(Value::as_str);
            let kind = match (class, within) {
                (Some(class), "") => class.to_owned(),
                (Some(class), _) => format!("{within}/{class}"),
                (None, _) => within.to_owned(),
            };
            if let Some(private) = map.get_mut("private") {
                seen(&kind, private);
            }
            map.values_mut().for_each(|v| visit(v, &kind, seen));
        }
        Value::Array(list) => list.iter_mut().for_each(|v| visit(v, within, seen)),
        _ => {}
    }
}

fn counts(db: &DbGeneric) -> Counts {
    let mut counts = Counts::new();
    for key in ALL_KEYS {
        for row in db.iter_raw_data(key) {
            visit(&mut row.unwrap().1, "", &mut |kind, private| {
                let count = counts.entry(kind.to_owned()).or_default();
                count.0 += usize::from(private.as_bool() == Some(true));
                count.1 += 1;
            });
        }
    }
    counts
}

/// Mark the things of these kinds, and nothing else.
fn mark(db: &mut DbGeneric, private_kinds: &BTreeSet<&String>) {
    let mut trans: DbTxn = db.transaction_begin("Mark", true);
    macro_rules! mark {
        ($($key:ident),*) => {$(
            for (_, mut value) in db.iter_raw_data(ObjKey::$key).map(Result::unwrap).collect::<Vec<_>>() {
                visit(&mut value, "", &mut |kind, private| {
                    *private = private_kinds.iter().any(|k| *k == kind).into();
                });
                let mut object = $key::default();
                object.set_object_state(&value).unwrap();
                db.commit_base(&mut object, &mut trans, None);
            }
        )*};
    }
    use saga_model::{
        citation::Citation, event::Event, family::Family, media::Media, note::Note, person::Person,
        place::Place, repo::Repository, src::Source,
    };
    mark!(
        Person, Family, Event, Place, Source, Citation, Repository, Media, Note
    );
    db.transaction_commit(&mut trans).unwrap();
}

fn sent(dir: &TempDir, db: &DbGeneric) -> DbGeneric {
    let choice = ExportChoice {
        format: ExportFormat::Gedcom,
        hide_living: false,
        private: false,
        ..ExportChoice::default()
    };
    let report = export_tree(db, &dir.file("sent"), &choice, &mut NoUser).unwrap();
    let mut back = DbGeneric::new();
    import_file(&mut back, &report.path, None, Box::new(NoUser)).unwrap();
    back
}

/// How many of `all` things of this kind come back private, when `asked` says whether its kind was marked.
fn expected(kind: &str, asked: bool, all: usize) -> usize {
    match kind {
        // GEDCOM has no reference to an event: the event is private instead, here the 665 of the families.
        "Family/EventRef" => 0,
        // The reference of a witness has its own mark.
        "Person/EventRef" => usize::from(asked),
        "Event" if !asked => 665,
        // The images of the places of events, five of them, come back on the events, each with its attribute.
        "Event/MediaRef" | "Event/MediaRef/Attribute" => [5, 1][usize::from(asked)],
        // The import adds seven notes of its own, about the images it does not find.
        "Note" if asked => all - 7,
        _ if asked => all,
        _ => 0,
    }
}

/// Half of the kinds of things are private, then the other half: what is private stays so, and nothing else becomes private.
#[test]
fn what_is_private_stays_private() {
    let dir = TempDir::new("private-marks");
    let mut db = common::example_db();
    let kinds: Vec<String> = counts(&db).into_keys().collect();
    let mut wrong = Vec::new();
    for half in 0..2 {
        let private: BTreeSet<&String> = kinds.iter().skip(half).step_by(2).collect();
        mark(&mut db, &private);
        let back = counts(&sent(&dir, &db));
        for (kind, (marked, all)) in back {
            let expected = expected(&kind, private.contains(&kind), all);
            if marked != expected {
                wrong.push(format!("{kind}: {marked} of {all}, not {expected}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
