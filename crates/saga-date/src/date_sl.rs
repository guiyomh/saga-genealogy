//! Port of gramps/gen/datehandler/_date_sl.py
//!
//! Slovenian date parsing (`DateParserSL`) and display (`DateDisplaySL`), registered for sl_SI, sl, SL, slovenščina, slovenian and Slovenian with the numerical format "%d. %m. %Y".

use std::sync::Arc;

use crate::date::{Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, prepend, re_longest_first, re_match};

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
        parser.modifier_to_int = Keywords::new(&[
            ("pred", Modifier::Before),
            ("pr.", Modifier::Before),
            ("po", Modifier::After),
            ("okoli", Modifier::About),
            ("okrog", Modifier::About),
            ("okr.", Modifier::About),
            ("ok.", Modifier::About),
            ("cca.", Modifier::About),
            ("cca", Modifier::About),
            ("circa", Modifier::About),
            ("ca.", Modifier::About),
            ("približno", Modifier::About),
            ("pribl.", Modifier::About),
            ("~", Modifier::About),
            ("od", Modifier::From),
            ("do", Modifier::To),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("ocenjeno", Quality::Estimated),
            ("oc.", Quality::Estimated),
            ("po oceni", Quality::Estimated),
            ("izračunano", Quality::Calculated),
            ("izrač.", Quality::Calculated),
            ("po izračunu", Quality::Calculated),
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
        let mon_str = re_longest_first(parser.month_to_int.words());
        let jmon_str = re_longest_first(parser.hebrew_to_int.words());
        let p = &mut parser.patterns;
        p.gregorian.month_within = re_match(
            &format!(r"(\d+)?\.?\s*?{mon_str}\.?\s*((\d+)(/\d+)?)?\s*\.?$"),
            true,
        );
        p.numeric = re_match(r"((\d+)[/\.-])?\s*((\d+)[/\.-])?\s*(\d+)\.?$", false);
        p.span = re_match(r"od\s+(?P<start>.+)\s+do\s+(?P<stop>.+)", true);
        p.range = re_match(r"med\s+(?P<start>.+)\s+in\s+(?P<stop>.+)", true);
        p.hebrew.month_within =
            re_match(&format!(r"(\d+)?.?\s+?{jmon_str}\s*((\d+)(/\d+)?)?"), true);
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
