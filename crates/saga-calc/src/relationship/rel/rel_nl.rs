//! Port of gramps/plugins/rel/rel_nl.py
//!
//! The Dutch relationship calculator: its level tables, the Dutch versions of the base helpers (`_get_father`, `_get_uncle`, `_get_male_cousin`, …), the class constants `STEP` ("stief"), `HALF` ("half") and `INLAW` ("aangetrouwde "), and the overrides of `get_plural_relationship_string`, `get_single_relationship_string` and `get_sibling_relationship_string`. The partner strings are the base class's.
//!
//! Deviations:
//! - `get_plural_relationship_string` raises `NameError` in Gramps for cousins of different generations (`Ga > 1` and `Gb > 1`, `Ga != Gb`), as the module reads `_LEVEL_NAME`, which it never defines; Saga names them with the plural of the words it has for one of them.
//! - A `sib_type` outside the five sibling types makes Gramps raise `UnboundLocalError` (`typestr` is never bound); the port returns `Raise("UnboundLocalError")`.
//! - An index past the end of a level table raises `IndexError` in Gramps; the port returns `Raise("IndexError")`.
//!
//! Not ported: `get_parents` (old API, nothing calls it), `_get_sibling` (only the base `get_single_relationship_string` calls it, and this module overrides that method) and the `__main__` test code (replaced by the oracle fixture).

use crate::relationship::{
    FEMALE, HALF_SIB_FATHER, HALF_SIB_MOTHER, Language, MALE, NORM_SIB, Raise, STEP_SIB,
    UNKNOWN_SIB,
};
use saga_model::person::Gender;

const ORDINAL_LEVEL: [&str; 51] = [
    "",
    "eerste",
    "tweede",
    "derde",
    "vierde",
    "vijfde",
    "zesde",
    "zevende",
    "achtste",
    "negende",
    "tiende",
    "elfde",
    "twaalfde",
    "dertiende",
    "veertiende",
    "vijftiende",
    "zestiende",
    "zeventiende",
    "achttiende",
    "negentiende",
    "twintigste",
    "eenentwintigste",
    "tweeëntwintigste",
    "drieëntwintigste",
    "vierentwintigste",
    "vijfentwintigste",
    "zesentwintigste",
    "zevenentwintigste",
    "achtentwintigste",
    "negenentwintigste",
    "dertigste",
    "eenendertigste",
    "tweeëndertigste",
    "drieëndertigste",
    "vierendertigste",
    "vijfendertigste",
    "zesendertigste",
    "zevenendertigste",
    "achtendertigste",
    "negenendertigste",
    "veertigste",
    "eenenveertigste",
    "tweeënveertigste",
    "drieënveertigste",
    "vierenveertigste",
    "vijfenveertigste",
    "zesenveertigste",
    "zevenenveertigste",
    "achtenveertigste",
    "negenenveertigste",
    "vijftigste",
];

const REMOVED_LEVEL: [&str; 50] = [
    "",
    "",
    "groot",
    "overgroot",
    "betovergroot",
    "oud",
    "oudgroot",
    "oudovergroot",
    "oudbetovergroot",
    "stam",
    "stamgroot",
    "stamovergroot",
    "stambetovergroot",
    "stamoud",
    "stamoudgroot",
    "stamoudovergroot",
    "stamoudbetovergroot",
    "edel",
    "edelgroot",
    "edelovergroot",
    "edelbetovergroot",
    "edeloud",
    "edeloudgroot",
    "edeloudovergroot",
    "edeloudbetovergroot",
    "edelstam",
    "edelstamgroot",
    "edelstamovergroot",
    "edelstambetovergroot",
    "edelstamoud",
    "edelstamoudgroot",
    "edelstamoudovergroot",
    "edelstamoudbetovergroot",
    "voor",
    "voorgroot",
    "voorovergroot",
    "voorbetovergroot",
    "vooroud",
    "vooroudgroot",
    "vooroudovergroot",
    "vooroudbetovergroot",
    "voorstam",
    "voorstamgroot",
    "voorstamovergroot",
    "voorstambetovergroot",
    "voorstamoud",
    "voorstamoudgroot",
    "voorstamoudovergroot",
    "voorstamoudbetovergroot",
    "vooredel",
];

const CHILD_LEVEL: [&str; 5] = ["", "", "klein", "achterklein", "achterachterklein"];

const NIBLING_LEVEL: [&str; 5] = ["", "", "achter", "achterachter", "achterachterachter"];

const PARENTS_LEVEL: [&str; 51] = [
    "",
    "ouders",
    "grootouders",
    "overgrootouders",
    "betovergrootouders",
    "overgrootouders 5e graad",
    "overgrootouders 6e graad",
    "overgrootouders 7e graad",
    "overgrootouders 8e graad",
    "overgrootouders 9e graad",
    "overgrootouders 10e graad",
    "overgrootouders 11e graad",
    "overgrootouders 12e graad",
    "overgrootouders 13e graad",
    "overgrootouders 14e graad",
    "overgrootouders 15e graad",
    "overgrootouders 16e graad",
    "overgrootouders 17e graad",
    "overgrootouders 18e graad",
    "overgrootouders 19e graad",
    "overgrootouders 20e graad",
    "overgrootouders 21e graad",
    "overgrootouders 22e graad",
    "overgrootouders 23e graad",
    "overgrootouders 24e graad",
    "overgrootouders 25e graad",
    "overgrootouders 26e graad",
    "overgrootouders 27e graad",
    "overgrootouders 28e graad",
    "overgrootouders 29e graad",
    "overgrootouders 30e graad",
    "overgrootouders 31e graad",
    "overgrootouders 32e graad",
    "overgrootouders 33e graad",
    "overgrootouders 34e graad",
    "overgrootouders 35e graad",
    "overgrootouders 36e graad",
    "overgrootouders 37e graad",
    "overgrootouders 38e graad",
    "overgrootouders 39e graad",
    "overgrootouders 40e graad",
    "overgrootouders 41e graad",
    "overgrootouders 42e graad",
    "overgrootouders 43e graad",
    "overgrootouders 44e graad",
    "overgrootouders 45e graad",
    "overgrootouders 46e graad",
    "overgrootouders 47e graad",
    "overgrootouders 48e graad",
    "overgrootouders 49e graad",
    "overgrootouders 50e graad",
];

const SIBLINGS_LEVEL: [&str; 41] = [
    "",
    "broers en zussen",
    "ooms en tantes",
    "oudooms en -tantes",
    "overoudooms en -tantes",
    "overoudooms en -tantes 5e graad",
    "overoudooms en -tantes 6e graad",
    "overoudooms en -tantes 7e graad",
    "overoudooms en -tantes 8e graad",
    "overoudooms en -tantes 9e graad",
    "overoudooms en -tantes 10e graad",
    "overoudooms en -tantes 11e graad",
    "overoudooms en -tantes 12e graad",
    "overoudooms en -tantes 13e graad",
    "overoudooms en -tantes 14e graad",
    "overoudooms en -tantes 15e graad",
    "overoudooms en -tantes 16e graad",
    "overoudooms en -tantes 17e graad",
    "overoudooms en -tantes 18e graad",
    "overoudooms en -tantes 19e graad",
    "overoudooms en -tantes 20e graad",
    "overoudooms en -tantes 21e graad",
    "overoudooms en -tantes 22e graad",
    "overoudooms en -tantes 23e graad",
    "overoudooms en -tantes 24e graad",
    "overoudooms en -tantes 25e graad",
    "overoudooms en -tantes 26e graad",
    "overoudooms en -tantes 27e graad",
    "overoudooms en -tantes 28e graad",
    "overoudooms en -tantes 29e graad",
    "overoudooms en -tantes 30e graad",
    "overoudooms en -tantes 41e graad",
    "overoudooms en -tantes 42e graad",
    "overoudooms en -tantes 43e graad",
    "overoudooms en -tantes 44e graad",
    "overoudooms en -tantes 45e graad",
    "overoudooms en -tantes 46e graad",
    "overoudooms en -tantes 47e graad",
    "overoudooms en -tantes 48e graad",
    "overoudooms en -tantes 49e graad",
    "overoudooms en -tantes 50e graad",
];

const CHILDREN_LEVEL: [&str; 51] = [
    "",
    "kinderen",
    "kleinkinderen",
    "achterkleinkinderen",
    "betachterkleinkinderen",
    "kleinkinderen 5e graad",
    "kleinkinderen 6e graad",
    "kleinkinderen 7e graad",
    "kleinkinderen 8e graad",
    "kleinkinderen 9e graad",
    "kleinkinderen 10e graad",
    "kleinkinderen 11e graad",
    "kleinkinderen 12e graad",
    "kleinkinderen 13e graad",
    "kleinkinderen 14e graad",
    "kleinkinderen 15e graad",
    "kleinkinderen 16e graad",
    "kleinkinderen 17e graad",
    "kleinkinderen 18e graad",
    "kleinkinderen 19e graad",
    "kleinkinderen 20e graad",
    "kleinkinderen 21e graad",
    "kleinkinderen 22e graad",
    "kleinkinderen 23e graad",
    "kleinkinderen 24e graad",
    "kleinkinderen 25e graad",
    "kleinkinderen 26e graad",
    "kleinkinderen 27e graad",
    "kleinkinderen 28e graad",
    "kleinkinderen 29e graad",
    "kleinkinderen 30e graad",
    "kleinkinderen 31e graad",
    "kleinkinderen 32e graad",
    "kleinkinderen 33e graad",
    "kleinkinderen 34e graad",
    "kleinkinderen 35e graad",
    "kleinkinderen 36e graad",
    "kleinkinderen 37e graad",
    "kleinkinderen 38e graad",
    "kleinkinderen 39e graad",
    "kleinkinderen 40e graad",
    "kleinkinderen 41e graad",
    "kleinkinderen 42e graad",
    "kleinkinderen 43e graad",
    "kleinkinderen 44e graad",
    "kleinkinderen 45e graad",
    "kleinkinderen 46e graad",
    "kleinkinderen 47e graad",
    "kleinkinderen 48e graad",
    "kleinkinderen 49e graad",
    "kleinkinderen 50e graad",
];

const NEPHEWS_NIECES_LEVEL: [&str; 51] = [
    "",
    "broers en zussen",
    "neven en nichten",
    "achterneven en -nichten",
    "achterneven en -nichten 4e graad",
    "achterneven en -nichten 5e graad",
    "achterneven en -nichten 6e graad",
    "achterneven en -nichten 7e graad",
    "achterneven en -nichten 8e graad",
    "achterneven en -nichten 9e graad",
    "achterneven en -nichten 10e graad",
    "achterneven en -nichten 11e graad",
    "achterneven en -nichten 12e graad",
    "achterneven en -nichten 13e graad",
    "achterneven en -nichten 14e graad",
    "achterneven en -nichten 15e graad",
    "achterneven en -nichten 16e graad",
    "achterneven en -nichten 17e graad",
    "achterneven en -nichten 18e graad",
    "achterneven en -nichten 19e graad",
    "achterneven en -nichten 20e graad",
    "achterneven en -nichten 21e graad",
    "achterneven en -nichten 22e graad",
    "achterneven en -nichten 23e graad",
    "achterneven en -nichten 24e graad",
    "achterneven en -nichten 25e graad",
    "achterneven en -nichten 26e graad",
    "achterneven en -nichten 27e graad",
    "achterneven en -nichten 28e graad",
    "achterneven en -nichten 29e graad",
    "achterneven en -nichten 30e graad",
    "achterneven en -nichten 31e graad",
    "achterneven en -nichten 32e graad",
    "achterneven en -nichten 33e graad",
    "achterneven en -nichten 34e graad",
    "achterneven en -nichten 35e graad",
    "achterneven en -nichten 36e graad",
    "achterneven en -nichten 37e graad",
    "achterneven en -nichten 38e graad",
    "achterneven en -nichten 39e graad",
    "achterneven en -nichten 40e graad",
    "achterneven en -nichten 41e graad",
    "achterneven en -nichten 42e graad",
    "achterneven en -nichten 43e graad",
    "achterneven en -nichten 44e graad",
    "achterneven en -nichten 45e graad",
    "achterneven en -nichten 46e graad",
    "achterneven en -nichten 47e graad",
    "achterneven en -nichten 48e graad",
    "achterneven en -nichten 49e graad",
    "achterneven en -nichten 50e graad",
];

/// The class constant `STEP`.
const STEP: &str = "stief";
/// The class constant `HALF`.
const HALF: &str = "half";
/// The class constant `INLAW`.
const INLAW: &str = "aangetrouwde ";

/// `table[index]` with Python's rules: a negative index counts from the end, out of range raises `IndexError`.
fn at<'t>(table: &[&'t str], index: i64) -> Result<&'t str, Raise> {
    let len = table.len() as i64;
    let i = if index < 0 { index + len } else { index };
    if (0..len).contains(&i) {
        Ok(table[i as usize])
    } else {
        Err(Raise("IndexError"))
    }
}

fn len(table: &[&str]) -> i64 {
    table.len() as i64
}

/// `_get_father`.
fn get_father(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&REMOVED_LEVEL) - 1 {
        format!("verre {inlaw}{step}voorvader ({level} generaties)")
    } else if level > 4 {
        format!(
            "{inlaw}{step}{}vader ({level} generaties)",
            at(&REMOVED_LEVEL, level)?
        )
    } else {
        format!("{inlaw}{step}{}vader", at(&REMOVED_LEVEL, level)?)
    })
}

/// `_get_son`.
fn get_son(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&CHILD_LEVEL) - 1 {
        format!("verre {inlaw}{step}achterkleinzoon ({level} generaties)")
    } else {
        format!("{inlaw}{step}{}zoon", at(&CHILD_LEVEL, level)?)
    })
}

/// `_get_mother`.
fn get_mother(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&REMOVED_LEVEL) - 1 {
        format!("verre {inlaw}{step}voormoeder ({level} generaties)")
    } else if level > 4 {
        format!(
            "{inlaw}{step}{}moeder ({level} generaties)",
            at(&REMOVED_LEVEL, level)?
        )
    } else {
        format!("{inlaw}{step}{}moeder", at(&REMOVED_LEVEL, level)?)
    })
}

/// `_get_daughter`.
fn get_daughter(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&CHILD_LEVEL) - 1 {
        format!("verre {inlaw}{step}achterkleindochter ({level} generaties)")
    } else {
        format!("{inlaw}{step}{}dochter", at(&CHILD_LEVEL, level)?)
    })
}

/// `_get_parent_unknown`.
fn get_parent_unknown(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&REMOVED_LEVEL) - 1 {
        format!("verre {inlaw}{step}voorouder ({level} generaties)")
    } else if level > 4 {
        format!(
            "{inlaw}{step}{}ouder ({level} generaties)",
            at(&REMOVED_LEVEL, level)?
        )
    } else {
        format!("{inlaw}{step}{}ouder", at(&REMOVED_LEVEL, level)?)
    })
}

/// `_get_child_unknown`.
fn get_child_unknown(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    // The word "kind" is grammatically neuter, so it has a different adjective.
    let inlaw = if inlaw == "aangetrouwde " {
        "aangetrouwd "
    } else {
        inlaw
    };
    Ok(if level > len(&CHILD_LEVEL) - 1 {
        format!("ver {inlaw}{step}achterkleinkind ({level} generaties)")
    } else {
        format!("{inlaw}{step}{}kind", at(&CHILD_LEVEL, level)?)
    })
}

/// `_get_aunt` and `_get_uncle`, which differ only in the word.
fn aunt_uncle(
    word: &str,
    level: i64,
    removed: i64,
    step: &str,
    inlaw: &str,
) -> Result<String, Raise> {
    Ok(if removed == 1 && level < len(&REMOVED_LEVEL) {
        if level > 4 {
            format!(
                "{inlaw}{step}{}{word} ({level} generaties)",
                at(&REMOVED_LEVEL, level)?
            )
        } else {
            format!("{inlaw}{step}{}{word}", at(&REMOVED_LEVEL, level)?)
        }
    } else if removed == 1 {
        format!("verre {inlaw}{step}{word} ({level} generaties)")
    } else if level > len(&REMOVED_LEVEL) - 1 && removed > len(&ORDINAL_LEVEL) - 1 {
        format!("verre {inlaw}{step}{word} ({level} generaties, {removed} graden)")
    } else if level > len(&REMOVED_LEVEL) - 1 {
        format!(
            "verre {inlaw}{step}{word} van de {} graad ({level} generaties)",
            at(&ORDINAL_LEVEL, removed)?
        )
    } else if level > 4 {
        format!(
            "{inlaw}{step}{}{word} ({level} generaties) {} graad",
            at(&REMOVED_LEVEL, level)?,
            at(&ORDINAL_LEVEL, removed)?
        )
    } else {
        format!(
            "{inlaw}{step}{}{word} {} graad",
            at(&REMOVED_LEVEL, level)?,
            at(&ORDINAL_LEVEL, removed)?
        )
    })
}

/// `_get_aunt`.
fn get_aunt(level: i64, removed: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    aunt_uncle("tante", level, removed, step, inlaw)
}

/// `_get_uncle`.
fn get_uncle(level: i64, removed: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    aunt_uncle("oom", level, removed, step, inlaw)
}

/// `_get_nephew` and `_get_niece`, which differ only in the word.
fn nibling(word: &str, level: i64, removed: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    Ok(if removed == 1 && level < len(&NIBLING_LEVEL) {
        format!("{inlaw}{step}{}{word}", at(&NIBLING_LEVEL, level)?)
    } else if removed == 1 {
        format!("verre {inlaw}{step}{word} ({level} generaties)")
    } else if level > len(&NIBLING_LEVEL) - 1 && removed > len(&ORDINAL_LEVEL) - 1 {
        format!("verre {inlaw}{step}{word} ({level} generaties, {removed} graden)")
    } else if level > len(&NIBLING_LEVEL) - 1 {
        format!(
            "verre {inlaw}{step}{word} van de {} graad ({level} generaties)",
            at(&ORDINAL_LEVEL, removed)?
        )
    } else {
        format!(
            "{inlaw}{step}{}{word} {} graad",
            at(&NIBLING_LEVEL, level)?,
            at(&ORDINAL_LEVEL, removed)?
        )
    })
}

/// `_get_nephew`.
fn get_nephew(level: i64, removed: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    nibling("neef", level, removed, step, inlaw)
}

/// `_get_niece`.
fn get_niece(level: i64, removed: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    nibling("nicht", level, removed, step, inlaw)
}

/// Cousins `level` generations apart, by the words for one of them: the prefix of the first word holds for the second, "achterneven en -nichten".
fn cousins_apart(
    words: fn(&str, i64, i64, &str, &str) -> Result<String, Raise>,
    men: &str,
    women: &str,
    level: i64,
    removed: i64,
) -> Result<String, Raise> {
    let both = words(&format!("{men} en {women}"), level, removed, "", "")?;
    let has_prefix = !both.starts_with(men) && !both.starts_with("verre ");
    Ok(if has_prefix {
        both.replacen(" en ", " en -", 1)
    } else {
        both
    })
}

/// `_get_male_cousin` and `_get_female_cousin`: `sibling` is "broer" or "zus", `cousin` "neef" or "nicht".
fn cousin(
    sibling: &str,
    cousin: &str,
    removed: i64,
    step: &str,
    inlaw: &str,
) -> Result<String, Raise> {
    let removed = removed - 1;
    Ok(if removed > len(&ORDINAL_LEVEL) - 1 {
        format!("verre {inlaw}{step}{cousin} (kozijn, {removed} graden)")
    } else if removed == 0 {
        format!("{inlaw}{step}{sibling}")
    } else {
        format!(
            "{inlaw}{step}{cousin} (kozijn) {} graad",
            at(&ORDINAL_LEVEL, removed)?
        )
    })
}

/// `_get_male_cousin`.
fn get_male_cousin(removed: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    cousin("broer", "neef", removed, step, inlaw)
}

/// `_get_female_cousin`.
fn get_female_cousin(removed: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    cousin("zus", "nicht", removed, step, inlaw)
}

/// `RelationshipCalculator`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RelationshipCalculator;

impl Language for RelationshipCalculator {
    fn get_plural_relationship_string(
        &self,
        ga: i64,
        gb: i64,
        _reltocommon_a: &str,
        _reltocommon_b: &str,
        _only_birth: bool,
        _in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let mut rel_str = "verre familie".to_owned();
        if ga == 0 {
            rel_str = if gb < len(&CHILDREN_LEVEL) {
                at(&CHILDREN_LEVEL, gb)?.to_owned()
            } else {
                "verre afstammelingen".to_owned()
            };
        } else if gb == 0 {
            rel_str = if ga < len(&PARENTS_LEVEL) {
                at(&PARENTS_LEVEL, ga)?.to_owned()
            } else {
                "verre voorouders".to_owned()
            };
        } else if gb == 1 {
            rel_str = if ga < len(&SIBLINGS_LEVEL) {
                at(&SIBLINGS_LEVEL, ga)?.to_owned()
            } else {
                "verre ooms/tantes".to_owned()
            };
        } else if ga == 1 {
            rel_str = if gb < len(&NEPHEWS_NIECES_LEVEL) {
                at(&NEPHEWS_NIECES_LEVEL, gb)?.to_owned()
            } else {
                "verre neven/nichten".to_owned()
            };
        } else if ga > 1 && ga == gb {
            rel_str = if ga <= len(&ORDINAL_LEVEL) {
                format!("{} neven", at(&ORDINAL_LEVEL, ga - 1)?)
            } else {
                "verre neven".to_owned()
            };
        } else if ga.min(gb) < len(&ORDINAL_LEVEL) {
            rel_str = if ga > gb {
                cousins_apart(aunt_uncle, "ooms", "tantes", ga - gb, gb)?
            } else {
                cousins_apart(nibling, "neven", "nichten", gb - ga, ga)?
            };
        }
        if in_law_b {
            rel_str = format!("echtgenoten van {rel_str}");
        }
        Ok(rel_str)
    }

    fn get_single_relationship_string(
        &self,
        ga: i64,
        gb: i64,
        _gender_a: Gender,
        gender_b: Gender,
        _reltocommon_a: &str,
        _reltocommon_b: &str,
        only_birth: bool,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let step = if only_birth { "" } else { STEP };
        let inlaw = if in_law_a || in_law_b { INLAW } else { "" };
        let by_gender = |male: &str, female: &str, unknown: &str| {
            if gender_b == MALE {
                male
            } else if gender_b == FEMALE {
                female
            } else {
                unknown
            }
            .to_owned()
        };
        Ok(if gb == 0 {
            if ga == 0 {
                "zelfde persoon".to_owned()
            } else if ga == 1 && !inlaw.is_empty() && step.is_empty() {
                by_gender("schoonvader", "schoonmoeder", "schoonouder")
            } else if gender_b == MALE {
                get_father(ga, step, inlaw)?
            } else if gender_b == FEMALE {
                get_mother(ga, step, inlaw)?
            } else {
                get_parent_unknown(ga, step, inlaw)?
            }
        } else if ga == 0 {
            if gb == 1 && !inlaw.is_empty() && step.is_empty() {
                by_gender("schoonzoon", "schoondochter", "schoonkind")
            } else if gb == 1 && !inlaw.is_empty() && !step.is_empty() {
                by_gender(
                    "aangetrouwde stiefzoon",
                    "aangetrouwde stiefdochter",
                    "aangetrouwd stiefkind",
                )
            } else if gender_b == MALE {
                get_son(gb, step, inlaw)?
            } else if gender_b == FEMALE {
                get_daughter(gb, step, inlaw)?
            } else {
                get_child_unknown(gb, step, inlaw)?
            }
        } else if ga > gb {
            if gender_b == MALE {
                get_uncle(ga - gb, gb, step, inlaw)?
            } else if gender_b == FEMALE {
                get_aunt(ga - gb, gb, step, inlaw)?
            } else {
                format!(
                    "{} of {}",
                    get_uncle(ga - gb, gb, step, inlaw)?,
                    get_aunt(ga - gb, gb, step, inlaw)?
                )
            }
        } else if ga < gb {
            if gender_b == MALE {
                get_nephew(gb - ga, ga, step, inlaw)?
            } else if gender_b == FEMALE {
                get_niece(gb - ga, ga, step, inlaw)?
            } else {
                format!(
                    "{} of {}",
                    get_nephew(gb - ga, ga, step, inlaw)?,
                    get_niece(gb - ga, ga, step, inlaw)?
                )
            }
        } else if gender_b == MALE {
            get_male_cousin(ga, step, inlaw)?
        } else if gender_b == FEMALE {
            get_female_cousin(ga, step, inlaw)?
        } else {
            format!(
                "{} of {}",
                get_male_cousin(ga, step, inlaw)?,
                get_female_cousin(ga, step, inlaw)?
            )
        })
    }

    fn get_sibling_relationship_string(
        &self,
        sib_type: i64,
        _gender_a: Gender,
        gender_b: Gender,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let typestr = match sib_type {
            NORM_SIB | UNKNOWN_SIB => "",
            HALF_SIB_FATHER | HALF_SIB_MOTHER => HALF,
            STEP_SIB => STEP,
            _ => return Err(Raise("UnboundLocalError")),
        };
        let inlaw = if in_law_a || in_law_b { INLAW } else { "" };
        Ok(if !inlaw.is_empty() && typestr.is_empty() {
            if gender_b == MALE {
                "schoonbroer".to_owned()
            } else if gender_b == FEMALE {
                "schoonzus".to_owned()
            } else {
                "schoonbroer of -zus".to_owned()
            }
        } else if gender_b == MALE {
            get_male_cousin(1, typestr, inlaw)?
        } else if gender_b == FEMALE {
            get_female_cousin(1, typestr, inlaw)?
        } else {
            format!(
                "{} of {}",
                get_male_cousin(1, typestr, inlaw)?,
                get_female_cousin(1, typestr, inlaw)?
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cousins_of_different_generations_have_a_plural() {
        for (ga, gb, in_law, words) in [
            (3, 2, false, "ooms en tantes tweede graad"),
            (4, 2, false, "grootooms en -tantes tweede graad"),
            (2, 3, false, "neven en nichten tweede graad"),
            (
                3,
                5,
                true,
                "echtgenoten van achterneven en -nichten derde graad",
            ),
            (
                2,
                9,
                false,
                "verre neven en nichten van de tweede graad (7 generaties)",
            ),
            (60, 55, false, "verre familie"),
        ] {
            let found = RelationshipCalculator
                .get_plural_relationship_string(ga, gb, "", "", true, false, in_law);
            assert_eq!(found.unwrap(), words, "{ga} {gb}");
        }
    }
}
