//! Port of gramps/gen/datehandler/_date_ca.py
//!
//! Catalan date parsing (`DateParserCA`) and display (`DateDisplayCA`), registered for ca_ES, ca, català, Catalan, ca_FR, ca_AD and ca_IT with the numerical format "%d/%m/%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, re_match};

/// The `register_datehandler` call of `_date_ca.py`.
pub const HANDLER: Handler = Handler {
    locales: &[
        "ca_ES", "ca", "català", "Catalan", "ca_FR", "ca_AD", "ca_IT",
    ],
    tformat: "%d/%m/%Y",
    parser: Some(|| Arc::new(ParserCA)),
    displayer: Some(|base| Box::new(DateDisplayCA(base))),
};

/// `DateParserCA`.
pub struct ParserCA;

impl ParserLocale for ParserCA {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = Keywords::new(&[
            ("abans de", Modifier::Before),
            ("abans", Modifier::Before),
            ("ab.", Modifier::Before),
            ("després de", Modifier::After),
            ("després", Modifier::After),
            ("desp.", Modifier::After),
            ("desp", Modifier::After),
            ("aprox.", Modifier::About),
            ("aprox", Modifier::About),
            ("circa", Modifier::About),
            ("ca.", Modifier::About),
            ("ca", Modifier::About),
            ("c.", Modifier::About),
            ("cap a", Modifier::About),
            ("al voltant", Modifier::About),
            ("al voltant de", Modifier::About),
            ("des de", Modifier::From),
            ("fins", Modifier::To),
        ]);
        parser.calendar_to_int = Keywords::complete(&[
            ("gregorià", Calendar::Gregorian),
            ("g", Calendar::Gregorian),
            ("julià", Calendar::Julian),
            ("j", Calendar::Julian),
            ("hebreu", Calendar::Hebrew),
            ("h", Calendar::Hebrew),
            ("islàmic", Calendar::Islamic),
            ("i", Calendar::Islamic),
            ("revolucionari", Calendar::French),
            ("r", Calendar::French),
            ("persa", Calendar::Persian),
            ("p", Calendar::Persian),
            ("swedish", Calendar::Swedish),
            ("s", Calendar::Swedish),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("estimat", Quality::Estimated),
            ("est.", Quality::Estimated),
            ("est", Quality::Estimated),
            ("calc.", Quality::Calculated),
            ("calc", Quality::Calculated),
            ("calculat", Quality::Calculated),
        ]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let p = &mut parser.patterns;
        p.span = re_match(r"(des de)\s+(?P<start>.+)\s+(fins a)\s+(?P<stop>.+)", true);
        p.range = re_match(
            r"(entre|ent\.|ent)\s+(?P<start>.+)\s+(i)\s+(?P<stop>.+)",
            true,
        );
    }
}

/// `DateDisplayCA`. Its class attributes `long_months`, `short_months`, `calendar`, `_mod_str`, `_qual_str` and `french` are hidden by the instance attributes `DateDisplay.__init__` sets from the catalogue; `formats` is not.
pub struct DateDisplayCA(pub DisplayBase);

impl DateDisplay for DateDisplayCA {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn formats(&self) -> Vec<String> {
        [
            "AAAA-MM-DD (ISO)",
            "Numèrica",
            "Mes Dia, Any",
            "MES Dia, Any",
            "Dia Mes, Any",
            "Dia MES, Any",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayCA.display`.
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
            Modifier::Span => compound("des de", "fins a"),
            Modifier::Range => compound("entre", "i"),
            _ => {
                let text = self.display_cal(cal, start, "");
                let scal = self.format_extras(cal, newyear);
                format!("{qual_str}{}{text}{scal}", self.mod_str(modifier))
            }
        }
    }
}
