//! Port of gramps/gen/datehandler/_date_sk.py
//!
//! Slovak date parsing (`DateParserSK`) and display (`DateDisplaySK`), registered for sk_SK, sk, SK and Slovak with the numerical format "%d.%m.%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_match};

/// The `register_datehandler` call of `_date_sk.py`.
pub const HANDLER: Handler = Handler {
    locales: &["sk_SK", "sk", "SK", "Slovak"],
    tformat: "%d.%m.%Y",
    parser: Some(|| Arc::new(ParserSK)),
    displayer: Some(|base| Box::new(DateDisplaySK(base))),
};

/// `DateParserSK`.
pub struct ParserSK;

impl ParserLocale for ParserSK {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("pred", Modifier::Before as i64),
            ("po", Modifier::After as i64),
            ("asi", Modifier::About as i64),
            ("okolo", Modifier::About as i64),
            ("pribl.", Modifier::About as i64),
            ("od", Modifier::From as i64),
            ("do", Modifier::To as i64),
        ]);
        // A class attribute of its own: it shadows `DateParser.calendar_to_int`, which receives the prefix table.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("gregoriánsky", Calendar::Gregorian.code()),
            ("g", Calendar::Gregorian.code()),
            ("juliánsky", Calendar::Julian.code()),
            ("j", Calendar::Julian.code()),
            ("hebrejský", Calendar::Hebrew.code()),
            ("h", Calendar::Hebrew.code()),
            ("islamský", Calendar::Islamic.code()),
            ("i", Calendar::Islamic.code()),
            ("republikánsky", Calendar::French.code()),
            ("r", Calendar::French.code()),
            ("perzský", Calendar::Persian.code()),
            ("p", Calendar::Persian.code()),
            ("švédsky", Calendar::Swedish.code()),
            ("s", Calendar::Swedish.code()),
        ]));
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("odhadovaný", Quality::Estimated as i64),
            ("odh.", Quality::Estimated as i64),
            ("vypočítaný", Quality::Calculated as i64),
            ("vyp.", Quality::Calculated as i64),
        ]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let p = &mut parser.patterns;
        p.span = re_match(r"(od)\s+(?P<start>.+)\s+(do)\s+(?P<stop>.+)", true);
        p.range = re_match(r"(medzi)\s+(?P<start>.+)\s+(a)\s+(?P<stop>.+)", true);
    }
}

/// The `display` method that `_date_sk.py`, `_date_bg.py`, `_date_pl.py` and `_date_sr.py` define: no inflection, fixed words around spans and ranges, and the modifier and quality words of the catalogue (their class attributes `_mod_str` and `_qual_str` are hidden by those `DateDisplay.__init__` assigns).
pub(crate) fn display_words<D: DateDisplay + ?Sized>(
    dd: &D,
    date: &Date,
    span: (&str, &str),
    range: (&str, &str),
) -> String {
    let modifier = date.get_modifier();
    let cal = date.get_calendar();
    let start = date.get_start_date();
    let newyear = date.get_new_year();
    let qual_str = dd.qual_str(date.get_quality());
    if modifier == Modifier::TextOnly {
        return date.get_text().to_owned();
    }
    if start == Date::EMPTY {
        return String::new();
    }
    let words = match modifier {
        Modifier::Span => Some(span),
        Modifier::Range => Some(range),
        _ => None,
    };
    if let Some((word1, word2)) = words {
        let d1 = dd.display_cal(cal, start, "");
        let d2 = dd.display_cal(cal, date.get_stop_date(), "");
        let scal = dd.format_extras(cal, newyear);
        return format!("{qual_str}{word1} {d1} {word2} {d2}{scal}");
    }
    let text = dd.display_cal(cal, start, "");
    let scal = dd.format_extras(cal, newyear);
    format!("{qual_str}{}{text}{scal}", dd.mod_str(modifier))
}

/// `DateDisplaySK`.
pub struct DateDisplaySK(pub DisplayBase);

impl DateDisplay for DateDisplaySK {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn display(&self, date: &Date) -> String {
        display_words(self, date, ("od", "do"), ("medzi", "a"))
    }

    fn formats(&self) -> Vec<String> {
        [
            "RRRR-MM-DD (ISO)",
            "numerický",
            "Mesiac Deň, Rok",
            "MES Deň, Rok",
            "Deň, Mesiac, Rok",
            "Deň MES Rok",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }
}
