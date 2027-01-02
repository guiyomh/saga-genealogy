//! Port of gramps/plugins/lib/libgedcom.py: the GEDCOM lexer, the first pass and the parser.

mod common;
pub mod dates;
pub mod dispatch;
mod event;
mod fam;
mod header;
mod indi;
pub mod lexer;
mod own;
pub mod parser;
pub(crate) mod privacy;
pub mod readers;
mod source;
pub mod stageone;
pub mod state;
pub mod tables;
mod witnesses;
