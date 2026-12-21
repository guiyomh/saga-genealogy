//! Port of gramps/gen/utils/unittest.py: a helper of the filter rule tests.

use std::sync::Arc;

use saga_date::datehandler;
use saga_i18n::English;

/// `localize_date`: a date written in English, displayed in the current locale.
pub fn localize_date(date_str: &str) -> String {
    let parser = datehandler::make_parser("en", Arc::new(English));
    datehandler::display(&parser.parse(date_str))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_dates_are_read() {
        // The display depends on the locale of the process; the default format is ISO in every locale.
        assert_eq!(localize_date("1 Jan 1900"), "1900-01-01");
        assert!(localize_date("before 1800").contains("1800"));
    }
}
