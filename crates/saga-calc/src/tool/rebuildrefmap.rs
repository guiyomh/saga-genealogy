//! Port of gramps/plugins/tool/rebuildrefmap.py
//!
//! "Rebuild Reference Maps": empty the table of references between objects and fill it again from the objects.

use saga_db::generic::{DbError, DbGeneric};

use super::tr;

/// `RebuildRefMap(dbstate, user, ...)` from the command line: the lines Gramps prints, none for a read-only database.
pub fn rebuild_ref_map(db: &mut DbGeneric) -> Result<Vec<String>, DbError> {
    if db.readonly {
        return Ok(Vec::new());
    }
    let mut lines = vec![tr("Rebuilding reference maps...")];
    db.reindex_reference_map()?;
    lines.push(tr("All reference maps have been rebuilt."));
    Ok(lines)
}
