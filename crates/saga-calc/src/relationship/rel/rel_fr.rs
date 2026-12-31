//! Port of gramps/plugins/rel/rel_fr.py
//!
//! The French relationship calculator: its own level tables and helpers (`get_father`, `get_cousin`, …), and the overrides of `get_plural_relationship_string`, `get_single_relationship_string` and `get_sibling_relationship_string`, with the class constant `INLAW` (" (par alliance)"). The partner strings are the base class's.
//!
//! Deviations:
//! - `get_cousin` and `get_cousine` return `None` in Gramps when `level < removed` (they call `get_uncle`/`get_aunt` and drop the result). Every caller passes `removed = 0` with `level >= 1`, so the branch is unreachable; the port returns an empty string there.
//! - A `sib_type` outside the five sibling types makes Gramps raise `UnboundLocalError` (`rel_str` is never bound); the port returns `Raise("UnboundLocalError")`.
//!
//! Not ported: `get_parents` (a module helper that nothing calls) and the `__main__` test code (replaced by the oracle fixture).

use crate::relationship::{
    FEMALE, HALF_SIB_FATHER, HALF_SIB_MOTHER, Language, MALE, NORM_SIB, Raise, STEP, STEP_SIB,
    UNKNOWN, UNKNOWN_SIB,
};
use saga_model::person::Gender;

const LEVEL_NAME: [&str; 30] = [
    "première",
    "deuxième",
    "troisième",
    "quatrième",
    "cinquième",
    "sixième",
    "septième",
    "huitième",
    "neuvième",
    "dixième",
    "onzième",
    "douzième",
    "treizième",
    "quatorzième",
    "quinzième",
    "seizième",
    "dix-septième",
    "dix-huitième",
    "dix-neuvième",
    "vingtième",
    "vingt-et-unième",
    "vingt-deuxième",
    "vingt-troisième",
    "vingt-quatrième",
    "vingt-cinquième",
    "vingt-sixième",
    "vingt-septième",
    "vingt-huitième",
    "vingt-neuvième",
    "trentième",
];

const REMOVED_LEVEL: [&str; 41] = [
    "premier",
    "deuxième",
    "troisième",
    "quatrième",
    "cinquième",
    "sixième",
    "septième",
    "huitième",
    "neuvième",
    "dixième",
    "onzième",
    "douzième",
    "treizième",
    "quatorzième",
    "quinzième",
    "seizième",
    "dix-septième",
    "dix-huitième",
    "dix-neuvième",
    "vingtième",
    "vingt-et-unième",
    "vingt-deuxième",
    "vingt-troisième",
    "vingt-quatrième",
    "vingt-cinquième",
    "vingt-sixième",
    "vingt-septième",
    "vingt-huitième",
    "vingt-neuvième",
    "trentième",
    "trente-et-unième",
    "trente-deuxième",
    "trente-troisième",
    "trente-quatrième",
    "trente-cinquième",
    "trente-sixième",
    "trente-septième",
    "trente-huitième",
    "trente-neuvième",
    "quarantième",
    "quanrante-et-unième",
];

const FATHER_LEVEL: [&str; 5] = [
    "",
    "le père%s",
    "le grand-père%s",
    "l'arrière-grand-père%s",
    "le trisaïeul%s",
];

const MOTHER_LEVEL: [&str; 5] = [
    "",
    "la mère%s",
    "la grand-mère%s",
    "l'arrière-grand-mère%s",
    "la trisaïeule%s",
];

const SON_LEVEL: [&str; 4] = ["", "le fils%s", "le petit-fils%s", "l'arrière-petit-fils%s"];

const DAUGHTER_LEVEL: [&str; 4] = [
    "",
    "la fille%s",
    "la petite-fille%s",
    "l'arrière-petite-fille%s",
];

const SISTER_LEVEL: [&str; 5] = [
    "",
    "la sœur%s",
    "la tante%s",
    "la grand-tante%s",
    "l'arrière-grand-tante%s",
];

const BROTHER_LEVEL: [&str; 5] = [
    "",
    "le frère%s",
    "l'oncle%s",
    "le grand-oncle%s",
    "l'arrière-grand-oncle%s",
];

const NEPHEW_LEVEL: [&str; 4] = [
    "",
    "le neveu%s",
    "le petit-neveu%s",
    "l'arrière-petit-neveu%s",
];

const NIECE_LEVEL: [&str; 4] = [
    "",
    "la nièce%s",
    "la petite-nièce%s",
    "l'arrière-petite-nièce%s",
];

const PARENTS_LEVEL: [&str; 5] = [
    "",
    "les parents",
    "les grands-parents",
    "les arrières-grands-parents",
    "les trisaïeux",
];

const CHILDREN_LEVEL: [&str; 5] = [
    "",
    "les enfants",
    "les petits-enfants",
    "les arrières-petits-enfants",
    "les arrières-arrières-petits-enfants",
];

const SIBLINGS_LEVEL: [&str; 5] = [
    "",
    "les frères et les sœurs",
    "les oncles et les tantes",
    "les grands-oncles et les grands-tantes",
    "les arrières-grands-oncles et les arrières-grands-tantes",
];

const NEPHEWS_NIECES_LEVEL: [&str; 4] = [
    "",
    "les neveux et les nièces",
    "les petits-neveux et les petites-nièces",
    "les arrière-petits-neveux et les arrières-petites-nièces",
];

/// The class constant `INLAW`.
const INLAW: &str = " (par alliance)";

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

/// `template % value` for a template with one `%s`.
fn pct(template: &str, value: &str) -> String {
    template.replacen("%s", value, 1)
}

fn len(table: &[&str]) -> i64 {
    table.len() as i64
}

/// `get_cousin`.
fn get_cousin(level: i64, removed: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(if removed == 0 && level < len(&LEVEL_NAME) {
        format!("le {} cousin{inlaw}", at(&REMOVED_LEVEL, level - 1)?)
    } else if level < removed {
        String::new()
    } else if level < 30 {
        format!(
            "le cousin lointain, relié à la {} génération",
            at(&LEVEL_NAME, removed)?
        )
    } else {
        format!("le cousin lointain, relié à la {}ème génération", level + 1)
    })
}

/// `get_cousine`.
fn get_cousine(level: i64, removed: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(if removed == 0 && level < len(&LEVEL_NAME) {
        format!("la {} cousine{inlaw}", at(&LEVEL_NAME, level - 1)?)
    } else if level < removed {
        String::new()
    } else if level < 30 {
        format!(
            "la cousine lointaine, reliée à la {} génération",
            at(&LEVEL_NAME, removed)?
        )
    } else {
        format!(
            "la cousine lointaine, reliée à la {}ème génération",
            level + 1
        )
    })
}

/// `get_father`.
fn get_father(level: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&FATHER_LEVEL) - 1 && level < 30 {
        format!(
            "l'ascendant lointain, à la {} génération",
            at(&LEVEL_NAME, level)?
        )
    } else if level > len(&FATHER_LEVEL) - 1 {
        format!("l'ascendant lointain, à la {level}ème génération")
    } else {
        pct(at(&FATHER_LEVEL, level)?, inlaw)
    })
}

/// `get_mother`.
fn get_mother(level: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&MOTHER_LEVEL) - 1 && level < 30 {
        format!(
            "l'ascendante lointaine, à la {} génération",
            at(&LEVEL_NAME, level)?
        )
    } else if level > len(&MOTHER_LEVEL) - 1 {
        format!("l'ascendante lointaine, à la {level}ème génération")
    } else {
        pct(at(&MOTHER_LEVEL, level)?, inlaw)
    })
}

/// `get_parent_unknown`.
fn get_parent_unknown(level: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&LEVEL_NAME) - 1 && level < 30 {
        format!(
            "l'ascendant lointain, à la {} génération",
            at(&LEVEL_NAME, level)?
        )
    } else if level == 1 {
        format!("un parent{inlaw}")
    } else {
        format!("un parent lointain{inlaw}")
    })
}

/// `get_son`.
fn get_son(level: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&SON_LEVEL) - 1 && level < 30 {
        format!(
            "le descendant lointain, à la {} génération",
            at(&LEVEL_NAME, level + 1)?
        )
    } else if level > len(&SON_LEVEL) - 1 {
        format!("le descendant lointain, à la {level}ème génération")
    } else {
        pct(at(&SON_LEVEL, level)?, inlaw)
    })
}

/// `get_daughter`.
fn get_daughter(level: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&DAUGHTER_LEVEL) - 1 && level < 30 {
        format!(
            "la descendante lointaine, à la {} génération",
            at(&LEVEL_NAME, level + 1)?
        )
    } else if level > len(&DAUGHTER_LEVEL) - 1 {
        format!("la descendante lointaine, à la {level}ème génération")
    } else {
        pct(at(&DAUGHTER_LEVEL, level)?, inlaw)
    })
}

/// `get_child_unknown`.
fn get_child_unknown(level: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&LEVEL_NAME) - 1 && level < 30 {
        format!(
            "le descendant lointain, à la {} génération",
            at(&LEVEL_NAME, level + 1)?
        )
    } else if level == 1 {
        format!("un enfant{inlaw}")
    } else {
        format!("un descendant lointain{inlaw}")
    })
}

/// `get_sibling_unknown`.
fn get_sibling_unknown(inlaw: &str) -> String {
    format!("un parent lointain{inlaw}")
}

/// `get_uncle`.
fn get_uncle(level: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&BROTHER_LEVEL) - 1 && level < 30 {
        format!(
            "l'oncle lointain, relié à la {} génération",
            at(&LEVEL_NAME, level)?
        )
    } else if level > len(&BROTHER_LEVEL) - 1 {
        format!("l'oncle lointain, relié à la {}ème génération", level + 1)
    } else {
        pct(at(&BROTHER_LEVEL, level)?, inlaw)
    })
}

/// `get_aunt`.
fn get_aunt(level: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&SISTER_LEVEL) - 1 && level < 30 {
        format!(
            "la tante lointaine, reliée à la {} génération",
            at(&LEVEL_NAME, level)?
        )
    } else if level > len(&SISTER_LEVEL) - 1 {
        format!(
            "la tante lointaine, reliée à la {}ème génération",
            level + 1
        )
    } else {
        pct(at(&SISTER_LEVEL, level)?, inlaw)
    })
}

/// `get_nephew`.
fn get_nephew(level: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&NEPHEW_LEVEL) - 1 && level < 30 {
        format!(
            "le neveu lointain, à la {} génération",
            at(&LEVEL_NAME, level)?
        )
    } else if level > len(&NEPHEW_LEVEL) - 1 {
        format!("le neveu lointain, à la {}ème génération", level + 1)
    } else {
        pct(at(&NEPHEW_LEVEL, level)?, inlaw)
    })
}

/// `get_niece`.
fn get_niece(level: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(if level > len(&NIECE_LEVEL) - 1 && level < 30 {
        format!(
            "la nièce lointaine, à la {} génération",
            at(&LEVEL_NAME, level)?
        )
    } else if level > len(&NIECE_LEVEL) - 1 {
        format!("la nièce lointaine, à la {}ème génération", level + 1)
    } else {
        pct(at(&NIECE_LEVEL, level)?, inlaw)
    })
}

/// `" du %s au %s degré (canon)"` and `" et au %s degré (civil)"`.
fn canon_civil(ga: i64, gb: i64) -> Result<String, Raise> {
    let can = format!(
        " du {} au {} degré (canon)",
        at(&REMOVED_LEVEL, gb)?,
        at(&REMOVED_LEVEL, ga)?
    );
    let civ = format!(" et au {} degré (civil)", at(&REMOVED_LEVEL, ga + gb + 1)?);
    Ok(can + &civ)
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
        let mut rel_str = "des parents lointains".to_owned();
        let atgen = |n: i64| format!(" à la {n}ème génération");
        let bygen = |n: i64| format!(" par la {n}ème génération");
        let cmt = format!(" (frères ou sœurs d'un ascendant{})", atgen(ga));
        if ga == 0 {
            rel_str = if gb < len(&CHILDREN_LEVEL) {
                at(&CHILDREN_LEVEL, gb)?.to_owned()
            } else {
                format!("les descendants{}", atgen(gb + 1))
            };
        } else if gb == 0 {
            rel_str = if ga < len(&PARENTS_LEVEL) {
                at(&PARENTS_LEVEL, ga)?.to_owned()
            } else {
                format!("les ascendants{}", atgen(ga + 1))
            };
        } else if gb == 1 {
            rel_str = if ga < len(&SIBLINGS_LEVEL) {
                at(&SIBLINGS_LEVEL, ga)?.to_owned()
            } else {
                format!("les enfants d'un ascendant{}{cmt}", atgen(ga + 1))
            };
        } else if ga == 1 {
            rel_str = if gb < len(&NEPHEWS_NIECES_LEVEL) {
                at(&NEPHEWS_NIECES_LEVEL, gb - 1)?.to_owned()
            } else {
                format!("les neveux et les nièces{}", atgen(gb))
            };
        } else if ga > 1 && ga == gb {
            rel_str = if ga == 2 {
                "les cousins germains et cousines germaines".to_owned()
            } else if ga <= len(&LEVEL_NAME) {
                format!("les {}s cousins et cousines", at(&LEVEL_NAME, ga - 2)?)
            } else {
                "les cousins et cousines".to_owned()
            };
        } else if ga > 1 && ga > gb {
            if ga == 3 && gb == 2 {
                rel_str =
                    "les oncles et tantes à la mode de Bretagne (cousins germains d'un parent)"
                        .to_owned();
            } else if gb <= len(&LEVEL_NAME)
                && ga - gb < len(&REMOVED_LEVEL)
                && ga + gb + 1 < len(&REMOVED_LEVEL)
            {
                rel_str = format!("les oncles et tantes{}", canon_civil(ga, gb)?);
            } else if ga < len(&LEVEL_NAME) {
                rel_str = format!("les grands-oncles et grands-tantes{}", bygen(ga + 1));
            }
        } else if gb > 1 && gb > ga {
            if ga == 2 && gb == 3 {
                rel_str = "les neveux et nièces à la mode de Bretagne (cousins issus d'un germain)"
                    .to_owned();
            } else if ga <= len(&LEVEL_NAME)
                && gb - ga < len(&REMOVED_LEVEL)
                && ga + gb + 1 < len(&REMOVED_LEVEL)
            {
                rel_str = format!("les neveux et nièces{}", canon_civil(ga, gb)?);
            } else if ga < len(&LEVEL_NAME) {
                rel_str = format!("les neveux et nièces{}", bygen(gb));
            }
        }
        if in_law_b {
            rel_str = format!("les conjoints pour {rel_str}");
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
        let mut rel_str = format!("un parent lointains{inlaw}");
        let bygen = |n: i64| format!(" par la {n}ème génération");
        if ga == 0 {
            if gb == 0 {
                rel_str = "le même individu".to_owned();
            } else if gender_b == MALE && gb < len(&SON_LEVEL) {
                rel_str = if !inlaw.is_empty() && gb == 1 && step.is_empty() {
                    "le gendre".to_owned()
                } else {
                    get_son(gb, "")?
                };
            } else if gender_b == FEMALE && gb < len(&DAUGHTER_LEVEL) {
                rel_str = if !inlaw.is_empty() && gb == 1 && step.is_empty() {
                    "la bru".to_owned()
                } else {
                    get_daughter(gb, "")?
                };
            } else if gb < len(&LEVEL_NAME) && gender_b == MALE {
                rel_str = format!("le descendant lointain ({}ème génération)", gb + 1);
            } else if gb < len(&LEVEL_NAME) && gender_b == FEMALE {
                rel_str = format!("la descendante lointaine ({}ème génération)", gb + 1);
            } else {
                return get_child_unknown(gb, "");
            }
        } else if gb == 0 {
            // `self.STEP_SIB` is 3, always true.
            if gender_b == MALE && ga < len(&FATHER_LEVEL) {
                rel_str = if ga == 1 && !inlaw.is_empty() && STEP_SIB != 0 {
                    "le beau-père".to_owned()
                } else if ga == 1 && !inlaw.is_empty() {
                    "le père du conjoint".to_owned()
                } else {
                    get_father(ga, inlaw)?
                };
            } else if gender_b == FEMALE && ga < len(&MOTHER_LEVEL) {
                rel_str = if ga == 1 && !inlaw.is_empty() && STEP_SIB != 0 {
                    "la belle-mère".to_owned()
                } else if ga == 1 && !inlaw.is_empty() {
                    "la mère du conjoint".to_owned()
                } else {
                    get_mother(ga, inlaw)?
                };
            } else if ga < len(&LEVEL_NAME) && gender_b == MALE {
                rel_str = format!("l'ascendant lointain{inlaw} ({}ème génération)", ga + 1);
            } else if ga < len(&LEVEL_NAME) && gender_b == FEMALE {
                rel_str = format!("l'ascendante lointaine{inlaw} ({}ème génération)", ga + 1);
            } else {
                return get_parent_unknown(ga, inlaw);
            }
        } else if gb == 1 {
            if gender_b == MALE && ga < len(&BROTHER_LEVEL) {
                rel_str = get_uncle(ga, inlaw)?;
            } else if gender_b == FEMALE && ga < len(&SISTER_LEVEL) {
                rel_str = get_aunt(ga, inlaw)?;
            } else if gender_b == MALE {
                rel_str = format!("l'oncle lointain{}", bygen(ga + 1));
            } else if gender_b == FEMALE {
                rel_str = format!("la tante lointaine{}", bygen(ga + 1));
            } else if gender_b == UNKNOWN {
                rel_str = get_sibling_unknown(inlaw);
            } else {
                return Ok(rel_str);
            }
        } else if ga == 1 {
            if gender_b == MALE && gb < len(&NEPHEW_LEVEL) {
                rel_str = get_nephew(gb - 1, inlaw)?;
            } else if gender_b == FEMALE && gb < len(&NIECE_LEVEL) {
                rel_str = get_niece(gb - 1, inlaw)?;
            } else if gender_b == MALE {
                rel_str = format!("le neveu lointain{inlaw} ({gb}ème génération)");
            } else if gender_b == FEMALE {
                rel_str = format!("la nièce lointaine{inlaw} ({gb}ème génération)");
            } else if gender_b == UNKNOWN {
                rel_str = get_sibling_unknown(inlaw);
            } else {
                return Ok(rel_str);
            }
        } else if ga == gb {
            if gender_b == MALE {
                rel_str = get_cousin(ga - 1, 0, inlaw)?;
            } else if gender_b == FEMALE {
                rel_str = get_cousine(ga - 1, 0, inlaw)?;
            } else if gender_b == UNKNOWN {
                rel_str = get_sibling_unknown(inlaw);
            } else {
                return Ok(rel_str);
            }
        } else if ga > 1 && ga > gb {
            if ga == 3 && gb == 2 {
                if gender_b == MALE {
                    rel_str =
                        "l'oncle à la mode de Bretagne (cousin germain d'un parent)".to_owned();
                } else if gender_b == FEMALE {
                    rel_str =
                        "la tante à la mode de Bretagne (cousine germaine d'un parent)".to_owned();
                } else if gender_b == UNKNOWN {
                    return Ok(get_sibling_unknown(inlaw));
                } else {
                    return Ok(rel_str);
                }
            } else if gb <= len(&LEVEL_NAME)
                && ga - gb < len(&REMOVED_LEVEL)
                && ga + gb + 1 < len(&REMOVED_LEVEL)
            {
                let cc = canon_civil(ga, gb)?;
                if gender_b == MALE {
                    rel_str = format!("l'oncle{cc}");
                } else if gender_b == FEMALE {
                    rel_str = format!("la tante{cc}");
                } else if gender_b == UNKNOWN {
                    rel_str = get_sibling_unknown(inlaw);
                } else {
                    return Ok(rel_str);
                }
            } else if gender_b == MALE {
                rel_str = get_uncle(ga, inlaw)?;
            } else if gender_b == FEMALE {
                rel_str = get_aunt(ga, inlaw)?;
            } else if gender_b == UNKNOWN {
                rel_str = get_sibling_unknown(inlaw);
            } else {
                return Ok(rel_str);
            }
        } else if gb > 1 && gb > ga {
            if ga == 2 && gb == 3 {
                let info = " (cousins issus d'un germain)";
                if gender_b == MALE {
                    rel_str = format!("le neveu à la mode de Bretagne{info}");
                } else if gender_b == FEMALE {
                    rel_str = format!("la nièce à la mode de Bretagne{info}");
                } else if gender_b == UNKNOWN {
                    rel_str = get_sibling_unknown(inlaw);
                } else {
                    return Ok(rel_str);
                }
            } else if ga <= len(&LEVEL_NAME)
                && gb - ga < len(&REMOVED_LEVEL)
                && ga + gb + 1 < len(&REMOVED_LEVEL)
            {
                let cc = canon_civil(ga, gb)?;
                // Gramps writes `if … MALE` then `if … FEMALE … elif … else: return`: a male falls to the `return` with the same string.
                if gender_b == MALE {
                    rel_str = format!("le neveu{cc}");
                }
                if gender_b == FEMALE {
                    rel_str = format!("la nièce{cc}");
                } else if gender_b == UNKNOWN {
                    rel_str = get_sibling_unknown(inlaw);
                } else {
                    return Ok(rel_str);
                }
            } else if ga > len(&LEVEL_NAME) {
                return Ok(rel_str);
            } else if gender_b == MALE {
                rel_str = get_nephew(ga, inlaw)?;
            } else if gender_b == FEMALE {
                rel_str = get_niece(ga, inlaw)?;
            } else if gender_b == UNKNOWN {
                rel_str = get_sibling_unknown(inlaw);
            } else {
                return Ok(rel_str);
            }
        }
        Ok(rel_str)
    }

    fn get_sibling_relationship_string(
        &self,
        sib_type: i64,
        _gender_a: Gender,
        gender_b: Gender,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let inlaw = in_law_a || in_law_b;
        let by_gender = |male: &str, female: &str, unknown: &str| {
            Ok(if gender_b == MALE {
                male
            } else if gender_b == FEMALE {
                female
            } else {
                unknown
            }
            .to_owned())
        };
        match sib_type {
            NORM_SIB if !inlaw => by_gender(
                "le frère (germain)",
                "la sœur (germaine)",
                "le frère ou la sœur germain(e)",
            ),
            UNKNOWN_SIB if !inlaw => by_gender("le frère", "la sœur", "le frère ou la sœur"),
            NORM_SIB | UNKNOWN_SIB => by_gender(
                "le beau-frère",
                "la belle-sœur",
                "le beau-frère ou la belle-sœur",
            ),
            // Gramps swaps the two words: "utérin" is of the same mother, "consanguin" of the same father.
            HALF_SIB_FATHER => by_gender(
                "le demi-frère consanguin",
                "la demi-sœur consanguine",
                "le demi-frère ou la demi-sœur consanguin(e)",
            ),
            HALF_SIB_MOTHER => by_gender(
                "le demi-frère utérin",
                "la demi-sœur utérine",
                "le demi-frère ou la demi-sœur utérin(e)",
            ),
            STEP_SIB => by_gender(
                "le demi-frère",
                "la demi-sœur",
                "le demi-frère ou la demi-sœur",
            ),
            _ => Err(Raise("UnboundLocalError")),
        }
    }
}
