//! The translation of the interface. Saga's strings are English msgids; where the wording is Gramps' own, the msgid is Gramps' and the Gramps catalogue of `saga-i18n` translates it, otherwise Saga's catalogue in `po/` does (French for now, the other languages at M9). See `port/notes.md`, M7.

use std::sync::{Arc, OnceLock};

use saga_calc::grampslocale::GrampsLocale;
use saga_i18n::{Catalogue, Translation};

static SAGA_FR: &str = include_str!("../po/fr.po");

static SAGA: OnceLock<Option<Catalogue>> = OnceLock::new();

/// Choose the language from the environment, as Gramps does at start: the Gramps catalogue becomes the process-wide translation, and Saga's own catalogue is loaded when there is one for that language.
pub fn init() {
    let locale = GrampsLocale::from_process();
    let code = locale.locale_code().to_owned();
    init_language(&code);
}

/// [`init`] for a given locale code (`fr_FR`, `pt_BR.UTF-8`, `en_GB`…).
pub fn init_language(code: &str) {
    if let Some(catalogue) = gramps_catalogue(code) {
        saga_i18n::set_glocale(catalogue);
    }
    let _ = SAGA.set(saga_catalogue(code));
    // The date parser and displayer of the editors speak the user's language, as Gramps' `datehandler` picks them from the locale.
    saga_date::datehandler::set_lang(code);
}

/// The Gramps catalogue of a locale code: the one of the language and region (`pt_BR`), else of the language (`fr` for `fr_FR`), as `GrampsLocale.check_available_translations` (gramps/gen/utils/grampslocale.py) chooses it.
pub fn gramps_catalogue(code: &str) -> Option<Arc<Catalogue>> {
    let code = code.split(['.', '@']).next().unwrap_or_default();
    Catalogue::for_language(code).or_else(|| {
        let language = code.split('_').next().unwrap_or_default();
        Catalogue::for_language(language)
    })
}

fn saga_catalogue(code: &str) -> Option<Catalogue> {
    let language = code.split(['_', '.', '@']).next().unwrap_or_default();
    match language {
        "fr" => match Catalogue::parse("fr", SAGA_FR) {
            Ok(catalogue) => Some(catalogue),
            Err(error) => {
                log::error!("Saga's French catalogue does not parse: {error:?}");
                None
            }
        },
        _ => None,
    }
}

/// `_()`: the translation of an interface string.
pub fn tr(msgid: &str) -> String {
    if let Some(Some(saga)) = SAGA.get() {
        let text = saga.gettext(msgid, "");
        if text != msgid {
            return text;
        }
    }
    saga_i18n::glocale().gettext(msgid, "")
}

/// The Gramps translation of a Gramps msgid, for strings that must stay Gramps' own.
pub fn gramps(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}

/// The process-wide Gramps translation.
pub fn glocale() -> Arc<dyn Translation> {
    saga_i18n::glocale()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn french_catalogue_parses() {
        let catalogue = saga_catalogue("fr_FR").expect("Saga's French catalogue");
        assert_eq!(
            catalogue.gettext("Open Recent", ""),
            "Ouvrir un fichier récent"
        );
        assert!(saga_catalogue("de_DE").is_none());
    }

    #[test]
    fn gramps_catalogue_of_a_locale() {
        assert_eq!(gramps_catalogue("fr_FR").unwrap().language(), "fr");
        assert_eq!(gramps_catalogue("fr_FR.UTF-8").unwrap().language(), "fr");
        assert_eq!(gramps_catalogue("pt_BR").unwrap().language(), "pt_BR");
        assert_eq!(gramps_catalogue("de").unwrap().language(), "de");
        assert!(gramps_catalogue("xx_YY").is_none());
    }
}
