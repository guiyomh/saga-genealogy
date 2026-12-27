//! Port of gramps/plugins/rel/rel_de_AT.py
//!
//! The Austrian German relationship calculator. rel_de_AT.py is a copy of rel_de.py with Austrian words: "siebente" for "siebte", "Stief-/Wahl" for "Stief-/Adoptiv", `_schwiegerschwager` for `_schwippschwager`, and `"(%s)" % self._make_roman(removed - 2)` beyond `_removed`. This module gives those words to the code of `rel_de` (`Dialect`). The partner strings are the base class's.
//!
//! Deviations:
//! - A `sib_type` outside the five sibling types makes Gramps raise `UnboundLocalError` (`rel` is never bound); the port returns `Raise("UnboundLocalError")`.
//!
//! Not ported: the `__main__` test code (replaced by the oracle fixture).

use super::rel_de::{Dialect, Forms, make_roman};
use crate::relationship::{Language, Raise};
use saga_model::person::Gender;

const ORDINAL: [&str; 13] = [
    "nullte", "erste", "zweite", "dritte", "vierte", "fünfte", "sechste", "siebente", "achte",
    "neunte", "zehnte", "elfte", "zwölfte",
];

const SCHWIEGERSCHWAGER: Forms = [
    "%(p)sSchwiegerschwager%(s)s",
    "%(p)sSchwiegerschwager%(s)s",
    "%(p)sSchwiegerschwager%(s)s",
    "%(p)sSchwiegerschwägerin%(s)s",
];

/// `"(%s)" % self._make_roman(removed - 2)`.
fn removed_beyond(removed: i64) -> String {
    format!("({})", make_roman(removed - 2))
}

/// The dialect of rel_de_AT.py.
const AUSTRIAN: Dialect = Dialect {
    ordinal: &ORDINAL,
    in_law_both: SCHWIEGERSCHWAGER,
    step: "Stief-/Wahl",
    removed_beyond,
};

/// `RelationshipCalculator`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RelationshipCalculator;

impl Language for RelationshipCalculator {
    fn get_plural_relationship_string(
        &self,
        ga: i64,
        gb: i64,
        reltocommon_a: &str,
        reltocommon_b: &str,
        only_birth: bool,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        AUSTRIAN.plural(
            ga,
            gb,
            reltocommon_a,
            reltocommon_b,
            only_birth,
            in_law_a,
            in_law_b,
        )
    }

    fn get_single_relationship_string(
        &self,
        ga: i64,
        gb: i64,
        _gender_a: Gender,
        gender_b: Gender,
        reltocommon_a: &str,
        reltocommon_b: &str,
        only_birth: bool,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        AUSTRIAN.single(
            ga,
            gb,
            gender_b,
            reltocommon_a,
            reltocommon_b,
            only_birth,
            in_law_a,
            in_law_b,
        )
    }

    fn get_sibling_relationship_string(
        &self,
        sib_type: i64,
        _gender_a: Gender,
        gender_b: Gender,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        AUSTRIAN.sibling(sib_type, gender_b, in_law_a, in_law_b)
    }
}
