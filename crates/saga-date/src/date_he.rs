//! Port of gramps/gen/datehandler/_date_he.py
//!
//! Hebrew date parsing (`DateParserHE`) and display (`DateDisplayHE`), registered for he_IL, he, Hebrew, Ivrit and עברית with the numerical format "%d-%m-%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, prepend, re_longest_first, re_match};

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
        parser.calendar_to_int = Keywords::complete(&[
            ("גרגוריאני", Calendar::Gregorian),
            ("אזרחי", Calendar::Gregorian),
            ("יוליאני", Calendar::Julian),
            ("י", Calendar::Julian),
            ("עברי", Calendar::Hebrew),
            ("ע", Calendar::Hebrew),
            ("מוסלמי", Calendar::Islamic),
            ("מ", Calendar::Islamic),
            ("המהפכה הצרפתית", Calendar::French),
            ("צ", Calendar::French),
            ("פרסי", Calendar::Persian),
            ("פ", Calendar::Persian),
            ("שוודי", Calendar::Swedish),
            ("ש", Calendar::Swedish),
        ]);
        // "ב" ("in") is a modifier that sets no modifier.
        parser.modifier_to_int = Keywords::new(&[
            ("ב־", Modifier::None),
            ("ב", Modifier::None),
            ("לפני", Modifier::Before),
            ("לפני ה־", Modifier::Before),
            ("לפ.", Modifier::Before),
            ("אחרי", Modifier::After),
            ("אחרי ה־", Modifier::After),
            ("אח.", Modifier::After),
            ("בסביבות־", Modifier::About),
            ("בסביבות", Modifier::About),
            ("בערך ב־", Modifier::About),
            ("בערך ב", Modifier::About),
            ("באזור ה־", Modifier::About),
            ("באזור ה", Modifier::About),
            ("קרוב ל־", Modifier::About),
            ("קרוב ל", Modifier::About),
            ("בקרוב", Modifier::About),
            ("במקורב", Modifier::About),
            ("מיום", Modifier::From),
            ("מה־", Modifier::From),
            ("מ־", Modifier::From),
            ("מ", Modifier::From),
            ("עד ל־", Modifier::To),
            ("עד ל", Modifier::To),
            ("עד", Modifier::To),
            ("עד יום", Modifier::To),
            ("עד ה־", Modifier::To),
            ("ועד יום", Modifier::To),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("מוערך", Quality::Estimated),
            ("משוער", Quality::Estimated),
            ("מחושב", Quality::Calculated),
        ]);
        prepend(
            &mut parser.bce,
            &[
                "לפני הספירה",
                "לפני עידן זה",
                // Gramps writes 'לפנה"\\ס', with a backslash.
                r#"לפנה"\ס"#,
                "לפני ספירת הנוצרים",
                "לספירתם",
            ],
        );
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let mod_str = re_longest_first(parser.modifier_to_int.words());
        let mon_str = re_longest_first(parser.month_to_int.words());
        let jmon_str = re_longest_first(parser.hebrew_to_int.words());
        let fmon_str = re_longest_first(parser.french_to_int.words());
        let pmon_str = re_longest_first(parser.persian_to_int.words());
        let imon_str = re_longest_first(parser.islamic_to_int.words());
        let smon_str = re_longest_first(parser.month_to_int.words());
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
        p.gregorian.month_within = text2(&mon_str, r"\.?");
        p.hebrew.month_within = text2(&jmon_str, "");
        p.french.month_within = text2(&fmon_str, "");
        p.persian.month_within = text2(&pmon_str, "");
        p.islamic.month_within = text2(&imon_str, "");
        p.swedish.month_within = text2(&smon_str, r"\.?");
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
