//! Port of gramps/gen/datehandler/_date_hu.py
//!
//! Hungarian date parsing (`DateParserHU`) and display (`DateDisplayHU`), registered for hu_HU, hu, hungarian, Hungarian and magyar with the numerical format "%Y-%m-%d". Dates are written year first ("1789. március 05."), and "before", "about" and "after" follow the date.

use std::sync::Arc;

use saga_i18n::lexeme::Lexeme;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{
    BaseLocale, DateParser, OrderedTable, ParseError, ParserLocale, re_longest_first, re_match,
};

/// The `register_datehandler` call of `_date_hu.py`.
pub const HANDLER: Handler = Handler {
    locales: &["hu_HU", "hu", "hungarian", "Hungarian", "magyar"],
    tformat: "%Y-%m-%d",
    parser: Some(|| Arc::new(ParserHU)),
    displayer: Some(|base| Box::new(DateDisplayHU(base))),
};

/// The names `DateParserHU` adds to `DateParser.month_to_int` when its class is defined: "-" for a missing month, the month names, their abbreviations and Roman numerals.
const MONTHS: &[(&str, i64)] = &[
    ("-", 0),
    ("január", 1),
    ("jan", 1),
    ("jan.", 1),
    ("I", 1),
    ("február", 2),
    ("feb", 2),
    ("feb.", 2),
    ("II", 2),
    ("március", 3),
    ("márc", 3),
    ("márc.", 3),
    ("III", 3),
    ("április", 4),
    ("ápr", 4),
    ("ápr.", 4),
    ("IV", 4),
    ("május", 5),
    ("máj", 5),
    ("máj.", 5),
    ("V", 5),
    ("június", 6),
    ("jún", 6),
    ("jún.", 6),
    ("VI", 6),
    ("július", 7),
    ("júl", 7),
    ("júl.", 7),
    ("VII", 7),
    ("augusztus", 8),
    ("aug", 8),
    ("aug.", 8),
    ("VIII", 8),
    ("szeptember", 9),
    ("szept", 9),
    ("szept.", 9),
    ("IX", 9),
    ("október", 10),
    ("okt", 10),
    ("okt.", 10),
    ("X", 10),
    ("november", 11),
    ("nov", 11),
    ("nov.", 11),
    ("XI", 11),
    ("december", 12),
    ("dec", 12),
    ("dec.", 12),
    ("XII", 12),
];

/// `DateParserHU`.
pub struct ParserHU;

impl ParserLocale for ParserHU {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("-tól", Modifier::From as i64),
            ("-ig", Modifier::To as i64),
        ]);
        parser.modifier_after_to_int = OrderedTable::from_pairs(&[
            ("előtt", Modifier::Before as i64),
            ("körül", Modifier::About as i64),
            ("után", Modifier::After as i64),
        ]);
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("becsült", Quality::Estimated as i64),
            ("hozzávetőleg", Quality::Estimated as i64),
            ("becs.", Quality::Estimated as i64),
            ("számított", Quality::Calculated as i64),
            ("körülbelül", Quality::Estimated as i64),
            ("számolt", Quality::Calculated as i64),
            ("szám.", Quality::Calculated as i64),
        ]);
        let mut bce: Vec<String> = [
            "időszámításunk előtt",
            "időszámítás előtt",
            "i. e.",
            "Krisztus előtt",
            "Krisztus előtti",
            "Kr. e.",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        bce.append(&mut parser.bce);
        parser.bce = bce;
        // A class attribute of its own, which shadows the base class dictionary.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("Gergely", Calendar::Gregorian.code()),
            ("Julián", Calendar::Julian.code()),
            ("julián", Calendar::Julian.code()),
            ("héber", Calendar::Hebrew.code()),
            ("iszlám", Calendar::Islamic.code()),
            ("francia köztársasági", Calendar::French.code()),
            ("perzsa", Calendar::Persian.code()),
            ("svéd", Calendar::Swedish.code()),
        ]));
    }

    fn before_init_strings(&self, parser: &mut DateParser) {
        // `month_to_int = DateParser.month_to_int` is the base class dictionary itself, so the names go to the base table, before the prefix tables.
        for (name, month) in MONTHS {
            parser.month_to_int.insert((*name).to_owned(), *month);
        }
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let mon_str = re_longest_first(parser.month_to_int_view().keys());
        let p = &mut parser.patterns;
        p.numeric = re_match(r"((\d+)[/\.])?\s*((\d+)[/\.])?\s*(\d+)[/\. ]?$", false);
        p.text2 = re_match(
            &format!(r"((\d+)(/\d+)?\.)?\s+?{mon_str}\.?\s*(\d+\.)?\s*$"),
            true,
        );
        p.span = re_match(
            r"(?P<start>.+)(-tó\(ő\)l|-tól|-től)\s+(?P<stop>.+)(-ig)",
            true,
        );
        p.range = re_match(r"(?P<start>.+)\s+(és)\s+(?P<stop>.+)\s+(között)", true);
    }

    /// `DateParserHU._get_int`: the periods ("1789.", "05.") are removed before `int`.
    fn get_int(&self, val: Option<&str>) -> Result<i64, ParseError> {
        match val {
            None => Ok(0),
            Some(text) => BaseLocale.get_int(Some(&text.replace('.', ""))),
        }
    }
}

/// `DateDisplayHU.roman_months`.
const ROMAN_MONTHS: [&str; 13] = [
    "-.", "I.", "II.", "III.", "IV.", "V.", "VI.", "VII.", "VIII.", "IX.", "X.", "XI.", "XII.",
];

/// `DateDisplayHU`, with `display = DateDisplay.display_formatted`.
pub struct DateDisplayHU(pub DisplayBase);

impl DateDisplay for DateDisplayHU {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn display(&self, date: &Date) -> String {
        self.display_formatted(date)
    }

    fn bce_str(&self) -> &str {
        "i. e. %s"
    }

    fn formats(&self) -> Vec<String> {
        [
            "ÉÉÉÉ-HH-NN (ISO)",
            "Alapértelmezett éééé. hh. nn.",
            "Év hónap nap",
            "Év hó nap",
            "Év római h.sz. nap",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayHU._display_calendar`. Formats 2 to 4 read `self.long_months`, `self.short_months` and `roman_months`, the Gregorian names, whatever the calendar, as Gramps does.
    ///
    /// Gramps raises `IndexError` for month 13 of the Hebrew and French calendars in formats 2 to 4; Saga shows the number (see `port/notes.md`).
    fn display_calendar(
        &self,
        date_val: Dmy,
        long_months: &[Lexeme],
        _short_months: Option<&[Lexeme]>,
        inflect: &str,
    ) -> String {
        let b = self.base();
        let year = self.slash_year(date_val.year, date_val.slash);
        let (d, m) = (date_val.day, date_val.month);
        let name = |months: &[Lexeme]| {
            usize::try_from(m)
                .ok()
                .and_then(|i| months.get(i))
                .map_or_else(|| m.to_string(), ToString::to_string)
        };
        let roman = usize::try_from(m)
            .ok()
            .and_then(|i| ROMAN_MONTHS.get(i))
            .map_or_else(|| m.to_string(), |s| (*s).to_owned());
        let value = match b.format {
            0 => return self.display_iso(date_val),
            1 => {
                if date_val.slash {
                    return self.display_iso(date_val);
                }
                if d == 0 {
                    if m == 0 {
                        year
                    } else {
                        format!("{year}. {m:02}.")
                    }
                } else {
                    format!("{year}. {m:02}. {d:02}.")
                }
            }
            2 | 3 => {
                let (months, missing) = if b.format == 2 {
                    (&b.ds.long_months, "-")
                } else {
                    (&b.ds.short_months, "-.")
                };
                if d == 0 {
                    if m == 0 {
                        year
                    } else {
                        format!("{year}. {}", name(months))
                    }
                } else if m == 0 {
                    // To show that the month is missing.
                    format!("{year}. {missing} {d:02}.")
                } else {
                    format!("{year}. {} {d:02}.", name(months))
                }
            }
            4 => {
                if d == 0 {
                    if m == 0 {
                        year
                    } else {
                        format!("{year}. {roman}")
                    }
                } else {
                    format!("{year}. {roman} {d:02}.")
                }
            }
            _ => self.dd_dformat04(date_val, inflect, long_months),
        };
        if date_val.year < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::DateVal;
    use crate::datehandler::make_parser;
    use saga_i18n::{Catalogue, Translation};

    fn dmy(day: i64, month: i64, year: i64) -> Dmy {
        Dmy::new(day, month, year, false)
    }

    /// Year-first dates, `_get_int` on "05.", modifiers after the date, spans and ranges; the expected dates are those the Gramps code gives.
    #[test]
    fn hungarian_texts() {
        let t: Arc<dyn Translation> = Catalogue::for_language("hu").expect("hu catalogue");
        let parser = make_parser("hu_HU", t);
        let y = |year| dmy(0, 0, year);
        let cases = [
            ("1789. március 05.", Modifier::None, dmy(5, 3, 1789), None),
            ("1789. - 05.", Modifier::None, dmy(5, 0, 1789), None),
            ("1789. 03. 05.", Modifier::None, dmy(5, 3, 1789), None),
            ("1789.03.05", Modifier::None, dmy(5, 3, 1789), None),
            ("1789 előtt", Modifier::Before, y(1789), None),
            (
                "1789. márc. 5. körül",
                Modifier::About,
                dmy(5, 3, 1789),
                None,
            ),
            ("1789. ápr 7. után", Modifier::After, dmy(7, 4, 1789), None),
            ("1789-tól 1790-ig", Modifier::Span, y(1789), Some(y(1790))),
            (
                "1789 és 1790 között",
                Modifier::Range,
                y(1789),
                Some(y(1790)),
            ),
        ];
        for (text, modifier, start, stop) in cases {
            let date = parser.parse(text);
            assert_eq!(date.get_modifier(), modifier, "{text}");
            assert_eq!(date.dateval, DateVal { start, stop }, "{text}");
        }
    }

    /// Kept from Gramps: the parser looks month names up in lower case, so the Roman numerals `DateParserHU` adds ("III") never match and the format 4 display does not parse back.
    #[test]
    fn roman_months_are_not_parsed() {
        let t: Arc<dyn Translation> = Catalogue::for_language("hu").expect("hu catalogue");
        let parser = make_parser("hu_HU", t);
        for text in ["1789. III. 05.", "1789. XII", "1789. I. 5."] {
            let date = parser.parse(text);
            assert_eq!(date.get_modifier(), Modifier::TextOnly, "{text}");
            assert_eq!(date.get_text(), text);
        }
    }
}
