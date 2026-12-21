//! The database of Gramps' rule, proxy and display tests: `data/tests/example.gramps` imported with `import_as_dict`, and the fixtures `port/tools/oracle/` records.

#![allow(dead_code)]

use std::path::Path;

use saga_db::generic::DbGeneric;
use saga_xml::importxml::{ImportOptions, import_data};
use serde_json::Value;

/// `import_as_dict(EXAMPLE, User())`.
pub fn example_db() -> DbGeneric {
    let example =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/example.gramps");
    let mut db = DbGeneric::new();
    import_data(
        &mut db,
        &example.to_string_lossy(),
        &ImportOptions::default(),
    )
    .expect("import example.gramps");
    db
}

/// A fixture of `crates/saga-calc/tests/data/`.
pub fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    serde_json::from_str(&text).expect("fixture is JSON")
}
