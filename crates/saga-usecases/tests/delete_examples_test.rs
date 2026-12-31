//! What goes and what stays when something is deleted: the examples of `docs/specs/examples/delete.toml`, which the user reads, and trees drawn at random. The specification is `docs/specs/supprimer.md`.

mod common;

use common::invented::{everyone, tables, texts, tree, unused};
use common::{actions, drawn};
use proptest::prelude::*;
use saga_calc::tool::removeunused::collect_unused;
use saga_db::dbconst::ALL_KEYS;
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/delete.toml");

#[test]
fn each_deletion_leaves_what_is_expected() {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 1, "example");
    let mut wrong = Vec::new();
    for example in tables(&file, "example") {
        for key in example.keys() {
            let known = ["name", "tree", "delete", "after", "unused", "refused"];
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let name = texts(&example, "name")[0];
        let mut db = tree(&tables(&example, "tree"));
        let before = everyone(&db);
        assert_eq!(unused(&db), Vec::<String>::new(), "{name}");
        let mut what = texts(&example, "delete").into_iter();
        let done = what.try_for_each(|what| actions::delete(&mut db, what));
        let refused = done.err().unwrap_or_default();
        let expected = texts(&example, "refused").concat();
        assert!(refused.contains(&expected), "{name}: {refused}");
        assert_eq!(refused.is_empty(), expected.is_empty(), "{name}: {refused}");
        if !refused.is_empty() {
            assert_eq!(everyone(&db), before, "{name}");
            continue;
        }
        let found = (everyone(&db), unused(&db));
        // The tool that removes what is unused finds them all.
        let rows = collect_unused(&db, [true; 7]).unwrap();
        assert_eq!(rows.len(), found.1.len(), "{name}: {rows:?}");
        if found != (tables(&example, "after"), own(&texts(&example, "unused"))) {
            let people: Vec<String> = found.0.iter().map(ToString::to_string).collect();
            let unused = Value::from(found.1);
            wrong.push(format!(
                "## {name}\n{}unused = {unused}",
                people.join("--\n")
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn own(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_owned()).collect()
}

/// Whatever is deleted, nothing leads to it any more, everyone else is still there, and what leads somewhere is led back to.
#[test]
fn nothing_leads_to_what_is_deleted() {
    drawn::runner(150)
        .run(
            &(drawn::people(), any::<prop::sample::Index>()),
            |(people, which)| {
                let mut db = tree(&people);
                let all: Vec<_> = ALL_KEYS
                    .iter()
                    .flat_map(|key| db.get_handles(*key).into_iter().map(|h| (*key, h)))
                    .collect();
                let (key, handle) = which.get(&all).clone();
                let known = db.get_number_of_people();
                let done = actions::delete_record(&mut db, key, &handle);
                prop_assert!(done.is_ok(), "{done:?}");
                prop_assert!(!db.has_handle(key, &handle));
                prop_assert!(db.find_backlink_handles(&handle, None).is_empty());
                prop_assert_eq!(actions::astray(&db), Vec::<String>::new());
                prop_assert_eq!(actions::one_way(&db), Vec::<String>::new());
                let gone = usize::from(key == saga_db::dbconst::ObjKey::Person);
                prop_assert_eq!(db.get_number_of_people(), known - gone);
                Ok(())
            },
        )
        .unwrap();
}
