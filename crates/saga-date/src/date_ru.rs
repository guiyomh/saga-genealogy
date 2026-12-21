//! Port of gramps/gen/datehandler/_date_ru.py
//!
//! Russian date parsing (`DateParserRU`) and display (`DateDisplayRU`), registered for ru_RU, ru, russian and Russian with the numerical format "%d.%m.%Y".

use std::sync::Arc;

use saga_i18n::lexeme::{Arg, Lexeme, py_format};

use crate::date::{Calendar, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_match};

/// The `register_datehandler` call of `_date_ru.py`.
pub const HANDLER: Handler = Handler {
    locales: &["ru_RU", "ru", "russian", "Russian"],
    tformat: "%d.%m.%Y",
    parser: Some(|| Arc::new(ParserRU)),
    displayer: Some(|base| Box::new(DateDisplayRU(base))),
};

/// `DateParserRU`.
pub struct ParserRU;

impl ParserLocale for ParserRU {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("перед", Modifier::Before as i64),
            ("по", Modifier::Before as i64),
            ("до", Modifier::Before as i64),
            ("после", Modifier::After as i64),
            ("п.", Modifier::After as i64),
            ("п", Modifier::After as i64),
            ("с", Modifier::After as i64),
            ("ок", Modifier::About as i64),
            ("ок.", Modifier::About as i64),
            ("около", Modifier::About as i64),
            ("примерно", Modifier::About as i64),
            ("прим", Modifier::About as i64),
            ("прим.", Modifier::About as i64),
            ("приблизительно", Modifier::About as i64),
            ("приб.", Modifier::About as i64),
            ("прибл.", Modifier::About as i64),
            ("приб", Modifier::About as i64),
            ("прибл", Modifier::About as i64),
            ("от", Modifier::From as i64),
            ("к", Modifier::To as i64),
        ]);
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("оценено", Quality::Estimated as i64),
            ("оцен.", Quality::Estimated as i64),
            ("оц.", Quality::Estimated as i64),
            ("оцен", Quality::Estimated as i64),
            ("оц", Quality::Estimated as i64),
            ("вычислено", Quality::Calculated as i64),
            ("вычисл.", Quality::Calculated as i64),
            ("выч.", Quality::Calculated as i64),
            ("вычисл", Quality::Calculated as i64),
            ("выч", Quality::Calculated as i64),
        ]);
        prepend(
            &mut parser.bce,
            &["до нашей эры", "до н. э.", "до н.э.", "до н э", "до нэ"],
        );
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        // Gramps adds these after `DateParser.init_strings`: the calendar pattern is already compiled without them.
        for (name, cal) in [("персидский", Calendar::Persian), ("п", Calendar::Persian)]
        {
            parser.calendar_to_int.insert(name.to_owned(), cal.code());
        }
        // "до" is left out of the span ends: it clashes with the BCE marks.
        parser.patterns.span = re_match(r"(с|от)\s+(?P<start>.+)\s+(по)\s+(?P<stop>.+)", true);
        parser.patterns.range = re_match(
            r"(между|меж\.|меж)\s+(?P<start>.+)\s+(и)\s+(?P<stop>.+)",
            true,
        );
    }
}

/// `bce = [...] + DateParser.bce`.
pub(crate) fn prepend(bce: &mut Vec<String>, words: &[&str]) {
    let mut out: Vec<String> = words.iter().map(|s| (*s).to_owned()).collect();
    out.append(bce);
    *bce = out;
}

/// `months[month]`; Gramps fails on a month beyond the table, Saga shows the number.
pub(crate) fn month_at(months: &[Lexeme], month: i64) -> Lexeme {
    usize::try_from(month)
        .ok()
        .and_then(|i| months.get(i))
        .cloned()
        .unwrap_or_else(|| Lexeme::plain(month.to_string()))
}

/// `DateDisplayRU`.
pub struct DateDisplayRU(pub DisplayBase);

impl DateDisplayRU {
    /// `dd_dformat04` and `dd_dformat05`: "day month year", the month in the genitive when it has forms.
    fn day_month_year(
        &self,
        date_val: Dmy,
        inflect: &str,
        months: &[Lexeme],
        long: bool,
    ) -> String {
        let year = self.slash_year(date_val.year, date_val.slash);
        if date_val.day == 0 {
            if date_val.month == 0 {
                return year;
            }
            return if long {
                self.format_long_month_year(date_val.month, &year, inflect, months)
            } else {
                self.format_short_month_year(date_val.month, &year, inflect, months)
            };
        }
        if date_val.month == 0 {
            // Month is zero but the day is not (Gramps bug 8477).
            return self.display_iso(date_val);
        }
        let lex = month_at(months, date_val.month);
        // Gramps tests the short month for an attribute "f", which a Lexeme does not have: format 5 always shows the first form.
        if !long || !lex.has_forms() {
            return format!("{} {lex} {year}", date_val.day);
        }
        py_format(
            "{day:d} {long_month.forms[Р]} {year}",
            &[
                ("day", Arg::Int(date_val.day)),
                ("long_month", Arg::Lexeme(&lex)),
                ("year", Arg::Str(&year)),
            ],
        )
        .unwrap_or_else(|_| format!("{} {lex} {year}", date_val.day))
    }
}

impl DateDisplay for DateDisplayRU {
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
        "%s до н.э."
    }

    fn dd_dformat04(&self, date_val: Dmy, inflect: &str, long_months: &[Lexeme]) -> String {
        self.day_month_year(date_val, inflect, long_months, true)
    }

    fn dd_dformat05(&self, date_val: Dmy, inflect: &str, short_months: &[Lexeme]) -> String {
        self.day_month_year(date_val, inflect, short_months, false)
    }
}
