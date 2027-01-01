//! Port of gramps/gen/datehandler/_date_ar.py
//!
//! Arabic date parsing (`DateParserAR`) and display (`DateDisplayAR`), registered for ar_EG, ar_AR, ar, Arabic and arabic with the numerical format "%d %b, %Y".
//!
//! The tables keep the keys Gramps repeats identically (a Python dictionary keeps one of each).

use std::sync::Arc;

use saga_i18n::lexeme::Lexeme;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, re_match};

/// `gramps.gen.const.ARABIC_COMMA`.
pub const ARABIC_COMMA: &str = "،";

/// The `register_datehandler` call of `_date_ar.py`.
pub const HANDLER: Handler = Handler {
    locales: &["ar_EG", "ar_AR", "ar", "Arabic", "arabic"],
    tformat: "%d %b, %Y",
    parser: Some(|| Arc::new(ParserAR)),
    displayer: Some(|base| Box::new(DateDisplayAR::new(base))),
};

/// `DateParserAR`.
pub struct ParserAR;

impl ParserLocale for ParserAR {
    fn class_tables(&self, parser: &mut DateParser) {
        // Modifiers before the date.
        parser.modifier_to_int = Keywords::new(&[
            ("قبل", Modifier::Before),
            ("قبل", Modifier::Before),
            ("قبل.", Modifier::Before),
            ("بعد", Modifier::After),
            ("بعد", Modifier::After),
            ("بعد.", Modifier::After),
            ("حوالي", Modifier::About),
            ("حوالي.", Modifier::About),
            ("حوالي", Modifier::About),
            ("حوالي", Modifier::About),
            ("حوالي.", Modifier::About),
            ("حوالي", Modifier::About),
            ("from", Modifier::From),
            ("to", Modifier::To),
        ]);
        parser.islamic_to_int = Keywords::complete(&[
            ("محرّم", 1),
            ("محرّم الحرام", 1),
            ("صفر", 2),
            ("ربيع الأول", 3),
            ("ربيع 1", 3),
            ("ربيع الأخير", 4),
            ("ربيع الثاني", 4),
            ("ربيع الثاني", 4),
            ("ربيع الثاني", 4),
            ("ربيع الثاني", 4),
            ("ربيع 2", 4),
            ("جمادى الأولى", 5),
            ("جمادى الأول", 5),
            ("جمادى 1", 5),
            ("جمادى الثانية", 6),
            ("جمادى الأخير", 6),
            ("جمادى الثاني", 6),
            // Gramps maps it to 5, as the base table does "jumaada ii".
            ("جمادى 2", 5),
            ("رجب", 7),
            ("شعبان", 8),
            ("شعبان", 8),
            ("رمضان", 9),
            ("رمضان", 9),
            ("شوال", 10),
            ("ذو القعدة", 11),
            ("ذو القعدة", 11),
            ("ذو القعدة", 11),
            ("ذو الحجة", 12),
            ("ذو الحجة", 12),
            ("ذو الحجة", 12),
        ]);
        parser.bce = [
            "قبل الميلاد",
            "قبل الميلاد",
            "قبل الميلاد",
            "قبل الميلاد",
            "قبل الميلاد",
            "قبل الميلاد",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        parser.calendar_to_int = Keywords::complete(&[
            ("غريغوري", Calendar::Gregorian),
            ("غريغوري", Calendar::Gregorian),
            ("يوليوسي", Calendar::Julian),
            ("يوليوسي", Calendar::Julian),
            ("عبري", Calendar::Hebrew),
            ("عبري", Calendar::Hebrew),
            ("إسلامي", Calendar::Islamic),
            ("إسلامي", Calendar::Islamic),
            ("فرنسي", Calendar::French),
            ("فرنسي جمهوري", Calendar::French),
            ("فرنسي", Calendar::French),
            ("فارسي", Calendar::Persian),
            ("فارسي", Calendar::Persian),
            ("سويدي", Calendar::Swedish),
            ("سويدي", Calendar::Swedish),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("متوقع", Quality::Estimated),
            ("متوقع.", Quality::Estimated),
            ("متوقع", Quality::Estimated),
            ("محسوب.", Quality::Calculated),
            ("محسوب", Quality::Calculated),
            ("محسوب", Quality::Calculated),
        ]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let p = &mut parser.patterns;
        p.span = re_match(r"(من)\s+(?P<start>.+)\s+(إلى)\s+(?P<stop>.+)", true);
        p.range = re_match(r"(بين)\s+(?P<start>.+)\s+(و)\s+(?P<stop>.+)", true);
    }
}

/// The methods of the base class `DateDisplay` as `DateDisplayAR` inherits them, for its overrides that call `DateDisplay.dd_dformat0x(self, …)`. Of what these methods use, `DateDisplayAR` overrides only `_bce_str`.
struct Inherited {
    base: DisplayBase,
}

impl DateDisplay for Inherited {
    fn base(&self) -> &DisplayBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.base
    }

    fn bce_str(&self) -> &str {
        BCE_STR
    }
}

/// `DateDisplayAR._bce_str`.
const BCE_STR: &str = "%s قبل الميلاد.";

/// `DateDisplayAR`.
///
/// Its class attributes `long_months`, `short_months`, `islamic`, `calendar`, `_mod_str` and `_qual_str` are hidden by the instance attributes `DateDisplay.__init__` sets from the catalogue, so they are not ported; `formats` and `_bce_str` are read.
pub struct DateDisplayAR {
    inherited: Inherited,
}

impl DateDisplayAR {
    pub fn new(base: DisplayBase) -> Self {
        Self {
            inherited: Inherited { base },
        }
    }
}

impl DateDisplay for DateDisplayAR {
    fn base(&self) -> &DisplayBase {
        &self.inherited.base
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.inherited.base
    }

    fn bce_str(&self) -> &str {
        BCE_STR
    }

    fn formats(&self) -> Vec<String> {
        [
            "YYYY-MM-DD (قياسي)",
            "عددي",
            "شهر يوم, سنة",
            "شهر يوم, سنة",
            "يوم شهر سنة",
            "يوم شهر سنة",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
    }

    /// `DateDisplayAR.display`: Arabic words for spans and ranges, no inflection.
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
        let scal = self.format_extras(cal, newyear);
        match modifier {
            Modifier::Span | Modifier::Range => {
                let d1 = self.display_cal(cal, start, "");
                let d2 = self.display_cal(cal, date.get_stop_date(), "");
                let (first, second) = if modifier == Modifier::Span {
                    ("من", "إلى")
                } else {
                    ("بين", "و")
                };
                format!("{qual_str}{first} {d1} {second} {d2}{scal}")
            }
            _ => {
                let text = self.display_cal(cal, start, "");
                format!("{qual_str}{}{text}{scal}", self.mod_str(modifier))
            }
        }
    }

    fn dd_dformat01(&self, date_val: Dmy) -> String {
        self.inherited
            .dd_dformat01(date_val)
            .replace(',', ARABIC_COMMA)
    }

    fn dd_dformat02(&self, date_val: Dmy, inflect: &str, long_months: &[Lexeme]) -> String {
        self.inherited
            .dd_dformat02(date_val, inflect, long_months)
            .replace(',', ARABIC_COMMA)
    }

    fn dd_dformat03(&self, date_val: Dmy, inflect: &str, short_months: &[Lexeme]) -> String {
        self.inherited
            .dd_dformat03(date_val, inflect, short_months)
            .replace(',', ARABIC_COMMA)
    }
}
