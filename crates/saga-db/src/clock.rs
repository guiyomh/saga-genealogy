//! The clock of `time.time()`, which Gramps reads for change times and file headers.
//!
//! Tests fix it, as `port/tools/oracle/gramps_cli.py` fixes Gramps' clock, so that runs are deterministic. The fixed time is per thread, so that tests running in parallel do not see each other's clock.

use std::cell::Cell;
use std::time::{SystemTime, UNIX_EPOCH};

thread_local! {
    static FIXED: Cell<Option<f64>> = const { Cell::new(None) };
}

/// `time.time()`: seconds since the epoch, or the fixed time of this thread.
pub fn time() -> f64 {
    FIXED.with(Cell::get).unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0)
    })
}

/// Fix the clock of this thread to `secs`, or release it with `None`.
pub fn set_fixed(secs: Option<f64>) {
    FIXED.with(|f| f.set(secs));
}

/// `strftime("%x %X", localtime())` in the C locale and UTC, the zone the oracle runs in: "MM/DD/YY HH:MM:SS". Gramps writes the user's locale and zone (`port/notes.md`, M3).
pub fn strftime_x_x() -> String {
    strftime_x_x_of(time() as i64)
}

/// `strftime("%x %X", localtime(secs))`, as [`strftime_x_x`].
pub fn strftime_x_x_of(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400);
    // 2440588 is the serial day number of 1970-01-01.
    let (y, m, d) = saga_date::gcalendar::gregorian_ymd(2_440_588 + days);
    format!(
        "{m:02}/{d:02}/{:02} {:02}:{:02}:{:02}",
        y.rem_euclid(100),
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}
