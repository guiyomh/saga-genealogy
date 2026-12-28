//! The clock of `time.time()`, which Gramps reads for change times and file headers.
//!
//! Tests fix it, as `port/tools/oracle/gramps_cli.py` fixes Gramps' clock, so that runs are deterministic. The fixed time is per thread, so that tests running in parallel do not see each other's clock.

use std::cell::Cell;
use std::time::{SystemTime, UNIX_EPOCH};

use jiff::Timestamp;
use jiff::fmt::strtime;
use jiff::tz::TimeZone;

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

/// The time now in UTC, for the name of a file: "YYYY-MM-DD-HH-MM-SS".
pub fn file_stamp() -> String {
    let secs = time() as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // 2440588 is the serial day number of 1970-01-01.
    let (y, m, d) = saga_date::gcalendar::gregorian_ymd(2_440_588 + days);
    format!(
        "{y:04}-{m:02}-{d:02}-{:02}-{:02}-{:02}",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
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

/// `time.strftime(format)`: now, in the user's time zone, or in UTC when a test fixes the clock. An unknown directive is written as it is, where Python leaves it to the system's C library.
pub fn strftime(format: &str) -> String {
    strftime_at(time() as i64, format)
}

/// `time.strftime(format, time.localtime(secs))`, as [`strftime`].
pub fn strftime_at(secs: i64, format: &str) -> String {
    let fixed = FIXED.with(Cell::get);
    let zone = if fixed.is_some() {
        TimeZone::UTC
    } else {
        TimeZone::system()
    };
    let at = Timestamp::from_second(secs).unwrap_or_default();
    let config = strtime::Config::new().lenient(true);
    strtime::BrokenDownTime::from(&at.to_zoned_datetime(zone))
        .to_string_with_config(&config, format)
        .unwrap_or_else(|_| format.to_owned())
}

/// The hour of a time of today, "22:02", in the zone of this computer; `None` for another day.
pub fn hour_of_today(secs: i64) -> Option<String> {
    let local = |time: Timestamp| time.to_zoned_datetime(TimeZone::system());
    let time = local(Timestamp::from_second(secs).ok()?);
    let today = time.date() == local(Timestamp::now()).date();
    today.then(|| format!("{:02}:{:02}", time.hour(), time.minute()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strftime_of_the_import_tag() {
        set_fixed(Some(1_775_692_800.0));
        assert_eq!(
            strftime("Imported %Y/%m/%d %H:%M:%S"),
            "Imported 2026/04/09 00:00:00"
        );
        // A format the user mistypes never fails.
        assert_eq!(strftime("100 % sure %"), "100 % sure %");
        set_fixed(None);
    }
}
