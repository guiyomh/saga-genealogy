//! Gramps XML: the `.gramps` format of Gramps 6.0 (XML 1.7.2), read and written as Gramps does.
//!
//! Ports `gramps/plugins/lib/libgrampsxml.py`, `gramps/plugins/importer/importxml.py` and `gramps/plugins/export/exportxml.py` (milestone M3), with the parts of later modules the importer uses (`gramps/gen/display/name.py`, `gramps/gen/utils/db.py`, `gramps/gen/mime`).

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

#[cfg(feature = "test-example")]
pub mod example;
pub mod exportxml;
pub mod importxml;
pub mod libgrampsxml;
pub mod mime;
pub mod name_display;
pub mod pyutil;
pub mod utils_db;
