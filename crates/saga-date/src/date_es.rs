//! Port of gramps/gen/datehandler/_date_es.py
//!
//! Spanish date parsing (`DateParserES`) and display (`DateDisplayES`), registered for es_ES, es, spanish and Spanish with the numerical format "%d/%m/%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, re_match};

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
        parser.modifier_to_int = Keywords::new(&[
            ("antes de", Modifier::Before),
            ("antes", Modifier::Before),
            ("ant.", Modifier::Before),
            ("ant", Modifier::Before),
            ("después de", Modifier::After),
            ("después", Modifier::After),
            ("desp.", Modifier::After),
            ("desp", Modifier::After),
            ("aprox.", Modifier::About),
            ("aprox", Modifier::About),
            ("apr.", Modifier::About),
            ("apr", Modifier::About),
            ("circa", Modifier::About),
            ("ca.", Modifier::About),
            ("ca", Modifier::About),
            ("c.", Modifier::About),
            ("hacia", Modifier::About),
            ("desde", Modifier::From),
            ("hasta", Modifier::To),
        ]);
        parser.calendar_to_int = Keywords::complete(&[
            ("gregoriano", Calendar::Gregorian),
            ("g", Calendar::Gregorian),
            ("juliano", Calendar::Julian),
            ("j", Calendar::Julian),
            ("hebreo", Calendar::Hebrew),
            ("h", Calendar::Hebrew),
            ("islámico", Calendar::Islamic),
            ("i", Calendar::Islamic),
            ("revolucionario", Calendar::French),
            ("r", Calendar::French),
            ("persa", Calendar::Persian),
            ("p", Calendar::Persian),
            ("swedish", Calendar::Swedish),
            ("s", Calendar::Swedish),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("estimado", Quality::Estimated),
            ("est.", Quality::Estimated),
            ("est", Quality::Estimated),
            ("calc.", Quality::Calculated),
            ("calc", Quality::Calculated),
            ("calculado", Quality::Calculated),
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
