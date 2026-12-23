//! Tabular documents: port of gramps/gen/utils/docgen/ (`tabbeddoc.py`, `csvtab.py`).
//!
//! `odstab.py` (OpenDocument spreadsheets) stays `later` (`port/plans/etape-8.md`, question 10).

pub mod csvtab;
pub mod tabbeddoc;

pub use csvtab::CsvTab;
pub use tabbeddoc::TabbedDoc;
