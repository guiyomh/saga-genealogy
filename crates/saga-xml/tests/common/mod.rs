//! The database of gramps/gen/lib/test/serialize_test.py and schema_test.py: `data/tests/example.gramps` imported with `import_as_dict`.

#![allow(dead_code)]

use std::path::Path;

use saga_db::generic::DbGeneric;
use saga_xml::importxml::{ImportOptions, import_data};

/// `import_as_dict(EXAMPLE, User())`.
pub(crate) fn example_db() -> DbGeneric {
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
