//! What the user asks of a family tree, whatever the interface: the layer between `saga-app` and `saga-cli` and the rest (`docs/architecture.md`).
//!
//! A use case checks the rules, does the work and returns a result or an error; it shows nothing. Today: opening and creating a tree ([`tree`]), saving and deleting its objects ([`edit`], [`delete`]), adding files to it ([`media`], [`record_image`]), merging ([`merge`]), importing into a tree and exporting it ([`exchange`]), and what the tree keeps beside its objects ([`settings`]).

#![forbid(unsafe_code)]

pub mod delete;
pub mod edit;
pub mod exchange;
pub mod i18n;
pub mod labels;
pub mod media;
pub mod merge;
pub mod record_image;
pub mod settings;
pub mod tree;
pub mod visible;
