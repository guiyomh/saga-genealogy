//! Port of gramps/gen/datehandler/_date_da.py
//!
//! Danish date parsing (`DateParserDa`) and display (`DateDisplayDa`), registered for da_DK, da, dansk and Danish with the numerical format "%d-%m-%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, re_match};

/// The `register_datehandler` call of `_date_da.py`.
pub const HANDLER: Handler = Handler {
    locales: &["da_DK", "da", "dansk", "Danish"],
    tformat: "%d-%m-%Y",
    parser: Some(|| Arc::new(ParserDa)),
    displayer: Some(|base| Box::new(DateDisplayDa::new(base))),
};

/// `DateParserDa`.
pub struct ParserDa;

impl ParserLocale for ParserDa {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = Keywords::new(&[
            ("før", Modifier::Before),
            ("inden", Modifier::Before),
            ("efter", Modifier::After),
            ("omkring", Modifier::About),
            ("ca.", Modifier::About),
            ("fra", Modifier::From),
            ("til", Modifier::To),
        ]);
        // Replaces the base list instead of extending it.
        parser.bce = vec!["f Kr".to_owned()];
        parser.calendar_to_int = Keywords::complete(&[
            ("gregoriansk   ", Calendar::Gregorian),
            ("g", Calendar::Gregorian),
            ("juliansk tidsregning", Calendar::Julian),
            ("juliansk", Calendar::Julian),
            ("j", Calendar::Julian),
            ("hebraisk", Calendar::Hebrew),
            ("h", Calendar::Hebrew),
            ("islamisk", Calendar::Islamic),
            ("muslimsk", Calendar::Islamic),
            ("i", Calendar::Islamic),
            ("fransk", Calendar::French),
            ("fransk republikansk", Calendar::French),
            ("f", Calendar::French),
            ("persisk", Calendar::Persian),
            ("p", Calendar::Persian),
            ("svensk", Calendar::Swedish),
            ("s", Calendar::Swedish),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("estimeret", Quality::Estimated),
            ("anslået", Quality::Estimated),
            ("beregnet", Quality::Calculated),
        ]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let p = &mut parser.patterns;
        // "fra" is optional, and "--" or "–" stand for "til".
        p.span = re_match(r"(fra)?\s*(?P<start>.+)\s*(til|--|–)\s*(?P<stop>.+)", true);
        p.range = re_match(r"(mellem)\s+(?P<start>.+)\s+og\s+(?P<stop>.+)", true);
    }
}

/// `DateDisplayDa`. Its class attributes `long_months`, `short_months`, `calendar`, `_mod_str` and `_qual_str` are hidden by the catalogue's, which `DateDisplay.__init__` assigns, so they are not ported. It keeps the base `_display_gregorian`.
pub struct DateDisplayDa {
    base: DisplayBase,
}

impl DateDisplayDa {
    pub fn new(base: DisplayBase) -> Self {
        Self { base }
    }
}

impl DateDisplay for DateDisplayDa {
    fn base(&self) -> &DisplayBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.base
    }

    fn bce_str(&self) -> &str {
        "%s f. Kr."
    }

    fn formats(&self) -> Vec<String> {
        [
            "ÅÅÅÅ-MM-DD (ISO)",
            "Numerisk",
            "Måned dag, år",
            "Md Dag År",
            "Dag måned år",
            "Dag md År",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayDa.display`.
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
                format!("{qual_str}fra {d1} til {d2}{scal}")
            }
            Modifier::Range => {
                let d1 = self.display_cal(cal, start, "");
                let d2 = self.display_cal(cal, date.get_stop_date(), "");
                format!("{qual_str}mellem {d1} og {d2}{scal}")
            }
            _ => {
                let text = self.display_cal(cal, start, "");
                format!("{qual_str}{}{text}{scal}", self.mod_str(modifier))
            }
        }
    }
}
