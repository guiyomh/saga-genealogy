//! gramps/gen/relationship.py against Gramps, on what `port/tools/oracle/relationship_fixture.py` recorded: the strings of the English calculator, and the relationships of pairs of people of example.gramps. The fixture replaces Gramps' test functions `_test`, `_testsibling`, `_test_spouse` and `_test_plural`, which print random cases.

mod common;

use saga_calc::relationship::{
    Collapsed, English, Fam, Language, Relation, RelationshipCalculator,
};
use saga_model::person::Gender;
use std::path::Path;

use saga_db::generic::DbGeneric;
use saga_xml::importxml::{ImportOptions, import_data};
use serde_json::{Value, json};

const MAX: i64 = 30;
const GENDERS: [Gender; 3] = [Gender::Male, Gender::Female, Gender::Unknown];
const CASES: [(bool, bool, bool); 4] = [
    (true, false, false),
    (false, false, false),
    (true, true, false),
    (true, false, true),
];

/// `rel_path` of the fixture.
fn rel_path(length: i64, gender_first: i64, birth: bool) -> String {
    if length == 0 {
        return String::new();
    }
    let mut steps: String = (0..length - 1)
        .map(|i| {
            if (i + gender_first) % 2 == 0 {
                'f'
            } else {
                'm'
            }
        })
        .collect();
    steps.push('a');
    if !birth {
        let first = steps.remove(0).to_ascii_uppercase();
        steps.insert(0, first);
    }
    steps
}

/// `strings` of the fixture, for a language.
fn strings(language: &dyn Language) -> Value {
    let trans = saga_i18n::glocale();
    let mut single = Vec::new();
    for ga in 0..MAX {
        for gb in 0..MAX {
            for gender_b in GENDERS {
                for (only_birth, in_law_a, in_law_b) in CASES {
                    let rel_a = rel_path(ga, ga % 2, only_birth);
                    let rel_b = rel_path(gb, gb % 2, true);
                    single.push(
                        language
                            .get_single_relationship_string(
                                ga,
                                gb,
                                Gender::Male,
                                gender_b,
                                &rel_a,
                                &rel_b,
                                only_birth,
                                in_law_a,
                                in_law_b,
                            )
                            .unwrap(),
                    );
                }
            }
        }
    }
    let mut plural = Vec::new();
    for ga in 0..MAX {
        for gb in 0..MAX {
            for in_law_b in [false, true] {
                plural.push(
                    language
                        .get_plural_relationship_string(
                            ga,
                            gb,
                            &rel_path(ga, 0, true),
                            &rel_path(gb, 1, true),
                            true,
                            false,
                            in_law_b,
                        )
                        .unwrap(),
                );
            }
        }
    }
    let mut sibling = Vec::new();
    for gender_b in GENDERS {
        for in_law in [false, true] {
            for sib_type in 0..5 {
                sibling.push(
                    language
                        .get_sibling_relationship_string(
                            sib_type,
                            Gender::Male,
                            gender_b,
                            in_law,
                            false,
                        )
                        .unwrap(),
                );
            }
        }
    }
    let mut partner = Vec::new();
    for gender_b in GENDERS {
        for spouse_type in 1..9 {
            partner.push(
                language
                    .get_partner_relationship_string(spouse_type, Gender::Male, gender_b, &*trans)
                    .unwrap(),
            );
        }
    }
    json!({"single": single, "plural": plural, "sibling": sibling, "partner": partner})
}

fn fam_json(path: &[Fam]) -> Value {
    Value::Array(
        path.iter()
            .map(|f| match f {
                Fam::N(n) => json!(n),
                Fam::L(list) => fam_json(list),
                Fam::None => Value::Null,
            })
            .collect(),
    )
}

fn relation_json(r: &Relation) -> Value {
    json!([
        r.rank,
        r.handle,
        r.rel_a,
        fam_json(&r.fam_a),
        r.rel_b,
        fam_json(&r.fam_b)
    ])
}

fn collapsed_json(r: &Collapsed) -> Value {
    if r.rank == -1 {
        // `collapse_relations` gives back the relations it was given.
        return json!([
            -1,
            null,
            r.rel_a,
            fam_json(&r.fam_a),
            r.rel_b,
            fam_json(&r.fam_b)
        ]);
    }
    json!([
        r.rank,
        r.handles,
        r.rel_a,
        fam_json(&r.fam_a),
        r.rel_b,
        fam_json(&r.fam_b)
    ])
}

/// `pair` of the fixture.
fn pair(rc: &mut RelationshipCalculator, db: &DbGeneric, a: &str, b: &str) -> Value {
    let pa = db.get_person_from_handle(a).unwrap();
    let pb = db.get_person_from_handle(b).unwrap();
    let (dist, msg) = rc.get_relationship_distance_new(db, &pa, &pb, true, true, false);
    if dist[0].rank == -1 && msg.is_empty() {
        return json!([a, b]);
    }
    let (short, short_msg) = rc.get_relationship_distance_new(db, &pa, &pb, false, false, true);
    let collapsed = rc.collapse_relations(&dist);
    let one = rc.get_one_relationship(db, Some(&pa), &pb, None).unwrap();
    let all = rc.get_all_relationships(db, Some(&pa), &pb).unwrap();
    json!({
        "a": a,
        "b": b,
        "dist": dist.iter().map(relation_json).collect::<Vec<_>>(),
        "msg": msg,
        "short": relation_json(&short[0]),
        "short_msg": short_msg,
        "collapsed": collapsed.iter().map(collapsed_json).collect::<Vec<_>>(),
        "one": [one.0, one.1, one.2],
        "all": [all.0, all.1],
        "sibling_type": rc.get_sibling_type(db, &pa, &pb).unwrap(),
        "spouse_types": rc.get_spouse_types(db, &pa, &pb).unwrap(),
    })
}

#[test]
fn english_strings_match_gramps() {
    let record = common::fixture("relationship_oracle.json");
    let got = strings(&English);
    for key in ["single", "plural", "sibling", "partner"] {
        let (want, got) = (
            record["strings"][key].as_array().unwrap(),
            got[key].as_array().unwrap(),
        );
        assert_eq!(want.len(), got.len(), "{key}");
        for (i, (w, g)) in want.iter().zip(got).enumerate() {
            assert_eq!(w, g, "{key} #{i}");
        }
    }
}

/// Check the pairs of a section of the fixture.
fn check_pairs(db: &DbGeneric, pairs: &Value) {
    let mut rc = RelationshipCalculator::default();
    let mut failures = Vec::new();
    for want in pairs.as_array().unwrap() {
        let (a, b) = match want {
            Value::Array(ab) => (ab[0].as_str().unwrap(), ab[1].as_str().unwrap()),
            _ => (want["a"].as_str().unwrap(), want["b"].as_str().unwrap()),
        };
        let got = pair(&mut rc, db, a, b);
        if &got != want {
            failures.push(format!("{a} {b}:\n gramps {want}\n saga   {got}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} pairs differ, first:\n{}",
        failures.len(),
        failures[..failures.len().min(3)].join("\n")
    );
}

#[test]
fn relationships_match_gramps() {
    let record = common::fixture("relationship_oracle.json");
    assert_eq!(
        json!(RelationshipCalculator::default().get_depth()),
        record["depth"]
    );
    check_pairs(&common::example_db(), &record["pairs"]);
}

#[test]
fn synthetic_tree_matches_gramps() {
    let record = common::fixture("relationship_oracle.json");
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/relationship_tree.gramps");
    let mut db = DbGeneric::new();
    import_data(&mut db, &path.to_string_lossy(), &ImportOptions::default()).unwrap();
    check_pairs(&db, &record["tree"]);
}
