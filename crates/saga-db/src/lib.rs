//! The family tree database.
//!
//! Ports the storage-independent part of `gramps/gen/db` (`DbGeneric` of `generic.py`, `DbTxn` of `txn.py`, `dbconst.py`, `bookmarks.py`) over an in-memory backend that plays the part of `gramps/plugins/db/dbapi/dbapi.py`, and the utilities the importers share (`gramps/gen/utils/id.py`). Pulled forward from M5 for the file formats (M3, M4): the SQLite backend, undo, signals and the reference map come with M5.

#![forbid(unsafe_code)]

pub mod bookmarks;
pub mod clock;
pub mod dbconst;
pub mod dump;
pub mod file;
pub mod generic;
pub mod id;
pub mod libplaceimport;
pub mod pyformat;
pub mod txn;
pub mod unknown;

pub use generic::{DbError, DbGeneric, DbObject};
pub use txn::DbTxn;
