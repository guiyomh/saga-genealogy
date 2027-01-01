//! Port of gramps/gen/datehandler/_date_bg.py
//!
//! Bulgarian date parsing (`DateParserBG`) and display (`DateDisplayBG`), registered for bg_BG, bg, bulgarian and Bulgarian with the numerical format "%e.%m.%Y".

use std::sync::Arc;

use crate::date::{Calendar, Date, Dmy, Modifier, Quality};
use crate::date_sk::display_words;
use crate::datedisplay::{DateDisplay, DisplayBase};
use crate::datehandler::Handler;
use crate::dateparser::{DateParser, Keywords, ParserLocale, prepend, re_match};

/// The `register_datehandler` call of `_date_bg.py`.
pub const HANDLER: Handler = Handler {
    locales: &["bg_BG", "bg", "bulgarian", "Bulgarian"],
    tformat: "%e.%m.%Y",
    parser: Some(|| Arc::new(ParserBG)),
    displayer: Some(|base| Box::new(DateDisplayBG(base))),
};

/// `DateParserBG`.
pub struct ParserBG;

impl ParserLocale for ParserBG {
    fn class_tables(&self, parser: &mut DateParser) {
        parser.modifier_to_int = Keywords::new(&[
            ("преди", Modifier::Before),
            ("пр.", Modifier::Before),
            ("пр", Modifier::Before),
            ("след", Modifier::After),
            ("сл.", Modifier::After),
            ("сл", Modifier::After),
            ("ок", Modifier::About),
            ("ок.", Modifier::About),
            ("около", Modifier::About),
            ("примерно", Modifier::About),
            ("прим", Modifier::About),
            ("прим.", Modifier::About),
            ("приблизително", Modifier::About),
            ("приб.", Modifier::About),
            ("прибл.", Modifier::About),
            ("приб", Modifier::About),
            ("прибл", Modifier::About),
            ("from", Modifier::From),
            ("to", Modifier::To),
        ]);
        parser.calendar_to_int = Keywords::complete(&[
            ("григориански", Calendar::Gregorian),
            ("г", Calendar::Gregorian),
            ("юлиански", Calendar::Julian),
            ("ю", Calendar::Julian),
            ("еврейски", Calendar::Hebrew),
            ("е", Calendar::Hebrew),
            ("ислямски", Calendar::Islamic),
            ("и", Calendar::Islamic),
            ("френски републикански", Calendar::French),
            ("републикански", Calendar::French),
            ("фр.реп.", Calendar::French),
            ("р", Calendar::French),
            ("френски", Calendar::French),
            ("фр.", Calendar::French),
            ("персийски", Calendar::Persian),
            ("п", Calendar::Persian),
        ]);
        // "eлул" starts with a Latin "e", as in Gramps.
        parser.hebrew_to_int = Keywords::complete(&[
            ("тишрей", 1),
            ("мархешван", 2),
            ("кислев", 3),
            ("тевет", 4),
            ("шват", 5),
            ("адар", 6),
            ("адар бет", 7),
            ("нисан", 8),
            ("ияр", 9),
            ("сиван", 10),
            ("тамуз", 11),
            ("ав", 12),
            ("eлул", 13),
        ]);
        parser.islamic_to_int = Keywords::complete(&[
            ("мухаррам", 1),
            ("саффар", 2),
            ("рабиу-л-ауал", 3),
            ("рабиу-с-сани", 4),
            ("джумадал-уля", 5),
            ("джумада-с-сания", 6),
            ("раджаб", 7),
            ("шаабан", 8),
            ("рамадан", 9),
            ("шауал", 10),
            ("зу-л-кида", 11),
            ("зул-л-хиджа", 12),
        ]);
        parser.persian_to_int = Keywords::complete(&[
            ("фарвардин", 1),
            ("урдбихищ", 2),
            ("хурдад", 3),
            ("тир", 4),
            ("мурдад", 5),
            ("шахривар", 6),
            ("михр", 7),
            ("абан", 8),
            ("азар", 9),
            ("дай", 10),
            ("бахман", 11),
            ("исфаидармуз", 12),
        ]);
        parser.french_to_int = Keywords::complete(&[
            ("вандемер", 1),
            ("брюмер", 2),
            ("фример", 3),
            ("нивоз", 4),
            ("плювиоз", 5),
            ("вантоз", 6),
            ("жерминал", 7),
            ("флореал", 8),
            ("прериал", 9),
            ("месидор", 10),
            ("термидор", 11),
            ("фрюктидор", 12),
            ("допълнителен", 13),
        ]);
        parser.quality_to_int = Keywords::new(&[
            ("приблизително", Quality::Estimated),
            ("прибл.", Quality::Estimated),
            ("изчислено", Quality::Calculated),
            ("изчисл.", Quality::Calculated),
            ("изч.", Quality::Calculated),
        ]);
        prepend(&mut parser.bce, &["преди Христа", "пр. Хр.", "пр.Хр."]);
    }

    fn after_init_strings(&self, parser: &mut DateParser) {
        let p = &mut parser.patterns;
        p.span = re_match(r"(от)\s+(?P<start>.+)\s+(до)\s+(?P<stop>.+)", true);
        p.range = re_match(r"(между)\s+(?P<start>.+)\s+(и)\s+(?P<stop>.+)", true);
    }
}

/// `DateDisplayBG`. Its class attributes `long_months`, `short_months`, `calendar`, `_mod_str`, `_qual_str`, `hebrew`, `islamic`, `persian` and `french` are hidden by those `DateDisplay.__init__` assigns from the catalogue.
pub struct DateDisplayBG(pub DisplayBase);

impl DateDisplay for DateDisplayBG {
    fn base(&self) -> &DisplayBase {
        &self.0
    }

    fn base_mut(&mut self) -> &mut DisplayBase {
        &mut self.0
    }

    fn display(&self, date: &Date) -> String {
        display_words(self, date, ("от", "до"), ("между", "и"))
    }

    fn bce_str(&self) -> &str {
        "%s пр. Хр."
    }

    fn formats(&self) -> Vec<String> {
        [
            "ГГГГ-ММ-ДД (ISO)",
            "Числов",
            "Месец Ден, Година",
            "Мес. Ден, Година",
            "Ден Месец Година",
            "Ден Мес. Година",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect()
    }

    /// `DateDisplayBG.dd_dformat01`: the day is "%e", not "%d".
    fn dd_dformat01(&self, date_val: Dmy) -> String {
        if date_val.slash {
            return self.display_iso(date_val);
        }
        if date_val.day == 0 && date_val.month == 0 {
            return date_val.year.to_string();
        }
        let mut value = self
            .base()
            .dhformat
            .replace("%m", &date_val.month.to_string())
            .replace("%b", &date_val.month.to_string());
        if date_val.day == 0 {
            // Ignore the zero day and its delimiter: `value[i_day : i_day + 3]`, where `find` gives -1 without "%e".
            let chars: Vec<char> = value.chars().collect();
            let removed: String = match value.find("%e") {
                Some(byte) => {
                    let i = value[..byte].chars().count();
                    chars[i..(i + 3).min(chars.len())].iter().collect()
                }
                // value[-1:2]: the last character of a value of one or two characters.
                None if (1..=2).contains(&chars.len()) => {
                    chars.last().map(ToString::to_string).unwrap_or_default()
                }
                None => String::new(),
            };
            value = value.replace(&removed, "");
        }
        value = value.replace("%e", &date_val.day.to_string());
        value = value.replace("%Y", &date_val.year.abs().to_string());
        value.replace('-', "/")
    }
}
