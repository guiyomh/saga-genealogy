//! Port of gramps/gen/datehandler/_date_fi.py
//!
//! Finnish date parsing (`DateParserFI`) and display (`DateDisplayFI`), registered for fi_FI, fi, finnish and Finnish with the numerical format "%d.%m.%Y". The "after" modifier follows the date ("1789 jälkeen").

use std::sync::Arc;

use saga_i18n::lexeme::{Arg, Lexeme, py_format};

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, OrderedTable, ParserLocale, re_longest_first, re_match};

/// The `register_datehandler` call of `_date_fi.py`.
pub const HANDLER: Handler = Handler {
    locales: &["fi_FI", "fi", "finnish", "Finnish"],
    tformat: "%d.%m.%Y",
    parser: Some(|| Arc::new(ParserFI)),
    displayer: Some(|base| Box::new(DateDisplayFI(base))),
};

/// `DateParserFI`.
pub struct ParserFI;

impl ParserLocale for ParserFI {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = OrderedTable::from_pairs(&[
            ("ennen", Modifier::Before as i64),
            ("e.", Modifier::Before as i64),
            ("noin", Modifier::About as i64),
            ("n.", Modifier::About as i64),
            ("alkaen", Modifier::From as i64),
            ("päättyen", Modifier::To as i64),
        ]);
        parser.modifier_after_to_int = OrderedTable::from_pairs(&[
            ("jälkeen", Modifier::After as i64),
            ("j.", Modifier::After as i64),
        ]);
        parser.bce = vec!["ekr.".to_owned(), "ekr".to_owned()];
        // A class attribute of its own, which shadows the base class dictionary.
        parser.own.calendar_to_int = Some(OrderedTable::from_pairs(&[
            ("gregoriaaninen", Calendar::Gregorian.code()),
            ("greg.", Calendar::Gregorian.code()),
            ("juliaaninen", Calendar::Julian.code()),
            ("jul.", Calendar::Julian.code()),
            ("heprealainen", Calendar::Hebrew.code()),
            ("hepr.", Calendar::Hebrew.code()),
            ("islamilainen", Calendar::Islamic.code()),
            ("isl.", Calendar::Islamic.code()),
            ("ranskan vallankumouksen aikainen", Calendar::French.code()),
            ("ranskan v.", Calendar::French.code()),
            ("persialainen", Calendar::Persian.code()),
            ("pers.", Calendar::Persian.code()),
            ("svensk", Calendar::Swedish.code()),
            ("s", Calendar::Swedish.code()),
        ]));
        parser.quality_to_int = OrderedTable::from_pairs(&[
            ("arviolta", Quality::Estimated as i64),
            ("arv.", Quality::Estimated as i64),
            ("laskettuna", Quality::Calculated as i64),
            ("lask.", Quality::Calculated as i64),
        ]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let mon_str = re_longest_first(parser.month_to_int_view().keys());
        let p = &mut parser.patterns;
        p.text2 = re_match(
            &format!(r"(\d+)?\.?\s+?{mon_str}\.?\s*((\d+)(/\d+)?)?\s*$"),
            true,
        );
        p.span = re_match(r"(?P<start>.+)\s+(-)\s+(?P<stop>.+)", true);
        p.range = re_match(
            r"(vuosien\s*)?(?P<start>.+)\s+ja\s+(?P<stop>.+)\s+välillä",
            true,
        );
    }
}

/// `DateDisplayFI`, with `display = DateDisplay.display_formatted`.
pub struct DateDisplayFI(pub DisplayBase);

impl DateDisplayFI {
    /// `DateDisplayFI.dd_dformat04`: "day. month year" with the month in its P form, or "month year" in its IN form.
    ///
    /// Gramps raises where a month name is not a `Lexeme` with the form it reads (`AttributeError`, `KeyError`) or is beyond the table (`IndexError`); Saga then shows the name itself (see `port/notes.md`).
    fn dd_dformat04_fi(&self, date_val: Dmy, inflect: &str, long_months: &[Lexeme]) -> String {
        let year = self.slash_year(date_val.year, date_val.slash);
        let lex = usize::try_from(date_val.month)
            .ok()
            .and_then(|i| long_months.get(i))
            .cloned()
            .unwrap_or_else(|| Lexeme::plain(date_val.month.to_string()));
        if date_val.day == 0 {
            if date_val.month == 0 {
                return year;
            }
            if !inflect.is_empty() {
                return self.format_long_month_year(date_val.month, &year, inflect, long_months);
            }
            return py_format(
                "{long_month.forms[IN]} {year}",
                &[("long_month", Arg::Lexeme(&lex)), ("year", Arg::Str(&year))],
            )
            .unwrap_or_else(|_| format!("{lex} {year}"));
        }
        if !lex.has_forms() {
            // Not a Lexeme: maybe the month is zero.
            return self.dd_dformat01(date_val);
        }
        py_format(
            "{day:d}. {long_month.forms[P]} {year}",
            &[
                ("day", Arg::Int(date_val.day)),
                ("long_month", Arg::Lexeme(&lex)),
                ("year", Arg::Str(&year)),
            ],
        )
        .unwrap_or_else(|_| format!("{}. {lex} {year}", date_val.day))
    }
}

impl DateDisplay for DateDisplayFI {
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
        "%s ekr."
    }

    fn formats(&self) -> Vec<String> {
        ["VVVV-KK-PP (ISO)", "PP.KK.VVVV", "Päivä Kuukausi Vuosi"]
            .iter()
            .map(|f| (*f).to_owned())
            .collect()
    }

    /// `DateDisplayFI._display_calendar`: ISO, numerical, or `dd_dformat04`.
    fn display_calendar(
        &self,
        date_val: Dmy,
        long_months: &[Lexeme],
        _short_months: Option<&[Lexeme]>,
        inflect: &str,
    ) -> String {
        let value = match self.base().format {
            0 => return self.display_iso(date_val),
            1 => self.dd_dformat01(date_val),
            _ => self.dd_dformat04_fi(date_val, inflect, long_months),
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

    /// Modifiers after the date, spans and ranges, which the random oracle texts seldom form; the expected dates are those the Gramps code gives.
    #[test]
    fn finnish_modifiers_spans_and_ranges() {
        let t: Arc<dyn Translation> = Catalogue::for_language("fi").expect("fi catalogue");
        let parser = make_parser("fi_FI", t);
        let y = |year| dmy(0, 0, year);
        let cases = [
            ("1789 j.", Modifier::After, y(1789), None),
            ("5.3.1789 jälkeen", Modifier::After, dmy(5, 3, 1789), None),
            (
                "vuosien 1789 ja 1790 välillä",
                Modifier::Range,
                y(1789),
                Some(y(1790)),
            ),
            (
                "1789 ja 1790 välillä",
                Modifier::Range,
                y(1789),
                Some(y(1790)),
            ),
            ("1789 - 1790", Modifier::Span, y(1789), Some(y(1790))),
            ("5. maaliskuuta 1789", Modifier::None, dmy(5, 3, 1789), None),
            ("noin 1789", Modifier::About, y(1789), None),
        ];
        for (text, modifier, start, stop) in cases {
            let date = parser.parse(text);
            assert_eq!(date.get_modifier(), modifier, "{text}");
            assert_eq!(date.dateval, DateVal { start, stop }, "{text}");
        }
    }
}
