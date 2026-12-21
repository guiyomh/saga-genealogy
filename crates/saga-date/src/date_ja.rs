//! Port of gramps/gen/datehandler/_date_ja.py
//!
//! Japanese date parsing (`DateParserJA`) and display (`DateDisplayJA`), registered for ja_JP, ja, japanese and Japanese with the numerical format "%Y年%m月%d日".

use std::sync::Arc;

use crate::date::{Calendar, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};

/// The `register_datehandler` call of `_date_ja.py`.
pub const HANDLER: Handler = Handler {
    locales: &["ja_JP", "ja", "japanese", "Japanese"],
    tformat: "%Y年%m月%d日",
    parser: Some(|| Arc::new(ParserJA)),
    displayer: Some(|base| Box::new(DateDisplayJA::new(base))),
};

/// `DateParserJA`.
///
/// Its `month_to_int` is the base class dictionary itself (`month_to_int = DateParser.month_to_int`), so it has no table of its own.
pub struct ParserJA;

impl ParserLocale for ParserJA {
    fn class_tables(&self, parser: &mut DateParser) {
        // Modifiers after the date.
        parser.modifier_after_to_int = OrderedTable::from_pairs(&[
            ("以前", Modifier::Before as i64),
            ("以降", Modifier::After as i64),
            ("頃", Modifier::About as i64),
            ("ごろ", Modifier::About as i64),
            ("from", Modifier::From as i64),
            ("to", Modifier::To as i64),
        ]);
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("およそ", Quality::Estimated as i64),
            ("ごろ", Quality::Estimated as i64),
            ("位", Quality::Estimated as i64),
            ("の見積り", Quality::Estimated as i64),
            ("計算上", Quality::Calculated as i64),
        ]);
        let mut bce: Vec<String> = vec!["紀元前".to_owned(), "BC".to_owned()];
        bce.append(&mut parser.bce);
        parser.bce = bce;
    }

    /// After `DateParser.init_strings`, `DateParserJA.init_strings` adds calendar and month names to the base class dictionaries. The regular expressions already built do not contain them, and `_cal` is rebuilt from the `_cal_str` built before; only the lookups of a matched name see them (and, in Gramps, the parsers built later in the same process).
    fn after_init_strings(&self, parser: &mut DateParser) {
        let cal_str = re_longest_first(parser.calendar_to_int_view().keys());
        let qual_str = re_longest_first(parser.quality_to_int.keys());
        let calendars: &[(&str, Calendar)] = &[
            ("グレゴリオ暦", Calendar::Gregorian),
            ("g", Calendar::Gregorian),
            ("ユリウス暦", Calendar::Julian),
            ("j", Calendar::Julian),
            ("ユダヤ暦", Calendar::Hebrew),
            ("h", Calendar::Hebrew),
            ("ヒジュラ暦", Calendar::Islamic),
            ("i", Calendar::Islamic),
            ("フランス革命暦", Calendar::French),
            ("共和暦", Calendar::French),
            ("f", Calendar::French),
            ("イラン暦", Calendar::Persian),
            ("p", Calendar::Persian),
            ("スウェーデン暦", Calendar::Swedish),
            ("s", Calendar::Swedish),
        ];
        for (name, cal) in calendars {
            parser
                .calendar_to_int
                .insert((*name).to_owned(), cal.code());
        }
        let months: &[(&str, i64)] = &[
            ("一月", 1),
            ("ichigatsu", 1),
            ("睦月", 1),
            ("mutsuki", 1),
            ("二月", 2),
            ("nigatsu", 2),
            ("如月", 2),
            ("kisaragi", 2),
            ("衣更着", 2),
            ("kinusaragi", 2),
            ("三月", 3),
            ("sangatsu", 3),
            ("弥生", 3),
            ("yayoi", 3),
            ("四月", 4),
            ("shigatsu", 4),
            ("卯月", 4),
            ("uzuki", 4),
            ("五月", 5),
            ("gogatsu", 5),
            ("皐月", 5),
            ("satsuki", 5),
            ("早苗月", 5),
            ("sanaetsuki", 5),
            ("六月", 6),
            ("rokugatsu", 6),
            ("水無月", 6),
            ("minazuki", 6),
            ("七月", 7),
            ("shichigatsu", 7),
            ("文月", 7),
            ("fumizuki", 7),
            ("八月", 8),
            ("hachigatsu", 8),
            ("葉月", 8),
            ("hazuki", 8),
            ("九月", 9),
            ("kugatsu", 9),
            ("長月", 9),
            ("nagatsuki", 9),
            ("十月", 10),
            ("jugatsu", 10),
            ("jūgatsu", 10),
            ("juugatsu", 10),
            ("神無月", 10),
            ("kannazuki", 10),
            ("kaminazuki", 10),
            ("神有月", 10),
            ("神在月", 10),
            ("kamiarizuki", 10),
            ("十一月", 11),
            ("juichigatsu", 11),
            ("jūichigatsu", 11),
            ("juuichigatsu", 11),
            ("霜月", 11),
            ("shimotsuki", 11),
            ("十二月", 12),
            ("junigatsu", 12),
            ("jūnigatsu", 12),
            ("juunigatsu", 12),
            ("師走", 12),
            ("shiwasu", 12),
        ];
        for (name, month) in months {
            parser.month_to_int.insert((*name).to_owned(), *month);
        }
        let p = &mut parser.patterns;
        // The date first, then the span or range words, without spaces.
        p.span = re_match(r"(?P<start>.+)(から|~|〜)(?P<stop>.+)(まで)", true);
        p.range = re_match(
            r"(?P<start>.+)(から|と|~|〜)(?P<stop>.+)(までの間|の間)",
            true,
        );
        p.numeric = re_match(r"((\d+)年\s*)?((\d+)月\s*)?(\d+)?日?\s*$", false);
        p.cal = re_match(&format!(r"(.*?)\s*\({cal_str}\)\s*(.*)"), true);
        p.qual = re_match(&format!(r"(.*?)\s*{qual_str}\s*(.*)"), true);
    }
}

/// `DateDisplayJA`.
pub struct DateDisplayJA {
    base: DisplayBase,
    formats: Vec<String>,
}

impl DateDisplayJA {
    pub fn new(base: DisplayBase) -> Self {
        // formats_changed: the numerical format is shown with an example date.
        let example = base
            .dhformat
            .replace("%d", "31")
            .replace("%m", "12")
            .replace("%Y", "1999");
        let formats = vec![
            "YYYY-MM-DD (ISO)".to_owned(),
            format!("システムデフォールト ({example})"),
            "1999年12月31日".to_owned(),
            "1999年十二月31日".to_owned(),
        ];
        Self { base, formats }
    }
}

impl DateDisplay for DateDisplayJA {
    fn base(&self) -> &DisplayBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.base
    }

    fn display(&self, date: &crate::date::Date) -> String {
        self.display_formatted(date)
    }

    fn formats(&self) -> Vec<String> {
        self.formats.clone()
    }

    /// `DateDisplayJA._display_gregorian`: four formats of its own.
    fn display_gregorian(&self, date_val: Dmy, _inflect: &str) -> String {
        let b = self.base();
        // Gramps fails on a month beyond the table (`IndexError`); Saga shows the number.
        let name = |months: &[saga_i18n::lexeme::Lexeme], m: i64| {
            usize::try_from(m)
                .ok()
                .and_then(|i| months.get(i))
                .map_or_else(|| m.to_string(), ToString::to_string)
        };
        let year = self.slash_year(date_val.year, date_val.slash);
        let (d, m, y) = (date_val.day, date_val.month, date_val.year);
        let named = |months: &[saga_i18n::lexeme::Lexeme]| {
            if d == 0 {
                if m == 0 {
                    format!("{year}年")
                } else {
                    format!("{year}年{}", name(months, m))
                }
            } else {
                format!("{year}年{}{d}日", name(months, m))
            }
        };
        let value = match b.format {
            0 => return self.display_iso(date_val),
            1 => {
                if y < 0 || date_val.slash {
                    return self.display_iso(date_val);
                }
                if d == 0 && m == 0 {
                    y.to_string()
                } else {
                    let mut value = b.dhformat.replace("%m", &m.to_string());
                    if d == 0 {
                        // Ignore the zero day and its delimiter: the three characters from "%d".
                        if let Some(i_day) = value.find("%d") {
                            let end = value[i_day..]
                                .char_indices()
                                .nth(3)
                                .map_or(value.len(), |(i, _)| i_day + i);
                            let removed = value[i_day..end].to_owned();
                            value = value.replace(&removed, "");
                        }
                    }
                    value
                        .replace("%d", &d.to_string())
                        .replace("%Y", &y.to_string())
                }
            }
            2 => named(&b.ds.short_months),
            3 => named(&b.ds.long_months),
            _ => return self.display_iso(date_val),
        };
        if y < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }
}
