//! Port of gramps/gen/datehandler/_date_el.py
//!
//! Greek date parsing (`DateParserEL`) and display (`DateDisplayEL`), registered for el_GR, el_CY, el, Greek and greek with the numerical format "%d/%m/%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, re_match};

/// The `register_datehandler` call of `_date_el.py`.
pub const HANDLER: Handler = Handler {
    locales: &["el_GR", "el_CY", "el", "Greek", "greek"],
    tformat: "%d/%m/%Y",
    parser: Some(|| Arc::new(ParserEL)),
    displayer: Some(|base| Box::new(DateDisplayEL(base))),
};

/// `DateParserEL`.
pub struct ParserEL;

impl ParserLocale for ParserEL {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = Keywords::new(&[
            ("προ του", Modifier::Before),
            ("πριν το", Modifier::Before),
            ("πριν από τις", Modifier::Before),
            ("πριν από την", Modifier::Before),
            ("πριν από το", Modifier::Before),
            ("πριν από τον", Modifier::Before),
            ("προ", Modifier::Before),
            ("πρ.", Modifier::Before),
            ("μετά το", Modifier::After),
            ("μετά από τις", Modifier::After),
            ("μετά από την", Modifier::After),
            ("μετά από το", Modifier::After),
            ("μετά από τον", Modifier::After),
            ("μετά", Modifier::After),
            ("μετ.", Modifier::After),
            ("γύρω στο", Modifier::About),
            ("γύρω στον", Modifier::About),
            ("γύρω στις", Modifier::About),
            ("περίπου το", Modifier::About),
            ("περ.", Modifier::About),
            ("γυρ.", Modifier::About),
            ("~", Modifier::About),
            ("from", Modifier::From),
            ("to", Modifier::To),
        ]);
        parser.bce = ["π.Χ.", "π.Κ.Χ.", "π.Κ.Ε.", "π.Χ"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        // Its own list. Gramps lists "γ" twice: the Python dict keeps its first place and its last value, the French calendar.
        parser.calendar_to_int = Keywords::complete(&[
            ("γρηγοριανό", Calendar::Gregorian),
            ("γ", Calendar::Gregorian),
            ("ιουλιανό", Calendar::Julian),
            ("ι", Calendar::Julian),
            ("εβραϊκό", Calendar::Hebrew),
            ("ε", Calendar::Hebrew),
            ("ισλαμικό", Calendar::Islamic),
            ("ισλ", Calendar::Islamic),
            ("γαλλικό", Calendar::French),
            ("γαλλικής δημοκρατίας", Calendar::French),
            ("γ", Calendar::French),
            ("περσικό", Calendar::Persian),
            ("π", Calendar::Persian),
            ("σουηδικό", Calendar::Swedish),
            ("σ", Calendar::Swedish),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("κατʼ εκτίμηση", Quality::Estimated),
            ("εκτιμώμενη", Quality::Estimated),
            ("εκτ.", Quality::Estimated),
            ("εκτ", Quality::Estimated),
            ("υπολογ", Quality::Calculated),
            ("υπολογ.", Quality::Calculated),
            ("υπολογισμένη", Quality::Calculated),
            ("με υπολογισμό", Quality::Calculated),
        ]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let p = &mut parser.patterns;
        p.span = re_match(r"(από)\s+(?P<start>.+)\s+(έως)\s+(?P<stop>.+)", true);
        p.range = re_match(
            r"(μετ|μετ\.|μεταξύ)\s+(?P<start>.+)\s+(και)\s+(?P<stop>.+)",
            true,
        );
    }
}

/// `DateDisplayEL`. Its class attributes `long_months`, `short_months`, `_mod_str` and `_qual_str` are hidden by the instance attributes `DateDisplay.__init__` sets from the catalogue; `_bce_str` and `formats` are not.
pub struct DateDisplayEL(pub DisplayBase);

impl DateDisplay for DateDisplayEL {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn bce_str(&self) -> &str {
        "%s π.Χ."
    }

    fn formats(&self) -> Vec<String> {
        [
            "ΕΕΕΕ-ΜΜ-ΗΗ (ISO)",
            "ΗΗ-ΜΜ-ΕΕΕΕ",
            "ΗΗ/ΜΜ/ΕΕΕΕ",
            "ΗΗ Μήνας ΕΕΕΕ",
            "ΗΗ Μήν ΕΕΕΕ",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayEL._display_gregorian`: five formats of its own. Julian and Swedish dates keep the base method (see `port/notes.md`).
    fn display_gregorian(&self, date_val: Dmy, _inflect: &str) -> String {
        let b = self.base();
        let year = self.slash_year(date_val.year, date_val.slash);
        let (d, m) = (date_val.day, date_val.month);
        let name = |months: &[saga_i18n::lexeme::Lexeme]| {
            usize::try_from(m)
                .ok()
                .and_then(|i| months.get(i))
                .map_or_else(|| m.to_string(), ToString::to_string)
        };
        let value = match b.format {
            0 => return self.display_iso(date_val),
            1 | 2 => {
                let sep = if b.format == 1 { "-" } else { "/" };
                if d == 0 {
                    if m == 0 {
                        year
                    } else {
                        format!("{m}{sep}{year}")
                    }
                } else {
                    format!("{d}{sep}{m}{sep}{year}")
                }
            }
            _ => {
                let months = if b.format == 3 {
                    &b.ds.long_months
                } else {
                    &b.ds.short_months
                };
                if d == 0 {
                    if m == 0 {
                        year
                    } else {
                        format!("{} {year}", name(months))
                    }
                } else {
                    format!("{d} {} {year}", name(months))
                }
            }
        };
        if date_val.year < 0 {
            self.bce_str().replacen("%s", &value, 1)
        } else {
            value
        }
    }

    /// `DateDisplayEL.display`.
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
            Modifier::Span => compound("από", "έως"),
            Modifier::Range => compound("μεταξύ", "και"),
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
    use crate::datehandler::make_parser;
    use saga_i18n::{Catalogue, Translation};

    /// "γ" is listed twice in `DateParserEL.calendar_to_int`; the last value, the French calendar, wins, as in the Gramps code.
    #[test]
    fn gamma_is_the_french_calendar() {
        let t: Arc<dyn Translation> = Catalogue::for_language("el").expect("el catalogue");
        let parser = make_parser("el_GR", t);
        let date = parser.parse("1789 (γ)");
        assert_eq!(date.get_calendar(), Calendar::French);
        assert_eq!(date.get_start_date(), Dmy::new(0, 0, 1789, false));
        // A Gregorian month name is not a French one: Gramps keeps the text.
        let date = parser.parse("5 Μαρ 1789 (γ)");
        assert_eq!(date.get_modifier(), Modifier::TextOnly);
        assert_eq!(date.get_text(), "5 Μαρ 1789");
    }
}
