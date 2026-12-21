//! Calculations on a family tree: relationships, preferences, displayers, sorting, filters and proxies.
//!
//! Ports the read-only part of milestone M6 (`port/plans/etape-6-calc.md`). Everything here reads the tree through [`dbread::ReadDb`], the read side of `gramps/gen/db/base.py`, which both the database and the proxies implement.

#![forbid(unsafe_code)]

pub mod cast;
pub mod config;
pub mod configmanager;
pub mod dbread;
pub mod pyvalue;
pub mod utils_config;

pub use dbread::ReadDb;
