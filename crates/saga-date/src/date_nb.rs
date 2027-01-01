//! Port of gramps/gen/datehandler/_date_nb.py
//!
//! Norwegian date parsing (`DateParserNb`) and display (`DateDisplayNb`), registered for nb_NO, nb, nn_NO, nn, norsk and Norwegian with the numerical format "%d. %b %Y". Each locale reads its own catalogue: nn and nn_NO read the Nynorsk one.

use std::sync::Arc;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, re_match};

/// The `register_datehandler` call of `_date_nb.py`.
pub const HANDLER: Handler = Handler {
    locales: &["nb_NO", "nb", "nn_NO", "nn", "norsk", "Norwegian"],
    tformat: "%d. %b %Y",
    parser: Some(|| Arc::new(ParserNb)),
    displayer: Some(|base| Box::new(DateDisplayNb::new(base))),
};

/// `DateParserNb`.
pub struct ParserNb;

impl ParserLocale for ParserNb {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = Keywords::new(&[
            ("før", Modifier::Before),
            ("innen", Modifier::Before),
            ("etter", Modifier::After),
            ("omkring", Modifier::About),
            ("omtrent", Modifier::About),
            ("ca", Modifier::About),
            ("fra", Modifier::From),
            ("til", Modifier::To),
        ]);
        // Replaces the base list instead of extending it.
        parser.bce = vec!["f Kr".to_owned()];
        parser.calendar_to_int = Keywords::complete(&[
            ("gregoriansk   ", Calendar::Gregorian),
            ("g", Calendar::Gregorian),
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
            ("estimert", Quality::Estimated),
            ("beregnet", Quality::Calculated),
        ]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let p = &mut parser.patterns;
        p.numeric = re_match(r"((\d+)[/\.\s]\s*)?((\d+)[/\.\-\s]\s*)?(\d+)\s*$", false);
        // "fra" is optional, and "--" or "–" stand for "til".
        p.span = re_match(r"(fra)?\s*(?P<start>.+)\s*(til|--|–)\s*(?P<stop>.+)", true);
        p.range = re_match(r"(mellom)\s+(?P<start>.+)\s+og\s+(?P<stop>.+)", true);
    }
}

/// `DateDisplayNb`. Its class attributes `long_months`, `short_months`, `calendar`, `_mod_str` and `_qual_str` are hidden by the catalogue's, which `DateDisplay.__init__` assigns, so they are not ported. It keeps the base `_display_gregorian`.
pub struct DateDisplayNb {
    base: DisplayBase,
}

impl DateDisplayNb {
    pub fn new(base: DisplayBase) -> Self {
        Self { base }
    }
}

impl DateDisplay for DateDisplayNb {
    fn base(&self) -> &DisplayBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.base
    }

    fn bce_str(&self) -> &str {
        "%s f Kr"
    }

    fn formats(&self) -> Vec<String> {
        [
            "ÅÅÅÅ-MM-DD (ISO)",
            "Numerisk",
            "Måned dag, år",
            "Mån Dag År",
            "Dag måned år",
            "Dag Mån År",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayNb.display`.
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
                format!("{qual_str}mellom {d1} og {d2}{scal}")
            }
            _ => {
                let text = self.display_cal(cal, start, "");
                format!("{qual_str}{}{text}{scal}", self.mod_str(modifier))
            }
        }
    }

    /// `DateDisplayNb.dd_dformat01`: the base one without leading whitespace (" 6 1789" when "%d. " loses a zero day).
    fn dd_dformat01(&self, date_val: Dmy) -> String {
        self.dd_dformat01_base(date_val).trim_start().to_owned()
    }
}
