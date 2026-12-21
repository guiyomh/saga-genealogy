//! Port of gramps/gen/datehandler/_date_sl.py
//!
//! Slovenian date parsing (`DateParserSL`) and display (`DateDisplaySL`), registered for sl_SI, sl, SL, slovenščina, slovenian and Slovenian with the numerical format "%d. %m. %Y".

use std::sync::Arc;

use crate::date::{Modifier, Quality};
use crate::date_ru::prepend;
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};

/// The `register_datehandler` call of `_date_sl.py`.
pub const HANDLER: Handler = Handler {
    locales: &["sl_SI", "sl", "SL", "slovenščina", "slovenian", "Slovenian"],
    tformat: "%d. %m. %Y",
    parser: Some(|| Arc::new(ParserSL)),
    displayer: Some(|base| Box::new(DateDisplaySL(base))),
};

/// `DateParserSL`.
pub struct ParserSL;

impl ParserLocale for ParserSL {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("pred", Modifier::Before as i64),
            ("pr.", Modifier::Before as i64),
            ("po", Modifier::After as i64),
            ("okoli", Modifier::About as i64),
            ("okrog", Modifier::About as i64),
            ("okr.", Modifier::About as i64),
            ("ok.", Modifier::About as i64),
            ("cca.", Modifier::About as i64),
            ("cca", Modifier::About as i64),
            ("circa", Modifier::About as i64),
            ("ca.", Modifier::About as i64),
            ("približno", Modifier::About as i64),
            ("pribl.", Modifier::About as i64),
            ("~", Modifier::About as i64),
            ("od", Modifier::From as i64),
            ("do", Modifier::To as i64),
        ]);
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("ocenjeno", Quality::Estimated as i64),
            ("oc.", Quality::Estimated as i64),
            ("po oceni", Quality::Estimated as i64),
            ("izračunano", Quality::Calculated as i64),
            ("izrač.", Quality::Calculated as i64),
            ("po izračunu", Quality::Calculated as i64),
        ]);
        prepend(
            &mut parser.bce,
            &[
                "pred našim štetjem",
                "pred Kristusom",
                "p.n.š.",
                "p. n. š.",
                "pr.Kr.",
                "pr. Kr.",
            ],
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
        p.numeric = re_match(r"((\d+)[/\.-])?\s*((\d+)[/\.-])?\s*(\d+)\.?$", false);
        p.span = re_match(r"od\s+(?P<start>.+)\s+do\s+(?P<stop>.+)", true);
        p.range = re_match(r"med\s+(?P<start>.+)\s+in\s+(?P<stop>.+)", true);
        p.jtext2 = re_match(&format!(r"(\d+)?.?\s+?{jmon_str}\s*((\d+)(/\d+)?)?"), true);
    }
}

/// `DateDisplaySL`.
pub struct DateDisplaySL(pub DisplayBase);

impl DateDisplay for DateDisplaySL {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn display(&self, date: &crate::date::Date) -> String {
        self.display_formatted(date)
    }

    fn bce_str(&self) -> &str {
        "%s pr.Kr."
    }
}
