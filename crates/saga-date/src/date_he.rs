//! Port of gramps/gen/datehandler/_date_he.py
//!
//! Hebrew date parsing (`DateParserHE`) and display (`DateDisplayHE`), registered for he_IL, he, Hebrew, Ivrit and עברית with the numerical format "%d-%m-%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};

/// The `register_datehandler` call of `_date_he.py`.
pub const HANDLER: Handler = Handler {
    locales: &["he_IL", "he", "Hebrew", "Ivrit", "עברית"],
    tformat: "%d-%m-%Y",
    parser: Some(|| Arc::new(ParserHE)),
    displayer: Some(|base| Box::new(DateDisplayHE(base))),
};

/// `DateParserHE`.
pub struct ParserHE;

impl ParserLocale for ParserHE {
    fn class_tables(&self, parser: &mut DateParser) {
        // A class attribute of its own: it shadows the base class dictionary, which still receives the prefix table.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("גרגוריאני", Calendar::Gregorian.code()),
            ("אזרחי", Calendar::Gregorian.code()),
            ("יוליאני", Calendar::Julian.code()),
            ("י", Calendar::Julian.code()),
            ("עברי", Calendar::Hebrew.code()),
            ("ע", Calendar::Hebrew.code()),
            ("מוסלמי", Calendar::Islamic.code()),
            ("מ", Calendar::Islamic.code()),
            ("המהפכה הצרפתית", Calendar::French.code()),
            ("צ", Calendar::French.code()),
            ("פרסי", Calendar::Persian.code()),
            ("פ", Calendar::Persian.code()),
            ("שוודי", Calendar::Swedish.code()),
            ("ש", Calendar::Swedish.code()),
        ]));
        // "ב" ("in") is a modifier that sets no modifier.
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("ב־", Modifier::None as i64),
            ("ב", Modifier::None as i64),
            ("לפני", Modifier::Before as i64),
            ("לפני ה־", Modifier::Before as i64),
            ("לפ.", Modifier::Before as i64),
            ("אחרי", Modifier::After as i64),
            ("אחרי ה־", Modifier::After as i64),
            ("אח.", Modifier::After as i64),
            ("בסביבות־", Modifier::About as i64),
            ("בסביבות", Modifier::About as i64),
            ("בערך ב־", Modifier::About as i64),
            ("בערך ב", Modifier::About as i64),
            ("באזור ה־", Modifier::About as i64),
            ("באזור ה", Modifier::About as i64),
            ("קרוב ל־", Modifier::About as i64),
            ("קרוב ל", Modifier::About as i64),
            ("בקרוב", Modifier::About as i64),
            ("במקורב", Modifier::About as i64),
            ("מיום", Modifier::From as i64),
            ("מה־", Modifier::From as i64),
            ("מ־", Modifier::From as i64),
            ("מ", Modifier::From as i64),
            ("עד ל־", Modifier::To as i64),
            ("עד ל", Modifier::To as i64),
            ("עד", Modifier::To as i64),
            ("עד יום", Modifier::To as i64),
            ("עד ה־", Modifier::To as i64),
            ("ועד יום", Modifier::To as i64),
        ]);
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("מוערך", Quality::Estimated as i64),
            ("משוער", Quality::Estimated as i64),
            ("מחושב", Quality::Calculated as i64),
        ]);
        let mut bce: Vec<String> = [
            "לפני הספירה",
            "לפני עידן זה",
            // Gramps writes 'לפנה"\\ס', with a backslash.
            r#"לפנה"\ס"#,
            "לפני ספירת הנוצרים",
            "לספירתם",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        bce.append(&mut parser.bce);
        parser.bce = bce;
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let mod_str = re_longest_first(parser.modifier_to_int.keys());
        let mon_str = re_longest_first(parser.month_to_int_view().keys());
        let jmon_str = re_longest_first(parser.hebrew_to_int_view().keys());
        let fmon_str = re_longest_first(parser.french_to_int_view().keys());
        let pmon_str = re_longest_first(parser.persian_to_int_view().keys());
        let imon_str = re_longest_first(parser.islamic_to_int_view().keys());
        let smon_str = re_longest_first(parser.month_to_int.keys());
        let p = &mut parser.patterns;
        // No space needed after a modifier, which may be a prefix of the date.
        p.modifier = re_match(&format!(r"{mod_str}\s*(.*)"), true);
        // An optional "ב" ("in") before the month.
        let text2 = |mon: &str, dot: &str| {
            re_match(
                &format!(r"(\d+)?\s+?ב?{mon}{dot}\s*((\d+)(/\d+)?)?\s*$"),
                true,
            )
        };
        p.text2 = text2(&mon_str, r"\.?");
        p.jtext2 = text2(&jmon_str, "");
        p.ftext2 = text2(&fmon_str, "");
        p.ptext2 = text2(&pmon_str, "");
        p.itext2 = text2(&imon_str, "");
        p.stext2 = text2(&smon_str, r"\.?");
        p.span = re_match(r"(מ־|מ)\s*(?P<start>.+)\s+(עד)\s+(?P<stop>.+)", true);
        p.range = re_match(r"(בין)\s+(?P<start>.+)\s+(ל־|ל)\s*(?P<stop>.+)", true);
    }
}

/// `add_prefix`: the prefix, with a maqaf before a text that does not start with a Hebrew letter.
fn add_prefix(text: &str, prefix: &str) -> String {
    // Gramps reads `text[0]`, which fails on an empty text; display never gives one.
    match text.chars().next() {
        Some(c) if ('א'..='ת').contains(&c) => format!("{prefix}{text}"),
        _ => format!("{prefix}־{text}"),
    }
}

/// `DateDisplayHE`.
///
/// Its class attributes `long_months`, `short_months` and `hebrew` are hidden by the instance attributes `DateDisplay.__init__` sets from the catalogue, so they are not ported; `formats` and `_bce_str` are read.
pub struct DateDisplayHE(pub DisplayBase);

impl DateDisplay for DateDisplayHE {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn bce_str(&self) -> &str {
        "%s לספירה"
    }

    fn formats(&self) -> Vec<String> {
        [
            "DD-MM-AAAA (ISO)",
            "סיפרתי",
            "חודש יום, שנה",
            "חודש יום, שנה",
            "יום חודש, שנה",
            "יום חודש, שנה",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
    }

    /// `DateDisplayHE.display`: Hebrew prefixes, no inflection.
    fn display(&self, date: &Date) -> String {
        let modifier = date.get_modifier();
        let cal = date.get_calendar();
        let qual = date.get_quality();
        let start = date.get_start_date();
        let newyear = date.get_new_year();
        let qual_str = self.qual_str(qual);
        if modifier == Modifier::TextOnly {
            return date.get_text().to_owned();
        }
        if start == Date::EMPTY {
            return String::new();
        }
        let scal = self.format_extras(cal, newyear);
        match modifier {
            Modifier::Span => {
                let d1 = self.display_cal(cal, start, "");
                let d2 = self.display_cal(cal, date.get_stop_date(), "");
                format!("{qual_str}{} עד {d2}{scal}", add_prefix(&d1, "מ"))
            }
            Modifier::Range => {
                let d1 = self.display_cal(cal, start, "");
                let d2 = self.display_cal(cal, date.get_stop_date(), "");
                format!("{qual_str}בין {d1} {}{scal}", add_prefix(&d2, "ל"))
            }
            Modifier::None => {
                let mut text = self.display_cal(cal, start, "");
                if start.day == 0 || qual != Quality::None {
                    text = add_prefix(&text, "ב");
                }
                format!("{qual_str}{text}{scal}")
            }
            _ => {
                let text = self.display_cal(cal, start, "");
                let term = self.mod_str(modifier);
                let modified = if term.ends_with(' ') {
                    term + &text
                } else {
                    add_prefix(&text, &term)
                };
                format!("{qual_str}{modified}{scal}")
            }
        }
    }
}
