//! Port of gramps/gen/utils/lds.py
//!
//! `LdsTemples`: the maps between LDS temple names and codes, read from `data/lds.xml` (here the generated table [`crate::ldsdata::TEMPLE_CODES`]).

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::ldsdata::TEMPLE_CODES;

/// `_(msgid)`.
fn tr(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}

/// `LdsTemples`.
#[derive(Debug, Clone, Default)]
pub struct LdsTemples {
    /// `__temple_codes`: temple name to its first code, in file order.
    temple_codes: indexmap::IndexMap<String, String>,
    /// `__temple_to_abrev`: code to the last temple that has it.
    temple_to_abrev: HashMap<String, String>,
}

impl LdsTemples {
    /// `__init__`: the `__end_element` of each `<code>`, in file order.
    pub fn new() -> Self {
        let mut temples = LdsTemples::default();
        for (name, code) in TEMPLE_CODES {
            temples
                .temple_codes
                .entry((*name).to_owned())
                .or_insert_with(|| (*code).to_owned());
            temples
                .temple_to_abrev
                .insert((*code).to_owned(), (*name).to_owned());
        }
        temples
    }

    /// `is_valid_code`.
    pub fn is_valid_code(&self, code: &str) -> bool {
        self.temple_to_abrev.contains_key(code)
    }

    /// `is_valid_name`.
    pub fn is_valid_name(&self, name: &str) -> bool {
        self.temple_codes.contains_key(name)
    }

    /// `code`: the code of a temple name, else the translated "Unknown".
    pub fn code(&self, name: &str) -> String {
        self.temple_codes
            .get(name)
            .cloned()
            .unwrap_or_else(|| tr("Unknown"))
    }

    /// `name`: the temple name of a code, else the translated "Unknown".
    pub fn name(&self, code: &str) -> String {
        self.temple_to_abrev
            .get(code)
            .cloned()
            .unwrap_or_else(|| tr("Unknown"))
    }

    /// `name_code_data`: `(code, name)` pairs sorted by name.
    pub fn name_code_data(&self) -> Vec<(String, String)> {
        let mut data: Vec<(String, String)> = self
            .temple_codes
            .iter()
            .map(|(name, code)| (code.clone(), name.clone()))
            .collect();
        data.sort_by(|a, b| a.1.cmp(&b.1));
        data
    }
}

/// `TEMPLES`.
pub static TEMPLES: LazyLock<LdsTemples> = LazyLock::new(LdsTemples::new);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_names() {
        assert!(TEMPLES.is_valid_code("ABA"));
        assert!(TEMPLES.is_valid_name("Aba, Nigeria"));
        assert_eq!(TEMPLES.code("Aba, Nigeria"), "ABA");
        assert_eq!(TEMPLES.name("ABA"), "Aba, Nigeria");
        assert_eq!(TEMPLES.name("NOPE"), "Unknown");
        assert!(!TEMPLES.is_valid_code("NOPE"));
    }
}
