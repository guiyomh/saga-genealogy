//! Port of gramps/gen/merge/mergerepositoryquery.py
//!
//! `MergeRepositoryQuery`: merge two repositories, then point every reference to the one that goes at the one that stays. Gramps takes the `dbstate`; Saga takes its database.

use super::{
    MergeError, check, execute_simple, handle_of, replace_reference, tr, unexpected, update,
};
use saga_db::generic::DbGeneric;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::src::Source;

/// `MergeRepositoryQuery`: the database, the repository that stays (`phoenix`) and the one that goes (`titanic`).
pub struct MergeRepositoryQuery<'a> {
    pub database: &'a mut DbGeneric,
    pub phoenix: Repository,
    pub titanic: Repository,
}

impl<'a> MergeRepositoryQuery<'a> {
    /// `MergeRepositoryQuery(dbstate, phoenix, titanic)`.
    pub fn new(database: &'a mut DbGeneric, phoenix: Repository, titanic: Repository) -> Self {
        Self {
            database,
            phoenix,
            titanic,
        }
    }

    /// `execute`: the merge, in a transaction "Merge Repositories".
    pub fn execute(&mut self) -> Result<(), MergeError> {
        let new_handle = handle_of(&self.phoenix);
        let old_handle = handle_of(&self.titanic);
        self.phoenix.merge(&self.titanic);
        execute_simple(
            self.database,
            &tr("Merge Repositories"),
            &mut self.phoenix,
            &old_handle,
            |database, class_name, handle, trans| match class_name {
                "Source" => update::<Source>(database, handle, trans, |source| {
                    check(
                        source.has_handle_reference("Repository", &old_handle),
                        || format!("source.has_handle_reference(\"Repository\", {old_handle:?})"),
                    )?;
                    source.replace_repo_references(&old_handle, &new_handle);
                    Ok(())
                }),
                "Note" => replace_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    "Repository",
                    &old_handle,
                    &new_handle,
                    true,
                ),
                _ => Err(unexpected(class_name, "a repository reference")),
            },
        )
    }
}
