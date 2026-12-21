//! Port of gramps/gen/datehandler/_date_hr.py
//!
//! Croatian date parsing (`DateParserHR`) and display (`DateDisplayHR`), registered for hr_HR, hr, HR, croatian, Croatian and hrvatski with the numerical format "%d. %m. %Y.".

use std::sync::Arc;

use saga_i18n::lexeme::Lexeme;

use crate::date::{Dmy, Modifier, Quality};
use crate::date_ru::{month_at, prepend};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};

/// The `register_datehandler` call of `_date_hr.py`.
pub const HANDLER: Handler = Handler {
    locales: &["hr_HR", "hr", "HR", "croatian", "Croatian", "hrvatski"],
    tformat: "%d. %m. %Y.",
    parser: Some(|| Arc::new(ParserHR)),
    displayer: Some(|base| Box::new(DateDisplayHR::new(base))),
};

/// `DateParserHR`.
pub struct ParserHR;

impl ParserLocale for ParserHR {
    fn class_tables(&self, parser: &mut DateParser) {
        // Gramps writes "pr. ", "po. ", "na. " and "ok. " with a trailing space: the modifier pattern then needs two spaces after them.
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("prije", Modifier::Before as i64),
            ("pr. ", Modifier::Before as i64),
            ("poslije", Modifier::After as i64),
            ("po. ", Modifier::After as i64),
            ("nakon", Modifier::After as i64),
            ("na. ", Modifier::After as i64),
            ("oko", Modifier::About as i64),
            ("okolo", Modifier::About as i64),
            ("ok. ", Modifier::About as i64),
            ("od", Modifier::From as i64),
            ("do", Modifier::To as i64),
        ]);
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("približno", Quality::Estimated as i64),
            ("prb.", Quality::Estimated as i64),
            ("izračunato", Quality::Calculated as i64),
            ("izr.", Quality::Calculated as i64),
        ]);
        prepend(
            &mut parser.bce,
            &["prije nove ere", "prije Krista", "p.n.e."],
        );
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let mon_str = re_longest_first(parser.month_to_int_view().keys());
        let jmon_str = re_longest_first(parser.hebrew_to_int_view().keys());
        let p = &mut parser.patterns;
        p.text2 = re_match(
            &format!(r"(\d+)?\.?\s*?{mon_str}\.?\s*((\d+)(/\d+)?)?\s*\.?$"),
            true,
        );
        p.numeric = re_match(r"((\d+)[/\. ])?\s*((\d+)[/\.])?\s*(\d+)\.?$", false);
        p.jtext2 = re_match(&format!(r"(\d+)?.?\s+?{jmon_str}\s*((\d+)(/\d+)?)?"), true);
        p.span = re_match(r"(od)\s+(?P<start>.+)\s+(do)\s+(?P<stop>.+)", true);
        p.range = re_match(r"(između)\s+(?P<start>.+)\s+(i)\s+(?P<stop>.+)", true);
    }
}

/// The base class methods that `DateDisplayHR` calls through `DateDisplay.<method>(self, …)`: a `DateDisplay` with Croatian's other overrides, whose `format_short_month_year` is still the base one.
struct BaseHR(DisplayBase);

impl DateDisplay for BaseHR {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn bce_str(&self) -> &str {
        "%s p.n.e."
    }

    fn get_localized_year(&self, year: String) -> String {
        year + "."
    }
}

/// `DateDisplayHR` without its `dd_dformat02` and `dd_dformat04`, which call the base methods.
struct InnerHR(BaseHR);

impl DateDisplay for InnerHR {
    fn base(&self) -> &DisplayBase {
        &self.0.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0.0
    }

    fn bce_str(&self) -> &str {
        self.0.bce_str()
    }

    fn get_localized_year(&self, year: String) -> String {
        self.0.get_localized_year(year)
    }

    /// Without inflections, a period after the year.
    fn format_short_month_year(
        &self,
        month: i64,
        year: &str,
        inflect: &str,
        short_months: &[Lexeme],
    ) -> String {
        if !short_months.get(1).is_some_and(Lexeme::has_forms) {
            return format!("{} {year}.", month_at(short_months, month));
        }
        self.0
            .format_short_month_year(month, year, inflect, short_months)
    }
}

/// `DateDisplayHR`.
pub struct DateDisplayHR(InnerHR);

impl DateDisplayHR {
    pub fn new(base: DisplayBase) -> Self {
        Self(InnerHR(BaseHR(base)))
    }
}

impl DateDisplay for DateDisplayHR {
    fn base(&self) -> &DisplayBase {
        self.0.base()
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        self.0.base_mut()
    }

    fn display(&self, date: &crate::date::Date) -> String {
        self.display_formatted(date)
    }

    fn bce_str(&self) -> &str {
        self.0.bce_str()
    }

    fn get_localized_year(&self, year: String) -> String {
        self.0.get_localized_year(year)
    }

    fn format_short_month_year(
        &self,
        month: i64,
        year: &str,
        inflect: &str,
        short_months: &[Lexeme],
    ) -> String {
        self.0
            .format_short_month_year(month, year, inflect, short_months)
    }

    /// "month_name day, year", without the space before the period the translated month formats leave.
    fn dd_dformat02(&self, date_val: Dmy, inflect: &str, long_months: &[Lexeme]) -> String {
        self.0
            .dd_dformat02(date_val, inflect, long_months)
            .replace(" .", "")
    }

    /// "day month_name year", as `dd_dformat02`.
    fn dd_dformat04(&self, date_val: Dmy, inflect: &str, long_months: &[Lexeme]) -> String {
        self.0
            .dd_dformat04(date_val, inflect, long_months)
            .replace(" .", "")
    }
}
