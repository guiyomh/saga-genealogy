//! Port of gramps/plugins/tool/rebuild.py
//!
//! "Rebuild Secondary Indexes": store every object again so that the secondary columns are computed anew. Gramps disables the database's signals for the time of the rebuild; Saga's rebuild emits none, so there is nothing to disable.

use saga_db::generic::{DbError, DbGeneric};

/// `Rebuild(dbstate, user, ...)` from the command line: the lines Gramps prints, none for a read-only database. Gramps prints them untranslated.
pub fn rebuild(db: &mut DbGeneric) -> Result<Vec<String>, DbError> {
    if db.readonly {
        return Ok(Vec::new());
    }
    let mut lines = vec!["Rebuilding Secondary Indexes...".to_owned()];
    db.rebuild_secondary()?;
    lines.push("All secondary indexes have been rebuilt.".to_owned());
    db.request_rebuild();
    Ok(lines)
}
