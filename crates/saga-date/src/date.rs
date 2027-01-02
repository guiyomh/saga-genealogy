//! Port of gramps/gen/lib/date.py
//!
//! `Date` holds partial dates, compound dates (ranges and spans), text-only dates and dates in other calendars; `Span` is the difference between two dates. Behaviour follows Gramps exactly, including its known quirks, which `port/notes.md` lists under M2.
//!
//! `serialize`, `unserialize`, `get_object_state`, `set_object_state` and `get_schema` use `serde_json::Value` for the Python tuples, lists and dictionaries: a tuple is a JSON array, as in the Gramps JSON format.

use std::fmt;

use saga_i18n::{Translation, glocale};
use serde_json::{Value, json};

use crate::config;
use crate::gcalendar::{self, Ymd};

/// Python `a // b`.
fn fdiv(a: i64, b: i64) -> i64 {
    a.div_euclid(b) - i64::from(b < 0 && a.rem_euclid(b) != 0)
}

/// Python `a % b`.
fn fmod(a: i64, b: i64) -> i64 {
    a - b * fdiv(a, b)
}

/// Gramps `DateError` (`gramps/gen/errors.py`), with the invalid date `Date.set` attaches to it.
#[derive(Debug, Clone, PartialEq)]
pub struct DateError {
    pub value: String,
    pub date: Option<Box<Date>>,
}

impl DateError {
    fn new(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            date: None,
        }
    }
}

impl fmt::Display for DateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.value)
    }
}

impl std::error::Error for DateError {}

/// The `AttributeError` Gramps raises for an unknown calendar, quality, modifier or comparison name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeError(pub String);

impl fmt::Display for AttributeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AttributeError {}

/// `Date.CAL_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Calendar {
    #[default]
    Gregorian = 0,
    Julian = 1,
    Hebrew = 2,
    French = 3,
    Persian = 4,
    Islamic = 5,
    Swedish = 6,
}

impl Calendar {
    /// `Date.CALENDARS`, in code order.
    pub const ALL: [Calendar; 7] = [
        Calendar::Gregorian,
        Calendar::Julian,
        Calendar::Hebrew,
        Calendar::French,
        Calendar::Persian,
        Calendar::Islamic,
        Calendar::Swedish,
    ];

    /// The Gramps integer code.
    pub fn code(self) -> i64 {
        self as i64
    }

    /// The calendar of a Gramps integer code; `DateError("Invalid calendar")` otherwise, as `Date.set_calendar` raises.
    pub fn from_code(code: i64) -> Result<Self, DateError> {
        usize::try_from(code)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
            .ok_or_else(|| DateError::new("Invalid calendar"))
    }

    /// `Date.calendar_names`.
    pub fn name(self) -> &'static str {
        match self {
            Calendar::Gregorian => "Gregorian",
            Calendar::Julian => "Julian",
            Calendar::Hebrew => "Hebrew",
            Calendar::French => "French Republican",
            Calendar::Persian => "Persian",
            Calendar::Islamic => "Islamic",
            Calendar::Swedish => "Swedish",
        }
    }

    /// `Date.ui_calendar_names`: the name translated in the "calendar" context.
    pub fn ui_name(self, translation: &dyn Translation) -> String {
        translation.sgettext(self.name(), "calendar")
    }

    /// `Date._calendar_convert`: (year, month, day) to serial day number.
    pub fn to_sdn(self, year: i64, month: i64, day: i64) -> i64 {
        match self {
            Calendar::Gregorian => gcalendar::gregorian_sdn(year, month, day),
            Calendar::Julian => gcalendar::julian_sdn(year, month, day),
            Calendar::Hebrew => gcalendar::hebrew_sdn(year, month, day),
            Calendar::French => gcalendar::french_sdn(year, month, day, false)
                .unwrap_or_else(|_| unreachable!("unrestricted")),
            Calendar::Persian => gcalendar::persian_sdn(year, month, day),
            Calendar::Islamic => gcalendar::islamic_sdn(year, month, day),
            Calendar::Swedish => gcalendar::swedish_sdn(year, month, day),
        }
    }

    /// `Date._calendar_change`: serial day number to (year, month, day).
    pub fn from_sdn(self, sdn: i64) -> Ymd {
        match self {
            Calendar::Gregorian => gcalendar::gregorian_ymd(sdn),
            Calendar::Julian => gcalendar::julian_ymd(sdn),
            Calendar::Hebrew => gcalendar::hebrew_ymd(sdn),
            Calendar::French => {
                gcalendar::french_ymd(sdn, false).unwrap_or_else(|_| unreachable!("unrestricted"))
            }
            Calendar::Persian => gcalendar::persian_ymd(sdn),
            Calendar::Islamic => gcalendar::islamic_ymd(sdn),
            Calendar::Swedish => gcalendar::swedish_ymd(sdn),
        }
    }
}

/// `Date.MOD_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Modifier {
    #[default]
    None = 0,
    Before = 1,
    After = 2,
    About = 3,
    Range = 4,
    Span = 5,
    TextOnly = 6,
    From = 7,
    To = 8,
}

impl Modifier {
    /// Every modifier, in code order.
    pub const ALL: [Modifier; 9] = [
        Modifier::None,
        Modifier::Before,
        Modifier::After,
        Modifier::About,
        Modifier::Range,
        Modifier::Span,
        Modifier::TextOnly,
        Modifier::From,
        Modifier::To,
    ];

    /// The Gramps integer code.
    pub fn code(self) -> i64 {
        self as i64
    }

    /// The modifier of a Gramps integer code; `DateError("Invalid modifier")` otherwise, as `Date.set_modifier` raises.
    pub fn from_code(code: i64) -> Result<Self, DateError> {
        usize::try_from(code)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
            .ok_or_else(|| DateError::new("Invalid modifier"))
    }
}

/// `Date.QUAL_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Quality {
    #[default]
    None = 0,
    Estimated = 1,
    Calculated = 2,
}

impl Quality {
    /// Every quality, in code order.
    pub const ALL: [Quality; 3] = [Quality::None, Quality::Estimated, Quality::Calculated];

    /// The Gramps integer code.
    pub fn code(self) -> i64 {
        self as i64
    }

    /// The quality of a Gramps integer code; `DateError("Invalid quality")` otherwise, as `Date.set_quality` raises.
    pub fn from_code(code: i64) -> Result<Self, DateError> {
        usize::try_from(code)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
            .ok_or_else(|| DateError::new("Invalid quality"))
    }
}

/// The first day of the year: a `Date.NEWYEAR_*` code, or the (month, day) pair Gramps also accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NewYear {
    #[default]
    Jan1,
    Mar1,
    Mar25,
    Sep1,
    /// Any other integer code. Gramps stores it and shows it as "Err".
    Code(i64),
    /// (month, day).
    MonthDay(i64, i64),
}

impl NewYear {
    /// The new year of a Gramps integer code.
    pub fn from_code(code: i64) -> Self {
        match code {
            0 => NewYear::Jan1,
            1 => NewYear::Mar1,
            2 => NewYear::Mar25,
            3 => NewYear::Sep1,
            other => NewYear::Code(other),
        }
    }

    /// Python truth value: false only for `NEWYEAR_JAN1` (0).
    fn is_set(self) -> bool {
        self != NewYear::Jan1
    }
}

/// One half of `Date.dateval`: (day, month, year, slash).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Dmy {
    pub day: i64,
    pub month: i64,
    pub year: i64,
    pub slash: bool,
}

impl Dmy {
    pub const fn new(day: i64, month: i64, year: i64, slash: bool) -> Self {
        Self {
            day,
            month,
            year,
            slash,
        }
    }

    /// (year, month, day).
    pub fn ymd(self) -> Ymd {
        (self.year, self.month, self.day)
    }
}

/// `Date.dateval`: (DD, MM, YY, slash) for a simple date, (DD, MM, YY, slash1, DD, MM, YY, slash2) for a compound one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct DateVal {
    pub start: Dmy,
    /// The second half; `None` when Gramps holds a 4-item tuple.
    pub stop: Option<Dmy>,
}

impl DateVal {
    /// A 4-item value.
    pub const fn single(day: i64, month: i64, year: i64, slash: bool) -> Self {
        Self {
            start: Dmy::new(day, month, year, slash),
            stop: None,
        }
    }

    /// An 8-item value.
    #[allow(clippy::too_many_arguments)]
    pub const fn compound(
        day: i64,
        month: i64,
        year: i64,
        slash: bool,
        day2: i64,
        month2: i64,
        year2: i64,
        slash2: bool,
    ) -> Self {
        Self {
            start: Dmy::new(day, month, year, slash),
            stop: Some(Dmy::new(day2, month2, year2, slash2)),
        }
    }
}

/// The comparisons of `Date.match`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    /// `=`: any part of the other date matches any part of this one.
    Overlaps,
    /// `==`: same start and stop.
    Same,
    /// `<`: any part of this date is before any part of the other.
    Lt,
    /// `<=`.
    Le,
    /// `<<`: all parts of this date are before all parts of the other.
    StrictlyLt,
    /// `>`.
    Gt,
    /// `>=`.
    Ge,
    /// `>>`.
    StrictlyGt,
}

impl Comparison {
    /// The Gramps operator string; `AttributeError` for any other.
    pub fn from_operator(op: &str) -> Result<Self, AttributeError> {
        Ok(match op {
            "=" => Comparison::Overlaps,
            "==" => Comparison::Same,
            "<" => Comparison::Lt,
            "<=" => Comparison::Le,
            "<<" => Comparison::StrictlyLt,
            ">" => Comparison::Gt,
            ">=" => Comparison::Ge,
            ">>" => Comparison::StrictlyGt,
            _ => {
                return Err(AttributeError(format!(
                    "invalid match comparison operator: '{op}'"
                )));
            }
        })
    }
}

/// The arguments of `Date.set`; `None` keeps the current value, as in Gramps.
#[derive(Debug, Clone, Default)]
pub struct SetArgs {
    pub quality: Option<Quality>,
    pub modifier: Option<Modifier>,
    pub calendar: Option<Calendar>,
    pub value: Option<DateVal>,
    pub text: Option<String>,
    pub newyear: NewYear,
}

/// Which half of a compound date an operation changes.
#[derive(Clone, Copy)]
enum Half {
    Start,
    Stop,
}

/// The core date handling class of Gramps.
///
/// Gramps compares dates with `==` on their sort value and with `<` and `>` through `match`; Saga names those operations (`same_sortval`, `lt`, `gt`…) instead of overloading operators, and its derived `PartialEq` compares every field.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Date {
    pub calendar: Calendar,
    pub modifier: Modifier,
    pub quality: Quality,
    pub dateval: DateVal,
    pub text: String,
    pub sortval: i64,
    pub newyear: NewYear,
}

impl Date {
    /// `Date.EMPTY`.
    pub const EMPTY: Dmy = Dmy::new(0, 0, 0, false);

    /// `Date()`: an empty (invalid) date.
    pub fn new() -> Self {
        Self::default()
    }

    /// `Date(year, month, day)`: an exact date.
    pub fn from_ymd(year: i64, month: i64, day: i64) -> Self {
        let mut date = Self::new();
        date.set_yr_mon_day(year, month, day, None)
            .unwrap_or_else(|_| unreachable!("not compound"));
        date
    }

    /// `Date(year)`.
    pub fn from_year(year: i64) -> Self {
        Self::from_ymd(year, 0, 0)
    }

    /// `Date(year, month)`.
    pub fn from_year_month(year: i64, month: i64) -> Self {
        Self::from_ymd(year, month, 0)
    }

    /// `Date.copy`: copy every attribute of `source`.
    pub fn copy(&mut self, source: &Date) {
        self.clone_from(source);
    }

    /// `Date.__eq__`: equality of the sort values.
    pub fn same_sortval(&self, other: &Date) -> bool {
        self.sortval == other.sortval
    }

    /// `Date.__le__`: compares the sort values, unlike [`Date::lt`].
    pub fn le_sortval(&self, other: &Date) -> bool {
        self.sortval <= other.sortval
    }

    /// `Date.__ge__`: compares the sort values, unlike [`Date::gt`].
    pub fn ge_sortval(&self, other: &Date) -> bool {
        self.sortval >= other.sortval
    }

    /// `Date.__add__` and `Date.__radd__`: a copy offset by (years, months, days).
    pub fn add(&self, years: i64, months: i64, days: i64) -> Date {
        self.copy_offset_ymd(years, months, days)
    }

    /// `Date.__sub__` with a number or a tuple: a copy offset back by (years, months, days).
    pub fn sub(&self, years: i64, months: i64, days: i64) -> Date {
        self.copy_offset_ymd(-years, -months, -days)
    }

    /// `Date.__sub__` with a date: the span between them.
    pub fn span(&self, other: &Date) -> Span {
        Span::new(self, other)
    }

    /// `Date.__contains__`: `string in date`.
    pub fn contains_text(&self, string: &str) -> bool {
        self.text.contains(string)
    }

    /// `Date.__lshift__`: `match(other, "<<")`.
    pub fn strictly_lt(&self, other: &Date) -> bool {
        self.match_date(other, Comparison::StrictlyLt)
    }

    /// `Date.__lt__`: `match(other, "<")`.
    pub fn lt(&self, other: &Date) -> bool {
        self.match_date(other, Comparison::Lt)
    }

    /// `Date.__rshift__`: `match(other, ">>")`.
    pub fn strictly_gt(&self, other: &Date) -> bool {
        self.match_date(other, Comparison::StrictlyGt)
    }

    /// `Date.__gt__`: `match(other, ">")`.
    pub fn gt(&self, other: &Date) -> bool {
        self.match_date(other, Comparison::Gt)
    }

    /// `Date.is_equal`: the same date in all regards.
    pub fn is_equal(&self, other: &Date) -> bool {
        if self.modifier == other.modifier && self.modifier == Modifier::TextOnly {
            self.text == other.text
        } else {
            self.calendar == other.calendar
                && self.modifier == other.modifier
                && self.quality == other.quality
                && self.dateval == other.dateval
        }
    }

    /// `Date.get_start_stop_range`: the minimal start and maximal stop of this date, as (year, month, day) in the Gregorian calendar.
    pub fn get_start_stop_range(&self) -> (Ymd, Ymd) {
        // Local function to do date arithmetic: add the offset, return (year, month, day) in the Gregorian calendar.
        fn date_offset(ymd: Ymd, offset: i64) -> Ymd {
            let mut new_date = Date::new();
            new_date
                .set_yr_mon_day(ymd.0, ymd.1, ymd.2, None)
                .unwrap_or_else(|_| unreachable!("not compound"));
            new_date.offset(offset)
        }

        let mut datecopy = self.clone();
        // We do all calculation in the Gregorian calendar.
        datecopy.convert_calendar(Calendar::Gregorian, true);

        let start = datecopy.get_start_date().ymd();
        let mut stop = datecopy.get_stop_date().ymd();
        if stop == (0, 0, 0) {
            stop = start;
        }

        let mut stopmax = stop;
        if stopmax.0 == 0 {
            // Gramps writes start[Date._POS_YR] here, but start is (year, month, day) and _POS_YR is 2: the stop year takes the start day.
            stopmax.0 = start.2;
        }
        if stopmax.1 == 0 {
            stopmax.1 = 12;
        }
        if stopmax.2 == 0 {
            stopmax.2 = 31;
        }
        let mut startmin = start;
        if startmin.1 == 0 {
            startmin.1 = 1;
        }
        if startmin.2 == 0 {
            startmin.2 = 1;
        }

        let config = config::get();
        // If BEFORE, AFTER, or ABOUT/EST, adjust.
        if matches!(self.modifier, Modifier::Before | Modifier::To) {
            if self.modifier == Modifier::Before {
                stopmax = date_offset(startmin, -1);
            }
            let fdiff = config.date_before_range;
            startmin = (stopmax.0 - fdiff, stopmax.1, stopmax.2);
        } else if matches!(self.modifier, Modifier::After | Modifier::From) {
            if self.modifier == Modifier::After {
                startmin = date_offset(stopmax, 1);
            }
            let fdiff = config.date_after_range;
            stopmax = (startmin.0 + fdiff, startmin.1, startmin.2);
        } else if self.modifier == Modifier::About || self.quality == Quality::Estimated {
            let fdiff = config.date_about_range;
            startmin = (startmin.0 - fdiff, startmin.1, startmin.2);
            stopmax = (stopmax.0 + fdiff, stopmax.1, stopmax.2);
        }
        (startmin, stopmax)
    }

    /// `Date.match_exact`: an exact match, not person-centric; used for date ranges of places.
    pub fn match_exact(&self, other_date: &Date) -> bool {
        match other_date.modifier {
            Modifier::None => return other_date.sortval == self.sortval,
            Modifier::Before | Modifier::To => return other_date.sortval > self.sortval,
            Modifier::After | Modifier::From => return other_date.sortval < self.sortval,
            _ => {}
        }
        if other_date.is_compound() {
            let (start, stop) = other_date.get_start_stop_range();
            let start = Date::from_ymd(start.0, start.1, start.2);
            let stop = Date::from_ymd(stop.0, stop.1, stop.2);
            return start.sortval <= self.sortval && self.sortval <= stop.sortval;
        }
        false
    }

    /// `Date.match`: compare two dates, looking for any match between two possible dates, date spans and qualities.
    pub fn match_date(&self, other_date: &Date, comparison: Comparison) -> bool {
        if other_date.modifier == Modifier::TextOnly || self.modifier == Modifier::TextOnly {
            return match comparison {
                Comparison::Overlaps => self
                    .text
                    .to_uppercase()
                    .contains(&other_date.text.to_uppercase()),
                Comparison::Same => self.text == other_date.text,
                _ => false,
            };
        }
        if self.sortval == 0 || other_date.sortval == 0 {
            return false;
        }

        // Obtain minimal start and maximal stop in the Gregorian calendar.
        let (other_start, other_stop) = other_date.get_start_stop_range();
        let (self_start, self_stop) = self.get_start_stop_range();

        match comparison {
            // If some overlap then match is true, otherwise false.
            Comparison::Overlaps => {
                (self_start <= other_start && other_start <= self_stop)
                    || (self_start <= other_stop && other_stop <= self_stop)
                    || (other_start <= self_start && self_start <= other_stop)
                    || (other_start <= self_stop && self_stop <= other_stop)
            }
            // Gramps compares other_stop with itself here, so only the starts count.
            Comparison::Same => self_start == other_start,
            Comparison::Lt => self_start < other_stop,
            Comparison::Le => self_start <= other_stop,
            Comparison::StrictlyLt => self_stop < other_start,
            Comparison::Gt => self_stop > other_start,
            Comparison::Ge => self_stop >= other_start,
            Comparison::StrictlyGt => self_start > other_stop,
        }
    }

    /// `Date.newyear_to_str`.
    pub fn newyear_to_str(&self) -> String {
        match self.newyear {
            NewYear::Jan1 => String::new(),
            NewYear::Mar1 => "Mar1".to_owned(),
            NewYear::Mar25 => "Mar25".to_owned(),
            NewYear::Sep1 => "Sep1".to_owned(),
            NewYear::MonthDay(month, day) => format!("{month}-{day}"),
            NewYear::Code(_) => "Err".to_owned(),
        }
    }

    /// `Date.newyear_to_code`, for strings such as "", "Jan1", "Mar1", "3-25" or "9-1".
    pub fn newyear_to_code(string: &str) -> NewYear {
        let string = string.trim().to_lowercase();
        match string.as_str() {
            "" | "jan1" => NewYear::Jan1,
            "mar1" => NewYear::Mar1,
            "mar25" => NewYear::Mar25,
            "sep1" => NewYear::Sep1,
            s if s.contains('-') => {
                let parts: Result<Vec<i64>, _> =
                    s.split('-').map(|p| p.trim().parse::<i64>()).collect();
                match parts.as_deref() {
                    Ok([month, day]) => NewYear::MonthDay(*month, *day),
                    // Gramps keeps a tuple of any other length; Saga only knows (month, day).
                    _ => NewYear::Jan1,
                }
            }
            _ => NewYear::Jan1,
        }
    }

    /// `Date.get_sort_value`: days since 1 January 4713 BC in the proleptic Julian calendar, or 0.
    pub fn get_sort_value(&self) -> i64 {
        self.sortval
    }

    pub fn get_modifier(&self) -> Modifier {
        self.modifier
    }

    pub fn set_modifier(&mut self, val: Modifier) {
        self.modifier = val;
    }

    pub fn get_quality(&self) -> Quality {
        self.quality
    }

    pub fn set_quality(&mut self, val: Quality) {
        self.quality = val;
    }

    pub fn get_calendar(&self) -> Calendar {
        self.calendar
    }

    pub fn set_calendar(&mut self, val: Calendar) {
        self.calendar = val;
    }

    /// `Date.get_start_date`: the first half of the value, or `EMPTY` for a text-only date.
    pub fn get_start_date(&self) -> Dmy {
        if self.modifier == Modifier::TextOnly {
            return Self::EMPTY;
        }
        self.dateval.start
    }

    /// `Date.get_stop_date`: the second half of a compound date, or `EMPTY`.
    pub fn get_stop_date(&self) -> Dmy {
        if self.is_compound() {
            // Gramps returns an empty tuple when a compound date holds a 4-item value; Saga returns EMPTY.
            return self.dateval.stop.unwrap_or(Self::EMPTY);
        }
        Self::EMPTY
    }

    fn low(&self) -> Option<Dmy> {
        (self.modifier != Modifier::TextOnly).then_some(self.dateval.start)
    }

    fn high(&self) -> Dmy {
        if self.is_compound() {
            self.dateval.stop.unwrap_or(Self::EMPTY)
        } else {
            Self::EMPTY
        }
    }

    /// `Date.get_year`: the year, or 0; the lower year of a compound date.
    pub fn get_year(&self) -> i64 {
        self.low().map_or(0, |d| d.year)
    }

    /// `Date.get_year_calendar`: the year of this date in the named calendar, or in its own.
    pub fn get_year_calendar(&self, calendar_name: Option<&str>) -> Result<i64, AttributeError> {
        let cal = match calendar_name {
            Some(name) if !name.is_empty() => lookup_calendar(name)?,
            _ => self.calendar,
        };
        if cal == self.calendar {
            return Ok(self.get_year());
        }
        let mut retval = self.clone();
        retval.convert_calendar(cal, true);
        Ok(retval.get_year())
    }

    pub fn get_new_year(&self) -> NewYear {
        self.newyear
    }

    pub fn set_new_year(&mut self, value: NewYear) {
        self.newyear = value;
    }

    fn set_half_ymd(&mut self, year: i64, month: i64, day: i64, half: Half) {
        let target = match half {
            Half::Start => &mut self.dateval.start,
            Half::Stop => self.dateval.stop.get_or_insert(Self::EMPTY),
        };
        target.year = year;
        target.month = month;
        target.day = day;
    }

    /// `Date.set_yr_mon_day`. A compound date needs `remove_stop_date`: `Some(true)` also sets the stop date, `Some(false)` keeps it.
    pub fn set_yr_mon_day(
        &mut self,
        year: i64,
        month: i64,
        day: i64,
        remove_stop_date: Option<bool>,
    ) -> Result<(), DateError> {
        if self.is_compound() && remove_stop_date.is_none() {
            return Err(DateError::new(
                "Required parameter remove_stop_date not set!",
            ));
        }
        self.set_half_ymd(year, month, day, Half::Start);
        self.calc_sort_value();
        if remove_stop_date == Some(true) && self.is_compound() {
            self.set2_yr_mon_day(year, month, day)?;
        }
        Ok(())
    }

    fn assert_compound(&mut self) -> Result<(), DateError> {
        if !self.is_compound() {
            return Err(DateError::new("Operation allowed for compound dates only!"));
        }
        // Ensure the dateval structure is suitable.
        if self.dateval.stop.is_none() {
            self.dateval.stop = Some(Self::EMPTY);
        }
        Ok(())
    }

    /// `Date.set2_yr_mon_day`: set the second half of a compound date.
    pub fn set2_yr_mon_day(&mut self, year: i64, month: i64, day: i64) -> Result<(), DateError> {
        self.assert_compound()?;
        self.set_half_ymd(year, month, day, Half::Stop);
        Ok(())
    }

    fn set_half_ymd_offset(&mut self, year: i64, month: i64, day: i64, half: Half) -> bool {
        let target = match half {
            Half::Start => &mut self.dateval.start,
            Half::Stop => self.dateval.stop.get_or_insert(Self::EMPTY),
        };
        if target.year != 0 {
            target.year += year;
        } else if year != 0 {
            target.year = year;
        }
        if target.month != 0 {
            target.month += month;
        } else if month != 0 {
            target.month = if month < 0 { 1 + month } else { month };
        }
        // Fix if month out of bounds; only check if changed.
        if month != 0 {
            if target.month == 0 {
                // Subtraction.
                target.month = 12;
                target.year -= 1;
            } else if target.month < 0 {
                // Subtraction.
                target.year -= fdiv(-target.month, 12) + 1;
                target.month = fmod(target.month, 12);
            } else if target.month > 12 || target.month < 1 {
                target.year += fdiv(target.month, 12);
                target.month = fmod(target.month, 12);
            }
        }
        let day_after = target.day;
        self.calc_sort_value();
        day != 0 || day_after > 28
    }

    /// `Date.set_yr_mon_day_offset`: offset the date by years, months and days; both halves of a compound date.
    pub fn set_yr_mon_day_offset(&mut self, year: i64, month: i64, day: i64) {
        if self.set_half_ymd_offset(year, month, day, Half::Start) {
            let (y, m, d) = self.offset(day);
            self.set_yr_mon_day(y, m, d, Some(false))
                .unwrap_or_else(|_| unreachable!("remove_stop_date is set"));
        }
        if self.is_compound() {
            self.set2_yr_mon_day_offset(year, month, day)
                .unwrap_or_else(|_| unreachable!("compound"));
        }
    }

    /// `Date.set2_yr_mon_day_offset`: offset the second half of a compound date.
    pub fn set2_yr_mon_day_offset(
        &mut self,
        year: i64,
        month: i64,
        day: i64,
    ) -> Result<(), DateError> {
        self.assert_compound()?;
        if self.set_half_ymd_offset(year, month, day, Half::Stop) {
            let (sy, sm, sd) = self.get_stop_ymd();
            let stop = Date::from_ymd(sy, sm, sd);
            let (y, m, d) = stop.offset(day);
            self.set2_yr_mon_day(y, m, d)?;
        }
        Ok(())
    }

    /// `Date.copy_offset_ymd`: a copy offset by years, months and days, computed in the Gregorian calendar.
    pub fn copy_offset_ymd(&self, year: i64, month: i64, day: i64) -> Date {
        let orig_cal = self.calendar;
        let mut retval = if self.calendar != Calendar::Gregorian {
            let mut gregorian = self.clone();
            gregorian.convert_calendar(Calendar::Gregorian, true);
            gregorian
        } else {
            self.clone()
        };
        retval.set_yr_mon_day_offset(year, month, day);
        if orig_cal == Calendar::Gregorian {
            return retval;
        }
        retval.convert_calendar(orig_cal, true);
        retval
    }

    /// `Date.copy_ymd`: a copy with year, month and day set.
    pub fn copy_ymd(
        &self,
        year: i64,
        month: i64,
        day: i64,
        remove_stop_date: Option<bool>,
    ) -> Result<Date, DateError> {
        let mut retval = self.clone();
        retval.set_yr_mon_day(year, month, day, remove_stop_date)?;
        Ok(retval)
    }

    /// `Date.set_year`.
    pub fn set_year(&mut self, year: i64) {
        self.dateval.start.year = year;
        self.calc_sort_value();
    }

    pub fn get_year_valid(&self) -> bool {
        self.low().is_some_and(|d| d.year != 0)
    }

    pub fn get_month(&self) -> i64 {
        self.low().map_or(0, |d| d.month)
    }

    pub fn get_month_valid(&self) -> bool {
        self.low().is_some_and(|d| d.month != 0)
    }

    pub fn get_day(&self) -> i64 {
        self.low().map_or(0, |d| d.day)
    }

    pub fn get_day_valid(&self) -> bool {
        self.low().is_some_and(|d| d.day != 0)
    }

    /// `Date.get_valid`.
    pub fn get_valid(&self) -> bool {
        self.modifier != Modifier::TextOnly || self.text.is_empty()
    }

    /// `Date.is_valid`.
    pub fn is_valid(&self) -> bool {
        self.modifier != Modifier::TextOnly && self.sortval != 0
    }

    pub fn get_stop_year(&self) -> i64 {
        self.high().year
    }

    pub fn get_stop_month(&self) -> i64 {
        self.high().month
    }

    pub fn get_stop_day(&self) -> i64 {
        self.high().day
    }

    /// `Date.get_high_year`. As in Gramps, a compound date whose stop year is 0 gives `None`.
    pub fn get_high_year(&self) -> Option<i64> {
        if self.is_compound() {
            let ret = self.get_stop_year();
            (ret != 0).then_some(ret)
        } else {
            Some(self.get_year())
        }
    }

    pub fn get_text(&self) -> &str {
        &self.text
    }

    /// `Date.get_dow`: day of the week (Monday is 0) of a regular date.
    pub fn get_dow(&self) -> Option<i64> {
        self.is_regular().then(|| fmod(self.sortval, 7))
    }

    fn zero_adjust_ymd(year: i64, month: i64, day: i64) -> Ymd {
        let year = if year != 0 { year } else { 1 };
        (year, month.max(1), day.max(1))
    }

    /// `Date._adjust_newyear`: returns the year adjustment performed (0 or -1).
    fn adjust_newyear(&mut self) -> i64 {
        let nyear = self.get_new_year();
        let mut year_delta = 0;
        if nyear.is_set() {
            let split = match nyear {
                NewYear::Mar1 => (3, 1),
                NewYear::Mar25 => (3, 25),
                NewYear::Sep1 => (9, 1),
                NewYear::MonthDay(month, day) => (month, day),
                NewYear::Jan1 | NewYear::Code(_) => (0, 0),
            };
            if (self.get_month(), self.get_day()) >= split && split != (0, 0) {
                year_delta = -1;
                let mut new_date = Date::from_ymd(
                    self.get_year() + year_delta,
                    self.get_month(),
                    self.get_day(),
                );
                new_date.set_calendar(self.calendar);
                new_date.recalc_sort_value();
                self.sortval = new_date.sortval;
            }
        }
        year_delta
    }

    /// `Date.set`: set the date; the sort value is recalculated. Fails when the value does not exist in the calendar.
    pub fn set(&mut self, args: SetArgs) -> Result<(), DateError> {
        let quality = args.quality.unwrap_or(self.quality);
        let modifier = args.modifier.unwrap_or(self.modifier);
        let calendar = args.calendar.unwrap_or(self.calendar);
        let value = args.value.unwrap_or(self.dateval);
        let newyear = args.newyear;

        if matches!(modifier, Modifier::Range | Modifier::Span) && value.stop.is_none() {
            return Err(DateError::new(
                "Invalid value. Should be: (DD, MM, YY, slash1, DD, MM, YY, slash2)",
            ));
        }
        if newyear.is_set() && calendar_has_fixed_newyear(calendar) {
            let code = match newyear {
                NewYear::MonthDay(m, d) => format!("({m}, {d})"),
                NewYear::Mar1 => "1".to_owned(),
                NewYear::Mar25 => "2".to_owned(),
                NewYear::Sep1 => "3".to_owned(),
                NewYear::Code(c) => c.to_string(),
                NewYear::Jan1 => "0".to_owned(),
            };
            return Err(DateError::new(format!(
                "May not adjust newyear to {code} for calendar {}",
                calendar.code()
            )));
        }

        self.quality = quality;
        self.modifier = modifier;
        self.calendar = calendar;
        self.dateval = value;
        self.set_new_year(newyear);
        self.calc_sort_value();

        if self.get_slash() && self.get_calendar() != Calendar::Julian {
            self.set_calendar(Calendar::Julian);
            self.recalc_sort_value();
        }

        let year_delta = self.adjust_newyear();

        if let Some(text) = args.text.filter(|t| !t.is_empty()) {
            self.text = text;
        }

        if modifier != Modifier::TextOnly {
            let mut sanity = self.clone();
            sanity.convert_calendar(self.calendar, false);
            // convert_calendar resets slash and new year, restore these as needed.
            if sanity.get_slash() != self.get_slash() {
                sanity.set_slash(self.get_slash());
            }
            if self.is_compound() && sanity.get_slash2() != self.get_slash2() {
                sanity.set_slash2(self.get_slash2());
            }
            if sanity.get_new_year() != self.get_new_year() {
                sanity.set_new_year(self.get_new_year());
                sanity.adjust_newyear();
            }

            // The round trip is not done on self, because it would remove uncertainty on day and month expressed with zeros. Did it change the date value?
            if sanity.dateval != value {
                if let Err(mut err) = Self::compare(&sanity.dateval, &value, year_delta) {
                    err.date = Some(Box::new(self.clone()));
                    return Err(err);
                }
            }
        }
        Ok(())
    }

    fn compare(sanity: &DateVal, value: &DateVal, year_delta: i64) -> Result<(), DateError> {
        let value_text = format_dateval(value);
        let mut pairs = vec![(sanity.start, value.start)];
        // Gramps zips the two tuples: the second half counts only when both have one.
        if let (Some(s), Some(v)) = (sanity.stop, value.stop) {
            pairs.push((s, v));
        }
        for (adjusted, original) in pairs {
            if adjusted.slash != original.slash {
                return Err(DateError::new(format!("Invalid date value {value_text}")));
            }
            for (a, o) in [
                (adjusted.day, original.day),
                (adjusted.month, original.month),
            ] {
                if a != o && !(o == 0 && a == 1) {
                    return Err(DateError::new(format!(
                        "Invalid day/month {o} passed in value {value_text}"
                    )));
                }
            }
            let a = adjusted.year - year_delta;
            let o = original.year;
            if a != o && !(o == 0 && a == 1) {
                return Err(DateError::new(format!(
                    "Invalid year {o} passed in value {value_text}"
                )));
            }
        }
        Ok(())
    }

    /// `Date.recalc_sort_value`.
    pub fn recalc_sort_value(&mut self) -> i64 {
        self.calc_sort_value();
        self.sortval
    }

    fn calc_sort_value(&mut self) {
        let start = self.dateval.start;
        if start.year == 0 && start.month == 0 && start.day == 0 {
            self.sortval = 0;
        } else {
            let (year, month, day) = Self::zero_adjust_ymd(start.year, start.month, start.day);
            self.sortval = self.calendar.to_sdn(year, month, day);
        }
    }

    /// `Date.convert_calendar`. The sort value is kept as it is.
    pub fn convert_calendar(&mut self, calendar: Calendar, known_valid: bool) {
        if known_valid && calendar == self.calendar && self.newyear == NewYear::Jan1 {
            return;
        }
        let (year, month, day) = calendar.from_sdn(self.sortval);
        if self.is_compound() {
            // Gramps fails on a compound date that holds a 4-item value; Saga reads its stop as EMPTY.
            let stop = self.dateval.stop.unwrap_or(Self::EMPTY);
            let (ryear, rmonth, rday) = Self::zero_adjust_ymd(stop.year, stop.month, stop.day);
            let sdn = self.calendar.to_sdn(ryear, rmonth, rday);
            let (nyear, nmonth, nday) = calendar.from_sdn(sdn);
            self.dateval = DateVal::compound(day, month, year, false, nday, nmonth, nyear, false);
        } else {
            self.dateval = DateVal::single(day, month, year, false);
        }
        self.calendar = calendar;
        self.newyear = NewYear::Jan1;
    }

    /// `Date.set_as_text`: a text-only date, with sort value 0.
    pub fn set_as_text(&mut self, text: impl Into<String>) {
        self.modifier = Modifier::TextOnly;
        self.text = text.into();
        self.sortval = 0;
    }

    pub fn set_text_value(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// `Date.is_empty`: no information at all.
    pub fn is_empty(&self) -> bool {
        !((self.modifier == Modifier::TextOnly && !self.text.is_empty())
            || self.get_start_date() != Self::EMPTY
            || self.get_stop_date() != Self::EMPTY)
    }

    /// `Date.is_compound`: a range or a span.
    pub fn is_compound(&self) -> bool {
        matches!(self.modifier, Modifier::Range | Modifier::Span)
    }

    /// `Date.is_regular`: a single exact date with year, month and day.
    pub fn is_regular(&self) -> bool {
        self.modifier == Modifier::None
            && self.quality == Quality::None
            && self.get_year_valid()
            && self.get_month_valid()
            && self.get_day_valid()
    }

    /// `Date.is_full`.
    pub fn is_full(&self) -> bool {
        self.get_year_valid() && self.get_month_valid() && self.get_day_valid()
    }

    pub fn get_ymd(&self) -> Ymd {
        (self.get_year(), self.get_month(), self.get_day())
    }

    /// `Date.get_dmy(get_slash=False)`.
    pub fn get_dmy(&self) -> (i64, i64, i64) {
        (self.get_day(), self.get_month(), self.get_year())
    }

    /// `Date.get_dmy(get_slash=True)`.
    pub fn get_dmy_slash(&self) -> (i64, i64, i64, bool) {
        (
            self.get_day(),
            self.get_month(),
            self.get_year(),
            self.get_slash(),
        )
    }

    pub fn get_stop_ymd(&self) -> Ymd {
        (
            self.get_stop_year(),
            self.get_stop_month(),
            self.get_stop_day(),
        )
    }

    /// `Date.offset`: (year, month, day) of this date plus `value` days, in the Gregorian calendar.
    pub fn offset(&self, value: i64) -> Ymd {
        Calendar::Gregorian.from_sdn(self.sortval + value)
    }

    /// `Date.offset_date`.
    pub fn offset_date(&self, value: i64) -> Date {
        let (y, m, d) = self.offset(value);
        Date::from_ymd(y, m, d)
    }

    /// `Date.lookup_quality`: a quality keyword, in English or translated.
    pub fn lookup_quality(quality: &str) -> Result<Quality, AttributeError> {
        let lower = quality.to_lowercase();
        let qualities = ["none", "estimated", "calculated"];
        if let Some(i) = qualities.iter().position(|q| *q == lower) {
            return Ok(Quality::ALL[i]);
        }
        let t = glocale();
        let ui_qualities = [
            t.sgettext("none", "date-quality"),
            t.sgettext("estimated", ""),
            t.sgettext("calculated", ""),
        ];
        if let Some(i) = ui_qualities.iter().position(|q| *q == lower) {
            return Ok(Quality::ALL[i]);
        }
        Err(AttributeError(format!("invalid quality: '{quality}'")))
    }

    /// `Date.lookup_modifier`: a modifier keyword, in English or translated.
    ///
    /// Gramps returns the position of the keyword in its list, which does not follow the modifier codes from "span" on: "from" gives `Span`, "to" `TextOnly`, "span" `From` and "textonly" `To`. Saga keeps that behaviour; see `port/notes.md`, M2.
    pub fn lookup_modifier(modifier: &str) -> Result<Modifier, AttributeError> {
        let lower = modifier.to_lowercase();
        let mods = [
            "none", "before", "after", "about", "range", "from", "to", "span", "textonly",
        ];
        if let Some(i) = mods.iter().position(|m| *m == lower) {
            return Ok(Modifier::ALL[i]);
        }
        let t = glocale();
        let ui_mods = [
            t.sgettext("none", "date-modifier"),
            t.sgettext("before", ""),
            t.sgettext("after", ""),
            t.sgettext("about", ""),
            t.sgettext("range", ""),
            t.sgettext("from", ""),
            t.sgettext("to", ""),
            t.sgettext("span", ""),
            t.sgettext("textonly", ""),
        ];
        if let Some(i) = ui_mods.iter().position(|m| *m == lower) {
            return Ok(Modifier::ALL[i]);
        }
        Err(AttributeError(format!("invalid modifier: '{modifier}'")))
    }

    /// `Date.to_calendar`: a copy in the named calendar.
    pub fn to_calendar(&self, calendar_name: &str) -> Result<Date, AttributeError> {
        let cal = lookup_calendar(calendar_name)?;
        let mut retval = self.clone();
        retval.convert_calendar(cal, true);
        Ok(retval)
    }

    /// `Date.get_slash`: a dual-dated (slash) date.
    pub fn get_slash(&self) -> bool {
        self.low().is_some_and(|d| d.slash)
    }

    pub fn set_slash(&mut self, value: bool) {
        self.dateval.start.slash = value;
    }

    /// `Date.get_slash2`: the stop date is dual-dated.
    pub fn get_slash2(&self) -> bool {
        self.modifier != Modifier::TextOnly && self.dateval.stop.is_some_and(|d| d.slash)
    }

    pub fn set_slash2(&mut self, value: bool) {
        if let Some(stop) = self.dateval.stop.as_mut() {
            stop.slash = value;
        }
    }

    /// `Date.make_vague`: remove month and day.
    pub fn make_vague(&mut self) {
        self.dateval.start.month = 0;
        self.dateval.start.day = 0;
        if let Some(stop) = self.dateval.stop.as_mut() {
            stop.day = 0;
            stop.month = 0;
        }
        self.calc_sort_value();
    }

    /// `Date.anniversary`: (month, day) of the anniversary in `year`, following `preferences.february-29` for 29 February.
    pub fn anniversary(&self, year: i64) -> (i64, i64) {
        let mut month = self.dateval.start.month;
        let mut day = self.dateval.start.day;
        if month == 2 && day == 29 && !is_leap(year) {
            match config::get().february_29 {
                0 => day = 28,
                1 => {
                    month = 3;
                    day = 1;
                }
                // In all other cases, keep 29 February.
                _ => {}
            }
        }
        (month, day)
    }
}

/// Serialization: the tuple of `Date.serialize` and the dictionary of `Date.get_object_state`, as JSON values.
impl Date {
    fn dateval_value(&self) -> Value {
        let d = self.dateval.start;
        let mut items = vec![json!(d.day), json!(d.month), json!(d.year), json!(d.slash)];
        if let Some(r) = self.dateval.stop {
            items.extend([json!(r.day), json!(r.month), json!(r.year), json!(r.slash)]);
        }
        Value::Array(items)
    }

    fn newyear_value(&self) -> Value {
        match self.newyear {
            NewYear::Jan1 => json!(0),
            NewYear::Mar1 => json!(1),
            NewYear::Mar25 => json!(2),
            NewYear::Sep1 => json!(3),
            NewYear::Code(code) => json!(code),
            NewYear::MonthDay(month, day) => json!([month, day]),
        }
    }

    /// `Date.serialize`: (calendar, modifier, quality, dateval, text, sortval, newyear), without the text when `no_text_date` is set.
    pub fn serialize(&self, no_text_date: bool) -> Value {
        json!([
            self.calendar.code(),
            self.modifier.code(),
            self.quality.code(),
            self.dateval_value(),
            if no_text_date { "" } else { self.text.as_str() },
            self.sortval,
            self.newyear_value(),
        ])
    }

    /// `Date.unserialize`: from the 7 items of `serialize`, or the 6 items Gramps 3.1.0 wrote, without the new year.
    pub fn unserialize(&mut self, data: &Value) -> Result<(), DateError> {
        let items = data
            .as_array()
            .ok_or_else(|| DateError::new("Invalid date to unserialize"))?;
        if items.len() != 7 && items.len() != 6 {
            return Err(DateError::new("Invalid date to unserialize"));
        }
        let invalid = || DateError::new("Invalid date to unserialize");
        self.calendar = Calendar::from_code(items[0].as_i64().ok_or_else(invalid)?)?;
        self.modifier = Modifier::from_code(items[1].as_i64().ok_or_else(invalid)?)?;
        self.quality = Quality::from_code(items[2].as_i64().ok_or_else(invalid)?)?;
        self.dateval = dateval_from_value(&items[3]).ok_or_else(invalid)?;
        self.text = items[4].as_str().ok_or_else(invalid)?.to_owned();
        self.sortval = items[5].as_i64().ok_or_else(invalid)?;
        self.newyear = match items.get(6) {
            Some(value) => newyear_from_value(value).ok_or_else(invalid)?,
            None => NewYear::Jan1,
        };
        Ok(())
    }

    /// `Date.get_object_state`: the public attributes in the order `Date.__init__` sets them, then `_class`. `format` is always `None` in Gramps: nothing sets it after `__init__`.
    pub fn get_object_state(&self) -> Value {
        json!({
            "format": null,
            "calendar": self.calendar.code(),
            "modifier": self.modifier.code(),
            "quality": self.quality.code(),
            "dateval": self.dateval_value(),
            "text": self.text,
            "sortval": self.sortval,
            "newyear": self.newyear_value(),
            "_class": "Date",
        })
    }

    /// `Date.set_object_state`: Gramps updates the attributes present in the dictionary and keeps the others; an attribute of the wrong type is a `DateError` here, where Gramps would store it and fail later.
    pub fn set_object_state(&mut self, state: &Value) -> Result<(), DateError> {
        let state = state
            .as_object()
            .ok_or_else(|| DateError::new("Invalid date state"))?;
        let invalid = |key: &str| DateError::new(format!("Invalid date state: {key}"));
        for (key, value) in state {
            match key.as_str() {
                "calendar" => {
                    self.calendar =
                        Calendar::from_code(value.as_i64().ok_or_else(|| invalid(key))?)?
                }
                "modifier" => {
                    self.modifier =
                        Modifier::from_code(value.as_i64().ok_or_else(|| invalid(key))?)?
                }
                "quality" => {
                    self.quality = Quality::from_code(value.as_i64().ok_or_else(|| invalid(key))?)?
                }
                "dateval" => {
                    self.dateval = dateval_from_value(value).ok_or_else(|| invalid(key))?
                }
                "text" => self.text = value.as_str().ok_or_else(|| invalid(key))?.to_owned(),
                "sortval" => self.sortval = value.as_i64().ok_or_else(|| invalid(key))?,
                "newyear" => {
                    self.newyear = newyear_from_value(value).ok_or_else(|| invalid(key))?
                }
                // `format` (always None) and `_class` carry nothing; Gramps would also store unknown keys.
                _ => {}
            }
        }
        Ok(())
    }

    /// `Date.get_schema`: the JSON Schema of the state, with translated titles.
    pub fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.sgettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Date"),
            "properties": {
                "_class": {"enum": ["Date"]},
                "calendar": {"type": "integer", "title": tr("Calendar")},
                "modifier": {"type": "integer", "title": tr("Modifier")},
                "quality": {"type": "integer", "title": tr("Quality")},
                "dateval": {
                    "type": "array",
                    "title": tr("Values"),
                    "items": {"type": ["integer", "boolean"]},
                },
                "text": {"type": "string", "title": tr("Text")},
                "sortval": {"type": "integer", "title": tr("Sort value")},
                "newyear": {"type": "integer", "title": tr("New year begins")},
            },
        })
    }
}

/// A `dateval` of 4 or 8 items; slashes may be booleans or 0 and 1, as Gramps accepts both.
fn dateval_from_value(value: &Value) -> Option<DateVal> {
    let items = value.as_array()?;
    let half = |chunk: &[Value]| -> Option<Dmy> {
        let slash = match &chunk[3] {
            Value::Bool(b) => *b,
            other => other.as_i64()? != 0,
        };
        Some(Dmy::new(
            chunk[0].as_i64()?,
            chunk[1].as_i64()?,
            chunk[2].as_i64()?,
            slash,
        ))
    };
    match items.len() {
        4 => Some(DateVal {
            start: half(&items[..4])?,
            stop: None,
        }),
        8 => Some(DateVal {
            start: half(&items[..4])?,
            stop: Some(half(&items[4..])?),
        }),
        _ => None,
    }
}

/// A new year: an integer code, or a (month, day) pair.
fn newyear_from_value(value: &Value) -> Option<NewYear> {
    match value {
        Value::Array(md) if md.len() == 2 => {
            Some(NewYear::MonthDay(md[0].as_i64()?, md[1].as_i64()?))
        }
        other => Some(NewYear::from_code(other.as_i64()?)),
    }
}

/// Python `calendar.isleap`.
fn is_leap(year: i64) -> bool {
    fmod(year, 4) == 0 && (fmod(year, 100) != 0 || fmod(year, 400) == 0)
}

/// Python `%0Nd`.
fn pad(value: i64, width: usize) -> String {
    format!("{value:0width$}")
}

fn format_dateval(value: &DateVal) -> String {
    let py_bool = |b: bool| if b { "True" } else { "False" };
    let s = value.start;
    match value.stop {
        None => format!("({}, {}, {}, {})", s.day, s.month, s.year, py_bool(s.slash)),
        Some(r) => format!(
            "({}, {}, {}, {}, {}, {}, {}, {})",
            s.day,
            s.month,
            s.year,
            py_bool(s.slash),
            r.day,
            r.month,
            r.year,
            py_bool(r.slash)
        ),
    }
}

impl fmt::Display for Date {
    /// `Date.__str__`: "YYYY-MM-DD", "YYYY-MM-DD - YYYY-MM-DD" for a compound date, or the text of a text-only date, with quality, modifier and calendar.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let qual = match self.quality {
            Quality::Estimated => "est ",
            Quality::Calculated => "calc ",
            Quality::None => "",
        };
        let pref = match self.modifier {
            Modifier::Before => "bef ",
            Modifier::After => "aft ",
            Modifier::From => "from ",
            Modifier::To => "to ",
            Modifier::About => "abt ",
            _ => "",
        };
        let nyear = self.newyear_to_str();
        let cal = if self.calendar != Calendar::Gregorian {
            if nyear.is_empty() {
                format!(" ({})", self.calendar.name())
            } else {
                format!(" ({},{nyear})", self.calendar.name())
            }
        } else if nyear.is_empty() {
            String::new()
        } else {
            format!(" ({nyear})")
        };
        let d = self.dateval.start;
        let val = if self.modifier == Modifier::TextOnly {
            self.text.clone()
        } else if self.get_slash() {
            format!(
                "{}/{}-{}-{}",
                pad(d.year - 1, 4),
                fmod(d.year, 10),
                pad(d.month, 2),
                pad(d.day, 2)
            )
        } else if self.is_compound() {
            let r = self.dateval.stop.unwrap_or(Self::EMPTY);
            format!(
                "{}-{}-{} - {}-{}-{}",
                pad(d.year, 4),
                pad(d.month, 2),
                pad(d.day, 2),
                pad(r.year, 4),
                pad(r.month, 2),
                pad(r.day, 2)
            )
        } else {
            format!("{}-{}-{}", pad(d.year, 4), pad(d.month, 2), pad(d.day, 2))
        };
        write!(f, "{qual}{pref}{val}{cal}")
    }
}

/// `Today()`: the current date.
///
/// Gramps reads the local date (`time.localtime`); Saga reads the UTC date, which differs only around midnight. See `port/notes.md`, M2.
pub fn today() -> Date {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
    // 2440588 is the serial day number of 1970-01-01.
    let (y, m, d) = gcalendar::gregorian_ymd(2_440_588 + secs.div_euclid(86_400));
    Date::from_ymd(y, m, d)
}

/// `NextYear()`: one year from today.
pub fn next_year() -> Date {
    today().add(1, 0, 0)
}

/// `lookup_calendar`: the calendar of an English or translated name.
pub fn lookup_calendar(calendar: &str) -> Result<Calendar, AttributeError> {
    let lower = calendar.to_lowercase();
    if let Some(cal) = Calendar::ALL
        .iter()
        .find(|c| c.name().to_lowercase() == lower)
    {
        return Ok(*cal);
    }
    let t = glocale();
    if let Some(cal) = Calendar::ALL
        .iter()
        .find(|c| c.ui_name(t.as_ref()).to_lowercase() == lower)
    {
        return Ok(*cal);
    }
    Err(AttributeError(format!("invalid calendar: '{calendar}'")))
}

/// `gregorian`: the date in the Gregorian calendar, without changing the original.
pub fn gregorian(date: &Date) -> Date {
    let mut date = date.clone();
    if date.get_calendar() != Calendar::Gregorian {
        date.convert_calendar(Calendar::Gregorian, true);
    }
    date
}

/// `calendar_has_fixed_newyear`: whether the new year of the calendar may not be changed.
pub fn calendar_has_fixed_newyear(cal: Calendar) -> bool {
    !matches!(
        cal,
        Calendar::Gregorian | Calendar::Julian | Calendar::Swedish
    )
}

/// The class attributes `Span.BEFORE`, `AFTER`, `ABOUT` and `ALIVE`, which Gramps reads from its preferences once, when `date.py` is imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanLimits {
    pub before: i64,
    pub after: i64,
    pub about: i64,
    pub alive: i64,
}

static SPAN_LIMITS: std::sync::OnceLock<SpanLimits> = std::sync::OnceLock::new();

/// The difference between two dates, for sorting, ranking and describing.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub valid: bool,
    pub date1: Date,
    pub date2: Date,
    /// (base day count, offset).
    pub sort: (i64, i64),
    /// (min days, max days).
    pub minmax: (i64, i64),
    pub precision: i64,
    pub negative: bool,
}

impl Span {
    /// The span limits, read from the preferences the first time a span is made, as Gramps reads them when `date.py` is imported.
    pub fn limits() -> SpanLimits {
        *SPAN_LIMITS.get_or_init(|| {
            let config = config::get();
            SpanLimits {
                before: config.date_before_range,
                after: config.date_after_range,
                about: config.date_about_range,
                alive: config.max_age_prob_alive,
            }
        })
    }

    /// `Span(date1, date2)`.
    pub fn new(date1: &Date, date2: &Date) -> Self {
        let mut span = Span {
            valid: date1.sortval != 0 && date2.sortval != 0,
            date1: crate::ends::with_sure_ends(date1),
            date2: crate::ends::with_sure_ends(date2),
            sort: (-9999, -9999),
            minmax: (9999, -9999),
            precision: 2,
            negative: false,
        };
        if span.valid {
            if span.date1.sortval < span.date2.sortval {
                std::mem::swap(&mut span.date1, &mut span.date2);
                span.negative = true;
            }
            if span.date1.calendar != Calendar::Gregorian {
                span.date1 = gregorian(&span.date1);
            }
            if span.date2.calendar != Calendar::Gregorian {
                span.date2 = gregorian(&span.date2);
            }
            match span.date1.get_modifier() {
                Modifier::None => span.init_date_mod_none(),
                Modifier::Before => span.init_date_mod_before(),
                Modifier::After => span.init_date_mod_after(),
                Modifier::About => span.init_date_mod_about(),
                _ if span.date1.is_compound() => span.init_compound_date(),
                _ => {}
            }
        }
        span
    }

    fn range_dates(date: &Date) -> (Date, Date) {
        let (start, stop) = date.get_start_stop_range();
        (
            Date::from_ymd(start.0, start.1, start.2),
            Date::from_ymd(stop.0, stop.1, stop.2),
        )
    }

    fn init_date_mod_none(&mut self) {
        let l = Self::limits();
        let val = self.date1.sortval - self.date2.sortval;
        match self.date2.get_modifier() {
            Modifier::None => {
                self.sort = (val, 0);
                self.minmax = (val, val);
            }
            Modifier::Before | Modifier::To => {
                self.sort = (val, -l.before);
                self.minmax = (val - l.before, val);
            }
            Modifier::After | Modifier::From => {
                self.sort = (val, l.after);
                self.minmax = (val, val + l.after);
            }
            Modifier::About => {
                self.sort = (val, -l.about);
                self.minmax = (val - l.about, val + l.about);
            }
            _ if self.date2.is_compound() => {
                let (start, stop) = Self::range_dates(&self.date2);
                let val1 = self.date1.sortval - stop.sortval; // min
                let val2 = self.date1.sortval - start.sortval; // max
                self.sort = (val1, val2 - val1);
                self.minmax = (val1, val2);
            }
            _ => {}
        }
    }

    fn init_date_mod_before(&mut self) {
        let l = Self::limits();
        let val = self.date1.sortval - self.date2.sortval;
        match self.date2.get_modifier() {
            Modifier::None => {
                self.sort = (val, 0);
                self.minmax = (0, val);
            }
            Modifier::Before | Modifier::To => {
                self.sort = (val, -l.before);
                self.minmax = (val, val + l.before);
            }
            Modifier::After | Modifier::From => {
                self.sort = (val, -l.after);
                self.minmax = (0, val);
            }
            Modifier::About => {
                self.sort = (val, -l.about);
                self.minmax = (val - l.about, val + l.about);
            }
            _ if self.date2.is_compound() => {
                self.sort = (val, -l.about);
                self.minmax = (val - l.about, val + l.about);
            }
            _ => {}
        }
    }

    fn init_date_mod_after(&mut self) {
        let l = Self::limits();
        let val = self.date1.sortval - self.date2.sortval;
        match self.date2.get_modifier() {
            Modifier::None => {
                self.sort = (val, l.after);
                self.minmax = (val, val + l.after);
            }
            Modifier::Before | Modifier::To => {
                self.sort = (val, l.after);
                self.minmax = (val - l.before, val + l.after);
            }
            Modifier::After | Modifier::From => {
                self.sort = (val, l.after);
                self.minmax = (val, val + l.after);
            }
            Modifier::About => {
                self.sort = (val, -l.about);
                self.minmax = (val - l.about, val + l.after);
            }
            _ if self.date2.is_compound() => {
                self.sort = (val, -l.about);
                self.minmax = (val - l.about, val + l.about);
            }
            _ => {}
        }
    }

    fn init_date_mod_about(&mut self) {
        let l = Self::limits();
        let val = self.date1.sortval - self.date2.sortval;
        match self.date2.get_modifier() {
            Modifier::None => {
                self.sort = (val, -l.about);
                self.minmax = (val - l.about, val + l.about);
            }
            Modifier::Before | Modifier::To => {
                self.sort = (val, -l.before);
                self.minmax = (val - l.before, val + l.about);
            }
            Modifier::After | Modifier::From => {
                self.sort = (val, l.after);
                self.minmax = (val - l.about, val + l.about);
            }
            Modifier::About => {
                self.sort = (val, -l.about);
                self.minmax = (val - l.about, val + l.about);
            }
            _ if self.date2.is_compound() => {
                self.sort = (val, -l.about);
                self.minmax = (val - l.about, val + l.about);
            }
            _ => {}
        }
    }

    fn init_compound_date(&mut self) {
        let l = Self::limits();
        match self.date2.get_modifier() {
            Modifier::None => {
                let (start, stop) = Self::range_dates(&self.date1);
                let val1 = start.sortval - self.date2.sortval; // min
                let val2 = stop.sortval - self.date2.sortval; // max
                self.sort = (val1, val2 - val1);
                self.minmax = (val1, val2);
            }
            Modifier::Before | Modifier::To => {
                let val = self.date1.sortval - self.date2.sortval;
                self.sort = (val, l.before);
                self.minmax = (val - l.before, val + l.before);
            }
            Modifier::After | Modifier::From => {
                let val = self.date1.sortval - self.date2.sortval;
                self.sort = (val, -l.after);
                self.minmax = (val - l.after, val + l.after);
            }
            Modifier::About => {
                let val = self.date1.sortval - self.date2.sortval;
                self.sort = (val, -l.about);
                self.minmax = (val - l.about, val + l.about);
            }
            _ if self.date2.is_compound() => {
                let (start1, stop1) = Self::range_dates(&self.date1);
                let (start2, stop2) = Self::range_dates(&self.date2);
                let val1 = start1.sortval - stop2.sortval; // min
                let val2 = stop1.sortval - start2.sortval; // max
                self.sort = (val1, val2 - val1);
                self.minmax = (val1, val2);
            }
            _ => {}
        }
    }

    /// `Span.is_valid`.
    pub fn is_valid(&self) -> bool {
        self.valid
    }

    /// `Span.tuple`: (years, months, days).
    pub fn tuple(&self) -> Ymd {
        self.diff(&self.date1, &self.date2)
    }

    /// `Span.__int__`: the number of days.
    pub fn as_int(&self) -> i64 {
        if self.negative {
            -(self.sort.0 + self.sort.1)
        } else {
            self.sort.0 + self.sort.1
        }
    }

    /// `Span.as_age`: the span as an age, at most "greater than ALIVE years".
    pub fn as_age(&self) -> String {
        self.get_repr(true, glocale().as_ref())
    }

    /// `Span.as_time`: the span as a time, which may exceed ALIVE years.
    pub fn as_time(&self) -> String {
        self.get_repr(false, glocale().as_ref())
    }

    /// `Span.get_repr`: the span as a time or an age, in the given translation.
    pub fn get_repr(&self, as_age: bool, dlocale: &dyn Translation) -> String {
        let t = |msgid: &str, ctx: &str| dlocale.sgettext(msgid, ctx);
        let mut repr = t("unknown", "");
        if self.valid {
            let diff12 = self.diff(&self.date1, &self.date2);
            let fdate12 = self.format_diff(diff12, dlocale);
            // Gramps calls str.format(precision=1) on the already formatted text, which changes nothing.
            let fdate12p1 = fdate12.clone();
            let alive = Self::limits().alive;
            let m1 = self.date1.get_modifier();
            let m2 = self.date2.get_modifier();
            let c2 = self.date2.is_compound();
            let unknown = || self.format_diff((-1, -1, -1), glocale().as_ref());
            if as_age && diff12.0 > alive {
                repr = dlocale
                    .ngettext(
                        "greater than {number_of} year",
                        "greater than {number_of} years",
                        alive,
                    )
                    .replace("{number_of}", &alive.to_string());
            } else if m1 == Modifier::None {
                match m2 {
                    Modifier::None => repr = fdate12,
                    Modifier::Before => repr = format!("{} {fdate12}", t("more than", "")),
                    Modifier::After => repr = format!("{} {fdate12}", t("less than", "")),
                    Modifier::About => repr = format!("{} {fdate12p1}", t("about", "age")),
                    _ if c2 => {
                        let (start, stop) = Self::range_dates(&self.date2);
                        repr = format!(
                            "{} {} {} {}",
                            t("between", ""),
                            self.format_diff(self.diff(&self.date1, &stop), dlocale),
                            t("and", ""),
                            self.format_diff(self.diff(&self.date1, &start), dlocale)
                        );
                    }
                    _ => {}
                }
            } else if m1 == Modifier::Before {
                match m2 {
                    Modifier::None | Modifier::After => {
                        repr = format!("{} {fdate12}", t("less than", ""))
                    }
                    Modifier::Before => repr = unknown(),
                    Modifier::About => repr = format!("{} {fdate12}", t("less than about", "")),
                    _ if c2 => repr = format!("{} {fdate12}", t("less than", "")),
                    _ => {}
                }
            } else if m1 == Modifier::After {
                match m2 {
                    Modifier::None | Modifier::Before => {
                        repr = format!("{} {fdate12}", t("more than", ""))
                    }
                    Modifier::After => repr = unknown(),
                    Modifier::About => repr = format!("{} {fdate12p1}", t("more than about", "")),
                    _ if c2 => repr = format!("{} {fdate12}", t("more than", "")),
                    _ => {}
                }
            } else if m1 == Modifier::About {
                match m2 {
                    Modifier::None | Modifier::About => {
                        repr = format!("{} {fdate12p1}", t("about", "age"))
                    }
                    Modifier::Before => repr = format!("{} {fdate12p1}", t("more than about", "")),
                    Modifier::After => repr = format!("{} {fdate12p1}", t("less than about", "")),
                    _ if c2 => repr = format!("{} {fdate12p1}", t("about", "age")),
                    _ => {}
                }
            } else if self.date1.is_compound() {
                match m2 {
                    Modifier::None => {
                        let (start, stop) = Self::range_dates(&self.date1);
                        repr = format!(
                            "{} {} {} {}",
                            t("between", ""),
                            self.format_diff(self.diff(&start, &self.date2), dlocale),
                            t("and", ""),
                            self.format_diff(self.diff(&stop, &self.date2), dlocale)
                        );
                    }
                    Modifier::Before => repr = format!("{} {fdate12}", t("more than", "")),
                    Modifier::After => repr = format!("{} {fdate12}", t("less than", "")),
                    Modifier::About => repr = format!("{} {fdate12p1}", t("about", "age")),
                    _ if c2 => {
                        let (start1, stop1) = Self::range_dates(&self.date1);
                        let (start2, stop2) = Self::range_dates(&self.date2);
                        repr = format!(
                            "{} {} {} {}",
                            t("between", ""),
                            self.format_diff(self.diff(&start1, &stop2), dlocale),
                            t("and", ""),
                            self.format_diff(self.diff(&stop1, &start2), dlocale)
                        );
                    }
                    _ => {}
                }
            }
        }
        if !repr.contains('-') {
            // We don't have a negative value to return.
            return repr;
        }
        format!("({})", repr.replace('-', ""))
    }

    /// `Span.__eq__`.
    pub fn eq_span(&self, other: Option<&Span>) -> bool {
        other.is_some_and(|o| self.as_int() == o.as_int())
    }

    /// `Span.__lt__`.
    pub fn lt_span(&self, other: Option<&Span>) -> bool {
        other.is_some_and(|o| self.as_int() < o.as_int())
    }

    /// `Span.__gt__`.
    pub fn gt_span(&self, other: Option<&Span>) -> bool {
        other.is_none_or(|o| self.as_int() > o.as_int())
    }

    /// `Span.format`: the span at a level of precision (1 to 3 of year, month, day). Like Gramps, it keeps the precision for later calls.
    pub fn format(&mut self, precision: i64, as_age: bool, dlocale: &dyn Translation) -> String {
        self.precision = precision;
        self.get_repr(as_age, dlocale)
    }

    /// `Span._format`.
    fn format_diff(&self, diff_tuple: Ymd, dlocale: &dyn Translation) -> String {
        let n = |singular: &str, plural: &str, value: i64| {
            dlocale
                .ngettext(singular, plural, value)
                .replace("{number_of}", &value.to_string())
        };
        if diff_tuple == (-1, -1, -1) {
            return dlocale.sgettext("unknown", "");
        }
        let mut retval = String::new();
        let mut detail = 0;
        if diff_tuple.0 != 0 {
            retval += &n("{number_of} year", "{number_of} years", diff_tuple.0);
            detail += 1;
        }
        if self.precision == detail {
            if diff_tuple.1 >= 6 && config::get().age_rounded_year {
                // Round up years.
                retval = n("{number_of} year", "{number_of} years", diff_tuple.0 + 1);
            }
            return retval;
        }
        if diff_tuple.1 != 0 {
            if !retval.is_empty() {
                retval += &dlocale.sgettext(", ", "");
            }
            retval += &n("{number_of} month", "{number_of} months", diff_tuple.1);
            detail += 1;
        }
        if self.precision == detail {
            return retval;
        }
        if diff_tuple.2 != 0 {
            if !retval.is_empty() {
                retval += &dlocale.sgettext(", ", "");
            }
            retval += &n("{number_of} day", "{number_of} days", diff_tuple.2);
            detail += 1;
        }
        if self.precision == detail {
            return retval;
        }
        if retval.is_empty() {
            retval = dlocale.sgettext("0 days", "");
        }
        retval
    }

    /// `Span._diff`: (years, months, days) from `date2` to `date1`, so that date2 + tuple gives date1.
    fn diff(&self, date1: &Date, date2: &Date) -> Ymd {
        let sign = |t: Ymd| if self.negative { (-t.0, -t.1, -t.2) } else { t };
        if date1.get_new_year().is_set() || date2.get_new_year().is_set() {
            let days = date1.sortval - date2.sortval;
            let years = fdiv(days, 365);
            let months = fdiv(days - years * 365, 30);
            let days = (days - years * 365) - months * 30;
            return sign((years, months, days));
        }
        let or1 = |i: i64| if i != 0 { i } else { 1 };
        let (y1, m1, d1) = date1.get_ymd();
        let (y2, m2, d2) = date2.get_ymd();
        let mut ymd1 = [or1(y1), or1(m1), or1(d1)];
        let ymd2 = [or1(y2), or1(m2), or1(d2)];
        // Days.
        if ymd2[2] > ymd1[2] {
            // Months.
            if ymd2[1] > ymd1[1] {
                ymd1[0] -= 1;
                ymd1[1] += 12;
            }
            ymd1[1] -= 1;
            ymd1[2] += 31;
        }
        // Months.
        if ymd2[1] > ymd1[1] {
            ymd1[0] -= 1; // from years
            ymd1[1] += 12; // to months
        }
        let mut days = ymd1[2] - ymd2[2];
        let mut months = ymd1[1] - ymd2[1];
        let mut years = ymd1[0] - ymd2[0];
        if days > 31 {
            months += fdiv(days, 31);
            days = fmod(days, 31);
        }
        if months > 12 {
            years += fdiv(months, 12);
            months = fmod(months, 12);
        }
        // Estimate (years, months, days); check transitivity.
        if date1.is_full() && date2.is_full() {
            let mut edate = date1.sub(years, months, days);
            if edate.lt(date2) {
                // Too small, strictly less than.
                let mut diff = 0;
                while edate.strictly_lt(date2) && diff < 60 {
                    diff += 1;
                    edate = edate.add(0, 0, diff);
                }
                if diff == 60 {
                    return (-1, -1, -1);
                }
                return sign((years, months, days - diff));
            }
            if edate.gt(date2) {
                let mut diff: i64 = 0;
                while edate.strictly_gt(date2) && diff > -60 {
                    diff -= 1;
                    edate = edate.sub(0, 0, diff.abs());
                }
                if diff == -60 {
                    return (-1, -1, -1);
                }
                return sign((years, months, days + diff));
            }
        }
        sign((years, months, days))
    }
}

impl fmt::Display for Span {
    /// `Span.__repr__`: the span as an age.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.as_age())
    }
}
