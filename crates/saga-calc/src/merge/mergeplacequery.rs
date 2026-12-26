//! Port of gramps/gen/merge/mergeplacequery.py
//!
//! `MergePlaceQuery`: merge two places, then point every reference to the one that goes at the one that stays. Gramps takes the `dbstate`; Saga takes its database.

use saga_db::DbTxn;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::place::Place;

use super::{MergeError, execute_simple, handle_of, replace_reference, tr, unexpected};

/// `MergePlaceQuery`: the database, the place that stays (`phoenix`) and the one that goes (`titanic`).
pub struct MergePlaceQuery<'a> {
    pub database: &'a mut DbGeneric,
    pub phoenix: Place,
    pub titanic: Place,
}

impl<'a> MergePlaceQuery<'a> {
    /// `MergePlaceQuery(dbstate, phoenix, titanic)`.
    pub fn new(database: &'a mut DbGeneric, phoenix: Place, titanic: Place) -> Self {
        Self {
            database,
            phoenix,
            titanic,
        }
    }

    /// `execute`: the merge, in a transaction "Merge Places".
    pub fn execute(&mut self) -> Result<(), MergeError> {
        let new_handle = handle_of(&self.phoenix);
        let old_handle = handle_of(&self.titanic);
        self.phoenix.merge(&self.titanic);
        execute_simple(
            self.database,
            &tr("Merge Places"),
            &mut self.phoenix,
            &old_handle,
            |database, class_name, handle, trans| match class_name {
                "Person" => replace_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    "Place",
                    &old_handle,
                    &new_handle,
                    true,
                ),
                "Family" => replace_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    "Place",
                    &old_handle,
                    &new_handle,
                    true,
                ),
                "Event" => replace_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    "Place",
                    &old_handle,
                    &new_handle,
                    true,
                ),
                "Place" => replace_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    "Place",
                    &old_handle,
                    &new_handle,
                    true,
                ),
                "Note" => replace_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    "Place",
                    &old_handle,
                    &new_handle,
                    true,
                ),
                _ => Err(unexpected(class_name, "a place reference")),
            },
        )
    }
}

/// Commit `phoenix`, already merged with the place `gone`, point every reference to `gone` at it, and remove `gone`: what `execute` does, inside the caller's transaction (a Saga addition, for the merges of several places at once).
pub fn redirect_place(
    database: &mut DbGeneric,
    phoenix: &mut Place,
    gone: &str,
    trans: &mut DbTxn,
) -> Result<(), MergeError> {
    let keep = handle_of(phoenix);
    database.commit(phoenix, trans, None);
    for (class_name, handle) in database.find_backlink_handles(gone, None) {
        replace_reference(
            database,
            &class_name,
            &handle,
            trans,
            "Place",
            gone,
            &keep,
            true,
        )?;
    }
    database.remove(ObjKey::Place, gone, trans);
    Ok(())
}
