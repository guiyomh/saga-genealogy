//! The family tree database.
//!
//! Ports `gramps/gen/db` (`DbGeneric` of `generic.py`, `DbTxn` of `txn.py`, `dbconst.py`, `bookmarks.py`, `exceptions.py`) over a storage (`storage`): in memory, or SQLite in a `.saga` file (`sqlite`, the part of `gramps/plugins/db/dbapi/`). Also family trees on disk and their lock (`utils`, `gramps/gen/db/utils.py`), the list of recent trees (`recentfiles`, `gramps/gen/recentfiles.py`), and the utilities the importers share (`gramps/gen/utils/id.py`, `file.py`, `unknown.py`, `libplaceimport.py`), the signals of the database (`callback`, `gramps/gen/utils/callback.py`), and how long operations report their progress (`user`, `updatecallback`: `gramps/gen/user.py`, `gramps/gen/updatecallback.py`).

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub mod bookmarks;
pub mod callback;
pub mod changes;
pub mod clock;
pub mod combine;
pub mod commit;
#[cfg(feature = "test-copy")]
mod copy;
pub mod dbconst;
pub mod dump;
pub mod exceptions;
pub mod file;
pub mod generic;
pub mod id;
pub mod libplaceimport;
pub mod mediafolder;
pub mod pyformat;
pub mod recentfiles;
pub mod sqlite;
pub mod storage;
pub mod txn;
pub mod undoredo;
pub mod unknown;
pub mod updatecallback;
pub mod user;
pub mod utils;
pub mod write;

pub use generic::{DbError, DbGeneric, DbObject};
pub use storage::StorageError;
pub use txn::DbTxn;
