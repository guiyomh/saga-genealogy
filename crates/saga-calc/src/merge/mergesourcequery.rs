//! Port of gramps/gen/merge/mergesourcequery.py
//!
//! `MergeSourceQuery`: merge two sources, then point every reference to the one that goes at the one that stays. Gramps takes the `dbstate`; Saga takes its database.

use super::{
    MergeError, check, execute_simple, handle_of, replace_reference, tr, unexpected, update,
};
use saga_db::generic::DbGeneric;
use saga_model::citation::Citation;
use saga_model::src::Source;

/// `MergeSourceQuery`: the database, the source that stays (`phoenix`) and the one that goes (`titanic`).
pub struct MergeSourceQuery<'a> {
    pub database: &'a mut DbGeneric,
    pub phoenix: Source,
    pub titanic: Source,
}

impl<'a> MergeSourceQuery<'a> {
    /// `MergeSourceQuery(dbstate, phoenix, titanic)`.
    pub fn new(database: &'a mut DbGeneric, phoenix: Source, titanic: Source) -> Self {
        Self {
            database,
            phoenix,
            titanic,
        }
    }

    /// `execute`: the merge, in a transaction "Merge Source".
    pub fn execute(&mut self) -> Result<(), MergeError> {
        let new_handle = handle_of(&self.phoenix);
        let old_handle = handle_of(&self.titanic);
        self.phoenix.merge(&self.titanic);
        execute_simple(
            self.database,
            &tr("Merge Source"),
            &mut self.phoenix,
            &old_handle,
            |database, class_name, handle, trans| match class_name {
                "Citation" => update::<Citation>(database, handle, trans, |citation| {
                    check(citation.get_reference_handle() == Some(&old_handle), || {
                        format!("citation.get_reference_handle() == {old_handle:?}")
                    })?;
                    citation.set_reference_handle(Some(new_handle.clone()));
                    Ok(())
                }),
                "Note" => replace_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    "Source",
                    &old_handle,
                    &new_handle,
                    true,
                ),
                _ => Err(unexpected(class_name, "a source reference")),
            },
        )
    }
}
