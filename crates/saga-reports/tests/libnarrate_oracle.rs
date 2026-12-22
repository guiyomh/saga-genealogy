//! `Narrator` (gramps/plugins/lib/libnarrate.py) against Gramps, on what `port/tools/oracle/libnarrate_fixture.py` recorded: for each option set and report language, the sentences of each person of example.gramps, and of a copy changed to have what it lacks (baptisms, christenings, dates "about", text-only and empty dates, missing places, unknown and other genders, unmarried and other relationships).

mod common;

use common::{example_db, fixture, report};
use saga_date::date::{Date, Modifier};
use saga_db::generic::DbGeneric;
use saga_model::event::Event;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::grampstype::GrampsType;
use saga_model::person::Person;
use saga_reports::docgen::recording::RecordingTextDoc;
use saga_reports::docgen::stylesheet::StyleSheet;
use saga_reports::libs::libnarrate::{Narrator, NarratorOptions};
use saga_reports::report::ReportError;
use saga_reports::report::reportbase::{ReportBase, ReportLocale, tree_name_formats};
use saga_xml::importxml::{ImportOptions, import_data};
use serde_json::{Value, json};

/// The clock of the oracle: 2026-04-09 00:00:00 UTC (`gramps_cli.FIXED_TIME`).
const FIXED_TIME: f64 = 1_775_692_800.0;

/// The report locale `Report.set_locale(language)` gives.
fn report_locale(db: &DbGeneric, language: &str) -> ReportLocale {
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

/// `endnote_numbers` of the oracle: the class of the object and its Gramps ID.
fn endnote_numbers(event: Option<&Event>) -> String {
    match event {
        Some(event) => format!("[Event:{}]", event.gramps_id.as_deref().unwrap_or("")),
        None => "[None]".to_owned(),
    }
}

fn result_json(result: Result<String, ReportError>) -> Value {
    match result {
        Ok(text) => json!(text),
        Err(err) => json!({ "error": err.value }),
    }
}

/// The objects of `items`, in Gramps ID order.
fn sorted_by_id<T>(mut items: Vec<T>, id: impl Fn(&T) -> String) -> Vec<T> {
    items.sort_by_key(|item| id(item));
    items
}

/// `change` of the oracle.
fn change(db: &mut DbGeneric) {
    let mut trans = db.transaction_begin("narrate", false);
    let events = sorted_by_id(
        db.get_event_handles()
            .iter()
            .map(|h| db.get_event_from_handle(h).unwrap())
            .collect(),
        |e: &Event| e.gramps_id.clone().unwrap_or_default(),
    );
    let mut burials = 0;
    for (j, mut event) in events.into_iter().enumerate() {
        if event.get_type().value() == EventType::BURIAL {
            let value = [EventType::BURIAL, EventType::BAPTISM, EventType::CHRISTEN][burials % 3];
            event.set_type(EventType::from_value(value));
            burials += 1;
        }
        match j % 7 {
            1 if event.date.is_regular() => event.date.set_modifier(Modifier::About),
            2 => event.date = Date::new(),
            3 => event.date.set_as_text("sometime"),
            4 => event.place = String::new(),
            5 if event.date.is_regular() => {
                let year = event.date.get_year();
                event.date.set_yr_mon_day(year, 0, 0, None).unwrap();
            }
            6 => {
                event.date = Date::new();
                event.place = String::new();
            }
            _ => {}
        }
        db.commit_event(&mut event, &mut trans, None);
    }
    let people = sorted_by_id(
        db.get_person_handles()
            .iter()
            .map(|h| db.get_person_from_handle(h).unwrap())
            .collect(),
        |p: &Person| p.gramps_id.clone().unwrap_or_default(),
    );
    for (i, mut person) in people.into_iter().enumerate() {
        if i % 5 == 1 {
            person.set_gender(Person::UNKNOWN).unwrap();
        } else if i % 11 == 2 {
            person.set_gender(Person::OTHER).unwrap();
        } else {
            continue;
        }
        db.commit_person(&mut person, &mut trans, None);
    }
    let families = sorted_by_id(
        db.get_family_handles()
            .iter()
            .map(|h| db.get_family_from_handle(h).unwrap())
            .collect(),
        |f: &Family| f.gramps_id.clone().unwrap_or_default(),
    );
    let relationships = [
        None,
        Some(FamilyRelType::UNMARRIED),
        Some(FamilyRelType::CIVIL_UNION),
        Some(FamilyRelType::UNKNOWN),
    ];
    for (i, mut family) in families.into_iter().enumerate() {
        if let Some(value) = relationships[i % 4] {
            family.set_relationship(FamilyRelType::from_value(value));
            db.commit_family(&mut family, &mut trans, None);
        }
    }
    db.transaction_commit(&mut trans).unwrap();
}

/// The changed copy of example.gramps.
fn changed_db() -> DbGeneric {
    let example = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/data/tests/example.gramps");
    let mut db = DbGeneric::new();
    import_data(
        &mut db,
        &example.to_string_lossy(),
        &ImportOptions::default(),
    )
    .expect("import example.gramps");
    change(&mut db);
    db
}

/// The options of a run, as the oracle gives them to `Narrator`.
fn narrator_options<'a>(
    options: &Value,
    endnotes: &'a dyn Fn(Option<&Event>) -> String,
) -> NarratorOptions<'a> {
    let flag = |key: &str, default: bool| options[key].as_bool().unwrap_or(default);
    let text = |key: &str| options[key].as_str().unwrap_or("").to_owned();
    NarratorOptions {
        verbose: flag("verbose", true),
        use_call_name: flag("use_call_name", false),
        use_fulldate: flag("use_fulldate", false),
        empty_date: text("empty_date"),
        empty_place: text("empty_place"),
        get_endnote_numbers: Some(endnotes),
        ..NarratorOptions::default()
    }
}

/// `set_subject`, then the method called with the name and with a pronoun.
fn twice(
    narrator: &mut Narrator<'_>,
    person: &Person,
    method: impl Fn(&mut Narrator<'_>) -> Result<String, ReportError>,
) -> Value {
    narrator.set_subject(person);
    let first = result_json(method(narrator));
    let second = result_json(method(narrator));
    json!([first, second])
}

fn compare(db: &DbGeneric, section: &str, runs: &Value, failures: &mut Vec<String>) {
    for run in runs.as_array().unwrap() {
        let name = run["name"].as_str().unwrap();
        let locale = report_locale(db, run["language"].as_str().unwrap());
        let nd = &locale.name_display;
        let mut narrator = Narrator::new(
            db,
            &locale,
            narrator_options(&run["options"], &endnote_numbers),
        );
        for case in run["cases"].as_array().unwrap() {
            let pid = case["person"].as_str().unwrap();
            let person = db.get_person_from_gramps_id(pid).unwrap().unwrap();
            let mut check = |what: &str, gramps: &Value, saga: Value| {
                if *gramps != saga {
                    failures.push(format!(
                        "{section}/{name} {pid} {what}\n  gramps: {gramps}\n  saga:   {saga}"
                    ));
                }
            };
            let n = &mut narrator;
            check(
                "born",
                &case["born"],
                twice(n, &person, |n| n.get_born_string()),
            );
            check(
                "baptised",
                &case["baptised"],
                twice(n, &person, |n| n.get_baptised_string()),
            );
            check(
                "christened",
                &case["christened"],
                twice(n, &person, |n| n.get_christened_string()),
            );
            check(
                "died",
                &case["died"],
                twice(n, &person, |n| n.get_died_string(false)),
            );
            check(
                "died_age",
                &case["died_age"],
                twice(n, &person, |n| n.get_died_string(true)),
            );
            check(
                "buried",
                &case["buried"],
                twice(n, &person, |n| n.get_buried_string()),
            );

            let mut child = Vec::new();
            for handle in person.get_parent_family_handle_list() {
                let family = db.get_family_from_handle(handle).unwrap();
                let parent_name = |handle: &Option<String>| match handle.as_deref() {
                    Some(h) if !h.is_empty() => {
                        nd.display(&db.get_person_from_handle(h).unwrap()).unwrap()
                    }
                    _ => String::new(),
                };
                let father = parent_name(&family.father_handle);
                let mother = parent_name(&family.mother_handle);
                for (f, m) in [
                    (father.as_str(), mother.as_str()),
                    (father.as_str(), ""),
                    ("", mother.as_str()),
                ] {
                    child.push(json!({
                        "father": f,
                        "mother": m,
                        "text": twice(n, &person, |n| n.get_child_string(f, m)),
                    }));
                }
            }
            check("child", &case["child"], json!(child));

            let mut married = Vec::new();
            for handle in person.get_family_handle_list() {
                let family = db.get_family_from_handle(handle).unwrap();
                n.set_subject(&person);
                married.push(json!({
                    "family": family.gramps_id,
                    "first": result_json(n.get_married_string(&family, true, Some(nd))),
                    "also": result_json(n.get_married_string(&family, false, Some(nd))),
                    "default_display": result_json(n.get_married_string(&family, true, None)),
                }));
            }
            check("married", &case["married"], json!(married));
        }
    }
}

#[test]
fn libnarrate_matches_gramps() {
    let record = fixture("libnarrate.json");
    // As the oracle, which runs Gramps in a new home: the default preferences, not those of the user running the tests.
    {
        let mut config = saga_calc::config::config();
        config.reset(None).unwrap();
        saga_calc::config::sync_date_config(&config);
    }
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    let example = example_db();
    // As the oracle: the tree's name formats given to the name displayer, as Gramps' XML import does.
    saga_calc::display_name::displayer().set_name_format(&tree_name_formats(&example.name_formats));
    let mut failures = Vec::new();
    compare(example, "example", &record["example"], &mut failures);
    let changed = changed_db();
    compare(&changed, "changed", &record["changed"], &mut failures);
    let total = failures.len();
    if total > 50 {
        failures.truncate(50);
        failures.push(format!("… and {} more", total - 50));
    }
    report("narrator", &failures);
}
