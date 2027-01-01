//! Port of gramps/gen/datehandler/_date_zh_TW.py
//!
//! Traditional-Chinese date parsing (`DateParserZH_TW`) and display (`DateDisplayZH_TW`), registered for zh_TW, zh_HK with the numerical format "西元%Y年%m月%d日".

use std::sync::Arc;

use crate::date::{Calendar, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, prepend, re_match};

/// The `register_datehandler` call of `_date_zh_TW.py`.
pub const HANDLER: Handler = Handler {
    locales: &["zh_TW", "zh_HK"],
    tformat: "西元%Y年%m月%d日",
    parser: Some(|| Arc::new(ParserZhTw)),
    displayer: Some(|base| Box::new(DateDisplayZhTw(base))),
};

/// `DateParserZH_TW`.
pub struct ParserZhTw;

impl ParserLocale for ParserZhTw {
    fn class_tables(&self, parser: &mut DateParser) {
        // Modifiers before the date.
        parser.modifier_to_int = Keywords::new(&[
            ("以前", Modifier::Before),
            ("以後", Modifier::After),
            ("大約", Modifier::About),
            ("from", Modifier::From),
            ("to", Modifier::To),
        ]);
        // `month_to_int = DateParser.month_to_int`: the class body adds these names to the base class dictionary itself, before any prefix table is built.
        parser.month_to_int.extend(&[
            ("正", 1),
            ("一", 1),
            ("zhēngyuè", 1),
            ("二", 2),
            ("èryuè", 2),
            ("三", 3),
            ("sānyuè", 3),
            ("四", 4),
            ("sìyuè", 4),
            ("五", 5),
            ("wǔyuè", 5),
            ("六", 6),
            ("liùyuè", 6),
            ("七", 7),
            ("qīyuè", 7),
            ("八", 8),
            ("bāyuè", 8),
            ("九", 9),
            ("jiǔyuè", 9),
            ("十", 10),
            ("shíyuè", 10),
            ("十一", 11),
            ("shíyīyuè", 11),
            ("十二", 12),
            ("shí'èryuè", 12),
            ("假閏", 13),
            ("jiǎ rùn yùe", 13),
        ]);
        parser.calendar_to_int = Keywords::complete(&[
            ("陽曆", Calendar::Gregorian),
            ("g", Calendar::Gregorian),
            ("儒略曆", Calendar::Julian),
            ("j", Calendar::Julian),
            ("希伯來歷", Calendar::Hebrew),
            ("h", Calendar::Hebrew),
            ("伊斯蘭曆", Calendar::Islamic),
            ("i", Calendar::Islamic),
            ("法國共和歷", Calendar::French),
            ("f", Calendar::French),
            ("伊郎歷", Calendar::Persian),
            ("p", Calendar::Persian),
            ("瑞典歷", Calendar::Swedish),
            ("s", Calendar::Swedish),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("據估計", Quality::Estimated),
            ("據計算", Quality::Calculated),
        ]);
        // Gramps leaves these in English (a FIXME of its own).
        prepend(&mut parser.bce, &["before calendar", "negative year"]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let p = &mut parser.patterns;
        p.span = re_match(r"(自|從)\s*(?P<start>.+)\s*(至|到)\s*(?P<stop>.+)", true);
        p.range = re_match(
            r"(介於)\s*(?P<start>.+)\s*(與)\s*(?P<stop>.+)\s*(之間)",
            true,
        );
        p.numeric = re_match(r"((\d+)年\s*)?((\d+)月\s*)?(\d+)?日?\s*$", false);
    }
}

/// `DateDisplayZH_TW`: the numerical format only.
pub struct DateDisplayZhTw(pub DisplayBase);

impl DateDisplay for DateDisplayZhTw {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn display(&self, date: &crate::date::Date) -> String {
        self.display_formatted(date)
    }

    fn formats(&self) -> Vec<String> {
        vec!["年年年年-月月-日日 (ISO)".to_owned(), "數字格式".to_owned()]
    }

    /// `DateDisplayZH_TW._display_calendar`: ISO for format 0, the numerical format otherwise.
    fn display_calendar(
        &self,
        date_val: Dmy,
        _long_months: &[saga_i18n::lexeme::Lexeme],
        _short_months: Option<&[saga_i18n::lexeme::Lexeme]>,
        _inflect: &str,
    ) -> String {
        if self.base().format == 0 {
            return self.display_iso(date_val);
        }
        let value = self.dd_dformat01(date_val);
        // As in Gramps (its bug 7064), non-Gregorian calendars also use the B.C.E. notation for negative years.
        if date_val.year < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }
}
