//! Port of gramps/gen/filters/rules/_changedsincebase.py: the objects changed after a date and time, or between two.
//!
//! Gramps reads the date and time in the local time zone (`time.mktime`); Saga reads them in UTC, as it writes change times in UTC (`port/notes.md`, M2).

use std::sync::{Arc, Mutex};

use regex::Regex;

use crate::dbread::ReadDb;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use crate::filters::{Error, FilterError, tr};

/// `ChangedSinceBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "ChangedSinceBase",
    labels: &[Msg::plain("Changed after:"), Msg::plain("but before:")],
    name: Msg::plain("Objects changed after <date time>"),
    description: Msg::plain(
        "Matches object records changed after a specified date/time (yyyy-mm-dd hh:mm:ss) or in range, if a second date/time is given.",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::changedsincebase::make,
};

/// `ChangedSinceBase`.
#[derive(Debug)]
pub struct ChangedSinceBase {
    base: RuleBase,
    /// `since` and `before`, once prepared.
    prepared: Mutex<Option<(Option<i64>, Option<i64>)>>,
}

/// `ChangedSinceBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(ChangedSinceBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        prepared: Mutex::new(None),
    })
}

/// `re.search(pattern, text)`.
fn search(pattern: &str, text: &str) -> bool {
    Regex::new(pattern).expect("a valid pattern").is_match(text)
}

/// `add_time`: complete a date and time to `yyyy-mm-dd hh:mm:ss`.
pub fn add_time(date: &str) -> String {
    if search(r"\d.*\s+\d{1,2}:\d{2}:\d{2}", date) {
        date.to_owned()
    } else if search(r"\d.*\s+\d{1,2}:\d{2}", date) {
        format!("{date}:00")
    } else if search(r"\d.*\s+\d{1,2}", date) {
        format!("{date}:00:00")
    } else if search(r"\d{4}-\d{1,2}-\d{1,2}", date) {
        format!("{date} 00:00:00")
    } else if search(r"\d{4}-\d{1,2}", date) {
        format!("{date}-01 00:00:00")
    } else if search(r"\d{4}", date) {
        format!("{date}-01-01 00:00:00")
    } else {
        date.to_owned()
    }
}

/// `time.strptime(text, "%Y-%m-%d %H:%M:%S")`: the fields, `None` when the text does not have the format or the day is not in the month.
fn strptime(text: &str) -> Option<(i64, i64, i64, i64, i64, i64)> {
    let re = Regex::new(
        r"(?i)^([0-9]{4})-(1[0-2]|0[1-9]|[1-9])-(3[01]|[12][0-9]|0[1-9]|[1-9]| [1-9])\s+(2[0-3]|[0-1][0-9]|[0-9]):([0-5][0-9]|[0-9]):(6[0-1]|[0-5][0-9]|[0-9])$",
    )
    .expect("a valid pattern");
    let caps = re.captures(text)?;
    let field = |i: usize| caps[i].trim().parse::<i64>().ok();
    let (year, month, day) = (field(1)?, field(2)?, field(3)?);
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if year < 1 || day > days[(month - 1) as usize] {
        return None;
    }
    Some((year, month, day, field(4)?, field(5)?, field(6)?))
}

/// The seconds since the epoch of a UTC date and time, `time.mktime` in UTC.
fn timegm(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> i64 {
    // Days from 1970-01-01 to the date, by Howard Hinnant's days_from_civil.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + hour * 3600 + minute * 60 + second
}

/// `time_str_to_sec`: the seconds of a date and time, a `FilterError` when it is not a date and time.
pub fn time_str_to_sec(time_str: &str) -> Result<i64, Error> {
    let iso_date_time = add_time(time_str);
    match strptime(&iso_date_time) {
        Some((y, m, d, hh, mm, ss)) => Ok(timegm(y, m, d, hh, mm, ss)),
        None => Err(FilterError::new(
            tr("Wrong format of date-time"),
            tr("Only date-times in the iso format of yyyy-mm-dd hh:mm:ss, where the time part is optional, are accepted. %s does not satisfy.")
                .replacen("%s", &iso_date_time, 1),
        )
        .into()),
    }
}

impl Rule for ChangedSinceBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let since_text = self.base.arg(0)?;
        let since = if since_text.is_empty() {
            None
        } else {
            Some(time_str_to_sec(&since_text)?)
        };
        let before_text = self.base.arg(1)?;
        let before = if before_text.is_empty() {
            None
        } else {
            Some(time_str_to_sec(&before_text)?)
        };
        *self.prepared.lock().unwrap_or_else(|e| e.into_inner()) = Some((since, before));
        Ok(())
    }

    /// A time of 0, the epoch, counts as no time, as in Gramps.
    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let (since, before) = self
            .prepared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .ok_or_else(|| Error::attribute(self.base.class().class_name, "since"))?;
        let since = since.filter(|s| *s != 0);
        let before = before.filter(|b| *b != 0);
        let obj_time = obj.primary().change();
        if let Some(since) = since {
            if obj_time < since {
                return Ok(false);
            }
            if let Some(before) = before {
                return Ok(obj_time < before);
            }
            return Ok(true);
        }
        if let Some(before) = before {
            return Ok(obj_time < before);
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_complete_and_convert() {
        assert_eq!(add_time("2020"), "2020-01-01 00:00:00");
        assert_eq!(add_time("2020-5"), "2020-5-01 00:00:00");
        assert_eq!(add_time("2020-05-06 7"), "2020-05-06 7:00:00");
        assert_eq!(time_str_to_sec("1970-01-02").unwrap(), 86_400);
        assert_eq!(time_str_to_sec("2000-03-01 12:30").unwrap(), 951_913_800);
        assert!(time_str_to_sec("2001-02-29").is_err());
        assert!(time_str_to_sec("nonsense").is_err());
    }
}
