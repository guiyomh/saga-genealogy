//! Port of gramps/gen/datehandler/_date_zh_CN.py
//!
//! Simplified-Chinese date parsing (`DateParserZH_CN`) and display (`DateDisplayZH_CN`), registered for zh_CN, zh_SG, zh, chinese, Chinese with the numerical format "%Y年%m月%d日".

use std::sync::Arc;

use crate::date::{Calendar, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_match};

/// The `register_datehandler` call of `_date_zh_CN.py`.
pub const HANDLER: Handler = Handler {
    locales: &["zh_CN", "zh_SG", "zh", "chinese", "Chinese"],
    tformat: "%Y年%m月%d日",
    parser: Some(|| Arc::new(ParserZhCn)),
    displayer: Some(|base| Box::new(DateDisplayZhCn(base))),
};

/// `DateParserZH_CN`.
pub struct ParserZhCn;

impl ParserLocale for ParserZhCn {
    fn class_tables(&self, parser: &mut DateParser) {
        // Modifiers before the date.
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("以前", Modifier::Before as i64),
            ("以后", Modifier::After as i64),
            ("大约", Modifier::About as i64),
            ("从", Modifier::From as i64),
            ("到", Modifier::To as i64),
        ]);
        // `month_to_int = DateParser.month_to_int`: the class body adds these names to the base class dictionary itself, before any prefix table is built.
        let months: &[(&str, i64)] = &[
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
        ];
        for (name, month) in months {
            parser.month_to_int.insert((*name).to_owned(), *month);
        }
        // A class attribute of its own: it shadows the base class dictionary, which still receives the prefix table.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("阳历", Calendar::Gregorian.code()),
            ("g", Calendar::Gregorian.code()),
            ("儒略历", Calendar::Julian.code()),
            ("j", Calendar::Julian.code()),
            ("希伯来历", Calendar::Hebrew.code()),
            ("h", Calendar::Hebrew.code()),
            ("伊斯兰历", Calendar::Islamic.code()),
            ("i", Calendar::Islamic.code()),
            ("法国共和历", Calendar::French.code()),
            ("f", Calendar::French.code()),
            ("伊郎历", Calendar::Persian.code()),
            ("p", Calendar::Persian.code()),
            ("瑞典历", Calendar::Swedish.code()),
            ("s", Calendar::Swedish.code()),
        ]));
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("据估计", Quality::Estimated as i64),
            ("据计算", Quality::Calculated as i64),
        ]);
        // Gramps leaves these in English (a FIXME of its own).
        let mut bce: Vec<String> = vec!["before calendar".to_owned(), "negative year".to_owned()];
        bce.append(&mut parser.bce);
        parser.bce = bce;
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let p = &mut parser.patterns;
        p.span = re_match(r"(自)\s*(?P<start>.+)\s*(至)\s*(?P<stop>.+)", true);
        p.range = re_match(
            r"(介于)\s*(?P<start>.+)\s*(与)\s*(?P<stop>.+)\s*(之间)",
            true,
        );
        p.numeric = re_match(r"((\d+)年\s*)?((\d+)月\s*)?(\d+)?日?\s*$", false);
    }
}

/// `DateDisplayZH_CN`: the numerical format only.
pub struct DateDisplayZhCn(pub DisplayBase);

impl DateDisplay for DateDisplayZhCn {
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
        vec!["年年年年-月月-日日 (ISO)".to_owned(), "数字格式".to_owned()]
    }

    /// `DateDisplayZH_CN._display_calendar`: ISO for format 0, the numerical format otherwise.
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
