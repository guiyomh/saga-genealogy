//! Port of gramps/gen/datehandler/_datehandler.py, `gramps/gen/datehandler/__init__.py` and gramps/gen/datehandler/_dateutils.py
//!
//! The table of date handlers by locale (`LANG_TO_PARSER`, `LANG_TO_DISPLAY`, `locale_tformat`), and the process-wide parser and displayer Gramps creates at import time for the user's locale, with the functions of `_dateutils.py` that use them.
//!
//! Each ported language module of `gramps/gen/datehandler/_date_<lang>.py` exports a [`Handler`] and adds one line to [`HANDLERS`].

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use saga_i18n::{Translation, glocale};

use crate::date::Date;
use crate::datedisplay::{DateDisplay, DateDisplayBase, DateDisplayEn, DateDisplayGB, DisplayBase};
use crate::dateparser::{BaseLocale, DateParser, ParserLocale};

/// A `register_datehandler` call: the locale names, the numerical format and the classes. Each language module exports one as `HANDLER`, and [`HANDLERS`] lists them.
pub struct Handler {
    /// The locale names; the first is `main_locale` of the others.
    pub locales: &'static [&'static str],
    /// The numerical date format, with "%y" already turned into "%Y" as `register_datehandler` does.
    pub tformat: &'static str,
    /// The `DateParser` subclass, or `None` when the locale has no `LANG_TO_PARSER` entry.
    pub parser: Option<fn() -> Arc<dyn ParserLocale>>,
    /// The `DateDisplay` subclass, or `None` when the locale has no `LANG_TO_DISPLAY` entry.
    pub displayer: Option<fn(DisplayBase) -> Box<dyn DateDisplay>>,
}

fn base_parser() -> Arc<dyn ParserLocale> {
    Arc::new(BaseLocale)
}

fn display_en(base: DisplayBase) -> Box<dyn DateDisplay> {
    Box::new(DateDisplayEn(base))
}

fn display_gb(base: DisplayBase) -> Box<dyn DateDisplay> {
    Box::new(DateDisplayGB(base))
}

fn display_base(base: DisplayBase) -> Box<dyn DateDisplay> {
    Box::new(DateDisplayBase(base))
}

const fn no_handler(locales: &'static [&'static str], tformat: &'static str) -> Handler {
    Handler {
        locales,
        tformat,
        parser: None,
        displayer: None,
    }
}

/// The `no_handler` table of `_datehandler.py`: locales with a date format but no handler of their own. "C" has the English classes.
const C: Handler = Handler {
    locales: &["C"],
    tformat: "%d/%m/%Y",
    parser: Some(base_parser),
    displayer: Some(display_en),
};
const EO: Handler = no_handler(&["eo_EO", "eo", "Esperanto"], "%d/%m/%Y");
const SQ: Handler = no_handler(&["sq_AL", "sq", "Albanian"], "%Y/%b/%d");
const TA: Handler = no_handler(&["ta_IN", "ta", "Tamil"], "%A %d %B %Y");
const TR: Handler = no_handler(&["tr_TR", "tr", "Turkish"], "%d/%m/%Y");
const VI: Handler = no_handler(&["vi_VN", "vi", "Vietnamese"], "%d/%m/%Y");
/// `LANG_TO_DISPLAY["ko_KR"] = DateDisplay`, with no parser and no format of its own.
const KO: Handler = Handler {
    locales: &["ko_KR"],
    tformat: "",
    parser: None,
    displayer: Some(display_base),
};
/// The `register_datehandler` calls of `_datehandler.py`.
const EN_GB: Handler = Handler {
    locales: &["en_GB", "English_United Kingdom"],
    tformat: "%d/%m/%Y",
    parser: Some(base_parser),
    displayer: Some(display_gb),
};
const EN_US: Handler = Handler {
    locales: &["en_US", "en", "English_United States"],
    tformat: "%m/%d/%Y",
    parser: Some(base_parser),
    displayer: Some(display_en),
};

/// Every handler, in registration order: those of `_datehandler.py`, then the language modules in the order `gramps/gen/datehandler/__init__.py` imports them (alphabetical), each with its `register_datehandler` calls in their order. When two calls name the same locale, the last one wins, as in the Gramps dictionaries.
pub const HANDLERS: &[&Handler] = &[
    &C,
    &EO,
    &SQ,
    &TA,
    &TR,
    &VI,
    &KO,
    &EN_GB,
    &EN_US,
    &crate::date_ar::HANDLER,
    &crate::date_bg::HANDLER,
    &crate::date_ca::HANDLER,
    &crate::date_cs::HANDLER,
    &crate::date_da::HANDLER,
    &crate::date_de::HANDLER,
    &crate::date_de::HANDLER_AT,
    &crate::date_el::HANDLER,
    &crate::date_es::HANDLER,
    &crate::date_fi::HANDLER,
    &crate::date_fr::HANDLER,
    &crate::date_he::HANDLER,
    &crate::date_hr::HANDLER,
    &crate::date_hu::HANDLER,
    &crate::date_is::HANDLER,
    &crate::date_it::HANDLER,
    &crate::date_ja::HANDLER,
    &crate::date_lt::HANDLER,
    &crate::date_nb::HANDLER,
    &crate::date_nl::HANDLER,
    &crate::date_pl::HANDLER,
    &crate::date_pt::HANDLER,
    &crate::date_ru::HANDLER,
    &crate::date_sk::HANDLER,
    &crate::date_sl::HANDLER,
    &crate::date_sr::HANDLER_LATIN,
    &crate::date_sr::HANDLER,
    &crate::date_sv::HANDLER,
    &crate::date_uk::HANDLER,
    &crate::date_zh_cn::HANDLER,
    &crate::date_zh_tw::HANDLER,
];

/// The last registration of a locale name, as the Gramps dictionaries keep it.
fn handler(lang: &str) -> Option<&'static Handler> {
    HANDLERS
        .iter()
        .rev()
        .find(|h| h.locales.contains(&lang))
        .copied()
}

/// `locale_tformat[lang]`: the numerical date format of a locale.
pub fn locale_tformat(lang: &str) -> Option<&'static str> {
    handler(lang).map(|h| h.tformat).filter(|f| !f.is_empty())
}

/// `main_locale[lang]`: the first name of the locale's entry.
pub fn main_locale(lang: &str) -> Option<&'static str> {
    handler(lang)
        .filter(|h| !h.tformat.is_empty())
        .map(|h| h.locales[0])
}

/// `LANG_TO_PARSER[lang]`.
pub fn parser_class(lang: &str) -> Option<fn() -> Arc<dyn ParserLocale>> {
    HANDLERS
        .iter()
        .rev()
        .find(|h| h.locales.contains(&lang) && h.parser.is_some())
        .and_then(|h| h.parser)
}

/// `LANG_TO_DISPLAY[lang]`.
pub fn display_class(lang: &str) -> Option<fn(DisplayBase) -> Box<dyn DateDisplay>> {
    HANDLERS
        .iter()
        .rev()
        .find(|h| h.locales.contains(&lang) && h.displayer.is_some())
        .and_then(|h| h.displayer)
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
        .unwrap_or(display_en);
    class(DisplayBase::new(dhformat_for(lang), format, t))
}

/// A date parser for a locale, like `LANG_TO_PARSER[LANG]` (or `[LANG_SHORT]`, or `["C"]`) with `plocale` for that locale.
pub fn make_parser(lang: &str, t: Arc<dyn Translation>) -> DateParser {
    let (lang_full, short) = lang_and_short(lang);
    let class = parser_class(&lang_full)
        .or_else(|| parser_class(&short))
        .unwrap_or(base_parser);
    DateParser::new_with(dhformat_for(lang), t, class())
}

struct ProcessHandlers {
    lang: String,
    parser: DateParser,
    displayer: Box<dyn DateDisplay>,
}

static PROCESS_HANDLERS: Mutex<Option<ProcessHandlers>> = Mutex::new(None);

fn default_lang() -> String {
    std::env::var("LC_ALL")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var("LC_TIME").ok().filter(|v| !v.is_empty()))
        .or_else(|| std::env::var("LANG").ok())
        .unwrap_or_default()
}

fn handlers() -> MutexGuard<'static, Option<ProcessHandlers>> {
    let mut guard = PROCESS_HANDLERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if guard.is_none() {
        let lang = default_lang();
        *guard = Some(ProcessHandlers {
            parser: make_parser(&lang, glocale()),
            displayer: make_displayer(&lang, 0, glocale()),
            lang,
        });
    }
    guard
}

/// Choose the locale of the process-wide parser and displayer, as Gramps does at import time from the user's locale (`LC_ALL`, `LC_TIME` or `LANG` by default).
pub fn set_lang(lang: &str) {
    let mut guard = PROCESS_HANDLERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let format = guard.as_ref().map_or(0, |h| h.displayer.base().format);
    *guard = Some(ProcessHandlers {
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

/// `parser.set_date(date, text)`; `_dateutils.set_date` and `get_date`, which take a `DateBase` object, are `saga_model::datebase::set_date` and `get_date`.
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

/// `_dateutils.get_date_valid` for a date; `saga_model::datebase::get_date_valid` takes the `DateBase` object as Gramps does.
pub fn get_date_valid(date: &Date) -> bool {
    date.get_valid()
}

/// `_dateutils.format_time`: a time in seconds since 1970 as the date in the current display format, then the time as `time.strftime(" %X")` writes it.
///
/// Gramps reads the local time (`time.localtime`) and writes `%X` in the user's locale; Saga reads UTC and writes the C locale form, "HH:MM:SS", as `TableObject.get_change_display` does. See `port/notes.md`, M2.
pub fn format_time(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400);
    // 2440588 is the serial day number of 1970-01-01.
    let (y, m, d) = crate::gcalendar::gregorian_ymd(2_440_588 + days);
    format!(
        "{} {:02}:{:02}:{:02}",
        display(&Date::from_ymd(y, m, d)),
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}
