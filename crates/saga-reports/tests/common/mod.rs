//! The fixtures `port/tools/oracle/report_fixture.py` records and the example database they were recorded on.

#![allow(dead_code)]

use std::path::Path;

use saga_calc::pyvalue::PyValue;
use saga_db::generic::DbGeneric;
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
