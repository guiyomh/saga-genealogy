//! The fixtures `port/tools/oracle/report_fixture.py` records and the example database they were recorded on.

#![allow(dead_code)]

pub(crate) mod invented;

use std::path::Path;

use saga_calc::pyvalue::PyValue;
use saga_db::generic::DbGeneric;
use saga_reports::menu::{Menu, MenuOption, OptionKind};
use serde_json::{Value, json};

/// `data/tests/example.gramps`, a copy for each test thread (a `DbGeneric` is not `Sync`).
pub(crate) fn example_db() -> &'static DbGeneric {
    thread_local! {
        static DB: &'static DbGeneric = Box::leak(Box::new(saga_xml::example::example_db()));
    }
    DB.with(|db| *db)
}

/// A fixture of `crates/saga-reports/tests/data/`.
pub(crate) fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    saga_ids(saga_footer(
        serde_json::from_str(&text).expect("fixture is JSON"),
    ))
}

/// The options' texts that name the "Gramps ID", in Saga's words (`port/notes.md`, M9).
fn saga_ids(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(match text.as_str() {
            "Gramps ID"
            | "Whether (and where) to include Gramps IDs"
            | "Whether to include Gramps IDs"
            | "Show Gramps ID"
            | "Whether to show Gramps ID"
            | "Gramps ID of the media object to use as an image." => {
                saga_i18n::saga_words(&text, &text)
            }
            _ => text,
        }),
        Value::Array(items) => Value::Array(items.into_iter().map(saga_ids).collect()),
        Value::Object(map) => {
            Value::Object(map.into_iter().map(|(k, v)| (k, saga_ids(v))).collect())
        }
        other => other,
    }
}

/// Give the display formats of a tree's menu Gramps' letters, "b.", "d." and "m.", where Saga's defaults have symbols (`port/notes.md`, M8).
pub(crate) fn gramps_letters(menu: &mut Menu) {
    // The birthday report of Gramps starts with the living people only.
    if menu.get_option_by_name("death_anniversaries").is_some() {
        menu.set_value("alive", PyValue::Bool(true));
    }
    let letters = |text: &str| {
        let text = text.replace("° $b", "b. $b").replace("† $d", "d. $d");
        PyValue::Str(text.replace("× $m", "m. $m"))
    };
    for name in menu.get_all_option_names() {
        let value = menu.get_option_by_name(&name).unwrap().get_value().clone();
        let new = match &value {
            PyValue::Str(text) => letters(text),
            PyValue::List(items) => PyValue::List(
                items
                    .iter()
                    .map(|item| item.as_str().map_or_else(|| item.clone(), letters))
                    .collect(),
            ),
            _ => continue,
        };
        if new.repr() != value.repr() {
            menu.set_value(&name, new);
        }
    }
}

/// Gramps' record as Saga writes it (`port/notes.md`, M8, the footer of the birthday report and the calendar): the default footer "Produced with Gramps" is "Produced with Saga", and Gramps' homepage, the default third line, is empty, so the birthday report writes no paragraph for it; "Gramps ID" of the Place report is "ID".
pub(crate) fn saga_footer(value: Value) -> Value {
    match value {
        Value::String(text) if text == "http://gramps-project.org/" => Value::String(String::new()),
        // Gramps' footer and its translations, alone or as a line of a plain text document, where the shorter line, centred, has one more space before it.
        Value::String(text) => {
            let mut rows = Vec::new();
            let mut lines = text.split('\n').peekable();
            while let Some(row) = lines.next() {
                match row.trim_start() {
                    // The homepage's paragraph and the blank line after it, which Saga does not write.
                    "http://gramps-project.org/" => {
                        if lines.peek() == Some(&"") {
                            lines.next();
                        }
                    }
                    line @ ("Produced with Gramps"
                    | "Généré avec Gramps"
                    | "Erstellt mit Gramps") => {
                        let indent = row.len() - line.len();
                        let pad = if indent > 0 { indent + 1 } else { 0 };
                        rows.push(format!(
                            "{}{}",
                            " ".repeat(pad),
                            line.replace("Gramps", "Saga")
                        ));
                    }
                    // The Place report's (`port/notes.md`, M9).
                    line if line.starts_with("Gramps ID: ")
                        || line.starts_with("Identifiant Gramps") =>
                    {
                        rows.push(saga_i18n::saga_words("Gramps ID: %s ", row));
                    }
                    _ => rows.push(row.to_owned()),
                }
            }
            Value::String(rows.join("\n"))
        }
        Value::Array(items) => {
            let items: Vec<Value> = items.into_iter().map(saga_footer).collect();
            let mut kept = Vec::with_capacity(items.len());
            let mut i = 0;
            while i < items.len() {
                let empty_footer = items[i].get(0).and_then(Value::as_str)
                    == Some("start_paragraph")
                    && items[i].get(1).and_then(Value::as_str) == Some("BIR-Text3style")
                    && items
                        .get(i + 1)
                        .and_then(|c| c.get(0))
                        .and_then(Value::as_str)
                        == Some("write_text")
                    && items
                        .get(i + 1)
                        .and_then(|c| c.get(1))
                        .and_then(Value::as_str)
                        == Some("");
                if empty_footer {
                    // start_paragraph, write_text, end_paragraph.
                    i += 3;
                } else {
                    kept.push(items[i].clone());
                    i += 1;
                }
            }
            Value::Array(kept)
        }
        Value::Object(map) => {
            Value::Object(map.into_iter().map(|(k, v)| (k, saga_footer(v))).collect())
        }
        other => other,
    }
}

/// A Python value as `json.dumps` writes it.
pub(crate) fn py_json(value: &PyValue) -> Value {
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
pub(crate) fn report(section: &str, failures: &[String]) {
    assert!(
        failures.is_empty(),
        "{section}: {} differences\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// `[value, description]` pairs of an enumerated option.
pub(crate) fn items_json(items: &[(PyValue, String)]) -> Value {
    Value::Array(items.iter().map(|(v, d)| json!([py_json(v), d])).collect())
}

/// `option_json` of the oracle.
pub(crate) fn option_json(name: &str, option: &MenuOption) -> Value {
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
    if let Some(style_file) = option.get_style_file() {
        map.insert("style_file".into(), json!(style_file));
    }
    out
}

/// `menu_json` of the oracle.
pub(crate) fn menu_json(menu: &Menu) -> Value {
    Value::Array(
        menu.get_categories()
            .iter()
            // Saga's own options, which Gramps does not have.
            .filter(|category| *category != saga_reports::drawreport::chartstyle::CATEGORY)
            .map(|category| {
                json!({
                    "category": category,
                    "options": menu.get_option_names(category).iter()
                        .filter(|n| n.as_str() != saga_reports::textreport::familygroup::PHOTOS)
                        .map(|n| {
                            let option = menu.get_option(category, n).unwrap();
                            // Who the birthday report includes is a tick box in Gramps (`port/notes.md`, M8).
                            if n == "alive" && matches!(option.kind, OptionKind::EnumeratedList(_)) {
                                let mut gramps =
                                    MenuOption::boolean("Include only living people", true);
                                gramps.set_help("Include only living people in the report");
                                return option_json(n, &gramps);
                            }
                            option_json(n, option)
                        })
                        .collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

/// A JSON value of a fixture as the Python value it was.
pub(crate) fn py_value(value: &Value) -> PyValue {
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
pub(crate) struct TextRun {
    pub calls: Value,
    pub txt: Option<String>,
    pub error: Option<(String, String)>,
}

/// A text report's `write_report`, as the reports of `saga_reports::textreport` take it.
pub(crate) type WriteReport = dyn Fn(
    &dyn saga_calc::dbread::ReadDb,
    &Menu,
    &[saga_calc::display_name::NameFormat],
    &mut dyn saga_reports::docgen::TextDoc,
) -> Result<(), saga_reports::report::ReportError>;

/// Run a text report on example.gramps as `textreport_lib.run_text_report` does: the options set from `changes`, the report's default style sheet, A4 portrait, once on a recording document and once in plain text.
pub(crate) fn run_text_report(
    class: &dyn saga_reports::report::options::OptionsClass,
    name: &str,
    changes: &Value,
    write: &WriteReport,
) -> TextRun {
    run_text_report_on(example_db(), class, name, changes, write)
}

/// [`run_text_report`] on the tree `db`.
pub(crate) fn run_text_report_on(
    db: &DbGeneric,
    class: &dyn saga_reports::report::options::OptionsClass,
    name: &str,
    changes: &Value,
    write: &WriteReport,
) -> TextRun {
    use saga_reports::docgen::asciidoc::AsciiDoc;
    use saga_reports::docgen::recording::RecordingTextDoc;
    use saga_reports::docgen::{Doc, PAPER_PORTRAIT, PaperStyle, StyleSheet};
    use saga_reports::report::options::ReportOptions;

    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = saga_reports::report::reportbase::tree_name_formats(&db.name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let mut options = ReportOptions::menu_report(name, "Example", class);
    gramps_letters(&mut options.menu);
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
pub(crate) fn compare_text_runs(
    fixture_name: &str,
    class: &dyn saga_reports::report::options::OptionsClass,
    name: &str,
    write: &WriteReport,
) -> Vec<String> {
    let record = fixture(fixture_name);
    compare_text_runs_on(example_db(), &record["runs"], class, name, write)
}

/// [`compare_text_runs`] of the runs `runs` of a fixture, on the tree `db`.
pub(crate) fn compare_text_runs_on(
    db: &DbGeneric,
    runs: &Value,
    class: &dyn saga_reports::report::options::OptionsClass,
    name: &str,
    write: &WriteReport,
) -> Vec<String> {
    let mut failures = Vec::new();
    for run in runs.as_array().expect("runs") {
        let case = run["name"].as_str().unwrap_or("?");
        let saga = run_text_report_on(db, class, name, &run["changes"], write);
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

/// `textreport_lib.styles_json` of the oracle: the paragraph, table and cell styles of `sheet`, by name, with Gramps' integer sizes and boolean borders as numbers.
pub(crate) fn styles_json(sheet: &saga_reports::docgen::StyleSheet) -> Value {
    let mut para = serde_json::Map::new();
    for name in sheet.get_paragraph_style_names() {
        let p = sheet.get_paragraph_style(&name).unwrap();
        let f = p.get_font();
        let (r, g, b) = f.get_color();
        let (br, bg, bb) = p.get_background_color();
        para.insert(
            name,
            json!([
                [
                    f.get_type_face(),
                    f.get_size(),
                    f.get_bold(),
                    f.get_italic(),
                    f.get_underline(),
                    [r, g, b]
                ],
                p.get_header_level(),
                p.get_alignment(),
                [
                    p.get_top_border(),
                    p.get_left_border(),
                    p.get_bottom_border(),
                    p.get_right_border()
                ],
                [
                    p.get_left_margin(),
                    p.get_right_margin(),
                    p.get_top_margin(),
                    p.get_bottom_margin(),
                    p.get_first_indent()
                ],
                p.get_padding(),
                [br, bg, bb],
                p.get_description()
            ]),
        );
    }
    let mut table = serde_json::Map::new();
    for name in sheet.get_table_style_names() {
        let t = sheet.get_table_style(&name).unwrap();
        let widths: Vec<i64> = (0..t.get_columns())
            .map(|i| t.get_column_width(i))
            .collect();
        table.insert(name, json!([t.get_width(), t.get_columns(), widths]));
    }
    let mut cell = serde_json::Map::new();
    for name in sheet.get_cell_style_names() {
        let c = sheet.get_cell_style(&name).unwrap();
        cell.insert(
            name,
            json!([
                c.get_padding(),
                [
                    c.get_top_border(),
                    c.get_left_border(),
                    c.get_bottom_border(),
                    c.get_right_border()
                ],
                c.get_longlist()
            ]),
        );
    }
    numbers(&json!({"para": para, "table": table, "cell": cell}))
}

/// Numbers and booleans as floats, to compare Python's integers, floats and booleans with Saga's.
pub(crate) fn numbers(v: &Value) -> Value {
    match v {
        Value::Bool(b) => json!(i64::from(*b) as f64),
        Value::Number(n) => json!(n.as_f64().unwrap()),
        Value::Array(items) => Value::Array(items.iter().map(numbers).collect()),
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), numbers(v))).collect())
        }
        other => other.clone(),
    }
}

/// The paragraph styles of a style sheet as the oracles' `styles_dump` writes them: font, header level, alignment, borders, margins, padding, background, description.
pub(crate) fn paragraph_styles_json(sheet: &saga_reports::docgen::StyleSheet) -> Value {
    styles_json(sheet)["para"].clone()
}

/// A call of a graph report without what Saga adds to a year alone to say what is not known of it ("~ 1850", "< 1911"): Gramps writes the year only.
pub(crate) fn without_signs(call: &Value) -> Value {
    let text = ["~", "&lt;", "&gt;"]
        .iter()
        .fold(call.to_string(), |text, sign| {
            text.replace(&format!("{sign}\u{a0}"), "")
        });
    serde_json::from_str(&text).expect("still JSON")
}
