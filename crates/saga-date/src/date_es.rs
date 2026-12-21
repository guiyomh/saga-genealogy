//! Port of gramps/gen/datehandler/_date_es.py
//!
//! Spanish date parsing (`DateParserES`) and display (`DateDisplayES`), registered for es_ES, es, spanish and Spanish with the numerical format "%d/%m/%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_match};

/// The `register_datehandler` call of `_date_es.py`.
pub const HANDLER: Handler = Handler {
    locales: &["es_ES", "es", "spanish", "Spanish"],
    tformat: "%d/%m/%Y",
    parser: Some(|| Arc::new(ParserES)),
    displayer: Some(|base| Box::new(DateDisplayES(base))),
};

/// `DateParserES`.
pub struct ParserES;

impl ParserLocale for ParserES {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("antes de", Modifier::Before as i64),
            ("antes", Modifier::Before as i64),
            ("ant.", Modifier::Before as i64),
            ("ant", Modifier::Before as i64),
            ("después de", Modifier::After as i64),
            ("después", Modifier::After as i64),
            ("desp.", Modifier::After as i64),
            ("desp", Modifier::After as i64),
            ("aprox.", Modifier::About as i64),
            ("aprox", Modifier::About as i64),
            ("apr.", Modifier::About as i64),
            ("apr", Modifier::About as i64),
            ("circa", Modifier::About as i64),
            ("ca.", Modifier::About as i64),
            ("ca", Modifier::About as i64),
            ("c.", Modifier::About as i64),
            ("hacia", Modifier::About as i64),
            ("desde", Modifier::From as i64),
            ("hasta", Modifier::To as i64),
        ]);
        // A class attribute of its own: it shadows the base class dictionary that receives the prefix tables.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("gregoriano", Calendar::Gregorian.code()),
            ("g", Calendar::Gregorian.code()),
            ("juliano", Calendar::Julian.code()),
            ("j", Calendar::Julian.code()),
            ("hebreo", Calendar::Hebrew.code()),
            ("h", Calendar::Hebrew.code()),
            ("islámico", Calendar::Islamic.code()),
            ("i", Calendar::Islamic.code()),
            ("revolucionario", Calendar::French.code()),
            ("r", Calendar::French.code()),
            ("persa", Calendar::Persian.code()),
            ("p", Calendar::Persian.code()),
            ("swedish", Calendar::Swedish.code()),
            ("s", Calendar::Swedish.code()),
        ]));
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("estimado", Quality::Estimated as i64),
            ("est.", Quality::Estimated as i64),
            ("est", Quality::Estimated as i64),
            ("calc.", Quality::Calculated as i64),
            ("calc", Quality::Calculated as i64),
            ("calculado", Quality::Calculated as i64),
        ]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let p = &mut parser.patterns;
        p.span = re_match(r"(de)\s+(?P<start>.+)\s+(a)\s+(?P<stop>.+)", true);
        p.range = re_match(
            r"(entre|ent\.|ent)\s+(?P<start>.+)\s+(y)\s+(?P<stop>.+)",
            true,
        );
    }
}

/// `DateDisplayES`. Its class attributes `short_months`, `calendar`, `_mod_str` and `_qual_str` are hidden by the instance attributes `DateDisplay.__init__` sets from the catalogue; `formats` is not.
pub struct DateDisplayES(pub DisplayBase);

impl DateDisplay for DateDisplayES {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn formats(&self) -> Vec<String> {
        [
            "AAAA-MM-DD (ISO)",
            "Numérica",
            "Mes Día, Año",
            "MES Día, Año",
            "Día Mes, Año",
            "Día MES, Año",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayES.display`.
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
            Modifier::Span => compound("de", "a"),
            Modifier::Range => compound("entre", "y"),
            _ => {
                let text = self.display_cal(cal, start, "");
                let scal = self.format_extras(cal, newyear);
                format!("{qual_str}{}{text}{scal}", self.mod_str(modifier))
            }
        }
    }
}
