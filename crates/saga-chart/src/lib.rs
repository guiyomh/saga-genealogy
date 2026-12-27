//! Saga's chart engine: a drawing library that knows nothing of genealogy.
//!
//! The reports of `saga-reports` hand it an abstract chart; it measures text with the embedded fonts ([`text`]), builds a vector scene in millimetres ([`scene`]) from a tree ([`tree`]), a fan ([`fan`]) or a layered graph ([`graph`]), styles it with a theme ([`style`]), places it on pages ([`page`]) or tiles it over sheets ([`tile`]), and writes SVG ([`svg`]) and PDF ([`pdf`]). The pages of books are described as boxes ([`boxes`]). Charts are Saga's own design, not Gramps' (`port/notes.md`, M8).

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub mod boxes;
pub mod calendar;
pub mod fan;
pub mod graph;
pub mod light;
pub mod page;
pub mod pdf;
pub mod plot;
pub mod scene;
pub mod specimen;
pub mod style;
pub mod svg;
pub mod text;
pub mod tile;
pub mod timeline;
pub mod tree;
pub mod typeset;
