//! The fixtures `port/tools/oracle/report_fixture.py` records and the example database they were recorded on.

#![allow(dead_code)]

use std::path::Path;

use saga_calc::pyvalue::PyValue;
use saga_db::generic::DbGeneric;
use saga_reports::menu::{Menu, MenuOption, OptionKind};
use saga_xml::importxml::{ImportOptions, import_data};
use serde_json::{Value, json};

/// `data/tests/example.gramps`, imported once per test thread (a `DbGeneric` is not `Sync`).
pub fn example_db() -> &'static DbGeneric {
    thread_local! {
        static DB: &'static DbGeneric = Box::leak(Box::new({
            let example = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../upstream/data/tests/example.gramps");
            let mut db = DbGeneric::new();
            import_data(&mut db, &example.to_string_lossy(), &ImportOptions::default())
                .expect("import example.gramps");
            db
        }));
    }
    DB.with(|db| *db)
}

/// A fixture of `crates/saga-reports/tests/data/`.
pub fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    serde_json::from_str(&text).expect("fixture is JSON")
}

/// A Python value as `json.dumps` writes it.
pub fn py_json(value: &PyValue) -> Value {
    match value {
        PyValue::None => Value::Null,
        PyValue::Bool(b) => json!(b),
        PyValue::Int(i) => json!(i),
        PyValue::Float(f) => json!(f),
        PyValue::Str(s) => json!(s),
        PyValue::List(items) | PyValue::Tuple(items) => {
            Value::Array(items.iter().map(py_json).collect())
        }
        PyValue::Dict(items) => Value::Object(
            items
                .iter()
                .map(|(k, v)| (k.py_str(), py_json(v)))
                .collect(),
        ),
    }
}

/// Fail with every difference at once.
pub fn report(section: &str, failures: &[String]) {
    assert!(
        failures.is_empty(),
        "{section}: {} differences\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// `[value, description]` pairs of an enumerated option.
pub fn items_json(items: &[(PyValue, String)]) -> Value {
    Value::Array(items.iter().map(|(v, d)| json!([py_json(v), d])).collect())
}

/// `option_json` of the oracle.
pub fn option_json(name: &str, option: &MenuOption) -> Value {
    let mut out = json!({
        "name": name,
        "class": option.kind.class_name(),
        "label": option.get_label(),
        "value": py_json(option.get_value()),
        "help": option.get_help(),
        "available": option.get_available(),
    });
    let map = out.as_object_mut().unwrap();
    if option.enum_items().is_some() {
        map.insert("items".into(), items_json(option.get_items(false)));
        map.insert("xml_items".into(), items_json(option.get_items(true)));
    }
    if let OptionKind::Number { .. } = option.kind {
        map.insert(
            "bounds".into(),
            json!([
                py_json(option.get_min().unwrap()),
                py_json(option.get_max().unwrap()),
                py_json(option.get_step().unwrap())
            ]),
        );
    }
    if let OptionKind::BooleanList { .. } = option.kind {
        map.insert("descriptions".into(), json!(option.get_descriptions()));
        map.insert("selected".into(), json!(option.get_selected()));
    }
    if let OptionKind::Destination { .. } = option.kind {
        map.insert("directory".into(), json!(option.get_directory_entry()));
        map.insert("extension".into(), json!(option.get_extension()));
    }
    out
}

/// `menu_json` of the oracle.
pub fn menu_json(menu: &Menu) -> Value {
    Value::Array(
        menu.get_categories()
            .iter()
            .map(|category| {
                json!({
                    "category": category,
                    "options": menu.get_option_names(category).iter()
                        .map(|n| option_json(n, menu.get_option(category, n).unwrap()))
                        .collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

/// A JSON value of a fixture as the Python value it was.
pub fn py_value(value: &Value) -> PyValue {
    match value {
        Value::Bool(b) => PyValue::Bool(*b),
        Value::Number(n) if n.is_i64() => PyValue::Int(n.as_i64().unwrap()),
        Value::Number(n) => PyValue::Float(n.as_f64().unwrap()),
        Value::String(s) => PyValue::Str(s.clone()),
        Value::Array(items) => PyValue::List(items.iter().map(py_value).collect()),
        _ => PyValue::None,
    }
}

/// What a text report wrote: its calls, its plain text and its error, as `port/tools/oracle/textreport_lib.py` records them.
pub struct TextRun {
    pub calls: Value,
    pub txt: Option<String>,
    pub error: Option<(String, String)>,
}

/// A text report's `write_report`, as the reports of `saga_reports::textreport` take it.
pub type WriteReport = dyn Fn(
    &dyn saga_calc::dbread::ReadDb,
    &Menu,
    &[saga_calc::display_name::NameFormat],
    &mut dyn saga_reports::docgen::TextDoc,
) -> Result<(), saga_reports::report::ReportError>;

/// Run a text report on example.gramps as `textreport_lib.run_text_report` does: the options set from `changes`, the report's default style sheet, A4 portrait, once on a recording document and once in plain text.
pub fn run_text_report(
    class: &dyn saga_reports::report::options::OptionsClass,
    name: &str,
    changes: &Value,
    write: &WriteReport,
) -> TextRun {
    use saga_reports::docgen::asciidoc::AsciiDoc;
    use saga_reports::docgen::recording::RecordingTextDoc;
    use saga_reports::docgen::{Doc, PAPER_PORTRAIT, PaperStyle, StyleSheet};
    use saga_reports::report::options::ReportOptions;

    let db = example_db();
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = saga_reports::report::reportbase::tree_name_formats(&db.name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let mut options = ReportOptions::menu_report(name, "Example", class);
    if let Some(changes) = changes.as_object() {
        for (option, value) in changes {
            options.menu.set_value(option, py_value(value));
        }
    }
    let mut sheet = StyleSheet::new();
    class.make_default_style(&mut sheet);
    let a4 = saga_reports::report::paper::paper_sizes()
        .into_iter()
        .find(|p| p.get_name() == "A4")
        .expect("A4");
    let paper = PaperStyle::new(&a4, PAPER_PORTRAIT, 2.54, 2.54, 2.54, 2.54);

    let mut recording = RecordingTextDoc::new(&sheet, Some(paper.clone()));
    let result = write(db, &options.menu, &formats, &mut recording);
    let error = result
        .err()
        .map(|e| (e.messages().0.to_owned(), e.messages().1.to_owned()));

    let dir = std::env::temp_dir().join(format!(
        "saga-textreport-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("report.txt");
    let mut txt_doc = AsciiDoc::new(&sheet, Some(paper), None);
    txt_doc.open(path.to_str().unwrap()).unwrap();
    let txt_result = write(db, &options.menu, &formats, &mut txt_doc);
    if txt_result.is_ok() {
        txt_doc.close().unwrap();
    }
    let txt = std::fs::read_to_string(&path).ok();
    std::fs::remove_dir_all(&dir).ok();
    TextRun {
        calls: Value::Array(recording.calls),
        txt,
        error,
    }
}

/// Compare every run of a text report fixture with Saga's; the failures, each with the first call or line that differs.
pub fn compare_text_runs(
    fixture_name: &str,
    class: &dyn saga_reports::report::options::OptionsClass,
    name: &str,
    write: &WriteReport,
) -> Vec<String> {
    let record = fixture(fixture_name);
    let mut failures = Vec::new();
    for run in record["runs"].as_array().expect("runs") {
        let case = run["name"].as_str().unwrap_or("?");
        let saga = run_text_report(class, name, &run["changes"], write);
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
        let gramps_calls = run["calls"].as_array().cloned().unwrap_or_default();
        let saga_calls = saga.calls.as_array().cloned().unwrap_or_default();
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
        let gramps_txt = run["txt"].as_str().unwrap_or("");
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
    failures
}
