//! The translation of the strings of the use cases and of the interface: Saga's strings are English msgids; where the wording is Gramps' own, the msgid is Gramps' and the Gramps catalogue of `saga-i18n` translates it, otherwise Saga's catalogue in `po/` does. The interface chooses the language (`saga_app::i18n`); until it does, the strings are Gramps' (the command line). See `port/notes.md`, M7.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

use saga_i18n::{Catalogue, Translation};

static SAGA_FR: &str = include_str!("../po/fr.po");

static SAGA: OnceLock<Option<Catalogue>> = OnceLock::new();

/// Saga's catalogue for the language of a locale code, `None` when there is none.
fn saga_catalogue(code: &str) -> Result<Option<Catalogue>, String> {
    let language = code.split(['_', '.', '@']).next().unwrap_or_default();
    match language {
        "fr" => Catalogue::parse("fr", SAGA_FR)
            .map(Some)
            .map_err(|error| format!("{error:?}")),
        _ => Ok(None),
    }
}

/// Translate Saga's own strings into the language of `code` from now on. The first call of the process wins, as the language is chosen once, at start. The error is a catalogue that does not parse; the strings then stay in English.
pub fn set_saga_catalogue(code: &str) -> Result<(), String> {
    let (catalogue, result) = match saga_catalogue(code) {
        Ok(catalogue) => (catalogue, Ok(())),
        Err(error) => (None, Err(error)),
    };
    let _ = SAGA.set(catalogue);
    result
}

/// The Gramps catalogue of a locale code: the one of the language and region (`pt_BR`), else of the language (`fr` for `fr_FR`), as `SagaLocale.check_available_translations` (gramps/gen/utils/grampslocale.py) chooses it.
pub fn gramps_catalogue(code: &str) -> Option<Arc<Catalogue>> {
    let code = code.split(['.', '@']).next().unwrap_or_default();
    Catalogue::for_language(code).or_else(|| {
        let language = code.split('_').next().unwrap_or_default();
        Catalogue::for_language(language)
    })
}

/// Speak the language of the environment (`LANGUAGE`, `LC_ALL`, `LC_MESSAGES`, `LANG`) from now on, for the commands Saga adds to the command line. The dates follow it, their parser being made with this catalogue at the first date read.
pub fn init_from_environment() {
    init_from(&std::env::vars().collect());
}

/// [`init_from_environment`], with the language of the system's settings where the environment has none ([`crate::system_locale`]): what the user types and reads is then in the language of the application, and so is what a command writes in the tree ("acte n° 27").
pub fn init_from_system() {
    init_from(&crate::system_locale::vars());
}

/// [`init_from_environment`] with these environment variables.
pub fn init_from(vars: &BTreeMap<String, String>) {
    let locale = saga_calc::sagalocale::SagaLocale::from_vars(vars);
    let code = locale.locale_code().to_owned();
    let code = code.as_str();
    if let Some(catalogue) = gramps_catalogue(code) {
        saga_i18n::set_glocale(catalogue);
    }
    saga_calc::config::translate_defaults();
    if let Err(error) = set_saga_catalogue(code) {
        log::error!("Saga's catalogue for {code} does not parse: {error}");
    }
    let given = |name: &str| {
        std::env::var(name).is_ok_and(|value| {
            let locale = value.split('.').next().unwrap_or_default();
            !matches!(locale, "" | "C" | "POSIX")
        })
    };
    if !["LC_ALL", "LC_TIME", "LANG"].into_iter().any(given) {
        // The dates and the sorting would look in the environment, which says nothing.
        saga_calc::sagalocale::set_date_language(code);
        saga_calc::sagalocale::set_saga_locale(locale);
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

/// A text of Saga's in the language of a locale code, whatever the interface speaks: a book is written in the language of its reports. Gramps' catalogue is read when Saga's has nothing, and the text stays in English when neither has. What follows a `|` in `msgid` is its context ("Born|female"), which is not shown.
pub fn word_in(code: &str, msgid: &str) -> String {
    static CATALOGUES: OnceLock<Mutex<BTreeMap<String, Arc<Option<Catalogue>>>>> = OnceLock::new();
    let (text, context) = msgid.split_once('|').unwrap_or((msgid, ""));
    let saga = CATALOGUES
        .get_or_init(Mutex::default)
        .lock()
        .ok()
        .map(|mut known| {
            known
                .entry(code.to_owned())
                .or_insert_with(|| Arc::new(saga_catalogue(code).ok().flatten()))
                .clone()
        });
    if let Some(Some(saga)) = saga.as_deref() {
        let translated = saga.gettext(text, context);
        if translated != text {
            return translated;
        }
    }
    gramps_catalogue(code).map_or_else(|| text.to_owned(), |c| c.gettext(text, context))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn french_catalogue_parses() {
        let catalogue = saga_catalogue("fr_FR")
            .unwrap()
            .expect("Saga's French catalogue");
        assert_eq!(
            catalogue.gettext("Open Recent", ""),
            "Ouvrir un fichier récent"
        );
        assert!(saga_catalogue("de_DE").unwrap().is_none());
    }
}
