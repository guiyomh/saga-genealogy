//! What changes a tree shared between computers: the changes of the others written here, who hears of the changes made here, and the settings of the tree taken from the other computer.
//!
//! A Saga addition, not a port (`port/notes.md`, M9). The window decides who is told and what is shown; what writes the tree is here, as for every other change (`docs/architecture.md`).

use std::path::Path;

use saga_db::changes::{Change, Watch};
use saga_db::combine::Since;
use saga_db::generic::{DbError, DbGeneric};

/// Set who hears of the changes made to the tree, or nobody once it is not shared any more.
pub fn watch(db: &mut DbGeneric, watch: Option<Box<dyn Watch>>) {
    db.set_watch(watch);
}

/// Write on the shared tree what a guest asks to change. `DbError::Changed` when a record is not any more as the guest had it; nothing is written then.
pub fn write_proposal(db: &mut DbGeneric, change: &Change) -> Result<(), DbError> {
    db.apply(change, true).map(|_| ())
}

/// Write on this copy of the tree what was changed on the other computer, whatever the copy holds. `false` when the copy already had it all.
pub fn write_theirs(db: &mut DbGeneric, change: &Change) -> Result<bool, DbError> {
    db.apply(change, false)
}

/// Take the settings everyone sees (title, home person, name formats, media folder, owner, surname groups) from the copy of the tree at `path`, then apply the preferences of this computer again. `false` when they were the same, or the copy cannot be read.
pub fn take_settings(db: &mut DbGeneric, path: &Path) -> bool {
    let Ok(mut other) = DbGeneric::load(path, true) else {
        return false;
    };
    let differ = db.shared_settings() != other.shared_settings();
    if differ {
        db.take_settings(&other);
        crate::tree::apply_preferences(db);
    }
    if let Err(error) = other.close() {
        log::warn!("the copy of a shared tree: {error}");
    }
    differ
}

/// The next save keeps what the others changed since the editor opened (`since`), with what was typed in it.
pub fn save_from(db: &mut DbGeneric, since: Option<Since>) {
    db.save_since(since);
}
