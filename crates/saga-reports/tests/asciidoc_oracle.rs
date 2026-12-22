//! The plain-text document (gramps/plugins/docgen/asciidoc.py) against Gramps, on what `port/tools/oracle/asciidoc_fixture.py` recorded: for each script of `TextDoc` calls and each number of characters per line, the text Gramps' `AsciiDoc` wrote, byte for byte.

mod common;

use common::fixture;
use saga_calc::pyvalue::PyValue;
use saga_reports::docgen::asciidoc::{AsciiDoc, AsciiDocOptions};
use saga_reports::docgen::replay::replay;
use saga_reports::docgen::{Doc, ParagraphStyle, StyleSheet, TableCellStyle, TableStyle};
use serde_json::Value;

/// The style sheet the fixture built with Gramps' classes.
fn sheet(styles: &Value) -> StyleSheet {
    let mut sheet = StyleSheet::new();
    for (name, p) in styles["paragraphs"].as_object().unwrap() {
        let mut para = ParagraphStyle::new();
        para.set_alignment(p["align"].as_i64().unwrap());
        para.set_left_margin(p["lmargin"].as_f64().unwrap());
        para.set_right_margin(p["rmargin"].as_f64().unwrap());
        para.set_first_indent(p["first_indent"].as_f64().unwrap());
        sheet.add_paragraph_style(name, &para);
    }
    for (name, t) in styles["tables"].as_object().unwrap() {
        let mut table = TableStyle::new();
        table.set_width(t["width"].as_i64().unwrap());
        let columns: Vec<i64> = t["columns"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_i64().unwrap())
            .collect();
        table.set_column_widths(&columns);
        sheet.add_table_style(name, &table);
    }
    for name in styles["cells"].as_array().unwrap() {
        sheet.add_cell_style(name.as_str().unwrap(), &TableCellStyle::new());
    }
    sheet
}

/// The first line where `got` and `want` differ, for the failure message.
fn first_difference(got: &str, want: &str) -> String {
    let got_lines: Vec<&str> = got.split('\n').collect();
    let want_lines: Vec<&str> = want.split('\n').collect();
    for i in 0..got_lines.len().max(want_lines.len()) {
        let (g, w) = (got_lines.get(i), want_lines.get(i));
        if g != w {
            return format!("line {}: got {g:?}, Gramps {w:?}", i + 1);
        }
    }
    "same lines".to_owned()
}

#[test]
fn asciidoc_writes_what_gramps_writes() {
    let data = fixture("asciidoc.json");
    let styles = sheet(&data["styles"]);
    let dir = std::env::temp_dir().join(format!("saga-asciidoc-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    let cases = data["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let mut options = AsciiDocOptions::doc_options("asciidoc");
        options.options.menu.set_value(
            "linechars",
            PyValue::Int(case["linechars"].as_i64().unwrap()),
        );
        let mut doc = AsciiDoc::new(&styles, None, Some(&options));
        let path = dir.join(name);
        doc.open(&path.to_string_lossy()).unwrap();
        replay(&mut doc, case["calls"].as_array().unwrap()).unwrap();
        doc.close().unwrap();
        assert!(doc.filename.ends_with(".txt"));
        let got = std::fs::read(&doc.filename).unwrap();
        let want = case["text"].as_str().unwrap();
        if got != want.as_bytes() {
            let got = String::from_utf8_lossy(&got);
            failures.push(format!("{name}: {}", first_difference(&got, want)));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    common::report("asciidoc", &failures);
}

#[test]
fn asciidoc_keeps_a_txt_name_and_reports_a_file_it_cannot_create() {
    let dir = std::env::temp_dir().join(format!("saga-asciidoc-open-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut doc = AsciiDoc::new(&StyleSheet::new(), None, None);
    let path = dir.join("named.txt");
    doc.open(&path.to_string_lossy()).unwrap();
    doc.close().unwrap();
    assert_eq!(doc.filename, path.to_string_lossy());
    assert_eq!(doc.get_usable_width(), 72);

    let missing = dir.join("no/such/dir/out");
    let err = doc.open(&missing.to_string_lossy()).unwrap_err();
    assert!(err.to_string().starts_with("Could not create "), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
