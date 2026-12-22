//! Port of gramps/plugins/tool/rebuildgenderstat.py
//!
//! "Rebuild Gender Statistics": count again, from every person's first name and gender, the statistics Gramps guesses a new person's gender from. Kept from Gramps: the statistics change in memory only, and are written when the tree closes if it changed since it was opened (`DbGeneric::close`), as Gramps' `close` saves them only when `has_changed`.

use saga_db::generic::{DbError, DbGeneric};
use saga_model::person::Person;

/// `RebuildGenderStat(dbstate, user, ...)` from the command line: the lines Gramps prints (untranslated), none for a read-only database.
pub fn rebuild_gender_stat(db: &mut DbGeneric) -> Result<Vec<String>, DbError> {
    if db.readonly {
        return Ok(Vec::new());
    }
    let mut lines = vec!["Rebuilding gender statistics for name gender guessing...".to_owned()];
    rebuild_genderstats(db)?;
    lines.push("Gender statistics for name gender guessing have been rebuilt.".to_owned());
    Ok(lines)
}

/// `rebuild_genderstats`: clear the statistics, then count each person's primary first name with their gender, in the order of the person table.
pub fn rebuild_genderstats(db: &mut DbGeneric) -> Result<(), DbError> {
    let people: Vec<Person> = db.iter_objects::<Person>().collect::<Result<_, _>>()?;
    db.gender_stats.clear_stats();
    for person in &people {
        db.gender_stats
            .count_name(person.primary_name.get_first_name(), person.gender);
    }
    Ok(())
}
