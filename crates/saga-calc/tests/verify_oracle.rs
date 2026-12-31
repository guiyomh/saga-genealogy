//! gramps/plugins/tool/verify.py, "Verify the Data", against Gramps (`port/tools/oracle/verify_fixture.py`): every result and the line the command line prints, in Gramps' order, on example.gramps and the synthetic relationship tree, with the default options and with tight limits.

mod common;

use std::path::Path;

use saga_calc::dbread::ReadDb;
use saga_calc::tool::verify::{Verify, VerifyOptions, VerifyResult};
use saga_db::generic::DbGeneric;
use saga_xml::importxml::{ImportOptions, import_data};
use serde_json::{Value, json};

const FIXED_TIME: f64 = 1775692800.0;

fn options(record: &Value) -> VerifyOptions {
    let n = |key: &str| record[key].as_i64().unwrap();
    VerifyOptions {
        oldage: n("oldage"),
        hwdif: n("hwdif"),
        cspace: n("cspace"),
        cbspan: n("cbspan"),
        yngmar: n("yngmar"),
        oldmar: n("oldmar"),
        oldmom: n("oldmom"),
        yngmom: n("yngmom"),
        yngdad: n("yngdad"),
        olddad: n("olddad"),
        wedder: n("wedder"),
        mxchildmom: n("mxchildmom"),
        mxchilddad: n("mxchilddad"),
        lngwdw: n("lngwdw"),
        oldunm: n("oldunm"),
        estimate_age: n("estimate_age") != 0,
        invdate: n("invdate") != 0,
    }
}

fn check(db: &dyn ReadDb, record: &Value, tree: &str) {
    for name in ["default", "tight"] {
        let results = Verify::run_the_tool(db, options(&record["options"][name])).unwrap();
        // Saga says when there are too many children; in Gramps this rule never fires (`docs/specs/verifier.md`).
        let too_many = |r: &&VerifyResult| r.rule_id.0 == 12;
        assert!(
            name == "default" || results.iter().any(|r| too_many(&r)),
            "{tree} {name}: rule 12"
        );
        let ours: Vec<Value> = results
            .iter()
            .filter(|r| !too_many(r))
            .map(|r| {
                json!([
                    r.msg,
                    r.saga_id,
                    r.name,
                    r.the_type,
                    [r.rule_id.0, r.rule_id.1],
                    r.severity,
                    r.handle,
                    r.cli_line()
                ])
            })
            .collect();
        let theirs = record[tree][name].as_array().unwrap();
        for (i, (a, b)) in ours.iter().zip(theirs).enumerate() {
            assert_eq!(a, b, "{tree} {name}: result {i}");
        }
        assert_eq!(ours.len(), theirs.len(), "{tree} {name}: number of results");
    }
}

#[test]
fn verify_matches_gramps_on_example() {
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    let record = common::fixture("verify_oracle.json");
    check(common::shared_example_db(), &record, "example");
}

#[test]
fn verify_matches_gramps_on_the_synthetic_tree() {
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    let record = common::fixture("verify_oracle.json");
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/relationship_tree.gramps");
    let mut db = DbGeneric::new();
    import_data(&mut db, &path.to_string_lossy(), &ImportOptions::default()).unwrap();
    check(&db, &record, "tree");
}

#[test]
fn default_options_are_gramps() {
    let record = common::fixture("verify_oracle.json");
    assert_eq!(
        VerifyOptions::default(),
        options(&record["options"]["default"])
    );
}
