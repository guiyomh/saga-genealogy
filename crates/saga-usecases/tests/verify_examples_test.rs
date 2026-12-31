//! What the tool that verifies a tree finds: the examples of `docs/specs/examples/verify.toml`, which the user reads, and trees drawn at random. The specification is `docs/specs/verifier.md`.

mod common;

use common::drawn;
use common::invented::{tables, texts, tree};
use proptest::prelude::*;
use saga_calc::tool::verify::{ERROR, Verify, VerifyOptions, WARNING};
use saga_db::DbGeneric;
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/verify.toml");

/// "error: Martin, Jean: Death before birth", in the order of the texts.
fn verify(db: &DbGeneric, options: VerifyOptions) -> Vec<String> {
    let found = Verify::run_the_tool(db, options).unwrap();
    let mut said: Vec<String> = found
        .iter()
        .map(|result| {
            let severity = match result.severity {
                ERROR => "error",
                WARNING => "warning",
                other => panic!("unknown severity {other}"),
            };
            format!("{severity}: {}: {}", result.name, result.msg)
        })
        .collect();
    said.sort();
    said
}

fn options(example: &Table) -> VerifyOptions {
    let mut options = VerifyOptions::default();
    let limits = example.get("limits").and_then(Value::as_table);
    for (limit, value) in limits.into_iter().flatten() {
        assert!(options.set(limit, value.as_integer().unwrap()), "{limit}");
    }
    options
}

#[test]
fn each_tree_is_verified_as_expected() {
    // "Old age but no death" depends on the day: 31 December 2026.
    saga_db::clock::set_fixed(Some(1_798_675_200.0));
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 1, "example");
    let mut wrong = Vec::new();
    for example in tables(&file, "example") {
        for key in example.keys() {
            let known = ["name", "tree", "limits", "says"];
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let name = texts(&example, "name")[0];
        let said = verify(&tree(&tables(&example, "tree")), options(&example));
        if said != texts(&example, "says") {
            wrong.push(format!("## {name}\nsays = {}", Value::from(said)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Wider limits never find more.
#[test]
fn wider_limits_find_no_more() {
    saga_db::clock::set_fixed(Some(1_798_675_200.0));
    let mut wide = VerifyOptions::default();
    for limit in [
        "oldage", "hwdif", "cspace", "cbspan", "oldmar", "oldmom", "olddad", "oldunm",
    ] {
        assert!(wide.set(limit, 500));
    }
    for limit in ["yngmar", "yngmom", "yngdad"] {
        assert!(wide.set(limit, -500));
    }
    drawn::runner(100)
        .run(&(drawn::people(), any::<bool>()), |(people, estimate)| {
            let db = tree(&people);
            let mut wide = wide.clone();
            let mut usual = VerifyOptions::default();
            (wide.estimate_age, usual.estimate_age) = (estimate, estimate);
            let usual = verify(&db, usual);
            for found in verify(&db, wide) {
                prop_assert!(usual.contains(&found), "{found}");
            }
            Ok(())
        })
        .unwrap();
}
