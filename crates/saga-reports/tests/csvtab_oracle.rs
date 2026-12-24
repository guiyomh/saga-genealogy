//! `CSVTab` (gramps/gen/utils/docgen/csvtab.py) against Gramps, on what `port/tools/oracle/csvtab_fixture.py` recorded: the bytes of the file written in each CSV dialect of the preferences, and its name.

mod common;

use saga_reports::tabbed::TabbedDoc;
use saga_reports::tabbed::csvtab::{CsvTab, Dialect};

#[test]
fn csvtab_writes_what_gramps_writes() {
    let data = common::fixture("csvtab.json");
    let rows: Vec<Vec<String>> = serde_json::from_value(data["rows"].clone()).unwrap();
    let dir = std::env::temp_dir().join(format!("saga-csvtab-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    for (index, run) in data["runs"].as_array().unwrap().iter().enumerate() {
        let dialect = Dialect::from_preferences(
            run["dialect"].as_str().unwrap(),
            run["delimiter"].as_str().unwrap(),
        )
        .unwrap();
        let mut tab = CsvTab::new(3);
        let base = dir.join(index.to_string());
        std::fs::create_dir_all(&base).unwrap();
        tab.open_with(
            base.join(run["name"].as_str().unwrap()).to_str().unwrap(),
            dialect,
        )
        .unwrap();
        tab.start_page();
        for row in &rows {
            tab.start_row();
            for cell in row {
                tab.write_cell(cell);
            }
            tab.end_row().unwrap();
        }
        tab.end_page();
        tab.close().unwrap();
        let filename = tab.filename.clone().unwrap();
        let written = std::path::Path::new(&filename);
        let name = written.file_name().unwrap().to_str().unwrap();
        if name != run["filename"].as_str().unwrap() {
            failures.push(format!("{index}: file {name}, Gramps {}", run["filename"]));
        }
        let mut expected: Vec<u8> = serde_json::from_value(run["bytes"].clone()).unwrap();
        if cfg!(windows) {
            // `utf_8_sig`: recorded on Linux, where Gramps writes no mark.
            expected.splice(0..0, *b"\xEF\xBB\xBF");
        }
        let bytes = std::fs::read(written).unwrap();
        if bytes != expected {
            failures.push(format!(
                "{index} ({}): {:?}\n  Gramps: {:?}",
                run["dialect"],
                String::from_utf8_lossy(&bytes),
                String::from_utf8_lossy(&expected)
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    common::report("csvtab", &failures);
}

#[test]
fn an_unknown_dialect_or_a_long_delimiter_is_refused() {
    assert!(Dialect::from_preferences("nothing", ",").is_err());
    assert!(Dialect::from_preferences("Custom", ";;").is_err());
    assert!(Dialect::from_preferences("Custom", "").is_err());
}
