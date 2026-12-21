//! Port of gramps/gen/datehandler/_datedisplay.py
//!
//! Gramps defines `DateDisplay` as a base class that each language subclasses, overriding attributes and methods. Saga keeps that shape with the [`DateDisplay`] trait: its default methods are the methods of the Gramps base class, and a language overrides what its Gramps subclass overrides. The shared attributes live in [`DisplayBase`].

use std::collections::HashMap;
use std::sync::Arc;

use saga_i18n::Translation;

use crate::date::{Calendar, Date, Dmy, Modifier, NewYear, Quality};
use crate::date_fr::DateDisplayFR;
use crate::datehandler::DisplayClass;
use crate::datestrings::DateStrings;
use crate::gcalendar;
use saga_i18n::lexeme::{Arg, Lexeme, py_format};

/// Python `datetime.MAXYEAR`.
const MAXYEAR: i64 = 9999;

/// `DateDisplay.formats`: the names of the display formats, untranslated (`_T_`).
pub const FORMATS: [&str; 6] = [
    "YYYY-MM-DD (ISO)",
    "date format\x04Numerical",
    "Month Day, Year",
    "Mon Day, Year",
    "Day Month Year",
    "Day Mon Year",
];

/// `DateDisplay.newyear`.
pub const NEWYEAR: [&str; 4] = ["", "Mar1", "Mar25", "Sep1"];

/// Python `str.format`; a template the arguments do not fit is returned as it is, where Gramps would raise.
fn fmt(template: &str, args: &[(&str, Arg<'_>)]) -> String {
    py_format(template, args).unwrap_or_else(|_| template.to_owned())
}

/// The attributes `DateDisplay.__init__` sets.
pub struct DisplayBase {
    /// The current display format, an index into `formats`.
    pub format: usize,
    /// `dhformat`: the locale's numerical date format, such as "%m/%d/%Y".
    pub dhformat: String,
    pub ds: DateStrings,
    /// `calendar`: calendar names, empty for the Gregorian calendar.
    pub calendar: Vec<String>,
    pub t: Arc<dyn Translation>,
    formats_long_month_year: HashMap<&'static str, String>,
    formats_short_month_year: HashMap<&'static str, String>,
}

const INFLECTIONS: [&str; 10] = [
    "",
    "from",
    "to",
    "between",
    "and",
    "before",
    "after",
    "about",
    "estimated",
    "calculated",
];

impl DisplayBase {
    /// `DateDisplay.__init__(format, blocale)`; `dhformat` is `locale_tformat` of the locale.
    pub fn new(dhformat: &str, format: usize, t: Arc<dyn Translation>) -> Self {
        let ds = DateStrings::new(t.as_ref());
        let mut calendar = ds.calendar.clone();
        // That string is only used in parsing: the Gregorian calendar name is not output.
        calendar[Calendar::Gregorian as usize] = String::new();
        let table = |template: &str| -> HashMap<&'static str, String> {
            INFLECTIONS
                .iter()
                .map(|k| (*k, t.sgettext(template, k)))
                .collect()
        };
        let formats_long_month_year = table("{long_month} {year}");
        let formats_short_month_year = table("{short_month} {year}");
        Self {
            format,
            dhformat: dhformat.to_owned(),
            ds,
            calendar,
            t,
            formats_long_month_year,
            formats_short_month_year,
        }
    }

    fn tr(&self, msgid: &str, context: &str) -> String {
        self.t.sgettext(msgid, context)
    }
}

/// `DateDisplay` and its subclasses.
pub trait DateDisplay: Send {
    fn base(&self) -> &DisplayBase;
    fn base_mut(&mut self) -> &mut DisplayBase;

    /// `display`: the date as text. The base class shows ISO dates; `DateDisplayEn` and most languages use [`DateDisplay::display_formatted`].
    fn display(&self, date: &Date) -> String {
        self.display_base(date)
    }

    /// `DateDisplay._bce_str`, with `%s` for the date.
    fn bce_str(&self) -> &str {
        "%s B.C.E."
    }

    /// `DateDisplay.formats`: the names of the display formats, untranslated. Some languages compute them from the locale's numerical format.
    fn formats(&self) -> Vec<String> {
        FORMATS.iter().map(|f| (*f).to_owned()).collect()
    }

    fn set_format(&mut self, format: usize) {
        self.base_mut().format = format;
    }

    /// `_qual_str[quality]`.
    fn qual_str(&self, quality: Quality) -> String {
        self.base().ds.qualifiers[quality as usize].to_string()
    }

    /// `_mod_str[modifier]`.
    fn mod_str(&self, modifier: Modifier) -> String {
        self.base().ds.modifiers[modifier as usize].to_string()
    }

    /// `format_extras`: " (calendar, new year)" for a non-Gregorian calendar or a new year other than 1 January.
    fn format_extras(&self, cal: Calendar, newyear: NewYear) -> String {
        let scal = self.base().calendar[cal as usize].clone();
        let snewyear = match newyear {
            NewYear::Jan1 => NEWYEAR[0].to_owned(),
            NewYear::Mar1 => NEWYEAR[1].to_owned(),
            NewYear::Mar25 => NEWYEAR[2].to_owned(),
            NewYear::Sep1 => NEWYEAR[3].to_owned(),
            NewYear::MonthDay(m, d) => format!("{m}-{d}"),
            // Gramps fails on code 4 (it tests `newyear <= len(self.newyear)`) and shows "Err" above; Saga shows "Err" for both.
            NewYear::Code(_) => "Err".to_owned(),
        };
        let mut retval = String::new();
        for item in [scal, snewyear] {
            if !item.is_empty() {
                if !retval.is_empty() {
                    retval += ", ";
                }
                retval += &item;
            }
        }
        if retval.is_empty() {
            retval
        } else {
            format!(" ({retval})")
        }
    }

    /// `DateDisplay.display`: ISO dates, whatever the format.
    fn display_base(&self, date: &Date) -> String {
        let modifier = date.get_modifier();
        let cal = date.get_calendar();
        let start = date.get_start_date();
        let qual_str = self.qual_str(date.get_quality());
        if modifier == Modifier::TextOnly {
            date.get_text().to_owned()
        } else if start == Date::EMPTY {
            String::new()
        } else if matches!(modifier, Modifier::Span | Modifier::Range) {
            let d1 = self.display_iso(start);
            let d2 = self.display_iso(date.get_stop_date());
            let scal = self.format_extras(cal, date.get_new_year());
            format!("{qual_str} {d1} - {d2}{scal}")
        } else {
            let text = self.display_iso(start);
            let scal = self.format_extras(cal, date.get_new_year());
            format!("{qual_str}{}{text}{scal}", self.mod_str(modifier))
        }
    }

    /// `_slash_year`.
    fn slash_year(&self, val: i64, slash: bool) -> String {
        let val = val.abs();
        if slash {
            if (val - 1).rem_euclid(100) == 99 {
                format!("{}/{}", val - 1, val.rem_euclid(1000))
            } else if (val - 1).rem_euclid(10) == 9 {
                format!("{}/{}", val - 1, val.rem_euclid(100))
            } else {
                format!("{}/{}", val - 1, val.rem_euclid(10))
            }
        } else {
            val.to_string()
        }
    }

    /// `display_iso`: 1789, 1789-11 or 1789-11-04, with "B.C.E." for a negative year.
    fn display_iso(&self, date_val: Dmy) -> String {
        let year = self.slash_year(date_val.year, date_val.slash);
        let value = if date_val.day == 0 && date_val.month == 0 {
            year
        } else if date_val.day == 0 {
            format!("{year}-{:02}", date_val.month)
        } else {
            format!("{year}-{:02}-{:02}", date_val.month, date_val.day)
        };
        if date_val.year < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }

    /// `dd_span`: "from … to …".
    fn dd_span(&self, date: &Date) -> String {
        let b = self.base();
        let cal = date.get_calendar();
        let qual_str = self.qual_str(date.get_quality());
        let scal = self.format_extras(cal, date.get_new_year());
        let d1 = self.display_cal(cal, date.get_start_date(), &b.tr("", "from-date"));
        let d2 = self.display_cal(cal, date.get_stop_date(), &b.tr("", "to-date"));
        fmt(
            &b.tr(
                "{date_quality}from {date_start} to {date_stop}{nonstd_calendar_and_ny}",
                "",
            ),
            &[
                ("date_quality", Arg::Str(&qual_str)),
                ("date_start", Arg::Str(&d1)),
                ("date_stop", Arg::Str(&d2)),
                ("nonstd_calendar_and_ny", Arg::Str(&scal)),
            ],
        )
    }

    /// `dd_range`: "between … and …".
    fn dd_range(&self, date: &Date) -> String {
        let b = self.base();
        let cal = date.get_calendar();
        let qual_str = self.qual_str(date.get_quality());
        let scal = self.format_extras(cal, date.get_new_year());
        let d1 = self.display_cal(cal, date.get_start_date(), &b.tr("", "between-date"));
        let d2 = self.display_cal(cal, date.get_stop_date(), &b.tr("", "and-date"));
        fmt(
            &b.tr(
                "{date_quality}between {date_start} and {date_stop}{nonstd_calendar_and_ny}",
                "",
            ),
            &[
                ("date_quality", Arg::Str(&qual_str)),
                ("date_start", Arg::Str(&d1)),
                ("date_stop", Arg::Str(&d2)),
                ("nonstd_calendar_and_ny", Arg::Str(&scal)),
            ],
        )
    }

    /// `display_formatted`: the date in the current format.
    fn display_formatted(&self, date: &Date) -> String {
        let b = self.base();
        let modifier = date.get_modifier();
        let cal = date.get_calendar();
        let qual = date.get_quality();
        let start = date.get_start_date();
        let qual_str = self.qual_str(qual);
        if modifier == Modifier::TextOnly {
            return date.get_text().to_owned();
        }
        if start == Date::EMPTY {
            return String::new();
        }
        if modifier == Modifier::Span {
            return self.dd_span(date);
        }
        if modifier == Modifier::Range {
            return self.dd_range(date);
        }
        let date_type = match modifier {
            Modifier::Before => b.tr("", "before-date"),
            Modifier::After => b.tr("", "after-date"),
            Modifier::From => b.tr("", "from-date"),
            Modifier::To => b.tr("", "to-date"),
            Modifier::About => b.tr("", "about-date"),
            _ if qual == Quality::Estimated => b.tr("", "estimated-date"),
            _ if qual == Quality::Calculated => b.tr("", "calculated-date"),
            _ => String::new(),
        };
        let mut text = self.display_cal(cal, start, &date_type);
        let mut modifier_str = self.mod_str(modifier);
        // Some languages put the modifier after the date (e.g. Finnish).
        if modifier_str.starts_with(' ') {
            text += &modifier_str;
            modifier_str = String::new();
        }
        let scal = self.format_extras(cal, date.get_new_year());
        fmt(
            &b.tr(
                "{date_quality}{noncompound_modifier}{date}{nonstd_calendar_and_ny}",
                "",
            ),
            &[
                ("date_quality", Arg::Str(&qual_str)),
                ("noncompound_modifier", Arg::Str(&modifier_str)),
                ("date", Arg::Str(&text)),
                ("nonstd_calendar_and_ny", Arg::Str(&scal)),
            ],
        )
    }

    /// `display_cal[cal](date_val, inflect=…)`.
    fn display_cal(&self, cal: Calendar, date_val: Dmy, inflect: &str) -> String {
        match cal {
            Calendar::Gregorian => self.display_gregorian(date_val, inflect),
            Calendar::Julian => self.display_julian(date_val, inflect),
            Calendar::Hebrew => self.display_hebrew(date_val, inflect),
            Calendar::French => self.display_french(date_val, inflect),
            Calendar::Persian => self.display_persian(date_val, inflect),
            Calendar::Islamic => self.display_islamic(date_val, inflect),
            Calendar::Swedish => self.display_swedish(date_val, inflect),
        }
    }

    /// `_display_gregorian`; a language may override it.
    fn display_gregorian(&self, date_val: Dmy, inflect: &str) -> String {
        self.display_gregorian_base(date_val, inflect)
    }

    /// `DateDisplay._display_gregorian`, the base class method.
    fn display_gregorian_base(&self, date_val: Dmy, inflect: &str) -> String {
        let b = self.base();
        self.display_calendar(
            date_val,
            &b.ds.long_months,
            Some(&b.ds.short_months),
            inflect,
        )
    }

    /// `_display_julian`. Gramps binds `_display_julian = _display_swedish = _display_gregorian` in the base class, to the base method: a language that overrides `_display_gregorian` still shows Julian and Swedish dates with the base one.
    fn display_julian(&self, date_val: Dmy, inflect: &str) -> String {
        self.display_gregorian_base(date_val, inflect)
    }

    /// `_display_swedish`: see [`DateDisplay::display_julian`].
    fn display_swedish(&self, date_val: Dmy, inflect: &str) -> String {
        self.display_gregorian_base(date_val, inflect)
    }

    fn display_french(&self, date_val: Dmy, inflect: &str) -> String {
        self.display_calendar(date_val, &self.base().ds.french, None, inflect)
    }

    fn display_hebrew(&self, date_val: Dmy, inflect: &str) -> String {
        self.display_calendar(date_val, &self.base().ds.hebrew, None, inflect)
    }

    fn display_persian(&self, date_val: Dmy, inflect: &str) -> String {
        self.display_calendar(date_val, &self.base().ds.persian, None, inflect)
    }

    fn display_islamic(&self, date_val: Dmy, inflect: &str) -> String {
        self.display_calendar(date_val, &self.base().ds.islamic, None, inflect)
    }

    /// `format_long_month_year`.
    fn format_long_month_year(
        &self,
        month: i64,
        year: &str,
        inflect: &str,
        long_months: &[Lexeme],
    ) -> String {
        let lex = month_name(long_months, month);
        if !long_months.get(1).is_some_and(Lexeme::has_forms) {
            return format!("{lex} {year}");
        }
        fmt(
            inflected(&self.base().formats_long_month_year, inflect),
            &[("long_month", Arg::Lexeme(&lex)), ("year", Arg::Str(year))],
        )
    }

    /// `format_short_month_year`.
    fn format_short_month_year(
        &self,
        month: i64,
        year: &str,
        inflect: &str,
        short_months: &[Lexeme],
    ) -> String {
        let lex = month_name(short_months, month);
        if !short_months.get(1).is_some_and(Lexeme::has_forms) {
            return format!("{lex} {year}");
        }
        fmt(
            inflected(&self.base().formats_short_month_year, inflect),
            &[("short_month", Arg::Lexeme(&lex)), ("year", Arg::Str(year))],
        )
    }

    /// `format_long_month`.
    fn format_long_month(&self, month: i64, inflect: &str, long_months: &[Lexeme]) -> String {
        let lex = month_name(long_months, month);
        if !long_months.get(1).is_some_and(Lexeme::has_forms) {
            return lex.to_string();
        }
        fmt(
            inflected(&self.base().formats_long_month_year, inflect),
            &[("long_month", Arg::Lexeme(&lex)), ("year", Arg::Str(""))],
        )
        .trim_end()
        .to_owned()
    }

    /// `format_short_month`.
    fn format_short_month(&self, month: i64, inflect: &str, short_months: &[Lexeme]) -> String {
        let lex = month_name(short_months, month);
        if !short_months.get(1).is_some_and(Lexeme::has_forms) {
            return lex.to_string();
        }
        fmt(
            inflected(&self.base().formats_short_month_year, inflect),
            &[("short_month", Arg::Lexeme(&lex)), ("year", Arg::Str(""))],
        )
        .trim_end()
        .to_owned()
    }

    /// `_get_short_weekday`.
    fn get_short_weekday(&self, date_val: Dmy) -> String {
        weekday_index(date_val)
            .map_or_else(String::new, |i| self.base().ds.short_days[i].to_string())
    }

    /// `_get_long_weekday`.
    fn get_long_weekday(&self, date_val: Dmy) -> String {
        weekday_index(date_val)
            .map_or_else(String::new, |i| self.base().ds.long_days[i].to_string())
    }

    /// `_get_localized_year`: lets a language change the year, e.g. add a period.
    fn get_localized_year(&self, year: String) -> String {
        year
    }

    /// `dd_dformat01`: the locale's numerical format.
    fn dd_dformat01(&self, date_val: Dmy) -> String {
        if date_val.slash {
            return self.display_iso(date_val);
        }
        if date_val.day == 0 && date_val.month == 0 {
            return self.get_localized_year(date_val.year.to_string());
        }
        let mut value = self
            .base()
            .dhformat
            .replace("%m", &date_val.month.to_string());
        if value.contains("%b") || value.contains("%B") {
            // Some locales have %b or %B for the month; as the format is numeric, it becomes the month number.
            value = value.replace("%b", &date_val.month.to_string());
            value = value.replace("%B", &date_val.month.to_string());
        }
        if value.contains("%a") || value.contains("%A") {
            value = value.replace("%a", &self.get_short_weekday(date_val));
            value = value.replace("%A", &self.get_long_weekday(date_val));
        }
        if date_val.day == 0 {
            // Ignore the zero day and its delimiter.
            if let Some(i_day) = value.find("%d") {
                let removed = if value.len() == i_day + 2 {
                    // The delimiter is left of the day.
                    let start = value[..i_day]
                        .char_indices()
                        .last()
                        .map_or(i_day, |(i, _)| i);
                    value[start..i_day + 2].to_owned()
                } else {
                    // The delimiter is right of the day.
                    let end = value[i_day + 2..]
                        .chars()
                        .next()
                        .map_or(i_day + 2, |c| i_day + 2 + c.len_utf8());
                    value[i_day..end].to_owned()
                };
                value = value.replace(&removed, "");
            }
        }
        value = value.replace("%d", &date_val.day.to_string());
        value = value.replace("%Y", &date_val.year.abs().to_string());
        value.replace('-', "/")
    }

    /// `dd_dformat02`: "month_name day, year".
    fn dd_dformat02(&self, date_val: Dmy, inflect: &str, long_months: &[Lexeme]) -> String {
        let year = self.slash_year(date_val.year, date_val.slash);
        if date_val.day == 0 {
            if date_val.month == 0 {
                return self.get_localized_year(year);
            }
            return self.format_long_month_year(date_val.month, &year, inflect, long_months);
        }
        if date_val.month == 0 {
            return self.display_iso(date_val);
        }
        let month = self.format_long_month(date_val.month, inflect, long_months);
        fmt(
            &self.base().tr("{long_month} {day:d}, {year}", ""),
            &[
                ("long_month", Arg::Str(&month)),
                ("day", Arg::Int(date_val.day)),
                ("year", Arg::Str(&year)),
            ],
        )
    }

    /// `dd_dformat03`: "month_abbreviation day, year".
    fn dd_dformat03(&self, date_val: Dmy, inflect: &str, short_months: &[Lexeme]) -> String {
        let year = self.slash_year(date_val.year, date_val.slash);
        if date_val.day == 0 {
            if date_val.month == 0 {
                return self.get_localized_year(year);
            }
            return self.format_short_month_year(date_val.month, &year, inflect, short_months);
        }
        if date_val.month == 0 {
            return self.display_iso(date_val);
        }
        let month = self.format_short_month(date_val.month, inflect, short_months);
        fmt(
            &self.base().tr("{short_month} {day:d}, {year}", ""),
            &[
                ("short_month", Arg::Str(&month)),
                ("day", Arg::Int(date_val.day)),
                ("year", Arg::Str(&year)),
            ],
        )
    }

    /// `dd_dformat04`: "day month_name year".
    fn dd_dformat04(&self, date_val: Dmy, inflect: &str, long_months: &[Lexeme]) -> String {
        let year = self.slash_year(date_val.year, date_val.slash);
        if date_val.day == 0 {
            if date_val.month == 0 {
                return self.get_localized_year(year);
            }
            return self.format_long_month_year(date_val.month, &year, inflect, long_months);
        }
        if date_val.month == 0 {
            return self.display_iso(date_val);
        }
        let month = self.format_long_month(date_val.month, inflect, long_months);
        fmt(
            &self.base().tr("{day:d} {long_month} {year}", ""),
            &[
                ("day", Arg::Int(date_val.day)),
                ("long_month", Arg::Str(&month)),
                ("year", Arg::Str(&year)),
            ],
        )
    }

    /// `dd_dformat05`: "day month_abbreviation year".
    fn dd_dformat05(&self, date_val: Dmy, inflect: &str, short_months: &[Lexeme]) -> String {
        let year = self.slash_year(date_val.year, date_val.slash);
        if date_val.day == 0 {
            if date_val.month == 0 {
                return self.get_localized_year(year);
            }
            return self.format_short_month_year(date_val.month, &year, inflect, short_months);
        }
        if date_val.month == 0 {
            return self.display_iso(date_val);
        }
        let month = self.format_short_month(date_val.month, inflect, short_months);
        fmt(
            &self.base().tr("{day:d} {short_month} {year}", ""),
            &[
                ("day", Arg::Int(date_val.day)),
                ("short_month", Arg::Str(&month)),
                ("year", Arg::Str(&year)),
            ],
        )
    }

    /// `_display_calendar`: the date in the current format, with the given month names.
    fn display_calendar(
        &self,
        date_val: Dmy,
        long_months: &[Lexeme],
        short_months: Option<&[Lexeme]>,
        inflect: &str,
    ) -> String {
        // Without short names, the short formats work as the long ones.
        let short_months = short_months.unwrap_or(long_months);
        let value = match self.base().format {
            0 => return self.display_iso(date_val),
            1 => self.dd_dformat01(date_val),
            2 => self.dd_dformat02(date_val, inflect, long_months),
            3 => self.dd_dformat03(date_val, inflect, short_months),
            4 => self.dd_dformat04(date_val, inflect, long_months),
            _ => self.dd_dformat05(date_val, inflect, short_months),
        };
        // As in Gramps (its bug 7064), non-Gregorian calendars also use the B.C.E. notation for negative years.
        if date_val.year < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }
}

/// `months[month]`. Gramps fails on a month beyond the table (`IndexError`); Saga shows the number.
fn month_name(months: &[Lexeme], month: i64) -> Lexeme {
    usize::try_from(month)
        .ok()
        .and_then(|i| months.get(i))
        .cloned()
        .unwrap_or_else(|| Lexeme::plain(month.to_string()))
}

/// `FORMATS_*_month_year[inflect]`. Gramps fails on an unknown inflection (`KeyError`); Saga uses the uninflected format.
fn inflected<'a>(table: &'a HashMap<&'static str, String>, inflect: &str) -> &'a str {
    table
        .get(inflect)
        .or_else(|| table.get(""))
        .map_or("{long_month} {year}", String::as_str)
}

/// The index in `short_days`/`long_days` (1 is Sunday) of a valid Gregorian date, as `datetime.date(y, m, d).weekday()` gives it. Gramps fails (`ValueError`) on a date `datetime` refuses; Saga returns no weekday for it.
fn weekday_index(d: Dmy) -> Option<usize> {
    if d.day == 0 || d.month == 0 || d.month == 13 || d.year > MAXYEAR || d.year < 0 {
        return None;
    }
    if d.year < 1 || d.month > 12 || d.day > days_in_month(d.year, d.month) {
        return None;
    }
    let sdn = gcalendar::gregorian_sdn(d.year, d.month, d.day);
    // Python weekday(): Monday is 0; the serial day number modulo 7 is also 0 on Mondays.
    let weekday = sdn.rem_euclid(7);
    usize::try_from(((weekday + 1) % 7) + 1).ok()
}

fn days_in_month(year: i64, month: i64) -> i64 {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `DateDisplay`, the base class: ISO dates whatever the format (used by `ko_KR`).
pub struct DateDisplayBase(pub DisplayBase);

impl DateDisplay for DateDisplayBase {
    fn base(&self) -> &DisplayBase {
        &self.0
    }
    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }
}

/// `DateDisplayEn`: English, `display = DateDisplay.display_formatted`.
pub struct DateDisplayEn(pub DisplayBase);

impl DateDisplay for DateDisplayEn {
    fn base(&self) -> &DisplayBase {
        &self.0
    }
    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }
    fn display(&self, date: &Date) -> String {
        self.display_formatted(date)
    }
}

/// `DateDisplayGB`: British English, `display = DateDisplay.display_formatted`.
pub struct DateDisplayGB(pub DisplayBase);

impl DateDisplay for DateDisplayGB {
    fn base(&self) -> &DisplayBase {
        &self.0
    }
    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }
    fn display(&self, date: &Date) -> String {
        self.display_formatted(date)
    }
}

/// A displayer of the given class.
pub fn new_displayer(
    class: DisplayClass,
    dhformat: &str,
    format: usize,
    t: Arc<dyn Translation>,
) -> Box<dyn DateDisplay> {
    let base = DisplayBase::new(dhformat, format, t);
    match class {
        DisplayClass::Base => Box::new(DateDisplayBase(base)),
        DisplayClass::En => Box::new(DateDisplayEn(base)),
        DisplayClass::Gb => Box::new(DateDisplayGB(base)),
        DisplayClass::Fr => Box::new(DateDisplayFR::new(base)),
    }
}
