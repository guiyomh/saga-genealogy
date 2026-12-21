//! Port of gramps/gen/datehandler/_date_pl.py
//!
//! Polish date parsing (`DateParserPL`) and display (`DateDisplayPL`), registered for pl_PL, polish, Polish_Poland and pl with the numerical format "%d.%m.%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::date_ru::{month_at, prepend};
use crate::date_sk::display_words;
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};

/// The `register_datehandler` call of `_date_pl.py`.
pub const HANDLER: Handler = Handler {
    locales: &["pl_PL", "polish", "Polish_Poland", "pl"],
    tformat: "%d.%m.%Y",
    parser: Some(|| Arc::new(ParserPL)),
    displayer: Some(|base| Box::new(DateDisplayPL(base))),
};

/// The names `DateParserPL` adds, in its class body, to `DateParser.month_to_int` (its own `month_to_int` is the same dictionary). The Roman numerals are upper case, while the parser looks month names up in lower case: they raise a `KeyError`.
const MONTHS: &[(&str, i64)] = &[
    ("styczeń", 1),
    ("sty", 1),
    ("I", 1),
    ("luty", 2),
    ("lut", 2),
    ("II", 2),
    ("marzec", 3),
    ("mar", 3),
    ("III", 3),
    ("kwiecień", 4),
    ("kwi", 4),
    ("IV", 4),
    ("maj", 5),
    ("V", 5),
    ("czerwiec", 6),
    ("cze", 6),
    ("VI", 6),
    ("lipiec", 7),
    ("lip", 7),
    ("VII", 7),
    ("sierpień", 8),
    ("sie", 8),
    ("VIII", 8),
    ("wrzesień", 9),
    ("wrz", 9),
    ("IX", 9),
    ("październik", 10),
    ("paź", 10),
    ("X", 10),
    ("listopad", 11),
    ("lis", 11),
    ("XI", 11),
    ("grudzień", 12),
    ("gru", 12),
    ("XII", 12),
    // Genitive forms.
    ("stycznia", 1),
    ("lutego", 2),
    ("marca", 3),
    ("kwietnia", 4),
    ("maja", 5),
    ("czerwca", 6),
    ("lipca", 7),
    ("sierpnia", 8),
    ("września", 9),
    ("października", 10),
    ("listopada", 11),
    ("grudnia", 12),
    // Without diacritics.
    ("styczen", 1),
    ("kwiecien", 4),
    ("sierpien", 8),
    ("wrzesien", 9),
    ("pazdziernik", 10),
    ("grudzien", 12),
    ("wrzesnia", 9),
    ("pazdziernika", 10),
    ("paz", 10),
];

/// `DateParserPL`.
pub struct ParserPL;

impl ParserLocale for ParserPL {
    fn class_tables(&self, parser: &mut DateParser) {
        for &(name, month) in MONTHS {
            parser.month_to_int.insert(name.to_owned(), month);
        }
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("przed", Modifier::Before as i64),
            ("po", Modifier::After as i64),
            ("około", Modifier::About as i64),
            ("ok.", Modifier::About as i64),
            ("circa", Modifier::About as i64),
            ("ca.", Modifier::About as i64),
            // Without diacritics.
            ("okolo", Modifier::About as i64),
            ("ok", Modifier::About as i64),
            ("od", Modifier::From as i64),
            ("do", Modifier::To as i64),
        ]);
        // A class attribute of its own: it shadows `DateParser.calendar_to_int`.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("gregoriański", Calendar::Gregorian.code()),
            ("greg.", Calendar::Gregorian.code()),
            ("juliański", Calendar::Julian.code()),
            ("jul.", Calendar::Julian.code()),
            ("hebrajski", Calendar::Hebrew.code()),
            ("hebr.", Calendar::Hebrew.code()),
            ("islamski", Calendar::Islamic.code()),
            ("isl.", Calendar::Islamic.code()),
            ("francuski republikański", Calendar::French.code()),
            ("franc.", Calendar::French.code()),
            ("perski", Calendar::Persian.code()),
            ("szwedzki", Calendar::Swedish.code()),
            ("s", Calendar::Swedish.code()),
            // Without diacritics.
            ("gregorianski", Calendar::Gregorian.code()),
            ("julianski", Calendar::Julian.code()),
            ("francuski republikanski", Calendar::French.code()),
        ]));
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("szacowany", Quality::Estimated as i64),
            ("szac.", Quality::Estimated as i64),
            ("obliczony", Quality::Calculated as i64),
            ("obl.", Quality::Calculated as i64),
        ]);
        prepend(
            &mut parser.bce,
            &["przed naszą erą", "przed Chrystusem", "p.n.e."],
        );
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let mon_str = re_longest_first(parser.month_to_int_view().keys());
        let jmon_str = re_longest_first(parser.hebrew_to_int_view().keys());
        let p = &mut parser.patterns;
        p.span = re_match(r"(od)\s+(?P<start>.+)\s+(do)\s+(?P<stop>.+)", true);
        p.range = re_match(
            r"((?:po)?mi(?:ę|e)dzy)\s+(?P<start>.+)\s+(a)\s+(?P<stop>.+)",
            true,
        );
        // Without an end anchor, unlike the base patterns.
        p.text2 = re_match(&format!(r"(\d+)?.?\s+?{mon_str}\s*((\d+)(/\d+)?)?"), true);
        p.jtext2 = re_match(&format!(r"(\d+)?.?\s+?{jmon_str}\s*((\d+)(/\d+)?)?"), true);
    }
}

/// `DateDisplayPL.roman_months`.
pub(crate) const ROMAN_MONTHS: [&str; 13] = [
    "", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII",
];

/// `roman_months[month]`; Gramps fails on a month beyond the table, Saga shows the number.
pub(crate) fn roman(month: i64) -> String {
    usize::try_from(month)
        .ok()
        .and_then(|i| ROMAN_MONTHS.get(i))
        .map_or_else(|| month.to_string(), |r| (*r).to_owned())
}

/// `DateDisplayPL`. Its class attributes `long_months`, `short_months`, `calendar`, `_mod_str` and `_qual_str` are hidden by those `DateDisplay.__init__` assigns from the catalogue.
pub struct DateDisplayPL(pub DisplayBase);

impl DateDisplay for DateDisplayPL {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn display(&self, date: &Date) -> String {
        display_words(self, date, ("od", "do"), ("między", "a"))
    }

    fn bce_str(&self) -> &str {
        "%s p.n.e."
    }

    fn formats(&self) -> Vec<String> {
        [
            "RRRR-MM-DD (ISO)",
            "Numeryczny",
            "Miesiąc Dzień, Rok",
            "Miesiąc.Dzień.Rok",
            "Dzień Miesiąc Rok",
            "Dzień MieRzym Rok",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayPL._display_gregorian`: six formats of its own, the last with Roman month numbers.
    fn display_gregorian(&self, date_val: Dmy, _inflect: &str) -> String {
        let b = self.base();
        let year = self.slash_year(date_val.year, date_val.slash);
        let (d, m, y) = (date_val.day, date_val.month, date_val.year);
        let long = |m: i64| month_at(&b.ds.long_months, m).to_string();
        let value = match b.format {
            0 => return self.display_iso(date_val),
            1 => {
                if date_val.slash {
                    return self.display_iso(date_val);
                }
                if d == 0 && m == 0 {
                    y.to_string()
                } else {
                    b.dhformat
                        .replace("%d", &d.to_string())
                        .replace("%m", &m.to_string())
                        .replace("%Y", &y.to_string())
                }
            }
            2 => match (d, m) {
                (0, 0) => year,
                (0, _) => format!("{} {year}", long(m)),
                _ => format!("{} {d}, {year}", long(m)),
            },
            3 => match (d, m) {
                (0, 0) => year,
                (0, _) => format!("{m}.{year}"),
                _ => format!("{m}.{d}.{year}"),
            },
            4 => match (d, m) {
                (0, 0) => year,
                (0, _) => format!("{} {year}", long(m)),
                _ => format!("{d} {} {year}", long(m)),
            },
            _ => match (d, m) {
                (0, 0) => year,
                (0, _) => format!("{} {year}", roman(m)),
                _ => format!("{d} {} {year}", roman(m)),
            },
        };
        if y < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }
}
