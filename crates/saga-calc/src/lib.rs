//! Calculations on a family tree: relationships, preferences, displayers, sorting, filters and proxies.
//!
//! Ports the read-only part of milestone M6 (`port/plans/etape-6-calc.md`). Everything here reads the tree through [`dbread::ReadDb`], the read side of `gramps/gen/db/base.py`, which both the database and the proxies implement.

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub mod alive;
pub mod cast;
pub mod config;
pub mod configmanager;
pub mod dbread;
pub mod display_name;
pub mod display_place;
pub mod enclosing;
pub mod filters;
pub mod history;
pub mod keyword;
pub mod lds;
mod ldsdata;
pub mod location;
pub mod lru;
pub mod merge;
pub mod migrations;
pub mod minixml;
pub mod numeric;
pub mod portrait;
pub mod proxy;
pub mod pyconv;
pub mod pyvalue;
pub mod recordnumber;
pub mod records;
pub mod relationship;
pub mod releases;
pub mod remotemedia;
pub mod sagalocale;
pub mod sort;
pub mod soundex;
pub mod sourcing;
pub mod string;
pub mod symbols;
pub mod tilemap;
pub mod tool;
pub mod translation;
pub mod unittest;
pub mod utils_config;
pub mod utils_db;
pub mod utils_place;
pub mod websearch;

pub use dbread::ReadDb;
pub use saga_date::{civil_year, life_label, year_label};
