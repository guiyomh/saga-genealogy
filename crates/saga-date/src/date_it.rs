//! Port of gramps/gen/datehandler/_date_it.py
//!
//! Italian date parsing (`DateParserIT`) and display (`DateDisplayIT`), registered for it_IT, it, italian, Italian and it_CH with the numerical format "%d/%m/%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, re_match};

/// The `register_datehandler` call of `_date_it.py`.
pub const HANDLER: Handler = Handler {
    locales: &["it_IT", "it", "italian", "Italian", "it_CH"],
    tformat: "%d/%m/%Y",
    parser: Some(|| Arc::new(ParserIT)),
    displayer: Some(|base| Box::new(DateDisplayIT(base))),
};

/// `DateParserIT`.
pub struct ParserIT;

impl ParserLocale for ParserIT {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = Keywords::new(&[
            ("prima del", Modifier::Before),
            ("prima", Modifier::Before),
            ("dopo del", Modifier::After),
            ("dopo il", Modifier::After),
            ("dopo", Modifier::After),
            ("approssimativamente", Modifier::About),
            ("apross.", Modifier::About),
            ("apross", Modifier::About),
            ("circa nel", Modifier::About),
            ("circa il", Modifier::About),
            ("circa", Modifier::About),
            ("ca.", Modifier::About),
            ("ca", Modifier::About),
            ("c.", Modifier::About),
            ("da", Modifier::From),
            ("a", Modifier::To),
        ]);
        parser.calendar_to_int = Keywords::complete(&[
            ("gregoriano", Calendar::Gregorian),
            ("g", Calendar::Gregorian),
            ("giuliano", Calendar::Julian),
            ("j", Calendar::Julian),
            ("ebraico", Calendar::Hebrew),
            ("e", Calendar::Hebrew),
            ("islamico", Calendar::Islamic),
            ("i", Calendar::Islamic),
            ("rivoluzionario", Calendar::French),
            ("r", Calendar::French),
            ("persiano", Calendar::Persian),
            ("p", Calendar::Persian),
            ("svedese", Calendar::Swedish),
            ("s", Calendar::Swedish),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("stimata", Quality::Estimated),
            ("st.", Quality::Estimated),
            ("st", Quality::Estimated),
            ("calcolata", Quality::Calculated),
            ("calc.", Quality::Calculated),
            ("calc", Quality::Calculated),
        ]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let p = &mut parser.patterns;
        p.span = re_match(r"(dal|da)\s+(?P<start>.+)\s+(al|a)\s+(?P<stop>.+)", true);
        p.range = re_match(r"(tra|fra)\s+(?P<start>.+)\s+(e)\s+(?P<stop>.+)", true);
    }
}

/// `DateDisplayIT`. Its class attributes `long_months`, `short_months`, `calendar`, `_mod_str`, `_qual_str` and `french` are hidden by the instance attributes `DateDisplay.__init__` sets from the catalogue; `formats` is not.
pub struct DateDisplayIT(pub DisplayBase);

impl DateDisplay for DateDisplayIT {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn formats(&self) -> Vec<String> {
        [
            "AAAA-MM-DD (ISO)",
            "Numerico",
            "Mese Giorno Anno",
            "MES Giorno, Anno",
            "Giorno Mese Anno",
            "Giorno MES Anno",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayIT.display`.
    fn display(&self, date: &Date) -> String {
        let modifier = date.get_modifier();
        let cal = date.get_calendar();
        let start = date.get_start_date();
        let newyear = date.get_new_year();
        let qual_str = self.qual_str(date.get_quality());
        if modifier == Modifier::TextOnly {
            return date.get_text().to_owned();
        }
        if start == Date::EMPTY {
            return String::new();
        }
        let compound = |first: &str, second: &str| {
            let d1 = self.display_cal(cal, start, "");
            let d2 = self.display_cal(cal, date.get_stop_date(), "");
            let scal = self.format_extras(cal, newyear);
            format!("{qual_str}{first} {d1} {second} {d2}{scal}")
        };
        match modifier {
            Modifier::Span => compound("dal", "al"),
            Modifier::Range => compound("tra", "e"),
            _ => {
                let text = self.display_cal(cal, start, "");
                let scal = self.format_extras(cal, newyear);
                format!("{qual_str}{}{text}{scal}", self.mod_str(modifier))
            }
        }
    }
}
