//! gramps/plugins/rel/ against Gramps, on what `port/tools/oracle/relationship_lang_fixture.py` recorded: the strings of the relationship calculator of each language, and its relationships between the people of the synthetic `relationship_tree.gramps`. The fixture replaces the random cases of Gramps' `test`, which each module runs from `__main__`.

mod common;

use saga_model::person::Gender;
use std::path::Path;
use std::sync::OnceLock;

use saga_calc::relationship::{
    Language, Raise, RelationshipCalculator, RelationshipError, relcalc_plugins,
};
use saga_db::generic::DbGeneric;
use saga_xml::importxml::{ImportOptions, import_data};
use serde_json::{Value, json};

const MAX: i64 = 16;
const GENDERS: [Gender; 3] = [Gender::Male, Gender::Female, Gender::Unknown];
const OTHER_CASES: [(bool, bool, bool); 3] = [
    (false, false, false),
    (true, true, false),
    (true, false, true),
];

/// `rel_path` of the fixture.
fn rel_path(length: i64, seed: i64, birth: bool) -> String {
    if length == 0 {
        return String::new();
    }
    let mut steps: String = (0..length - 1)
        .map(|i| if (seed >> i) & 1 == 0 { 'f' } else { 'm' })
        .collect();
    steps.push(if seed % 3 != 0 {
        'a'
    } else if seed & 1 == 0 {
        'f'
    } else {
        'm'
    });
    if !birth {
        let first = steps.remove(0).to_ascii_uppercase();
        steps.insert(0, first);
    }
    steps
}

/// A result as the fixture records it.
fn outcome(result: Result<String, Raise>) -> Value {
    match result {
        Ok(s) => json!(s),
        Err(Raise(name)) => json!(["raise", name]),
    }
}

/// `strings` of the fixture.
fn strings(language: &dyn Language) -> Vec<(&'static str, Vec<Value>)> {
    let trans = saga_i18n::glocale();
    let mut single = Vec::new();
    for ga in 0..MAX {
        for gb in 0..MAX {
            let gender_a = GENDERS[((ga * 7 + gb) % 3) as usize];
            for gender_b in GENDERS {
                let cases = [(true, false, false), OTHER_CASES[((ga + gb) % 3) as usize]];
                for (only_birth, in_law_a, in_law_b) in cases {
                    let rel_a = rel_path(ga, ga * 37 + gb, only_birth);
                    let rel_b = rel_path(gb, gb * 41 + ga + 1, true);
                    single.push(outcome(language.get_single_relationship_string(
                        ga, gb, gender_a, gender_b, &rel_a, &rel_b, only_birth, in_law_a, in_law_b,
                    )));
                }
            }
        }
    }
    let mut plural = Vec::new();
    for ga in 0..MAX {
        for gb in 0..MAX {
            for in_law_b in [false, true] {
                plural.push(outcome(language.get_plural_relationship_string(
                    ga,
                    gb,
                    &rel_path(ga, ga * 37 + gb, true),
                    &rel_path(gb, gb * 41 + ga + 1, true),
                    true,
                    false,
                    in_law_b,
                )));
            }
        }
    }
    let mut sibling = Vec::new();
    for gender_a in GENDERS {
        for gender_b in GENDERS {
            for (in_law_a, in_law_b) in [(false, false), (true, false), (false, true)] {
                for sib_type in 0..5 {
                    sibling.push(outcome(language.get_sibling_relationship_string(
                        sib_type, gender_a, gender_b, in_law_a, in_law_b,
                    )));
                }
            }
        }
    }
    let mut partner = Vec::new();
    for gender_a in GENDERS {
        for gender_b in GENDERS {
            for spouse_type in 1..9 {
                partner.push(outcome(language.get_partner_relationship_string(
                    spouse_type,
                    gender_a,
                    gender_b,
                    &*trans,
                )));
            }
        }
    }
    vec![
        ("single", single),
        ("plural", plural),
        ("sibling", sibling),
        ("partner", partner),
    ]
}

fn raised(err: RelationshipError) -> Value {
    match err {
        RelationshipError::Raise(Raise(name)) => json!(["raise", name]),
        RelationshipError::Db(err) => panic!("database error: {err}"),
    }
}

/// The synthetic tree, imported once per test thread: `DbGeneric` holds its storage as a `Box<dyn Storage>`, which is neither `Send` nor `Sync`, so it cannot sit in a shared `static`.
fn tree_db() -> &'static DbGeneric {
    thread_local! {
        static DB: &'static DbGeneric = {
            let path =
                Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/relationship_tree.gramps");
            let mut db = DbGeneric::new();
            import_data(&mut db, &path.to_string_lossy(), &ImportOptions::default()).unwrap();
            Box::leak(Box::new(db))
        };
    }
    DB.with(|db| *db)
}

fn record() -> &'static Value {
    static RECORD: OnceLock<Value> = OnceLock::new();
    RECORD.get_or_init(|| common::fixture("relationship_lang_oracle.json"))
}

/// The calculators where Gramps returns `None` for some relationships (`rel_hu`'s `get_daughter`, `rel_tr`'s `get_son`, `get_daughter` and `get_child_unknown` past their tables): Saga returns an empty string there, a deviation recorded in their headers and in `port/notes.md`.
const NONE_AS_EMPTY: [&str; 2] = ["relcalc_hu", "relcalc_tr"];

/// The fixture with `None` read as an empty string.
fn none_as_empty(value: &Value) -> Value {
    match value {
        Value::Null => json!(""),
        Value::Array(items) => Value::Array(items.iter().map(none_as_empty).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), none_as_empty(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The French fixture with "utérin" and "consanguin" the right way round: Gramps swaps them, Saga does not (`docs/specs/parente.md`).
fn half_siblings_put_right(value: &Value) -> Value {
    let text = value.to_string();
    let text = text
        .replace("consanguin", "\u{0}")
        .replace("utérin", "consanguin")
        .replace('\u{0}', "utérin");
    serde_json::from_str(&text).unwrap()
}

/// Check the calculator registered under `id` against the fixture.
fn check(id: &str) {
    let normalized;
    let want = if NONE_AS_EMPTY.contains(&id) {
        normalized = none_as_empty(&record()[id]);
        &normalized
    } else if id == "relcalc_fr" {
        normalized = half_siblings_put_right(&record()[id]);
        &normalized
    } else {
        &record()[id]
    };
    let table = want["table"].as_array().unwrap();
    let plugin = relcalc_plugins().into_iter().find(|p| p.id == id).unwrap();
    let language = (plugin.make)();
    let mut failures = Vec::new();
    for (section, got) in strings(&*language) {
        let indexes = want[section].as_array().unwrap();
        assert_eq!(indexes.len(), got.len(), "{id} {section}");
        for (i, (index, got)) in indexes.iter().zip(got).enumerate() {
            let want = &table[index.as_u64().unwrap() as usize];
            if id == "relcalc_nl" && section == "plural" && *want == json!(["raise", "NameError"]) {
                // Gramps fails here; Saga has words (`rel_nl.rs`).
                assert!(got.is_string(), "{section} #{i}: {got}");
                continue;
            }
            if *want != got {
                failures.push(format!("{section} #{i}: gramps {want}, saga {got}"));
            }
        }
    }
    let db = tree_db();
    let people = db.get_person_handles();
    let mut rc = RelationshipCalculator::new((plugin.make)());
    let mut i = 0;
    for a in &people {
        let pa = db.get_person_from_handle(a).unwrap();
        for b in &people {
            let pb = db.get_person_from_handle(b).unwrap();
            let one = rc
                .get_one_relationship(db, Some(&pa), &pb, None)
                .map_or_else(raised, |(s, d1, d2)| json!([s, d1, d2]));
            let all = rc
                .get_all_relationships(db, Some(&pa), &pb)
                .map_or_else(raised, |(s, c)| json!([s, c]));
            let got = json!([one, all]);
            if got != want["tree"][i] {
                failures.push(format!(
                    "tree {a} {b}: gramps {}, saga {got}",
                    want["tree"][i]
                ));
            }
            i += 1;
        }
    }
    assert!(
        failures.is_empty(),
        "{id}: {} cases differ, first:\n{}",
        failures.len(),
        failures[..failures.len().min(5)].join("\n")
    );
}

macro_rules! languages {
    ($($test:ident => $id:literal,)*) => {
        $(
            #[test]
            fn $test() {
                check($id);
            }
        )*

        /// Every calculator of `relplugins.gpr.py` has a test.
        #[test]
        fn every_calculator_is_tested() {
            let tested = [$($id),*];
            let registered: Vec<&str> = relcalc_plugins().iter().map(|p| p.id).collect();
            assert_eq!(registered, tested);
            let recorded: Vec<&str> =
                record().as_object().unwrap().keys().map(String::as_str).collect();
            let mut sorted = registered.clone();
            sorted.sort_unstable();
            let mut recorded = recorded;
            recorded.sort_unstable();
            assert_eq!(recorded, sorted);
        }
    };
}

languages! {
    rel_ca_matches_gramps => "relcalc_ca",
    rel_cs_matches_gramps => "relcalc_cs",
    rel_da_matches_gramps => "relcalc_da",
    rel_de_matches_gramps => "relcalc_de",
    rel_de_at_matches_gramps => "relcalc_de_at",
    rel_es_matches_gramps => "relcalc_es",
    rel_fi_matches_gramps => "relcalc_fi",
    rel_fr_matches_gramps => "relcalc_fr",
    rel_he_matches_gramps => "relcalc_he",
    rel_hr_matches_gramps => "relcalc_hr",
    rel_hu_matches_gramps => "relcalc_hu",
    rel_is_matches_gramps => "relcalc_is",
    rel_it_matches_gramps => "relcalc_it",
    rel_nl_matches_gramps => "relcalc_nl",
    rel_no_matches_gramps => "relcalc_no",
    rel_pl_matches_gramps => "relcalc_pl",
    rel_pt_matches_gramps => "relcalc_pt",
    rel_ru_matches_gramps => "relcalc_ru",
    rel_sk_matches_gramps => "relcalc_sk",
    rel_sl_matches_gramps => "relcalc_sl",
    rel_sv_matches_gramps => "relcalc_sv",
    rel_tr_matches_gramps => "relcalc_tr",
    rel_uk_matches_gramps => "relcalc_uk",
}
