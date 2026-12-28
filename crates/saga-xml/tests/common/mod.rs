//! The database of gramps/gen/lib/test/serialize_test.py and schema_test.py: `data/tests/example.gramps` imported with `import_as_dict`.

#![allow(dead_code)]

use saga_db::generic::DbGeneric;

/// `import_as_dict(EXAMPLE, User())`.
pub(crate) fn example_db() -> DbGeneric {
    saga_xml::example::example_db()
}
