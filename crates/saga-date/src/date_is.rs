//! Port of gramps/gen/datehandler/_date_is.py
//!
//! Icelandic date parsing (`DateParserIs`) and display (`DateDisplayIs`), registered for is_IS, is, íslenskt and Icelandic with the numerical format "%a %e.%b %Y": weekday, day, month number and year.

use std::sync::Arc;

use regex::Regex;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};

/// Python `datetime.MAXYEAR`.
const MAXYEAR: i64 = 9999;

/// The `register_datehandler` call of `_date_is.py`.
pub const HANDLER: Handler = Handler {
    locales: &["is_IS", "is", "íslenskt", "Icelandic"],
    tformat: "%a %e.%b %Y",
    parser: Some(|| Arc::new(ParserIs)),
    displayer: Some(|base| Box::new(DateDisplayIs::new(base))),
};

/// `DateParserIs`.
pub struct ParserIs;

impl ParserLocale for ParserIs {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("fyrir", Modifier::Before as i64),
            ("á undan", Modifier::Before as i64),
            ("eftir", Modifier::After as i64),
            ("í kringum", Modifier::About as i64),
            ("uþb", Modifier::About as i64),
            ("um", Modifier::About as i64),
            ("frá", Modifier::From as i64),
            ("til", Modifier::To as i64),
        ]);
        // Replaces the base list instead of extending it.
        parser.bce = vec!["f Kr".to_owned()];
        // A class attribute of its own: `self.calendar_to_int` no longer reads the translated names of the prefix table.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("gregoríanskt   ", Calendar::Gregorian.code()),
            ("g", Calendar::Gregorian.code()),
            ("júlíanskt", Calendar::Julian.code()),
            ("j", Calendar::Julian.code()),
            ("hebreskt", Calendar::Hebrew.code()),
            ("h", Calendar::Hebrew.code()),
            ("íslamskt", Calendar::Islamic.code()),
            ("múslimskt", Calendar::Islamic.code()),
            ("i", Calendar::Islamic.code()),
            ("franskt", Calendar::French.code()),
            ("franska lýðveldisins", Calendar::French.code()),
            ("f", Calendar::French.code()),
            ("persneskt", Calendar::Persian.code()),
            ("p", Calendar::Persian.code()),
            ("sænskt", Calendar::Swedish.code()),
            ("s", Calendar::Swedish.code()),
        ]));
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("áætlað", Quality::Estimated as i64),
            ("reiknað", Quality::Calculated as i64),
        ]);
    }

    /// `DateParserIs.dhformat_changed`: read four fields of the numerical format, so that "%a %e.%b %Y" sets `_ddmy` (and `dmy`).
    fn dhformat_changed(&self, parser: &mut DateParser) {
        parser.dhformat_parse = Regex::new(r"^(?:.*%(\S).*%(\S).*%(\S).*%(\S).*)")
            .unwrap_or_else(|_| unreachable!("fixed pattern"));
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let mon_str = re_longest_first(parser.month_to_int_view().keys());
        // The short day names, joined without escaping as Gramps does.
        let short_day_str = format!(
            "({})",
            parser.ds.short_days[1..]
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("|")
        );
        let p = &mut parser.patterns;
        // "day. month year".
        p.text2 = re_match(
            &format!(r"(\d+)?\.?\s*?{mon_str}\.?\s*((\d+)(/\d+)?)?\s*$"),
            true,
        );
        // "short-day day.month year".
        p.numeric = re_match(
            &format!(r"{short_day_str}\s*((\d+)[\.]\s*)?((\d+)\s*)?(\d+)\s*$"),
            true,
        );
        p.span = re_match(r"(frá)?\s*(?P<start>.+)\s*(til|--|–)\s*(?P<stop>.+)", true);
        p.range = re_match(r"(milli)\s+(?P<start>.+)\s+og\s+(?P<stop>.+)", true);
    }
}

/// `DateDisplayIs`. Its class attributes `long_months`, `short_months`, `calendar`, `_mod_str` and `_qual_str` are hidden by the catalogue's, which `DateDisplay.__init__` assigns, so they are not ported. It keeps the base `_display_gregorian`.
pub struct DateDisplayIs {
    base: DisplayBase,
}

impl DateDisplayIs {
    pub fn new(base: DisplayBase) -> Self {
        Self { base }
    }

    /// `_get_weekday`: the short day name, empty without a day or a month or beyond `datetime.MAXYEAR`. Gramps raises a `ValueError` for a date `datetime` refuses (a year before 1, a day beyond the month); Saga gives no name.
    fn get_weekday(&self, date_val: Dmy) -> String {
        if date_val.day == 0 || date_val.month == 0 || date_val.year > MAXYEAR {
            return String::new();
        }
        self.get_short_weekday(date_val)
    }
}

impl DateDisplay for DateDisplayIs {
    fn base(&self) -> &DisplayBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.base
    }

    fn bce_str(&self) -> &str {
        "%s f. Kr"
    }

    fn formats(&self) -> Vec<String> {
        [
            "ÁÁÁÁ-MM-DD (ISO)",
            "Tölulegt",
            "Mánuður dagur, ár",
            "Mán Dag Ár",
            "Dagur mánuður ár",
            "Dag Mán Ár",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayIs.display`.
    fn display(&self, date: &Date) -> String {
        let modifier = date.get_modifier();
        let cal = date.get_calendar();
        let start = date.get_start_date();
        let qual_str = self.qual_str(date.get_quality());
        if modifier == Modifier::TextOnly {
            return date.get_text().to_owned();
        }
        if start == Date::EMPTY {
            return String::new();
        }
        let scal = self.format_extras(cal, date.get_new_year());
        match modifier {
            Modifier::Span => {
                let d1 = self.display_cal(cal, start, "");
                let d2 = self.display_cal(cal, date.get_stop_date(), "");
                format!("{qual_str}frá {d1} til {d2}{scal}")
            }
            Modifier::Range => {
                let d1 = self.display_cal(cal, start, "");
                let d2 = self.display_cal(cal, date.get_stop_date(), "");
                format!("{qual_str}milli {d1} og {d2}{scal}")
            }
            _ => {
                let text = self.display_cal(cal, start, "");
                format!("{qual_str}{}{text}{scal}", self.mod_str(modifier))
            }
        }
    }

    /// `DateDisplayIs.dd_dformat01`: "%a %e.%b %Y", with "%e" for the day.
    fn dd_dformat01(&self, date_val: Dmy) -> String {
        if date_val.slash {
            return self.display_iso(date_val);
        }
        if date_val.day == 0 && date_val.month == 0 {
            return date_val.year.to_string();
        }
        let month = date_val.month.to_string();
        let mut value = self
            .base()
            .dhformat
            .replace("%m", &month)
            .replace("%b", &month)
            .replace("%a", &self.get_weekday(date_val));
        if date_val.day == 0 {
            // Ignore the zero day and its delimiter: the three characters from "%e".
            if let Some(i_day) = value.find("%e") {
                let removed: String = value[i_day..].chars().take(3).collect();
                value = value.replace(&removed, "");
            }
        }
        value = value
            .replace("%e", &date_val.day.to_string())
            .replace("%Y", &date_val.year.abs().to_string());
        value.replace('-', "/")
    }
}
