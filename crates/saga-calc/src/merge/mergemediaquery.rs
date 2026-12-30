//! Port of gramps/gen/merge/mergemediaquery.py
//!
//! `MergeMediaQuery`: merge two media objects, then point every reference to the one that goes at the one that stays. Gramps takes the `dbstate`; Saga takes its database.

use saga_db::generic::DbGeneric;
use saga_db::txn::DbTxn;
use saga_model::media::Media;

use super::{
    MergeError, Mixin, execute_simple_in, handle_of, replace_mixin_reference, replace_reference,
    tr, unexpected,
};

/// `MergeMediaQuery`: the database, the media object that stays (`phoenix`) and the one that goes (`titanic`).
pub struct MergeMediaQuery<'a> {
    pub database: &'a mut DbGeneric,
    pub phoenix: Media,
    pub titanic: Media,
}

impl<'a> MergeMediaQuery<'a> {
    /// `MergeMediaQuery(dbstate, phoenix, titanic)`.
    pub fn new(database: &'a mut DbGeneric, phoenix: Media, titanic: Media) -> Self {
        Self {
            database,
            phoenix,
            titanic,
        }
    }

    /// `execute`: the merge, in a transaction "Merge Media Objects".
    pub fn execute(&mut self) -> Result<(), MergeError> {
        let mut trans = self
            .database
            .transaction_begin(&tr("Merge Media Objects"), false);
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

    /// The body of `execute`, in the caller's transaction, which the caller commits, or aborts on an error. Gramps has no such method: `saga_usecases::duplicate_media` merges several media in one undo step.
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
                    Mixin::Media,
                    &old_handle,
                    &new_handle,
                ),
                "Family" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Media,
                    &old_handle,
                    &new_handle,
                ),
                "Event" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Media,
                    &old_handle,
                    &new_handle,
                ),
                "Source" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Media,
                    &old_handle,
                    &new_handle,
                ),
                "Citation" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Media,
                    &old_handle,
                    &new_handle,
                ),
                "Place" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Media,
                    &old_handle,
                    &new_handle,
                ),
                "Note" => replace_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    "Media",
                    &old_handle,
                    &new_handle,
                    true,
                ),
                _ => Err(unexpected(class_name, "a media object reference")),
            },
        )
    }
}
