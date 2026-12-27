//! Port of gramps/plugins/rel/rel_de.py
//!
//! The German relationship calculator. One method, `_get_relationship_string`, builds every string from the degree and the removal of the relationship, a prefix (`Stief-/Adoptiv`, `Schwieger`, `Halb`, `Groß`, …) and a suffix (`zweiten Grades`, `(angeheiratet)`); the plural, single and sibling strings all go through it. The partner strings are the base class's.
//!
//! gramps/plugins/rel/rel_de_AT.py is a copy of this module with a few other words; `Dialect` holds what differs, so that `rel_de_at` reuses this code.
//!
//! Deviations:
//! - A `sib_type` outside the five sibling types makes Gramps raise `UnboundLocalError` (`rel` is never bound); the port returns `Raise("UnboundLocalError")`.
//!
//! Not ported: the `__main__` test code (replaced by the oracle fixture).

use crate::relationship::{
    FEMALE, HALF_SIB_FATHER, HALF_SIB_MOTHER, Language, MALE, NORM_SIB, REL_FAM_BIRTH,
    REL_FAM_BIRTH_FATH_ONLY, REL_FAM_BIRTH_MOTH_ONLY, REL_FAM_NONBIRTH, REL_FATHER, REL_MOTHER,
    Raise, STEP_SIB, UNKNOWN_SIB,
};
use saga_model::person::Gender;

/// A table keyed by "many", "unknown", "male" and "female", in that order.
pub(crate) type Forms = [&'static str; 4];

const ORDINAL: [&str; 13] = [
    "nullte", "erste", "zweite", "dritte", "vierte", "fünfte", "sechste", "siebte", "achte",
    "neunte", "zehnte", "elfte", "zwölfte",
];

pub(crate) const REMOVED: [&str; 25] = [
    "",
    "",
    "Groß",
    "Urgroß",
    "Alt",
    "Altgroß",
    "Alturgroß",
    "Ober",
    "Obergroß",
    "Oberurgroß",
    "Stamm",
    "Stammgroß",
    "Stammurgroß",
    "Ahnen",
    "Ahnengroß",
    "Ahnenurgroß",
    "Urahnen",
    "Urahnengroß",
    "Urahnenurgroß",
    "Erz",
    "Erzgroß",
    "Erzurgroß",
    "Erzahnen",
    "Erzahnengroß",
    "Erzahnenurgroß",
];

const LINEAL_UP: Forms = [
    "%(p)sEltern%(s)s",
    "%(p)sElter%(s)s",
    "%(p)sVater%(s)s",
    "%(p)sMutter%(s)s",
];
const LINEAL_DOWN: Forms = [
    "%(p)sKinder%(s)s",
    "%(p)sKind%(s)s",
    "%(p)sSohn%(s)s",
    "%(p)sTochter%(s)s",
];
const COLLATERAL_UP: Forms = [
    "%(p)sOnkel und %(p)sTanten%(s)s",
    "%(p)sOnkel oder %(p)sTante%(s)s",
    "%(p)sOnkel%(s)s",
    "%(p)sTante%(s)s",
];
const COLLATERAL_DOWN: Forms = [
    "%(p)sNeffen und %(p)sNichten%(s)s",
    "%(p)sNeffe oder %(p)sNichte%(s)s",
    "%(p)sNeffe%(s)s",
    "%(p)sNichte%(s)s",
];
const COLLATERAL_SAME: Forms = [
    "%(p)sCousins und %(p)sCousinen%(s)s",
    "%(p)sCousin oder %(p)sCousine%(s)s",
    "%(p)sCousin%(s)s",
    "%(p)sCousine%(s)s",
];
const COLLATERAL_SIB: Forms = [
    "%(p)sGeschwister%(s)s",
    "%(p)sGeschwisterkind%(s)s",
    "%(p)sBruder%(s)s",
    "%(p)sSchwester%(s)s",
];
const SCHWAGER: Forms = [
    "%(p)sSchwager%(s)s",
    "%(p)sSchwager%(s)s",
    "%(p)sSchwager%(s)s",
    "%(p)sSchwägerin%(s)s",
];
const SCHWIPPSCHWAGER: Forms = [
    "%(p)sSchwippschwager%(s)s",
    "%(p)sSchwippschwager%(s)s",
    "%(p)sSchwippschwager%(s)s",
    "%(p)sSchwippschwägerin%(s)s",
];

/// What differs between rel_de.py and rel_de_AT.py.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Dialect {
    /// `_ordinal`.
    pub ordinal: &'static [&'static str],
    /// `_schwippschwager` (rel_de) or `_schwiegerschwager` (rel_de_AT).
    pub in_law_both: Forms,
    /// The prefix of a non-birth relationship: "Stief-/Adoptiv" or "Stief-/Wahl".
    pub step: &'static str,
    /// The fallback of `_removed_text` beyond `_removed`.
    pub removed_beyond: fn(i64) -> String,
}

/// The dialect of rel_de.py.
const GERMAN: Dialect = Dialect {
    ordinal: &ORDINAL,
    in_law_both: SCHWIPPSCHWAGER,
    step: "Stief-/Adoptiv",
    removed_beyond,
};

/// `"(%s) Urgroß" % self._make_roman(removed - 1)`.
fn removed_beyond(removed: i64) -> String {
    format!("({}) Urgroß", make_roman(removed - 1))
}

/// `_make_roman`. Gramps compares with `>`, not `>=` (1 gives "", 10 gives "VIV"): kept.
pub(crate) fn make_roman(mut num: i64) -> String {
    let mut roman = String::new();
    for (v, r) in [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while num > v {
            num -= v;
            roman.push_str(r);
        }
    }
    roman
}

/// `_fix_caps`: `re.sub(r"(?<=[^\s(/A-Z])[A-Z]", lower, string)`.
fn fix_caps(string: &str) -> String {
    let mut out = String::with_capacity(string.len());
    let mut prev: Option<char> = None;
    for c in string.chars() {
        let lower = c.is_ascii_uppercase()
            && prev.is_some_and(|p| {
                !p.is_whitespace() && p != '(' && p != '/' && !p.is_ascii_uppercase()
            });
        out.push(if lower { c.to_ascii_lowercase() } else { c });
        prev = Some(c);
    }
    out
}

impl Dialect {
    /// `_removed_text`.
    fn removed_text(&self, degree: i64, removed: i64) -> String {
        if (degree, removed) == (0, -2) {
            return "Enkel".to_owned();
        } else if (degree, removed) == (0, -3) {
            return "Urenkel".to_owned();
        }
        let removed = removed.abs();
        if removed < REMOVED.len() as i64 {
            REMOVED[removed as usize].to_owned()
        } else {
            (self.removed_beyond)(removed)
        }
    }

    /// `_degree_text`.
    fn degree_text(&self, mut degree: i64, removed: i64) -> String {
        if removed == 0 {
            degree -= 1;
        }
        if degree <= 1 {
            return String::new();
        }
        if degree < self.ordinal.len() as i64 {
            format!(" {}n Grades", self.ordinal[degree as usize])
        } else {
            format!(" {degree}. Grades")
        }
    }

    /// `_get_relationship_string`. `gender` indexes a `Forms` table: 0 "many", 1 "unknown", 2 "male", 3 "female".
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn get_relationship_string(
        &self,
        ga: i64,
        gb: i64,
        gender: usize,
        reltocommon_a: &str,
        reltocommon_b: &str,
        only_birth: bool,
        mut in_law_a: bool,
        mut in_law_b: bool,
    ) -> String {
        let last = |rel: &str| rel.chars().last().unwrap_or(REL_FAM_BIRTH);
        let (a, b) = (last(reltocommon_a), last(reltocommon_b));
        let mut common_ancestor_count = 0;
        let female = [REL_MOTHER, REL_FAM_BIRTH, REL_FAM_BIRTH_MOTH_ONLY];
        if female.contains(&a) && female.contains(&b) {
            common_ancestor_count += 1;
        }
        let male = [REL_FATHER, REL_FAM_BIRTH, REL_FAM_BIRTH_FATH_ONLY];
        if male.contains(&a) && male.contains(&b) {
            common_ancestor_count += 1;
        }

        let degree = ga.min(gb);
        let removed = ga - gb;

        if degree == 0 && removed < 0 {
            std::mem::swap(&mut in_law_a, &mut in_law_b);
        }

        let mut pre = String::new();
        let mut post = String::new();

        if in_law_b && degree == 0 {
            pre += "Stief";
        } else if !only_birth || common_ancestor_count == 0 {
            pre += self.step;
        }
        if in_law_a && (degree, removed) != (1, 0) {
            pre += "Schwieger";
        }
        if degree != 0 && common_ancestor_count == 1 {
            pre += "Halb";
        }
        pre += &self.removed_text(degree, removed);
        post += &self.degree_text(degree, removed);
        if in_law_b && degree != 0 && (degree, removed) != (1, 0) {
            post += " (angeheiratet)";
        }

        let rel_str = if degree == 0 {
            if removed > 0 {
                LINEAL_UP[gender]
            } else if removed < 0 {
                LINEAL_DOWN[gender]
            } else if in_law_a || in_law_b {
                "Partner"
            } else {
                "Proband"
            }
        } else if removed > 0 {
            COLLATERAL_UP[gender]
        } else if removed < 0 {
            COLLATERAL_DOWN[gender]
        } else if degree == 1 {
            if in_law_a || in_law_b {
                if in_law_a && in_law_b {
                    self.in_law_both[gender]
                } else {
                    SCHWAGER[gender]
                }
            } else {
                COLLATERAL_SIB[gender]
            }
        } else {
            COLLATERAL_SAME[gender]
        };
        fix_caps(&rel_str.replace("%(p)s", &pre).replace("%(s)s", &post))
    }

    /// `get_plural_relationship_string`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn plural(
        &self,
        ga: i64,
        gb: i64,
        reltocommon_a: &str,
        reltocommon_b: &str,
        only_birth: bool,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        Ok(self.get_relationship_string(
            ga,
            gb,
            0,
            reltocommon_a,
            reltocommon_b,
            only_birth,
            in_law_a,
            in_law_b,
        ))
    }

    /// `get_single_relationship_string`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn single(
        &self,
        ga: i64,
        gb: i64,
        gender_b: Gender,
        reltocommon_a: &str,
        reltocommon_b: &str,
        only_birth: bool,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        Ok(self.get_relationship_string(
            ga,
            gb,
            gender_convert(gender_b),
            reltocommon_a,
            reltocommon_b,
            only_birth,
            in_law_a,
            in_law_b,
        ))
    }

    /// `get_sibling_relationship_string`.
    pub(crate) fn sibling(
        &self,
        sib_type: i64,
        gender_b: Gender,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let (rel, only_birth) = match sib_type {
            NORM_SIB | UNKNOWN_SIB => (REL_FAM_BIRTH, true),
            HALF_SIB_FATHER => (REL_FAM_BIRTH_FATH_ONLY, true),
            HALF_SIB_MOTHER => (REL_FAM_BIRTH_MOTH_ONLY, true),
            STEP_SIB => (REL_FAM_NONBIRTH, false),
            _ => return Err(Raise("UnboundLocalError")),
        };
        let rel = rel.to_string();
        Ok(self.get_relationship_string(
            1,
            1,
            gender_convert(gender_b),
            &rel,
            &rel,
            only_birth,
            in_law_a,
            in_law_b,
        ))
    }
}

/// `_gender_convert`, as an index of a `Forms` table.
fn gender_convert(gender: Gender) -> usize {
    if gender == MALE {
        2
    } else if gender == FEMALE {
        3
    } else {
        1
    }
}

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
        GERMAN.plural(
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
        GERMAN.single(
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
        GERMAN.sibling(sib_type, gender_b, in_law_a, in_law_b)
    }
}
