//! `SubstKeywords` and `CalcLines` against Gramps: `port/tools/oracle/substkeyword_fixture.py` records what Gramps gives on example.gramps.

mod common;

use common::{example_db, fixture, report};
use saga_reports::docgen::recording::RecordingTextDoc;
use saga_reports::docgen::stylesheet::StyleSheet;
use saga_reports::libs::substkeyword::{CalcLines, SubstError, SubstKeywords};
use saga_reports::report::reportbase::{ReportBase, ReportLocale, tree_name_formats};
use serde_json::{Value, json};

/// The clock of the oracle: 2026-04-09 00:00:00 UTC (`gramps_cli.FIXED_TIME`).
const FIXED_TIME: f64 = 1_775_692_800.0;

/// The report locale `Report.set_locale(language)` gives.
fn report_locale(language: &str) -> ReportLocale {
    let db = example_db();
    let mut doc = RecordingTextDoc::new(&StyleSheet::new(), None);
    let mut base = ReportBase::open(db, &mut doc, None).expect("no output");
    let name_format = saga_calc::config::config()
        .get("preferences.name-format")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(1);
    base.set_locale(
        language,
        &mut doc,
        &tree_name_formats(&db.name_formats),
        name_format,
    );
    base.locale.take().expect("set")
}

fn handle(id: &Value, person: bool) -> Option<String> {
    let id = id.as_str()?;
    let db = example_db();
    let found = if person {
        db.get_person_from_gramps_id(id)
            .unwrap()
            .and_then(|p| p.handle)
    } else {
        db.get_family_from_gramps_id(id)
            .unwrap()
            .and_then(|f| f.handle)
    };
    Some(found.unwrap_or_else(|| panic!("{id} is in example.gramps")))
}

fn result_json(result: Result<Vec<String>, SubstError>) -> Value {
    match result {
        Ok(lines) => json!(lines),
        Err(err) => json!({ "error": err.python_class() }),
    }
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("a list")
        .iter()
        .map(|v| v.as_str().expect("a string").to_owned())
        .collect()
}

#[test]
fn substitutions_match_gramps() {
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    let record = fixture("substkeyword.json");
    let db = example_db();
    let formats = strings(&record["formats"]);
    let replacements = strings(&record["replacements"]);
    let calc_lines_lines = strings(&record["calc_lines_lines"]);
    let multi: Vec<Vec<String>> = record["multi_lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(strings)
        .collect();
    let mut failures = Vec::new();
    let mut cases = 0;
    for (language, targets) in record["languages"].as_object().unwrap() {
        let locale = report_locale(language);
        let nd = &locale.name_display;
        for target in targets.as_array().unwrap() {
            let person = handle(&target["person"], true);
            let family = handle(&target["family"], false);
            let subst = SubstKeywords::new(db, &locale, nd, person.as_deref(), family.as_deref())
                .expect("the person and family exist");
            let who = format!("{language} {} {}", target["person"], target["family"]);
            for (format, expected) in formats.iter().zip(target["lines"].as_array().unwrap()) {
                cases += 1;
                let got = result_json(subst.replace_and_clean(std::slice::from_ref(format)));
                if &got != expected {
                    failures.push(format!("{who} {format:?}: Gramps {expected}, Saga {got}"));
                }
            }
            for (lines, expected) in multi.iter().zip(target["multi"].as_array().unwrap()) {
                cases += 1;
                let got = result_json(subst.replace_and_clean(lines));
                if &got != expected {
                    failures.push(format!("{who} {lines:?}: Gramps {expected}, Saga {got}"));
                }
            }
            cases += 1;
            let calc = CalcLines::new(db, &replacements, &locale, nd);
            let got = result_json(calc.calc_lines(
                person.as_deref(),
                family.as_deref(),
                &calc_lines_lines,
            ));
            if got != target["calc_lines"] {
                failures.push(format!(
                    "{who} calc_lines: Gramps {}, Saga {got}",
                    target["calc_lines"]
                ));
            }
        }
    }
    saga_db::clock::set_fixed(None);
    assert!(cases > 3000, "{cases} cases");
    report("substkeyword", &failures);
}
