//! Port of gramps/gen/datehandler/_date_cs.py
//!
//! Czech date parsing (`DateParserCZ`) and display (`DateDisplayCZ`), registered for cs_CZ, cs, CS and Czech with the numerical format "%-d.%-m.%Y", which `register_datehandler` turns into "%/d.%/m.%Y".

use std::sync::Arc;

use crate::date::{Modifier, Quality};
use crate::date_ru::prepend;
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};

/// The `register_datehandler` call of `_date_cs.py`.
pub const HANDLER: Handler = Handler {
    locales: &["cs_CZ", "cs", "CS", "Czech"],
    tformat: "%/d.%/m.%Y",
    parser: Some(|| Arc::new(ParserCZ)),
    displayer: Some(|base| Box::new(DateDisplayCZ::new(base))),
};

/// `DateParserCZ`.
pub struct ParserCZ;

impl ParserLocale for ParserCZ {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("před", Modifier::Before as i64),
            ("kolem", Modifier::About as i64),
            ("po", Modifier::After as i64),
            ("od", Modifier::From as i64),
            ("do", Modifier::To as i64),
        ]);
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("přibližně", Quality::Estimated as i64),
            ("odhadem", Quality::Estimated as i64),
            ("odh.", Quality::Estimated as i64),
            ("vypočteno", Quality::Calculated as i64),
            ("vypočtené", Quality::Calculated as i64),
            ("vyp.", Quality::Calculated as i64),
        ]);
        prepend(
            &mut parser.bce,
            &[
                "před naším letopočtem",
                "před Kristem",
                "př. n. l.",
                "př. Kr.",
            ],
        );
    }

    /// Gramps bug 9739: the locale format "%-d.%-m.%Y" arrives as "%/d.%/m.%Y".
    fn dhformat_changed(&self, parser: &mut DateParser) {
        parser.dhformat = parser.dhformat.replace('/', "");
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let mon_str = re_longest_first(parser.month_to_int_view().keys());
        let p = &mut parser.patterns;
        p.text2 = re_match(
            &format!(r"(\d+)?\.?\s+?{mon_str}\.?\s*((\d+)(/\d+)?)?\s*$"),
            true,
        );
        p.span = re_match(r"(od)\s+(?P<start>.+)\s+(do)\s+(?P<stop>.+)", true);
        p.range = re_match(r"(mezi)\s+(?P<start>.+)\s+(a)\s+(?P<stop>.+)", true);
    }
}

/// `DateDisplayCZ`.
pub struct DateDisplayCZ(pub DisplayBase);

impl DateDisplayCZ {
    pub fn new(mut base: DisplayBase) -> Self {
        // formats_changed: Gramps bug 9537, as in the parser.
        base.dhformat = base.dhformat.replace('/', "");
        Self(base)
    }
}

impl DateDisplay for DateDisplayCZ {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn display(&self, date: &crate::date::Date) -> String {
        self.display_formatted(date)
    }
}
