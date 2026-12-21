//! `__header_dest` of gramps/plugins/lib/libgedcom.py: a file from Legacy gets a warning (`user.warn`), on a synthetic header.

use std::path::PathBuf;

use saga_db::DbGeneric;
use saga_gedcom::importgedcom::{GedcomOptions, import_data_with};

#[test]
fn legacy_file_is_warned() {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/header/legacy.ged");
    let mut db = DbGeneric::new();
    let outcome = import_data_with(&mut db, &file.to_string_lossy(), GedcomOptions::gramps());
    assert_eq!(
        outcome.warnings,
        [(
            "Import of GEDCOM file legacy.ged with DEST=Legacy, could cause errors in the resulting database!".to_owned(),
            "Look for nameless events.".to_owned()
        )]
    );
}
