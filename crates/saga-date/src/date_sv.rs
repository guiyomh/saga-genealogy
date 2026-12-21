//! Port of gramps/gen/datehandler/_date_sv.py
//!
//! Swedish date parsing (`DateParserSv`) and display (`DateDisplaySv`), registered for sv_SE, sv_SE.UTF-8, sv and Swedish with the numerical format "%Y-%m-%d".

use std::sync::Arc;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};
use saga_i18n::lexeme::Lexeme;

/// The `register_datehandler` call of `_date_sv.py`.
pub const HANDLER: Handler = Handler {
    locales: &["sv_SE", "sv_SE.UTF-8", "sv", "Swedish"],
    tformat: "%Y-%m-%d",
    parser: Some(|| Arc::new(ParserSv)),
    displayer: Some(|base| Box::new(DateDisplaySv::new(base))),
};

/// `DateParserSv`.
pub struct ParserSv;

impl ParserLocale for ParserSv {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("före", Modifier::Before as i64),
            ("innan", Modifier::Before as i64),
            ("efter", Modifier::After as i64),
            ("omkring", Modifier::About as i64),
            ("ca", Modifier::About as i64),
            ("c:a", Modifier::About as i64),
            ("från", Modifier::From as i64),
            ("till", Modifier::To as i64),
        ]);
        // Replaces the base list instead of extending it.
        parser.bce = vec!["f Kr".to_owned()];
        // A class attribute of its own: `self.calendar_to_int` no longer reads the translated names of the prefix table.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("gregoriansk   ", Calendar::Gregorian.code()),
            ("g", Calendar::Gregorian.code()),
            ("juliansk", Calendar::Julian.code()),
            ("j", Calendar::Julian.code()),
            ("hebreisk", Calendar::Hebrew.code()),
            ("h", Calendar::Hebrew.code()),
            ("islamisk", Calendar::Islamic.code()),
            ("muslimsk", Calendar::Islamic.code()),
            ("i", Calendar::Islamic.code()),
            ("fransk", Calendar::French.code()),
            ("fransk republikansk", Calendar::French.code()),
            ("f", Calendar::French.code()),
            ("persisk", Calendar::Persian.code()),
            ("p", Calendar::Persian.code()),
            ("svensk", Calendar::Swedish.code()),
            ("s", Calendar::Swedish.code()),
        ]));
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("uppskattat", Quality::Estimated as i64),
            ("uppskattad", Quality::Estimated as i64),
            ("bedömt", Quality::Estimated as i64),
            ("bedömd", Quality::Estimated as i64),
            ("beräknat", Quality::Calculated as i64),
            ("beräknad", Quality::Calculated as i64),
        ]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let mon_str = re_longest_first(parser.month_to_int_view().keys());
        let p = &mut parser.patterns;
        p.numeric = re_match(r"((\d+)/)?\s*((\d+)/)?\s*(\d+)[/ ]?$", false);
        // The (possibly slashed) year at the start of the text.
        p.text2 = re_match(&format!(r"((\d+)(/\d+)?)?\s+?{mon_str}\s*(\d+)?\s*$"), true);
        p.span = re_match(
            r"(från)?\s*(?P<start>.+)\s*(till|--|–)\s*(?P<stop>.+)",
            true,
        );
        p.range = re_match(r"(mellan)\s+(?P<start>.+)\s+och\s+(?P<stop>.+)", true);
    }
}

/// `DateDisplaySv`: `display = DateDisplay.display_formatted`, with four formats of its own in `_display_calendar`.
pub struct DateDisplaySv {
    base: DisplayBase,
}

impl DateDisplaySv {
    pub fn new(base: DisplayBase) -> Self {
        Self { base }
    }

    /// `dd_dformat02_sv`: "year month_name day".
    fn dd_dformat02_sv(&self, date_val: Dmy, long_months: &[Lexeme]) -> String {
        self.year_month_day(date_val, long_months)
    }

    /// `dd_dformat03_sv`: "year month_abbreviation day".
    fn dd_dformat03_sv(&self, date_val: Dmy, short_months: &[Lexeme]) -> String {
        self.year_month_day(date_val, short_months)
    }

    /// The body `dd_dformat02_sv` and `dd_dformat03_sv` share.
    fn year_month_day(&self, date_val: Dmy, months: &[Lexeme]) -> String {
        let year = self.slash_year(date_val.year, date_val.slash);
        let name = |m: i64| {
            usize::try_from(m)
                .ok()
                .and_then(|i| months.get(i))
                .map_or_else(|| m.to_string(), ToString::to_string)
        };
        if date_val.day == 0 {
            if date_val.month == 0 {
                year
            } else {
                format!("{year} {}", name(date_val.month))
            }
        } else if date_val.month == 0 {
            // The month is zero but the day is not (Gramps bug 8477).
            self.display_iso(date_val)
        } else {
            format!("{year} {} {}", name(date_val.month), date_val.day)
        }
    }
}

impl DateDisplay for DateDisplaySv {
    fn base(&self) -> &DisplayBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.base
    }

    fn display(&self, date: &Date) -> String {
        self.display_formatted(date)
    }

    fn bce_str(&self) -> &str {
        "%s f Kr"
    }

    fn formats(&self) -> Vec<String> {
        [
            "ÅÅÅÅ-MM-DD (ISO)",
            "År/mån/dag",
            "År månad dag",
            "År mån dag",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplaySv._display_calendar`.
    fn display_calendar(
        &self,
        date_val: Dmy,
        long_months: &[Lexeme],
        short_months: Option<&[Lexeme]>,
        _inflect: &str,
    ) -> String {
        // Without short names, the short formats work as the long ones.
        let short_months = short_months.unwrap_or(long_months);
        let value = match self.base().format {
            0 => return self.display_iso(date_val),
            1 => self.dd_dformat01(date_val),
            2 => self.dd_dformat02_sv(date_val, long_months),
            _ => self.dd_dformat03_sv(date_val, short_months),
        };
        // As in Gramps (its bug 7064), non-Gregorian calendars also use the B.C.E. notation for negative years.
        if date_val.year < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }
}
