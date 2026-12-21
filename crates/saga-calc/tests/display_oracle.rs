//! The name and place displayers of gramps/gen/display/ and the helpers of gramps/gen/utils/db.py that use them, against Gramps, on what `port/tools/oracle/display_fixture.py` recorded on example.gramps.

mod common;
mod display_common;

use display_common::{functions_of, make_name, names_section, report, strings};
use saga_calc::config::config;
use saga_calc::display_name::NameDisplay;
use saga_calc::display_place::{PlaceDisplay, PlaceFormat};
use saga_calc::utils_db;
use serde_json::{Value, json};

fn record() -> Value {
    common::fixture("display_oracle.json")
}

#[test]
fn names_match_gramps() {
    let record = record();
    let db = common::example_db();
    let formats = strings(&record["formats"]);
    let mut nd = NameDisplay::new(None);
    let mut failures = Vec::new();
    for entry in record["people"].as_array().unwrap() {
        let name = make_name(&entry[0]);
        let got = functions_of(&nd, &db, &name);
        if got != entry[1] {
            failures.push(format!(
                "{}\n  gramps: {}\n  saga:   {got}",
                entry[0], entry[1]
            ));
        }
    }
    report("people", &failures);
    report(
        "sampled",
        &names_section(&nd, &db, &record["sampled"], &formats),
    );
    report(
        "synthetic",
        &names_section(&nd, &db, &record["synthetic"], &formats),
    );

    let synthetic: Vec<_> = record["synthetic"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| make_name(&e["name"]))
        .collect();
    nd.set_default_format(5);
    let got: Vec<Value> = synthetic
        .iter()
        .map(|n| functions_of(&nd, &db, n))
        .collect();
    assert_eq!(json!(got), record["default_lnfnp"]);
    let custom = nd.add_name_format("Custom", "%f %L (%n)");
    nd.set_default_format(custom);
    let got: Vec<Value> = synthetic
        .iter()
        .map(|n| functions_of(&nd, &db, n))
        .collect();
    assert_eq!(json!([custom, got]), record["default_custom"]);

    let mut pat = NameDisplay::new(None);
    pat.set_pat_as_surn(true);
    report(
        "pat_as_surn",
        &names_section(&pat, &db, &record["pat_as_surn"], &formats),
    );

    for case in record["truncate"].as_array().unwrap() {
        let text = case[0].as_str().unwrap();
        let n = case[1].as_u64().unwrap() as usize;
        assert_eq!(
            json!([
                text,
                n,
                nd.truncate(text, n, "..."),
                nd.truncate(text, n, "…")
            ]),
            *case
        );
    }
}

#[test]
fn db_helpers_match_gramps() {
    let record = record();
    let db = common::example_db();
    let mut failures = Vec::new();
    for case in record["participants"].as_array().unwrap() {
        let handle = case[0].as_str().unwrap();
        let one = utils_db::get_participant_from_event(&db, handle, false).unwrap();
        let all = utils_db::get_participant_from_event(&db, handle, true).unwrap();
        if case[3].as_u64().unwrap() <= 1 {
            if json!([one, all]) != json!([case[1], case[2]]) {
                failures.push(format!(
                    "{handle}: gramps {} {}, saga {one:?} {all:?}",
                    case[1], case[2]
                ));
            }
        } else {
            // Gramps takes the participants in the order of a `set`: compare the names, not their order.
            let parts = |s: &str| {
                let mut v: Vec<String> = s.split(", ").map(str::to_owned).collect();
                v.sort();
                v
            };
            let same_all = parts(&all) == parts(case[2].as_str().unwrap());
            let same_one = one.ends_with(", ...") == case[1].as_str().unwrap().ends_with(", ...");
            if !(same_all && same_one) {
                failures.push(format!(
                    "{handle}: gramps {} {}, saga {one:?} {all:?}",
                    case[1], case[2]
                ));
            }
        }
    }
    report("participants", &failures);
    let mut failures = Vec::new();
    for case in record["family_names"].as_array().unwrap() {
        let family = db
            .get_family_from_handle(case[0].as_str().unwrap())
            .unwrap();
        let got = utils_db::family_name(&family, &db, None).unwrap();
        if got != case[1] {
            failures.push(format!("{}: gramps {}, saga {got:?}", case[0], case[1]));
        }
    }
    report("family_names", &failures);
}

#[test]
fn places_match_gramps() {
    let record = record();
    let db = common::example_db();
    let formats: Vec<PlaceFormat> = record["place_formats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            PlaceFormat::new(
                f[0].as_str().unwrap(),
                f[1].as_str().unwrap(),
                f[2].as_str().unwrap(),
                f[3].as_i64().unwrap(),
                f[4].as_bool().unwrap(),
            )
        })
        .collect();
    let mut pd = PlaceDisplay::from_file("/nonexistent/place_formats.xml");
    pd.set_formats(formats.clone());
    let mut failures = Vec::new();
    for case in record["places"].as_array().unwrap() {
        let place = db.get_place_from_handle(case[0].as_str().unwrap()).unwrap();
        let mut got = vec![case[0].clone()];
        for i in 0..formats.len() {
            got.push(json!(
                pd.display(&db, Some(&place), None, i as i64).unwrap()
            ));
        }
        if json!(got) != *case {
            failures.push(format!("gramps {case}\n  saga  {}", json!(got)));
        }
    }
    for case in record["place_events"].as_array().unwrap() {
        let event = db.get_event_from_handle(case[0].as_str().unwrap()).unwrap();
        let got = json!([
            case[0],
            pd.display_event(&db, Some(&event), 0).unwrap(),
            pd.display_event(&db, Some(&event), 4).unwrap()
        ]);
        if got != *case {
            failures.push(format!("gramps {case}\n  saga  {got}"));
        }
    }
    report("places", &failures);

    // `place-auto` is read at each display; the other place tests are in this function so that none sees it off.
    config().set("preferences.place-auto", false).unwrap();
    for case in record["place_titles"].as_array().unwrap() {
        let place = db.get_place_from_handle(case[0].as_str().unwrap()).unwrap();
        assert_eq!(
            json!(pd.display(&db, Some(&place), None, -1).unwrap()),
            case[1]
        );
    }
    config().set("preferences.place-auto", true).unwrap();

    let mut failures = Vec::new();
    for case in record["navigation_labels"].as_array().unwrap() {
        let got =
            utils_db::navigation_label(&db, case[0].as_str().unwrap(), case[1].as_str().unwrap())
                .unwrap();
        if json!(got) != case[2] {
            failures.push(format!("gramps {case}\n  saga  {got:?}"));
        }
    }
    report("navigation_labels", &failures);

    pd.set_formats(
        formats[..3]
            .iter()
            .cloned()
            .chain([PlaceFormat::new("A & \"B\" <c>\t'd'\n", "p:", "", 2, true)])
            .collect(),
    );
    assert_eq!(json!(pd.formats_xml()), record["place_formats_xml"]);
}
