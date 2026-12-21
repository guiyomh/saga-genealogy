//! Port of gramps/gen/datehandler/_date_lt.py
//!
//! Lithuanian date parsing (`DateParserLT`) and display (`DateDisplayLT`), registered for lt_LT, lt, lithuanian and Lithuanian with the numerical format "%Y.%m.%d".

use std::sync::Arc;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};

/// The `register_datehandler` call of `_date_lt.py`.
pub const HANDLER: Handler = Handler {
    locales: &["lt_LT", "lt", "lithuanian", "Lithuanian"],
    tformat: "%Y.%m.%d",
    parser: Some(|| Arc::new(ParserLT)),
    displayer: Some(|base| Box::new(DateDisplayLT(base))),
};

/// The names `DateParserLT` adds to `DateParser.month_to_int` when its class is defined.
const MONTHS: &[(&str, i64)] = &[
    ("sausis", 1),
    ("vasaris", 2),
    ("kovas", 3),
    ("balandis", 4),
    ("gegužė", 5),
    ("gegužis", 5),
    ("birželis", 6),
    ("liepa", 7),
    ("rugpjūtis", 8),
    ("rugsėjis", 9),
    ("spalis", 10),
    ("lapkritis", 11),
    ("gruodis", 12),
    ("saus", 1),
    ("vasa", 2),
    ("vasar", 2),
    ("bala", 4),
    ("balan", 4),
    ("baland", 4),
    ("gegu", 5),
    ("geguž", 5),
    ("birž", 6),
    ("birže", 6),
    ("biržel", 6),
    ("liep", 7),
    ("rugp", 8),
    ("rugpj", 8),
    ("rugpjū", 8),
    ("rugpjūt", 8),
    ("rugs", 9),
    ("rugsė", 9),
    ("rugsėj", 9),
    ("rugsėjis", 9),
    ("spal", 10),
    ("lapk", 11),
    ("lapkr", 11),
    ("lapkri", 11),
    ("lapkrit", 11),
    ("gru", 12),
    ("gruo", 12),
    ("gruod", 12),
];

/// `DateParserLT`.
pub struct ParserLT;

impl ParserLocale for ParserLT {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("prieš", Modifier::Before as i64),
            ("po", Modifier::After as i64),
            ("apie", Modifier::About as i64),
            ("nuo", Modifier::From as i64),
            ("iki", Modifier::To as i64),
        ]);
        // A class attribute of its own, which shadows the base class dictionary.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("grigaliaus", Calendar::Gregorian.code()),
            ("g", Calendar::Gregorian.code()),
            ("julijaus", Calendar::Julian.code()),
            ("j", Calendar::Julian.code()),
            ("hebrajų", Calendar::Hebrew.code()),
            ("h", Calendar::Hebrew.code()),
            ("islamo", Calendar::Islamic.code()),
            ("i", Calendar::Islamic.code()),
            ("prancūzų respublikos", Calendar::French.code()),
            ("r", Calendar::French.code()),
            ("persų", Calendar::Persian.code()),
            ("p", Calendar::Persian.code()),
            ("švedų", Calendar::Swedish.code()),
            ("s", Calendar::Swedish.code()),
        ]));
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("apytikriai", Quality::Estimated as i64),
            ("apskaičiuota", Quality::Calculated as i64),
        ]);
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
        p.text2 = re_match(
            &format!(r"((\d+)(/\d+)?)?\s+?m\.\s+{mon_str}\s*(\d+)?\s*d?\.?$"),
            true,
        );
        p.span = re_match(r"(nuo)\s+(?P<start>.+)\s+(iki)\s+(?P<stop>.+)", true);
        p.range = re_match(r"(tarp)\s+(?P<start>.+)\s+(ir)\s+(?P<stop>.+)", true);
    }
}

/// `DateDisplayLT.long_months_vardininkas`, the nominative month names, which no instance attribute hides.
const LONG_MONTHS_VARDININKAS: [&str; 13] = [
    "",
    "sausis",
    "vasaris",
    "kovas",
    "balandis",
    "gegužė",
    "birželis",
    "liepa",
    "rugpjūtis",
    "rugsėjis",
    "spalis",
    "lapkritis",
    "gruodis",
];

/// `DateDisplayLT`. Its class attributes `long_months`, `short_months`, `calendar`, `_mod_str` and `_qual_str` are hidden by the instance attributes `DateDisplay.__init__` sets from the catalogue; `long_months_vardininkas` and `formats` are not.
pub struct DateDisplayLT(pub DisplayBase);

impl DateDisplay for DateDisplayLT {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn formats(&self) -> Vec<String> {
        [
            "mmmm-MM-DD (ISO)",
            "mmmm.MM.DD",
            "mmmm m. mėnesio diena d.",
            "Mėn diena, metai",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayLT._display_gregorian`. Julian and Swedish dates keep the base method (see `port/notes.md`).
    fn display_gregorian(&self, date_val: Dmy, _inflect: &str) -> String {
        let b = self.base();
        let year = self.slash_year(date_val.year, date_val.slash);
        let (d, m) = (date_val.day, date_val.month);
        let index = usize::try_from(m).ok();
        let name = |months: &[saga_i18n::lexeme::Lexeme]| {
            index
                .and_then(|i| months.get(i))
                .map_or_else(|| m.to_string(), ToString::to_string)
        };
        let value = match b.format {
            0 => return self.display_iso(date_val),
            1 => return self.dd_dformat01(date_val),
            2 => {
                if d == 0 {
                    if m == 0 {
                        year
                    } else {
                        let nominative = index
                            .and_then(|i| LONG_MONTHS_VARDININKAS.get(i))
                            .map_or_else(|| m.to_string(), |s| (*s).to_owned());
                        format!("{year} m. {nominative}")
                    }
                } else {
                    format!("{year} m. {} {d} d.", name(&b.ds.long_months))
                }
            }
            3 => {
                if d == 0 {
                    if m == 0 {
                        year
                    } else {
                        format!("{} {year}", name(&b.ds.short_months))
                    }
                } else {
                    format!("{} {d}, {year}", name(&b.ds.short_months))
                }
            }
            // Gramps starts from the ISO date, so a negative year gets the BCE text twice.
            _ => self.display_iso(date_val),
        };
        if date_val.year < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }

    /// `DateDisplayLT.display`.
    fn display(&self, date: &Date) -> String {
        let modifier = date.get_modifier();
        let cal = date.get_calendar();
        let start = date.get_start_date();
        let newyear = date.get_new_year();
        let qual_str = self.qual_str(date.get_quality());
        if modifier == Modifier::TextOnly {
            return date.get_text().to_owned();
        }
        if start == Date::EMPTY {
            return String::new();
        }
        let compound = |first: &str, second: &str| {
            let d1 = self.display_cal(cal, start, "");
            let d2 = self.display_cal(cal, date.get_stop_date(), "");
            let scal = self.format_extras(cal, newyear);
            format!("{qual_str}{first} {d1} {second} {d2}{scal}")
        };
        match modifier {
            Modifier::Span => compound("nuo", "iki"),
            Modifier::Range => compound("tarp", "ir"),
            _ => {
                let text = self.display_cal(cal, start, "");
                let scal = self.format_extras(cal, newyear);
                format!("{qual_str}{}{text}{scal}", self.mod_str(modifier))
            }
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

    /// Texts in the order of `DateParserLT._text2` ("year m. month day d."), with the names `DateParserLT` adds; the expected dates are those the Gramps code gives.
    #[test]
    fn lithuanian_text2_and_month_names() {
        let t: Arc<dyn Translation> = Catalogue::for_language("lt").expect("lt catalogue");
        let parser = make_parser("lt_LT", t);
        let cases = [
            (
                "1789 m. gegužis 5 d.",
                Modifier::None,
                dmy(5, 5, 1789),
                None,
            ),
            ("1789 m. kovas", Modifier::None, dmy(0, 3, 1789), None),
            ("1789 m. gruod 3 d.", Modifier::None, dmy(3, 12, 1789), None),
            ("1789 m. vasar 3", Modifier::None, dmy(3, 2, 1789), None),
            ("gegužis 1789", Modifier::None, dmy(0, 5, 1789), None),
            (
                "nuo 1789 m. sausis 2 d. iki 1790 m. liepa",
                Modifier::Span,
                dmy(2, 1, 1789),
                Some(dmy(0, 7, 1790)),
            ),
        ];
        for (text, modifier, start, stop) in cases {
            let date = parser.parse(text);
            assert_eq!(date.get_modifier(), modifier, "{text}");
            assert_eq!(date.dateval, DateVal { start, stop }, "{text}");
        }
    }
}
