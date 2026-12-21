//! Port of gramps/gen/datehandler/_date_nb.py
//!
//! Norwegian date parsing (`DateParserNb`) and display (`DateDisplayNb`), registered for nb_NO, nb, nn_NO, nn, norsk and Norwegian with the numerical format "%d. %b %Y". Each locale reads its own catalogue: nn and nn_NO read the Nynorsk one.

use std::sync::Arc;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_match};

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
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("før", Modifier::Before as i64),
            ("innen", Modifier::Before as i64),
            ("etter", Modifier::After as i64),
            ("omkring", Modifier::About as i64),
            ("omtrent", Modifier::About as i64),
            ("ca", Modifier::About as i64),
            ("fra", Modifier::From as i64),
            ("til", Modifier::To as i64),
        ]);
        // Replaces the base list instead of extending it.
        parser.bce = vec!["f Kr".to_owned()];
        // A class attribute of its own: `self.calendar_to_int` no longer reads the translated names of the prefix table.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("gregoriansk   ", Calendar::Gregorian.code()),
            ("g", Calendar::Gregorian.code()),
            ("juliansk", Calendar::Julian.code()),
            ("j", Calendar::Julian.code()),
            ("hebraisk", Calendar::Hebrew.code()),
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
            ("estimert", Quality::Estimated as i64),
            ("beregnet", Quality::Calculated as i64),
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
