//! Port of gramps/gen/merge/mergenotequery.py
//!
//! `MergeNoteQuery`: merge two notes, then point every reference to the one that goes at the one that stays. Gramps takes the `dbstate`; Saga takes its database.

use saga_db::generic::DbGeneric;
use saga_model::note::Note;

use super::{
    MergeError, Mixin, execute_simple, handle_of, replace_mixin_reference, replace_reference, tr,
    unexpected,
};

/// `MergeNoteQuery`: the database, the note that stays (`phoenix`) and the one that goes (`titanic`).
pub struct MergeNoteQuery<'a> {
    pub database: &'a mut DbGeneric,
    pub phoenix: Note,
    pub titanic: Note,
}

impl<'a> MergeNoteQuery<'a> {
    /// `MergeNoteQuery(dbstate, phoenix, titanic)`.
    pub fn new(database: &'a mut DbGeneric, phoenix: Note, titanic: Note) -> Self {
        Self {
            database,
            phoenix,
            titanic,
        }
    }

    /// `execute`: the merge, in a transaction "Merge Notes".
    pub fn execute(&mut self) -> Result<(), MergeError> {
        let new_handle = handle_of(&self.phoenix);
        let old_handle = handle_of(&self.titanic);
        self.phoenix.merge(&self.titanic);
        execute_simple(
            self.database,
            &tr("Merge Notes"),
            &mut self.phoenix,
            &old_handle,
            |database, class_name, handle, trans| match class_name {
                "Person" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Note,
                    &old_handle,
                    &new_handle,
                ),
                "Family" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Note,
                    &old_handle,
                    &new_handle,
                ),
                "Event" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Note,
                    &old_handle,
                    &new_handle,
                ),
                "Source" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Note,
                    &old_handle,
                    &new_handle,
                ),
                "Citation" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Note,
                    &old_handle,
                    &new_handle,
                ),
                "Place" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Note,
                    &old_handle,
                    &new_handle,
                ),
                "Media" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Note,
                    &old_handle,
                    &new_handle,
                ),
                "Repository" => replace_mixin_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    Mixin::Note,
                    &old_handle,
                    &new_handle,
                ),
                "Note" => replace_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    "Note",
                    &old_handle,
                    &new_handle,
                    true,
                ),
                _ => Err(unexpected(class_name, "a note reference")),
            },
        )
    }
}
