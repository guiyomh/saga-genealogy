//! Port of gramps/gen/datehandler/_datehandler.py, `gramps/gen/datehandler/__init__.py` and gramps/gen/datehandler/_dateutils.py
//!
//! The table of date handlers by locale (`LANG_TO_PARSER`, `LANG_TO_DISPLAY`, `locale_tformat`), and the process-wide parser and displayer Gramps creates at import time for the user's locale, with the functions of `_dateutils.py` that use them.
//!
//! Only the English handlers exist so far (the locales of `_datehandler.py` itself); the 28 other languages of `gramps/gen/datehandler/_date_<lang>.py` register here as they are ported.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use saga_i18n::{Translation, glocale};

use crate::date::Date;
use crate::datedisplay::{self, DateDisplay};
use crate::dateparser::DateParser;

/// Which `DateDisplay` class a locale uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayClass {
    /// `DateDisplay`: ISO only, whatever the format.
    Base,
    /// `DateDisplayEn`.
    En,
    /// `DateDisplayGB`.
    Gb,
    /// `DateDisplayFR`, with `DateParserFR`.
    Fr,
}

/// The locale strings of `_datehandler.py`: (names, date format, has a parser and displayer of its own).
const LOCALES: &[(&[&str], &str, Option<DisplayClass>)] = &[
    // Locales with no handler of their own (the `no_handler` table).
    (&["C"], "%d/%m/%Y", Some(DisplayClass::En)),
    (&["eo_EO", "eo", "Esperanto"], "%d/%m/%Y", None),
    (&["sq_AL", "sq", "Albanian"], "%Y/%b/%d", None),
    (&["ta_IN", "ta", "Tamil"], "%A %d %B %Y", None),
    (&["tr_TR", "tr", "Turkish"], "%d/%m/%Y", None),
    (&["vi_VN", "vi", "Vietnamese"], "%d/%m/%Y", None),
    // register_datehandler calls of `_datehandler.py`; "%y" becomes "%Y" as in Gramps.
    (
        &["en_GB", "English_United Kingdom"],
        "%d/%m/%Y",
        Some(DisplayClass::Gb),
    ),
    (
        &["en_US", "en", "English_United States"],
        "%m/%d/%Y",
        Some(DisplayClass::En),
    ),
    // gramps/gen/datehandler/_date_fr.py
    (
        &crate::date_fr::LOCALES,
        crate::date_fr::TFORMAT,
        Some(DisplayClass::Fr),
    ),
];

/// `locale_tformat[lang]`: the numerical date format of a locale.
pub fn locale_tformat(lang: &str) -> Option<&'static str> {
    LOCALES
        .iter()
        .find(|(names, _, _)| names.contains(&lang))
        .map(|(_, f, _)| *f)
}

/// `main_locale[lang]`: the first name of the locale's entry.
pub fn main_locale(lang: &str) -> Option<&'static str> {
    LOCALES
        .iter()
        .find(|(names, _, _)| names.contains(&lang))
        .map(|(names, _, _)| names[0])
}

/// `LANG_TO_DISPLAY[lang]`. `ko_KR` uses the base `DateDisplay` in Gramps.
pub fn display_class(lang: &str) -> Option<DisplayClass> {
    if lang == "ko_KR" {
        return Some(DisplayClass::Base);
    }
    LOCALES
        .iter()
        .find(|(names, _, _)| names.contains(&lang))
        .and_then(|(_, _, d)| *d)
}

/// `LANG_TO_PARSER[lang]` exists: every locale with a displayer of its own also has `DateParser`.
pub fn has_parser(lang: &str) -> bool {
    LOCALES
        .iter()
        .any(|(names, _, d)| names.contains(&lang) && d.is_some())
}

/// `LANG` and `LANG_SHORT` of `_datehandler.py`, from a locale name such as "fr_FR.UTF-8".
pub fn lang_and_short(calendar: &str) -> (String, String) {
    let lang = if calendar.to_uppercase().contains(".UTF-8") {
        calendar.split('.').next().unwrap_or_default().to_owned()
    } else {
        calendar.to_owned()
    };
    let short = if lang.is_empty() {
        "C".to_owned()
    } else {
        lang.split('_').next().unwrap_or_default().to_owned()
    };
    (lang, short)
}

/// `locale_tformat` of the locale, or of `en_GB` when it has none, as `DateParser` and `DateDisplay` choose it.
pub fn dhformat_for(lang: &str) -> &'static str {
    let (lang_full, _) = lang_and_short(lang);
    locale_tformat(&lang_full)
        .or_else(|| locale_tformat("en_GB"))
        .unwrap_or("%d/%m/%Y")
}

/// A date displayer for a locale, like `LANG_TO_DISPLAY[LANG]` (or `[LANG_SHORT]`, or `["C"]`) with `blocale` for that locale.
pub fn make_displayer(lang: &str, format: usize, t: Arc<dyn Translation>) -> Box<dyn DateDisplay> {
    let (lang_full, short) = lang_and_short(lang);
    let class = display_class(&lang_full)
        .or_else(|| display_class(&short))
        .unwrap_or(DisplayClass::En);
    datedisplay::new_displayer(class, dhformat_for(lang), format, t)
}

/// A date parser for a locale, like `LANG_TO_PARSER[LANG]` (or `[LANG_SHORT]`, or `["C"]`) with `plocale` for that locale.
pub fn make_parser(lang: &str, t: Arc<dyn Translation>) -> DateParser {
    let (lang_full, short) = lang_and_short(lang);
    let class = [lang_full.as_str(), short.as_str()]
        .into_iter()
        .find(|l| has_parser(l))
        .and_then(display_class);
    match class {
        Some(DisplayClass::Fr) => {
            DateParser::new_with(dhformat_for(lang), t, &crate::date_fr::ParserFR)
        }
        _ => DateParser::new(dhformat_for(lang), t),
    }
}

struct Handlers {
    lang: String,
    parser: DateParser,
    displayer: Box<dyn DateDisplay>,
}

static HANDLERS: Mutex<Option<Handlers>> = Mutex::new(None);

fn default_lang() -> String {
    std::env::var("LC_ALL")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var("LC_TIME").ok().filter(|v| !v.is_empty()))
        .or_else(|| std::env::var("LANG").ok())
        .unwrap_or_default()
}

fn handlers() -> MutexGuard<'static, Option<Handlers>> {
    let mut guard = HANDLERS.lock().unwrap_or_else(PoisonError::into_inner);
    if guard.is_none() {
        let lang = default_lang();
        *guard = Some(Handlers {
            parser: make_parser(&lang, glocale()),
            displayer: make_displayer(&lang, 0, glocale()),
            lang,
        });
    }
    guard
}

/// Choose the locale of the process-wide parser and displayer, as Gramps does at import time from the user's locale (`LC_ALL`, `LC_TIME` or `LANG` by default).
pub fn set_lang(lang: &str) {
    let mut guard = HANDLERS.lock().unwrap_or_else(PoisonError::into_inner);
    let format = guard.as_ref().map_or(0, |h| h.displayer.base().format);
    *guard = Some(Handlers {
        parser: make_parser(lang, glocale()),
        displayer: make_displayer(lang, format, glocale()),
        lang: lang.to_owned(),
    });
}

/// The locale of the process-wide parser and displayer.
pub fn lang() -> String {
    handlers()
        .as_ref()
        .map(|h| h.lang.clone())
        .unwrap_or_default()
}

/// `parser.parse(text)`.
pub fn parse(text: &str) -> Date {
    handlers()
        .as_ref()
        .map(|h| h.parser.parse(text))
        .unwrap_or_default()
}

/// `parser.set_date(date, text)`.
pub fn set_date(date: &mut Date, text: &str) {
    if let Some(h) = handlers().as_ref() {
        h.parser.set_date_or_text(date, text);
    }
}

/// `displayer.display(date)`.
pub fn display(date: &Date) -> String {
    handlers()
        .as_ref()
        .map(|h| h.displayer.display(date))
        .unwrap_or_default()
}

/// `_dateutils.set_format`.
pub fn set_format(value: usize) {
    if let Some(h) = handlers().as_mut() {
        h.displayer.set_format(value);
    }
}

/// `_dateutils.get_date_formats`: the names of the display formats, translated.
pub fn get_date_formats(flocale: &dyn Translation) -> Vec<String> {
    let formats = make_displayer(&lang(), 0, Arc::new(saga_i18n::English)).formats();
    formats.iter().map(|f| flocale.sgettext(f, "")).collect()
}

/// `_dateutils.get_date_valid` for a date.
pub fn get_date_valid(date: &Date) -> bool {
    date.get_valid()
}
