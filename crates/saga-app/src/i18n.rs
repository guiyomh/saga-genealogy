//! The translation of the interface. Saga's strings are English msgids; where the wording is Gramps' own, the msgid is Gramps' and the Gramps catalogue of `saga-i18n` translates it, otherwise Saga's catalogue does (French for now, the other languages at M9). The two functions that translate, [`tr`] and [`gramps`], and Saga's catalogue are in `saga_usecases::i18n`, for the strings of the use cases; the choice of the language is here, from the environment and the settings of the system (`saga_usecases::system_locale`). See `port/notes.md`, M7.

use std::collections::BTreeMap;
use std::sync::Arc;

use saga_calc::sagalocale::SagaLocale;
use saga_i18n::Translation;

pub use saga_usecases::i18n::{gramps, gramps_catalogue, tr};

/// Choose the language from the environment, as Gramps does at start: the Gramps catalogue becomes the process-wide translation, and Saga's own catalogue is loaded when there is one for that language. On macOS, an application started from the Finder or the Dock has no `LANG`: the language and region then come from the system settings, as `mac_setup_localization` (gramps/gen/utils/maclocale.py) reads them. Windows has no `LANG` at all: they always come from its settings.
pub fn init() {
    let vars = saga_usecases::system_locale::vars();
    let locale = SagaLocale::from_vars(&vars);
    let code = locale.locale_code().to_owned();
    set_language(&code, &locale.numeric);
}

/// Write dates in the format of the preferences (`crate::settings::date_format`), as gramps/gen/datehandler/__init__.py does when it starts.
pub fn use_date_format() {
    let known = saga_date::datehandler::get_date_formats(glocale().as_ref()).len();
    if let Some(format) = crate::settings::date_format().filter(|f| *f < known) {
        saga_date::datehandler::set_format(format);
    }
}

static LANGUAGE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// The locale code the interface speaks, as [`init_language`] was given it.
pub fn current_language() -> String {
    LANGUAGE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// [`init`] for a given locale code (`fr_FR`, `pt_BR.UTF-8`, `en_GB`…), whose numbers follow it too.
pub fn init_language(code: &str) {
    set_language(code, code);
}

/// Speak the language of `code`, and write numbers as the locale `numeric` does: the one of the environment or of the system's region, which may be another than the language's.
fn set_language(code: &str, numeric: &str) {
    *LANGUAGE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = code.to_owned();
    if let Some(catalogue) = gramps_catalogue(code) {
        saga_i18n::set_glocale(catalogue);
    }
    // The preferences were read to know the language: their default texts follow it.
    saga_calc::config::translate_defaults();
    if let Err(error) = saga_usecases::i18n::set_saga_catalogue(code) {
        log::error!("Saga's catalogue for {code} does not parse: {error}");
    }
    // The date parser and displayer of the editors speak the user's language, as Gramps' `datehandler` picks them from the locale.
    saga_date::datehandler::set_lang(code);
    // So do the relationships, as `get_relationship_calculator(glocale)` picks the calculator of the language: the process locale `GRAMPS_LOCALE` comes from the environment only, without the macOS language, so the calculator is chosen here from the language Saga speaks.
    let vars = BTreeMap::from([
        ("LANG".to_owned(), code.to_owned()),
        ("LANGUAGE".to_owned(), code.to_owned()),
        ("LC_NUMERIC".to_owned(), numeric.to_owned()),
    ]);
    saga_calc::relationship::get_relationship_calculator(true, Some(&SagaLocale::from_vars(&vars)));
    // The reports' "Default" translation is the process locale (`GRAMPS_LOCALE`): the language Saga speaks too.
    saga_calc::sagalocale::set_saga_locale(SagaLocale::from_vars(&vars));
}

/// The process-wide Gramps translation.
pub fn glocale() -> Arc<dyn Translation> {
    saga_i18n::glocale()
}

/// A menu label from a Gramps msgid with a mnemonic: the translation without its underscore.
pub fn menu_label(msgid: &str) -> String {
    tr(msgid).replace('_', "")
}

/// Lower case, accents removed: the form the index and the queries compare.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        for c in c.to_lowercase() {
            let base = match c {
                'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
                'æ' => "ae",
                'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
                'ď' | 'đ' => "d",
                'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
                'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
                'ĥ' | 'ħ' => "h",
                'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
                'ĵ' => "j",
                'ķ' => "k",
                'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
                'ñ' | 'ń' | 'ņ' | 'ň' => "n",
                'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
                'œ' => "oe",
                'ŕ' | 'ŗ' | 'ř' => "r",
                'ś' | 'ŝ' | 'ş' | 'š' => "s",
                'ß' => "ss",
                'ţ' | 'ť' | 'ŧ' => "t",
                'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
                'ŵ' => "w",
                'ý' | 'ÿ' | 'ŷ' => "y",
                'ź' | 'ż' | 'ž' => "z",
                _ => {
                    out.push(c);
                    continue;
                }
            };
            out.push_str(base);
        }
    }
    out
}

/// A surname after its particle: "de La Tour", "d'Arc".
pub fn with_particle(particle: &str, surname: &str) -> String {
    let joined = particle.is_empty() || particle.ends_with(joins);
    let space = if joined { "" } else { " " };
    format!("{particle}{space}{surname}")
}

/// Whether a character joins the parts of a name: "Marie-Anne", "O'Brien".
pub fn joins(c: char) -> bool {
    matches!(c, '-' | '\'' | '’')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gramps_catalogue_of_a_locale() {
        assert_eq!(gramps_catalogue("fr_FR").unwrap().language(), "fr");
        assert_eq!(gramps_catalogue("fr_FR.UTF-8").unwrap().language(), "fr");
        assert_eq!(gramps_catalogue("pt_BR").unwrap().language(), "pt_BR");
        assert_eq!(gramps_catalogue("de").unwrap().language(), "de");
        assert!(gramps_catalogue("xx_YY").is_none());
    }
}
