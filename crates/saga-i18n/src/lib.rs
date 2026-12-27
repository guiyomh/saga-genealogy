//! Translations, from the Gramps `.po` files.
//!
//! Ports the translation interface Gramps uses everywhere (`gramps/gen/utils/grampstranslation.py`, `Translator.sgettext` and `ngettext`) and the process-wide locale Gramps keeps in `gramps/gen/const.py` (`GRAMPS_LOCALE`). [`English`] is the untranslated catalogue; [`Catalogue`] reads the Gramps `.po` files of the date languages, embedded at build time ([`Catalogue::for_language`]).

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

mod catalogue;
pub mod lexeme;
mod own;
pub mod plural;
pub mod pystr;

use std::sync::{Arc, RwLock};

pub use catalogue::{Catalogue, LANGUAGES, PoError};
pub use own::{own, saga_words};

/// A message catalogue, with the gettext calls Gramps makes.
pub trait Translation: Send + Sync {
    /// Gramps `gettext(msgid, context)`: the translation of `msgid` in `context` (empty for none), or `msgid` itself when there is none.
    fn gettext(&self, msgid: &str, context: &str) -> String;

    /// Gramps `ngettext(singular, plural, n)`.
    fn ngettext(&self, singular: &str, plural: &str, n: i64) -> String;

    /// Gramps `sgettext(msgid, context)`: a msgid of the form `context\x04msgid` carries its own context.
    fn sgettext(&self, msgid: &str, context: &str) -> String {
        match msgid.split_once('\x04') {
            Some((ctx, id)) => self.gettext(id, ctx),
            None => self.gettext(msgid, context),
        }
    }
}

/// The untranslated catalogue: every message is returned as written in Gramps, in English.
#[derive(Debug, Default, Clone, Copy)]
pub struct English;

impl Translation for English {
    fn gettext(&self, msgid: &str, _context: &str) -> String {
        msgid.to_owned()
    }

    fn ngettext(&self, singular: &str, plural: &str, n: i64) -> String {
        if n == 1 { singular } else { plural }.to_owned()
    }
}

static GLOCALE: RwLock<Option<Arc<dyn Translation>>> = RwLock::new(None);

/// The process-wide translation, like Gramps `GRAMPS_LOCALE.translation`. English until [`set_glocale`] is called.
pub fn glocale() -> Arc<dyn Translation> {
    let current = GLOCALE
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    current.clone().unwrap_or_else(|| Arc::new(English))
}

/// Replace the process-wide translation.
pub fn set_glocale(translation: Arc<dyn Translation>) {
    let mut current = GLOCALE
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *current = Some(translation);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_identity() {
        assert_eq!(English.sgettext("Gregorian", "calendar"), "Gregorian");
        assert_eq!(English.sgettext("calendar\x04Julian", ""), "Julian");
        assert_eq!(
            English.ngettext("{number_of} year", "{number_of} years", 1),
            "{number_of} year"
        );
        assert_eq!(
            English.ngettext("{number_of} year", "{number_of} years", 2),
            "{number_of} years"
        );
        assert_eq!(
            English.ngettext("{number_of} year", "{number_of} years", 0),
            "{number_of} years"
        );
    }
}
