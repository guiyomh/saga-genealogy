//! Port of gramps/gen/datehandler/_date_pt.py
//!
//! Portuguese date parsing (`DateParserPT`) and display (`DateDisplayPT`), registered for pt_PT, pt_PT.UTF-8, pt_BR, pt_BR.UTF-8, "ptportuguese" and Portuguese with the numerical format "%d-%m-%Y". Gramps writes `"pt" "portuguese"` without a comma between them, which Python joins into the one name "ptportuguese": neither "pt" nor "portuguese" is registered.

use std::sync::Arc;

use crate::date::{Calendar, Date, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, re_match};

/// The `register_datehandler` call of `_date_pt.py`.
pub const HANDLER: Handler = Handler {
    locales: &[
        "pt_PT",
        "pt_PT.UTF-8",
        "pt_BR",
        "pt_BR.UTF-8",
        "ptportuguese",
        "Portuguese",
    ],
    tformat: "%d-%m-%Y",
    parser: Some(|| Arc::new(ParserPT)),
    displayer: Some(|base| Box::new(DateDisplayPT(base))),
};

/// `DateParserPT`.
pub struct ParserPT;

impl ParserLocale for ParserPT {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = Keywords::new(&[
            ("antes de", Modifier::Before),
            ("antes", Modifier::Before),
            ("ant.", Modifier::Before),
            ("ant", Modifier::Before),
            ("depois de", Modifier::After),
            ("depois", Modifier::After),
            ("dep.", Modifier::After),
            ("dep", Modifier::After),
            ("aprox.", Modifier::About),
            ("aprox", Modifier::About),
            ("apr.", Modifier::About),
            ("apr", Modifier::About),
            ("cerca de", Modifier::About),
            ("ca.", Modifier::About),
            ("ca", Modifier::About),
            ("c.", Modifier::About),
            ("por volta de", Modifier::About),
            ("por volta", Modifier::About),
            ("pvd.", Modifier::About),
            ("de", Modifier::From),
            ("até", Modifier::To),
        ]);
        parser.calendar_to_int = Keywords::complete(&[
            ("gregoriano", Calendar::Gregorian),
            ("g", Calendar::Gregorian),
            ("juliano", Calendar::Julian),
            ("j", Calendar::Julian),
            ("hebreu", Calendar::Hebrew),
            ("h", Calendar::Hebrew),
            ("islâmico", Calendar::Islamic),
            ("i", Calendar::Islamic),
            ("revolucionário", Calendar::French),
            ("r", Calendar::French),
            ("persa", Calendar::Persian),
            ("p", Calendar::Persian),
            ("swedish", Calendar::Swedish),
            ("s", Calendar::Swedish),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("estimado", Quality::Estimated),
            ("estimada", Quality::Estimated),
            ("est.", Quality::Estimated),
            ("est", Quality::Estimated),
            ("calc.", Quality::Calculated),
            ("calc", Quality::Calculated),
            ("calculado", Quality::Calculated),
            ("calculada", Quality::Calculated),
        ]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let p = &mut parser.patterns;
        p.span = re_match(r"(de)\s+(?P<start>.+)\s+(a)\s+(?P<stop>.+)", true);
        p.range = re_match(
            r"(entre|ent\.|ent)\s+(?P<start>.+)\s+(e)\s+(?P<stop>.+)",
            true,
        );
    }
}

/// `DateDisplayPT`. Its class attributes `long_months`, `short_months`, `calendar`, `_mod_str` and `_qual_str` are hidden by the instance attributes `DateDisplay.__init__` sets from the catalogue; `formats` is not.
pub struct DateDisplayPT(pub DisplayBase);

impl DateDisplay for DateDisplayPT {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn formats(&self) -> Vec<String> {
        [
            "AAAA-MM-DD (ISO)",
            "Numérica",
            "Mês Dia, Ano",
            "MÊS Dia, Ano",
            "Dia Mês, Ano",
            "Dia MÊS, Ano",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayPT.display`.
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
            Modifier::Span => compound("de", "a"),
            Modifier::Range => compound("entre", "e"),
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
    use crate::date::{DateVal, Dmy, NewYear, SetArgs};
    use crate::datehandler::{make_displayer, make_parser};
    use saga_i18n::{Catalogue, Translation};

    fn date(modifier: Modifier) -> Date {
        let mut date = Date::new();
        date.set(SetArgs {
            quality: Some(Quality::None),
            modifier: Some(modifier),
            calendar: Some(Calendar::Gregorian),
            value: Some(DateVal {
                start: Dmy::new(5, 2, 1789, false),
                stop: None,
            }),
            text: None,
            newyear: NewYear::Jan1,
        })
        .expect("valid date");
        date
    }

    /// `DateHandlerTest` fails for pt_BR in Gramps too: the pt_BR catalogue leaves the "from " and "to " date modifiers untranslated, and `DateParserPT` reads "de" and "até" only.
    #[test]
    fn pt_br_from_and_to_do_not_round_trip() {
        let t: Arc<dyn Translation> = Catalogue::for_language("pt_BR").expect("pt_BR catalogue");
        let displayer = make_displayer("pt_BR", 0, t.clone());
        let parser = make_parser("pt_BR", t);
        for (modifier, shown) in [
            (Modifier::From, "from 1789-02-05"),
            (Modifier::To, "to 1789-02-05"),
        ] {
            let d = date(modifier);
            assert_eq!(displayer.display(&d), shown);
            assert_eq!(parser.parse(shown).get_modifier(), Modifier::TextOnly);
        }
        for modifier in [
            Modifier::None,
            Modifier::Before,
            Modifier::After,
            Modifier::About,
        ] {
            let d = date(modifier);
            assert!(d.is_equal(&parser.parse(&displayer.display(&d))));
        }
    }
}
