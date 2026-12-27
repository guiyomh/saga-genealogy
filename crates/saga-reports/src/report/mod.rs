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

/// An error met while a report is made is the report's: Gramps lets the exception through, and the message is its text.
macro_rules! report_error_from {
    ($($error:ty),* $(,)?) => {
        $(impl From<$error> for ReportError {
            fn from(error: $error) -> Self {
                ReportError::new(&error.to_string(), "")
            }
        })*
    };
}

report_error_from!(
    saga_db::DbError,
    saga_calc::display_name::NameDisplayError,
    saga_calc::display_place::PlaceDisplayError,
    saga_calc::pyconv::PyException,
    saga_calc::alive::AliveError,
    saga_calc::utils_db::DisplayError,
    saga_calc::relationship::RelationshipError,
    saga_calc::relationship::Raise,
    saga_calc::filters::Error,
    crate::libs::substkeyword::SubstError,
    crate::libs::libholiday::HolidayError,
);
