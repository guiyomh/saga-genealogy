//! The Detailed Descendant report (gramps/plugins/textreport/detdescendantreport.py) against Gramps, on what `port/tools/oracle/detdescendantreport_fixture.py` recorded: the menu, and for each option set the calls the report makes and its plain text.
//!
//! Gramps' photographs are found under `{GRAMPS_RESOURCES}/example/gramps`, with `GRAMPS_RESOURCES` at upstream/; the fixture writes the repository's root `{ROOT}`, and Saga's calls are compared with that root written the same way.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::{example_db, fixture, menu_json, report, run_text_report};
use saga_db::file::{FileEnv, abspath};
use saga_reports::report::options::ReportOptions;
use saga_reports::report::reportbase::tree_name_formats;
use saga_reports::report::utils::media_path_full_in;
use saga_reports::textreport::detdescendantreport::{
    DetDescendantOptions, MediaFiles, write_report_with_media,
};
use serde_json::Value;

/// The repository's root, as the fixture's `{ROOT}` stands for it.
fn root() -> String {
    abspath(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .to_string_lossy(),
    )
}

/// The environment of the oracle: `GRAMPS_RESOURCES` at upstream/.
fn env() -> FileEnv {
    let mut vars = BTreeMap::new();
    vars.insert(
        "GRAMPS_RESOURCES".to_owned(),
        format!("{}/upstream", root()),
    );
    FileEnv::from_vars(vars)
}

fn no_warning(title: &str, warning: &str) {
    panic!("unexpected warning: {title}: {warning}");
}

#[test]
fn detdescendantreport_menu_matches_gramps() {
    let record = fixture("detdescendantreport.json");
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = tree_name_formats(&example_db().name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let options =
        ReportOptions::menu_report("det_descendant_report", "Example", &DetDescendantOptions);
    let saga = menu_json(&options.menu);
    let gramps = &record["menu"];
    let mut failures = Vec::new();
    let categories = |menu: &Value| -> Vec<Value> {
        menu.as_array()
            .unwrap()
            .iter()
            .map(|c| c["category"].clone())
            .collect()
    };
    if categories(gramps) != categories(&saga) {
        failures.push(format!(
            "categories\n  gramps: {:?}\n  saga:   {:?}",
            categories(gramps),
            categories(&saga)
        ));
    }
    for (g, s) in gramps
        .as_array()
        .unwrap()
        .iter()
        .zip(saga.as_array().unwrap())
    {
        let (g, s) = (
            g["options"].as_array().unwrap(),
            s["options"].as_array().unwrap(),
        );
        for i in 0..g.len().max(s.len()) {
            if g.get(i) != s.get(i) {
                failures.push(format!(
                    "option {i} of {}\n  gramps: {}\n  saga:   {}",
                    g.first().map(|o| o["name"].to_string()).unwrap_or_default(),
                    g.get(i).map(Value::to_string).unwrap_or_default(),
                    s.get(i).map(Value::to_string).unwrap_or_default()
                ));
            }
        }
    }
    report("detdescendantreport menu", &failures);
}

#[test]
fn detdescendantreport_writes_what_gramps_writes() {
    let record = fixture("detdescendantreport.json");
    let root = root();
    let write = move |db: &dyn saga_calc::dbread::ReadDb,
                      menu: &saga_reports::menu::Menu,
                      formats: &[saga_calc::display_name::NameFormat],
                      doc: &mut dyn saga_reports::docgen::TextDoc| {
        let env = env();
        let path_full =
            |db: &dyn saga_calc::dbread::ReadDb, path: &str| media_path_full_in(db, path, &env);
        let media = MediaFiles {
            path_full: &path_full,
            warn: &no_warning,
        };
        write_report_with_media(db, menu, formats, doc, &media)
    };
    let mut failures = Vec::new();
    for run in record["runs"].as_array().expect("runs") {
        let case = run["name"].as_str().unwrap_or("?");
        let saga = run_text_report(
            &DetDescendantOptions,
            "det_descendant_report",
            &run["changes"],
            &write,
        );
        let gramps_error = run["error"].as_array().map(|e| {
            (
                e[0].as_str().unwrap_or("").to_owned(),
                e[1].as_str().unwrap_or("").to_owned(),
            )
        });
        if gramps_error != saga.error {
            failures.push(format!(
                "{case}: error\n  gramps: {gramps_error:?}\n  saga:   {:?}",
                saga.error
            ));
            continue;
        }
        if gramps_error.is_some() {
            continue;
        }
        let saga_calls: Value =
            serde_json::from_str(&saga.calls.to_string().replace(&root, "{ROOT}")).unwrap();
        let gramps_calls = run["calls"].as_array().cloned().unwrap_or_default();
        let saga_calls = saga_calls.as_array().cloned().unwrap_or_default();
        if let Some(i) = (0..gramps_calls.len().max(saga_calls.len()))
            .find(|&i| gramps_calls.get(i) != saga_calls.get(i))
        {
            failures.push(format!(
                "{case}: call {i} of {}/{}\n  gramps: {}\n  saga:   {}",
                gramps_calls.len(),
                saga_calls.len(),
                gramps_calls
                    .get(i)
                    .map(Value::to_string)
                    .unwrap_or_default(),
                saga_calls.get(i).map(Value::to_string).unwrap_or_default()
            ));
            continue;
        }
        // The fixture keeps the plain text of a few runs only.
        let Some(gramps_txt) = run["txt"].as_str() else {
            continue;
        };
        let saga_txt = saga.txt.unwrap_or_default();
        if gramps_txt != saga_txt {
            let (g, s): (Vec<&str>, Vec<&str>) =
                (gramps_txt.lines().collect(), saga_txt.lines().collect());
            let i = (0..g.len().max(s.len()))
                .find(|&i| g.get(i) != s.get(i))
                .unwrap_or(0);
            failures.push(format!(
                "{case}: plain text line {}\n  gramps: {:?}\n  saga:   {:?}",
                i + 1,
                g.get(i),
                s.get(i)
            ));
        }
    }
    report("detdescendantreport", &failures);
}

/// `utils.insert_image` warns the user (`user.warn`) of a photograph whose file does not exist, and leaves it out.
#[test]
fn detdescendantreport_warns_of_a_missing_photograph() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let warnings: Rc<RefCell<Vec<(String, String)>>> = Rc::default();
    let seen = warnings.clone();
    let write = move |db: &dyn saga_calc::dbread::ReadDb,
                      menu: &saga_reports::menu::Menu,
                      formats: &[saga_calc::display_name::NameFormat],
                      doc: &mut dyn saga_reports::docgen::TextDoc| {
        let path_full = |_: &dyn saga_calc::dbread::ReadDb, path: &str| format!("/nowhere/{path}");
        let warn = |title: &str, warning: &str| {
            seen.borrow_mut()
                .push((title.to_owned(), warning.to_owned()))
        };
        let media = MediaFiles {
            path_full: &path_full,
            warn: &warn,
        };
        write_report_with_media(db, menu, formats, doc, &media)
    };
    let changes =
        serde_json::json!({"pid": "I0106", "incphotos": true, "incmates": true, "gen": 4});
    let saga = run_text_report(
        &DetDescendantOptions,
        "det_descendant_report",
        &changes,
        &write,
    );
    assert_eq!(saga.error, None);
    let warnings = warnings.borrow();
    assert!(!warnings.is_empty());
    for (title, warning) in warnings.iter() {
        assert_eq!(title, "Could not add photo to page");
        assert!(
            warning.starts_with("/nowhere/") && warning.ends_with(": File does not exist"),
            "{warning}"
        );
    }
    assert!(!saga.calls.to_string().contains("/nowhere/"));
}
