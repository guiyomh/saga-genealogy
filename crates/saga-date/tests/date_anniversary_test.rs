//! Port of `AnniversaryDateTest` of gramps/gen/lib/test/date_test.py.
//!
//! Each Gramps case changes the process-wide `preferences.february-29`, so they run in this separate test process, one after the other.

use saga_date::Date;
use saga_date::config;

fn with_february_29(value: i64) {
    config::update(|c| {
        c.date_before_range = 9999;
        c.date_after_range = 9999;
        c.date_about_range = 10;
        c.february_29 = value;
    });
}

#[test]
fn anniversary_date_test() {
    // test_leapyear_1
    with_february_29(0);
    assert_eq!(Date::from_ymd(1904, 2, 29).anniversary(1908), (2, 29));
    // test_leapyear_2
    with_february_29(1);
    assert_eq!(Date::from_ymd(1904, 2, 29).anniversary(1908), (2, 29));
    // test_nonleapyear_before
    with_february_29(0);
    assert_eq!(Date::from_ymd(1904, 2, 29).anniversary(1910), (2, 28));
    // test_nonleapyear_after
    with_february_29(1);
    assert_eq!(Date::from_ymd(1904, 2, 29).anniversary(1910), (3, 1));
    // test_nonleapyear_keep
    with_february_29(2);
    assert_eq!(Date::from_ymd(1904, 2, 29).anniversary(1910), (2, 29));
}
