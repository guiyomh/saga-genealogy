//! The translation of the strings of the use cases and of the interface: Saga's strings are English msgids; where the wording is Gramps' own, the msgid is Gramps' and the Gramps catalogue of `saga-i18n` translates it, otherwise Saga's catalogue in `po/` does. The interface chooses the language (`saga_app::i18n`); until it does, the strings are Gramps' (the command line). See `port/notes.md`, M7.

use std::sync::OnceLock;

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
