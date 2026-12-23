//! Port of gramps/gen/merge/mergecitationquery.py
//!
//! `MergeCitationQuery`: merge two citations, then point every reference to the one that goes at the one that stays. Gramps takes the `dbstate`; Saga takes its database.

use saga_db::DbTxn;
use saga_db::generic::DbGeneric;
use saga_model::citation::Citation;

use super::{
    MergeError, Mixin, execute_simple_in, handle_of, replace_mixin_reference, replace_reference,
    tr, unexpected,
};

/// `MergeCitationQuery`: the database, the citation that stays (`phoenix`) and the one that goes (`titanic`).
pub struct MergeCitationQuery<'a> {
    pub database: &'a mut DbGeneric,
    pub phoenix: Citation,
    pub titanic: Citation,
}

impl<'a> MergeCitationQuery<'a> {
    /// `MergeCitationQuery(dbstate, phoenix, titanic)`.
    pub fn new(database: &'a mut DbGeneric, phoenix: Citation, titanic: Citation) -> Self {
        Self {
            database,
            phoenix,
            titanic,
        }
    }

    /// `execute`: the merge, in a transaction "Merge Citation".
    pub fn execute(&mut self) -> Result<(), MergeError> {
        let mut trans = self
            .database
            .transaction_begin(&tr("Merge Citation"), false);
        match self.execute_in(&mut trans) {
            Ok(()) => {
                self.database.transaction_commit(&mut trans)?;
                Ok(())
            }
            Err(err) => {
                self.database.transaction_abort(&mut trans);
                Err(err)
            }
        }
    }

    /// The body of `execute`, in the caller's transaction, which the caller commits, or aborts on an error. Gramps has no such method: `crate::tool::duplicaterecords` merges several citations in one undo step.
    pub fn execute_in(&mut self, trans: &mut DbTxn) -> Result<(), MergeError> {
        let new_handle = handle_of(&self.phoenix);
        let old_handle = handle_of(&self.titanic);
        self.phoenix.merge(&self.titanic);
        execute_simple_in(
            self.database,
            trans,
            &mut self.phoenix,
            &old_handle,
            |database, class_name, handle, trans| match class_name {
                "Person" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Citation,
                    &old_handle,
                    &new_handle,
                ),
                "Family" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Citation,
                    &old_handle,
                    &new_handle,
                ),
                "Event" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Citation,
                    &old_handle,
                    &new_handle,
                ),
                "Place" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Citation,
                    &old_handle,
                    &new_handle,
                ),
                "Media" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Citation,
                    &old_handle,
                    &new_handle,
                ),
                "Repository" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Citation,
                    &old_handle,
                    &new_handle,
                ),
                "Citation" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Citation,
                    &old_handle,
                    &new_handle,
                ),
                "Source" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Citation,
                    &old_handle,
                    &new_handle,
                ),
                "Note" => replace_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    "Citation",
                    &old_handle,
                    &new_handle,
                    true,
                ),
                _ => Err(unexpected(class_name, "a citation reference")),
            },
        )
    }
}
