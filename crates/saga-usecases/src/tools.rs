//! The tools that change a tree, as the Tools section runs them: each is one action of the user, written in one transaction that Undo takes back.
//!
//! What a tool finds and how it corrects it is `saga_calc::tool`'s; an interface asks for it here and never gives a tree to a tool itself (`docs/architecture.md`; `port/tools/layers-check.py` refuses it).

use saga_calc::merge::MergeError;
use saga_calc::tool::ToolError;
use saga_calc::tool::check::{self, Checked};
use saga_calc::tool::duplicaterecords;
use saga_calc::tool::removeunused::{self, UnusedRow};
use saga_calc::tool::{normalizenames, normalizeplaces, normalizesources};
use saga_calc::tool::{rebuild, rebuildgenderstat, rebuildrefmap};
use saga_db::file::FileEnv;
use saga_db::generic::{DbError, DbGeneric};
use saga_model::baseobj::Handle;

/// "Check and Repair Database": the corrections in one batch transaction, which an error takes back. `None` when the tree is read-only.
pub fn repair(db: &mut DbGeneric, env: FileEnv) -> Result<Option<Checked>, ToolError> {
    check::repair(db, env)
}

/// "Remove Unused Objects": remove the rows the user left ticked.
pub fn remove_unused(db: &mut DbGeneric, rows: &[UnusedRow]) -> Result<(), DbError> {
    removeunused::do_remove(db, rows)
}

/// The three rebuilds Saga offers as one tool: the secondary indexes, the reference maps, then the gender statistics. The statistics come last: the rebuild of the secondary indexes reads them back from the file.
pub fn rebuild_all(db: &mut DbGeneric) -> Result<(), DbError> {
    rebuild_secondary(db)?;
    rebuild_reference_maps(db)?;
    rebuild_gender_statistics(db)?;
    Ok(())
}

/// "Rebuild Secondary Indexes", alone as the command line runs it: the lines Gramps prints. Nothing for a read-only tree.
pub fn rebuild_secondary(db: &mut DbGeneric) -> Result<Vec<String>, DbError> {
    rebuild::rebuild(db)
}

/// "Rebuild Reference Maps", alone: the lines Gramps prints.
pub fn rebuild_reference_maps(db: &mut DbGeneric) -> Result<Vec<String>, DbError> {
    rebuildrefmap::rebuild_ref_map(db)
}

/// "Rebuild Gender Statistics", alone: the lines Gramps prints.
pub fn rebuild_gender_statistics(db: &mut DbGeneric) -> Result<Vec<String>, DbError> {
    rebuildgenderstat::rebuild_gender_stat(db)
}

/// "Check and Repair Database" as Gramps' command line runs it: the corrections of Gramps alone, and what it prints. `None` when the tree is read-only.
pub fn check_as_gramps(db: &mut DbGeneric, env: FileEnv) -> Result<Option<String>, ToolError> {
    check::check(db, env)
}

/// "Find duplicate records": merge each list of records into its first, in one transaction named `name`. The number of records merged away.
pub fn merge_duplicates(
    db: &mut DbGeneric,
    lists: &[Vec<Handle>],
    name: &str,
) -> Result<usize, MergeError> {
    duplicaterecords::merge(db, lists, name)
}

/// "Correct the names": write the corrections of `options`, but those the user took out. The number of people changed.
pub fn correct_names(
    db: &mut DbGeneric,
    options: normalizenames::Options,
    excluded: &normalizenames::Excluded,
    title: &str,
) -> Result<usize, DbError> {
    normalizenames::apply(db, options, excluded, title)
}

/// "Normalise sources from web links": write the plan the user saw.
pub fn normalize_sources(
    db: &mut DbGeneric,
    plan: &normalizesources::NormalizePlan,
    name: &str,
) -> Result<normalizesources::Applied, DbError> {
    normalizesources::apply(db, plan, name)
}

/// "Normalise places": write the plan the user saw.
pub fn normalize_places(
    db: &mut DbGeneric,
    plan: &normalizeplaces::NormalizePlan,
    name: &str,
) -> Result<normalizeplaces::Applied, DbError> {
    normalizeplaces::apply(db, plan, name)
}
