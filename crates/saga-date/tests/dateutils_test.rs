//! `format_time` of gramps/gen/datehandler/_dateutils.py, which uses the process-wide displayer: this test runs in its own test process.
//!
//! Expected values recorded from Gramps 6.0.8 run with `TZ=UTC` and the en_US displayer; Gramps writes the local time, Saga UTC (see `port/notes.md`, M2).

use saga_date::datehandler::{format_time, set_format, set_lang};

#[test]
fn format_time_matches_gramps_in_utc() {
    set_lang("en_US");
    let times = [1_766_300_000, 86_399, 951_782_400];
    set_format(0);
    let iso: Vec<String> = times.iter().map(|t| format_time(*t)).collect();
    assert_eq!(
        iso,
        [
            "2025-12-21 06:53:20",
            "1970-01-01 23:59:59",
            "2000-02-29 00:00:00"
        ]
    );
    set_format(2);
    let long: Vec<String> = times.iter().map(|t| format_time(*t)).collect();
    assert_eq!(
        long,
        [
            "December 21, 2025 06:53:20",
            "January 1, 1970 23:59:59",
            "February 29, 2000 00:00:00"
        ]
    );
}
