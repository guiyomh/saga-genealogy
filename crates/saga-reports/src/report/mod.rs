//! The report framework: port of gramps/gen/plug/report/.

pub mod bibliography;
pub mod book;
pub mod constants;
pub mod endnotes;
pub mod options;
pub mod paper;
pub mod reportbase;
pub mod run;
pub mod stdoptions;
pub mod subject;
pub mod utils;

/// `ReportError` of gramps/gen/errors.py: a report cannot be made, with a message and a detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportError {
    pub value: String,
    pub value2: String,
}

impl ReportError {
    /// `ReportError(value, value2="")`.
    pub fn new(value: &str, value2: &str) -> Self {
        ReportError {
            value: value.to_owned(),
            value2: value2.to_owned(),
        }
    }

    /// `messages()`.
    pub fn messages(&self) -> (&str, &str) {
        (&self.value, &self.value2)
    }
}

impl std::fmt::Display for ReportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.value)
    }
}

impl std::error::Error for ReportError {}
