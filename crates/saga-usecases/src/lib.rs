//! What the user asks of a family tree, whatever the interface: the layer between `saga-app` and `saga-cli` and the rest (`docs/architecture.md`).
//!
//! A use case checks the rules, does the work and returns a result or an error; it shows nothing. Today: opening and creating a tree ([`tree`]). Saving, merging, importing and exporting come later (`port/plans/usecases.md`).

#![forbid(unsafe_code)]

pub mod i18n;
pub mod tree;
