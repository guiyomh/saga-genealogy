//! Dates and calendars, with their parsing and display in each language.
//!
//! Will port `gramps/gen/lib/date.py`, `gramps/gen/lib/calendar.py` and `gramps/gen/datehandler` at milestone M2.

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {
        assert_eq!(env!("CARGO_PKG_NAME"), "saga-date");
    }
}
