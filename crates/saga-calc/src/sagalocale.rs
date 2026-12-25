//! Port of gramps/gen/utils/grampslocale.py: which translation a locale gets, the names of the languages, the collation (`sort_key`, `strcoll`) and the numbers (`format_string`, `float`).
//!
//! Gramps sorts with ICU (PyICU) when it is installed, as it is for its users, else with the C library's `strxfrm`; Saga always sorts with ICU, through ICU4X (`icu_collator`). ICU4X's sort keys are not ICU4C's bytes, so `sort_key` gives other strings than Gramps but in the same order, which is what the tests check. Gramps reads the locale through Python's `locale` module; Saga reads the same environment variables. The available translations are English and the catalogues Saga embeds (`saga_i18n::LANGUAGES`) that Gramps installs. `date_displayer`, and so `get_date`, is `locale_date_displayer` of `saga-reports`; `date_parser` is in `saga_date::datehandler`; `get_type` is the `xml_str` of each type. Not ported: `get_addon_translator`, which waits for plugins; see `port/notes.md`, M6.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use icu_collator::options::CollatorOptions;
use icu_collator::{CollatorBorrowed, CollatorPreferences};
use icu_locale_core::Locale;
use saga_db::pyformat::PyFormatError;
use saga_i18n::{Catalogue, English, LANGUAGES, Translation};

use crate::numeric::{self, NumericConv};

/// `_RTL_LOCALES`: the languages written right to left.
const RTL_LOCALES: [&str; 2] = ["ar", "he"];

/// `INCOMPLETE_TRANSLATIONS`: languages less than 70% translated.
pub const INCOMPLETE_TRANSLATIONS: [&str; 7] = ["ar", "ba", "bg", "ko", "sq", "zh_HK", "zh_TW"];

/// The English name of each language, the third column of `_LOCALE_NAMES` (gramps/gen/utils/win32locale.py).
const LOCALE_NAMES: [(&str, &str); 49] = [
    ("ar", "Arabic"),
    ("ba", "Bashkir"),
    ("bg", "Bulgarian"),
    ("br", "Breton"),
    ("ca", "Catalan"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("de", "German"),
    ("de_AT", "German (Austria)"),
    ("el", "Greek"),
    ("en", "English (USA)"),
    ("en_GB", "English"),
    ("eo", "Esperanto"),
    ("es", "Spanish"),
    ("fa", "Farsi"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("ga", "Gaelic"),
    ("gl", "Galician"),
    ("he", "Hebrew"),
    ("hr", "Croatian"),
    ("hu", "Hungarian"),
    ("id", "Indonesian"),
    ("is", "Icelandic"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("lt", "Lithuanian"),
    ("mk", "Macedonian"),
    ("nb", "Norwegian Bokmal"),
    ("nl", "Dutch"),
    ("nn", "Norwegian Nynorsk"),
    ("pl", "Polish"),
    ("pt_BR", "Portuguese (Brazil)"),
    ("pt_PT", "Portuguese (Portugal)"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("sk", "Slovak"),
    ("sl", "Slovenian"),
    ("sq", "Albanian"),
    ("sr", "Serbian"),
    ("sv", "Swedish"),
    ("ta", "Tamil"),
    ("tr", "Turkish"),
    ("uk", "Ukrainian"),
    ("vi", "Vietnamese"),
    ("zh_CN", "Chinese (Simplified)"),
    ("zh_HK", "Chinese (Hong Kong)"),
    ("zh_TW", "Chinese (Traditional)"),
];

/// `SagaLocale`.
#[derive(Clone)]
pub struct SagaLocale {
    /// `lang`: the locale, like `fr_FR` or `fr_FR.UTF-8`.
    pub lang: String,
    /// `language`: the translations, best first.
    pub language: Vec<String>,
    /// `collation`: the locale of the sort order.
    pub collation: String,
    /// `calendar`: the locale of the dates.
    pub calendar: String,
    /// The C library's numeric locale (`LC_NUMERIC`), which `format_string` and `float` read: the one of the process, whatever `lang` is.
    pub numeric: String,
    /// `rtl_locale`: whether the first language is written right to left.
    pub rtl_locale: bool,
    /// `translation`.
    pub translation: Arc<dyn Translation>,
    collator: Arc<CollatorBorrowed<'static>>,
}

impl std::fmt::Debug for SagaLocale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SagaLocale")
            .field("lang", &self.lang)
            .field("language", &self.language)
            .field("collation", &self.collation)
            .field("calendar", &self.calendar)
            .field("numeric", &self.numeric)
            .field("rtl_locale", &self.rtl_locale)
            .finish_non_exhaustive()
    }
}

/// `get_available_translations`: English and the catalogues Saga embeds, sorted. Without `sr_Latn`, which `po/LINGUAS` leaves out: Gramps does not install it, and its name would hide `sr`'s in `get_language_dict`.
pub fn get_available_translations() -> Vec<String> {
    let mut languages: Vec<String> = std::iter::once("en")
        .chain(LANGUAGES)
        .filter(|code| *code != "sr_Latn")
        .map(str::to_owned)
        .collect();
    languages.sort();
    languages
}

/// `check_available_translations`: the translation for a language code, locale code or locale name, if there is one.
pub fn check_available_translations(loc: &str) -> Option<String> {
    if loc.is_empty() {
        return None;
    }
    let languages = get_available_translations();
    let head = |n: usize| loc.chars().take(n).collect::<String>();
    if languages.contains(&head(5)) {
        return Some(head(5));
    }
    // US English is the outlier, all other English locales want real English.
    if head(2) == "en" && head(5) != "en_US" {
        return Some("en_GB".to_owned());
    }
    if languages.contains(&head(2)) {
        return Some(head(2));
    }
    None
}

/// Python's `locale.getlocale()` of a locale setting: the name and the encoding, `None` for `C` and `POSIX`, but not for `C.UTF-8`.
fn getlocale(value: &str) -> Option<(String, String)> {
    let value = value.split('@').next().unwrap_or_default();
    if value.is_empty() || value == "C" || value == "POSIX" {
        return None;
    }
    let (name, encoding) = value.split_once('.').unwrap_or((value, ""));
    Some((name.to_owned(), encoding.to_owned()))
}

/// The value of a locale category, as `setlocale(LC_ALL, "")` reads it: `LC_ALL`, then the category, then `LANG`.
fn category(vars: &BTreeMap<String, String>, name: &str) -> Option<(String, String)> {
    ["LC_ALL", name, "LANG"]
        .iter()
        .find_map(|var| vars.get(*var).filter(|v| !v.is_empty()))
        .and_then(|v| getlocale(v))
}

/// The ICU collator of a locale name, like `Collator.createInstance(Locale.createFromName(name))`; an unknown name gets the root order, as in ICU.
fn make_collator(name: &str) -> CollatorBorrowed<'static> {
    let base = name.split(['.', '@']).next().unwrap_or_default();
    let prefs = Locale::try_from_str(&base.replace('_', "-"))
        .map(|locale| CollatorPreferences::from(&locale))
        .unwrap_or_default();
    CollatorBorrowed::try_new(prefs, CollatorOptions::default())
        .or_else(|_| {
            CollatorBorrowed::try_new(CollatorPreferences::default(), CollatorOptions::default())
        })
        .expect("the root collation is compiled in")
}

/// `_get_translation`: the catalogue of the first language that has one; English when an English code comes before it (`en`, or `en_GB`, whose catalogue Saga does not embed), or when there is none.
fn translation_for(language: &[String]) -> Arc<dyn Translation> {
    for code in language {
        if let Some(catalogue) = Catalogue::for_language(code) {
            return catalogue;
        }
        if code.starts_with("en") || code.starts_with('C') {
            break;
        }
    }
    Arc::new(English)
}

impl SagaLocale {
    fn build(
        lang: String,
        language: Vec<String>,
        collation: String,
        calendar: String,
        numeric: String,
    ) -> Self {
        let rtl_locale = language
            .first()
            .is_some_and(|l| RTL_LOCALES.contains(&l.as_str()));
        let collator = Arc::new(make_collator(&collation));
        let translation = translation_for(&language);
        Self {
            lang,
            language,
            collation,
            calendar,
            numeric,
            rtl_locale,
            translation,
            collator,
        }
    }

    /// The first instance, `_init_from_environment`: the locale of the environment variables `vars`.
    pub fn from_vars(vars: &BTreeMap<String, String>) -> Self {
        let mut lang = "C".to_owned();
        let mut language = vec!["en".to_owned()];
        if let Some((name, _)) = category(vars, "LC_MESSAGES") {
            let mut found = check_available_translations(&name);
            let mut name = name;
            if found.is_none() && name.starts_with("en") {
                name = "en_GB".to_owned();
                found = Some("en_GB".to_owned());
            }
            if let Some(found) = found {
                lang = name;
                language = vec![found];
            }
        }
        let mut calendar =
            category(vars, "LC_TIME").map_or_else(|| lang.chars().take(5).collect(), |(n, _)| n);
        let mut collation = match category(vars, "LC_COLLATE") {
            Some((name, encoding)) if encoding.is_empty() => name,
            Some((name, encoding)) => format!("{name}.{encoding}"),
            None => lang.clone(),
        };
        if let Some(value) = vars.get("COLLATION") {
            collation = value.clone();
        }
        if let Some(value) = vars.get("LANGUAGE") {
            let chosen: Vec<String> = value
                .split(':')
                .filter_map(check_available_translations)
                .collect();
            if let Some(first) = chosen.first().cloned() {
                language = chosen;
                if !lang.starts_with(&first) {
                    lang = first.clone();
                    calendar = first;
                }
            }
        }
        // "if 'en' is in self.language it's the last entry" (`__init_first_instance`).
        if let Some(english) = language.iter().position(|l| l == "en") {
            language.truncate(english + 1);
        }
        let numeric = category(vars, "LC_NUMERIC").map_or_else(|| "C".to_owned(), |(n, _)| n);
        Self::build(lang, language, collation, calendar, numeric)
    }

    /// The first instance, from this process' environment.
    pub fn from_process() -> Self {
        Self::from_vars(&std::env::vars().collect())
    }

    /// `SagaLocale(lang=..., languages=...)`, a secondary locale (`_init_secondary_locale`): what `first` does not give comes from it.
    pub fn new(lang: Option<&str>, languages: Option<&str>, first: &SagaLocale) -> Self {
        // `_matches`: no other parameters than the first instance's give the first instance.
        if lang.is_none_or(|l| l == first.lang) && languages.is_none_or(str::is_empty) {
            return first.clone();
        }
        let mut language: Vec<String> = languages
            .map(|l| {
                l.split(':')
                    .filter_map(check_available_translations)
                    .collect()
            })
            .unwrap_or_default();
        let lang = lang
            .filter(|l| !l.is_empty())
            .map_or_else(|| first.lang.clone(), str::to_owned);
        if language.is_empty() {
            if let Some(trans) = check_available_translations(&lang) {
                language = vec![trans];
            }
        }
        if language.is_empty() {
            language = first.language.clone();
        }
        let numeric = first.numeric.clone();
        Self::build(lang.clone(), language, lang.clone(), lang, numeric)
    }

    /// `_get_language_string`: the translated name of a language, from its code or the code's first two letters.
    pub fn get_language_string(&self, lang_code: &str) -> Option<String> {
        let find = |code: &str| {
            LOCALE_NAMES
                .iter()
                .find(|(c, _)| *c == code)
                .map(|(_, n)| *n)
        };
        let short: String = lang_code.chars().take(2).collect();
        find(lang_code)
            .or_else(|| find(&short))
            .map(|name| self.translation.gettext(name, ""))
    }

    /// `get_language_list`.
    pub fn get_language_list(&self) -> &[String] {
        &self.language
    }

    /// `locale_code`.
    pub fn locale_code(&self) -> &str {
        &self.lang
    }

    /// `get_language_dict`: language name to code, for the available translations with a name.
    pub fn get_language_dict(&self) -> BTreeMap<String, String> {
        get_available_translations()
            .into_iter()
            .filter_map(|code| self.get_language_string(&code).map(|name| (name, code)))
            .collect()
    }

    /// `trans_objclass`: "the person", "the family"… for an object class name.
    pub fn trans_objclass(&self, objclass_str: &str) -> String {
        let msgid = match objclass_str.to_lowercase().as_str() {
            "person" => "the person",
            "family" => "the family",
            "place" => "the place",
            "event" => "the event",
            "repository" => "the repository",
            "note" => "the note",
            "media" => "the media",
            "source" => "the source",
            "filter" => "the filter",
            "citation" => "the citation",
            _ => "See details",
        };
        self.translation.gettext(msgid, "")
    }

    /// `sort_key`: a string whose order is the collation order of `string`; the hexadecimal digits of its ICU sort key.
    pub fn sort_key(&self, string: &str) -> String {
        let mut key: Vec<u8> = Vec::new();
        let Ok(()) = self.collator.write_sort_key_to(string, &mut key);
        key.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// `locale.localeconv()`, its numeric part.
    fn localeconv(&self) -> NumericConv {
        numeric::localeconv(&self.numeric)
    }

    /// `format_string`: `fmt % val` with the decimal mark of the process' numeric locale, and its groups of digits when `grouping`. As in Gramps, a locale made for a report's language writes numbers as the process does.
    pub fn format_string(
        &self,
        fmt: &str,
        val: f64,
        grouping: bool,
    ) -> Result<String, PyFormatError> {
        numeric::format_string(&self.localeconv(), fmt, val, grouping)
    }

    /// `float`: the number `val` writes in the process' numeric locale; when it is none, a space or the other mark (`.` for `,`) is tried as the thousands separator.
    pub fn float(&self, val: &str) -> Option<f64> {
        let conv = self.localeconv();
        let other = match conv.decimal_point {
            "," => ".",
            "." => ",",
            _ => return numeric::atof(&conv, val),
        };
        numeric::atof(&conv, val).or_else(|| {
            let val = val.replace(' ', conv.thousands_sep);
            numeric::atof(&conv, &val.replace(other, conv.thousands_sep))
        })
    }

    /// `get_collation`: the collation without its encoding.
    pub fn get_collation(&self) -> &str {
        self.collation.split('.').next().unwrap_or_default()
    }

    /// `strcoll`: -1, 0 or 1 as `string1` sorts before, with or after `string2`.
    pub fn strcoll(&self, string1: &str, string2: &str) -> i32 {
        let (key1, key2) = (self.sort_key(string1), self.sort_key(string2));
        match key1.cmp(&key2) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        }
    }
}

/// The locale of this process, once known.
static FIRST: OnceLock<SagaLocale> = OnceLock::new();

/// `GRAMPS_LOCALE`: the locale of this process, from its environment unless [`set_saga_locale`] gave it first.
pub fn saga_locale() -> &'static SagaLocale {
    FIRST.get_or_init(SagaLocale::from_process)
}

/// Give the process its locale before anything reads it: the interface's language, which on macOS Gramps reads from the system's preferences and Saga's interface from its own setting, where the environment of an application has no `LANG`. Whether it was taken (it is not once the locale was read).
pub fn set_saga_locale(locale: SagaLocale) -> bool {
    FIRST.set(locale).is_ok()
}

/// Read and write dates in the language of `code` from now on (`saga_date::datehandler::set_lang`).
pub fn set_date_language(code: &str) {
    saga_date::datehandler::set_lang(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn translations_for_locales() {
        assert_eq!(
            check_available_translations("fr_FR.UTF-8"),
            Some("fr".to_owned())
        );
        assert_eq!(
            check_available_translations("pt_BR"),
            Some("pt_BR".to_owned())
        );
        assert_eq!(
            check_available_translations("en_AU"),
            Some("en_GB".to_owned())
        );
        assert_eq!(check_available_translations("en_US"), Some("en".to_owned()));
        assert_eq!(check_available_translations("xx_YY"), None);
        assert_eq!(check_available_translations(""), None);
    }

    #[test]
    fn locale_of_the_environment() {
        let loc = SagaLocale::from_vars(&vars(&[("LANG", "fr_FR.UTF-8")]));
        assert_eq!(loc.lang, "fr_FR");
        assert_eq!(loc.language, vec!["fr"]);
        assert_eq!(loc.collation, "fr_FR.UTF-8");
        assert_eq!(loc.get_collation(), "fr_FR");
        assert_eq!(loc.trans_objclass("Person"), "l'individu");
        assert_eq!(
            loc.get_language_string("de_AT").as_deref(),
            Some("Allemand (Autriche)")
        );
        let c = SagaLocale::from_vars(&vars(&[("LANG", "C")]));
        assert_eq!(
            (c.lang.as_str(), c.language.clone()),
            ("C", vec!["en".to_owned()])
        );
        assert_eq!(c.trans_objclass("thing"), "See details");
        let ar = SagaLocale::from_vars(&vars(&[("LANG", "ar_EG"), ("COLLATION", "de_DE")]));
        assert!(ar.rtl_locale);
        assert_eq!(ar.collation, "de_DE");
        let lang = SagaLocale::from_vars(&vars(&[("LANG", "fr_FR"), ("LANGUAGE", "de:fr")]));
        assert_eq!(
            (lang.lang.as_str(), lang.language.clone()),
            ("de", vec!["de".to_owned(), "fr".to_owned()])
        );
        let second = SagaLocale::new(Some("sv_SE"), None, &loc);
        assert_eq!(
            (second.language.clone(), second.collation.as_str()),
            (vec!["sv".to_owned()], "sv_SE")
        );
    }
}
