//! Port of gramps/gen/datehandler/_date_it.py
//!
//! Italian date parsing (`DateParserIT`) and display (`DateDisplayIT`), registered for it_IT, it, italian, Italian and it_CH with the numerical format "%d/%m/%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_match};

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
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("prima del", Modifier::Before as i64),
            ("prima", Modifier::Before as i64),
            ("dopo del", Modifier::After as i64),
            ("dopo il", Modifier::After as i64),
            ("dopo", Modifier::After as i64),
            ("approssimativamente", Modifier::About as i64),
            ("apross.", Modifier::About as i64),
            ("apross", Modifier::About as i64),
            ("circa nel", Modifier::About as i64),
            ("circa il", Modifier::About as i64),
            ("circa", Modifier::About as i64),
            ("ca.", Modifier::About as i64),
            ("ca", Modifier::About as i64),
            ("c.", Modifier::About as i64),
            ("da", Modifier::From as i64),
            ("a", Modifier::To as i64),
        ]);
        // A class attribute of its own: it shadows the base class dictionary that receives the prefix tables.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("gregoriano", Calendar::Gregorian.code()),
            ("g", Calendar::Gregorian.code()),
            ("giuliano", Calendar::Julian.code()),
            ("j", Calendar::Julian.code()),
            ("ebraico", Calendar::Hebrew.code()),
            ("e", Calendar::Hebrew.code()),
            ("islamico", Calendar::Islamic.code()),
            ("i", Calendar::Islamic.code()),
            ("rivoluzionario", Calendar::French.code()),
            ("r", Calendar::French.code()),
            ("persiano", Calendar::Persian.code()),
            ("p", Calendar::Persian.code()),
            ("svedese", Calendar::Swedish.code()),
            ("s", Calendar::Swedish.code()),
        ]));
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("stimata", Quality::Estimated as i64),
            ("st.", Quality::Estimated as i64),
            ("st", Quality::Estimated as i64),
            ("calcolata", Quality::Calculated as i64),
            ("calc.", Quality::Calculated as i64),
            ("calc", Quality::Calculated as i64),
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
