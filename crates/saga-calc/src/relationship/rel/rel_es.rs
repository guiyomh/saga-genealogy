//! Port of gramps/plugins/rel/rel_es.py
//!
//! The Spanish relationship calculator: its own `_get_*` helpers, with separate step tables ("padrastro", "hijastro", …) since Spanish cannot prefix "step", " político"/" política" as the in-law marker, and cousins of different generations named through the gender of the ancestor on the same generation ("hijo de un primo hermano"). The partner strings are the base class's.
//!
//! `self.STEP` is the base class's English `"step"`, as in Gramps, so the default string of a step relationship starts with "steppariente".
//!
//! Not ported: the `__main__` test code.

use crate::relationship::{
    FEMALE, HALF_SIB_FATHER, HALF_SIB_MOTHER, Language, MALE, NORM_SIB, Raise, STEP, STEP_SIB,
    UNKNOWN, UNKNOWN_SIB, fill,
};
use saga_model::person::Gender;

/// `RelationshipCalculator`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RelationshipCalculator;

/// Python's `table[index]`: a negative index counts from the end, one out of range raises `IndexError`.
fn item<'t>(table: &[&'t str], index: i64) -> Result<&'t str, Raise> {
    let i = if index < 0 {
        index + table.len() as i64
    } else {
        index
    };
    usize::try_from(i)
        .ok()
        .and_then(|i| table.get(i).copied())
        .ok_or(Raise("IndexError"))
}

/// Python's `string[index]`, on characters.
fn char_at(s: &str, index: i64) -> Result<char, Raise> {
    let count = s.chars().count() as i64;
    let i = if index < 0 { index + count } else { index };
    usize::try_from(i)
        .ok()
        .and_then(|i| s.chars().nth(i))
        .ok_or(Raise("IndexError"))
}

/// Python's `len()` of a table.
fn len(table: &[&str]) -> i64 {
    table.len() as i64
}

/// `table[level] % {"inlaw": inlaw}`.
fn level_inlaw(table: &[&str], level: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(fill(item(table, level)?, "", inlaw))
}

/// `_get_step_father`.
fn get_step_father(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level < len(&STEP_FATHER_LEVEL) {
        level_inlaw(&STEP_FATHER_LEVEL, level, inlaw)
    } else if level - 1 < len(&LEVEL_NAME_MALE_A) {
        Ok(format!(
            "{} abuelastro{inlaw}",
            item(&LEVEL_NAME_MALE_A, level - 1)?
        ))
    } else {
        Ok(format!("{}-ésimo abuelastro{inlaw}", level - 1))
    }
}

/// `_get_father`.
fn get_father(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if !step.is_empty() {
        return get_step_father(level, inlaw);
    }
    if !inlaw.is_empty() && level == 1 {
        return Ok("suegro".to_owned());
    }
    if level < len(&FATHER_LEVEL) {
        level_inlaw(&FATHER_LEVEL, level, inlaw)
    } else if level - 1 < len(&LEVEL_NAME_MALE_A) {
        Ok(format!(
            "{} abuelo{inlaw}",
            item(&LEVEL_NAME_MALE_A, level - 1)?
        ))
    } else {
        Ok(format!("{}-ésimo abuelo{inlaw}", level - 1))
    }
}

/// `_get_step_son`.
fn get_step_son(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level < len(&STEP_SON_LEVEL) {
        level_inlaw(&STEP_SON_LEVEL, level, inlaw)
    } else if level - 1 < len(&LEVEL_NAME_MALE_A) {
        Ok(format!(
            "{} nietastro{inlaw}",
            item(&LEVEL_NAME_MALE_A, level - 1)?
        ))
    } else {
        Ok(format!("{}-ésimo nietastro{inlaw}", level - 1))
    }
}

/// `_get_son`.
fn get_son(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if !step.is_empty() {
        return get_step_son(level, inlaw);
    }
    if !inlaw.is_empty() && level == 1 {
        return Ok("yerno".to_owned());
    }
    if level < len(&SON_LEVEL) {
        level_inlaw(&SON_LEVEL, level, inlaw)
    } else if level - 1 < len(&LEVEL_NAME_MALE_A) {
        Ok(format!(
            "{} nieto{inlaw}",
            item(&LEVEL_NAME_MALE_A, level - 1)?
        ))
    } else {
        Ok(format!("{}-ésimo nieto{inlaw}", level - 1))
    }
}

/// `_get_step_mother`.
fn get_step_mother(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level < len(&STEP_MOTHER_LEVEL) {
        level_inlaw(&STEP_MOTHER_LEVEL, level, inlaw)
    } else if level - 1 < len(&LEVEL_NAME_FEMALE) {
        Ok(format!(
            "{} abuelastra{inlaw}",
            item(&LEVEL_NAME_FEMALE, level - 1)?
        ))
    } else {
        Ok(format!("{}-ésima abuelastra{inlaw}", level - 1))
    }
}

/// `_get_mother`.
fn get_mother(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if !step.is_empty() {
        return get_step_mother(level, inlaw);
    }
    if !inlaw.is_empty() && level == 1 {
        return Ok("suegra".to_owned());
    }
    if level < len(&MOTHER_LEVEL) {
        level_inlaw(&MOTHER_LEVEL, level, inlaw)
    } else if level - 1 < len(&LEVEL_NAME_FEMALE) {
        Ok(format!(
            "{} abuela{inlaw}",
            item(&LEVEL_NAME_FEMALE, level - 1)?
        ))
    } else {
        Ok(format!("{}-ésima abuela{inlaw}", level - 1))
    }
}

/// `_get_step_daughter`.
fn get_step_daughter(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level < len(&STEP_DAUGHTER_LEVEL) {
        level_inlaw(&STEP_DAUGHTER_LEVEL, level, inlaw)
    } else if level - 1 < len(&LEVEL_NAME_FEMALE) {
        Ok(format!(
            "{} nietastra{inlaw}",
            item(&LEVEL_NAME_FEMALE, level - 1)?
        ))
    } else {
        Ok(format!("{}-ésima nietastra{inlaw}", level - 1))
    }
}

/// `_get_daughter`.
fn get_daughter(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if !step.is_empty() {
        return get_step_daughter(level, inlaw);
    }
    if !inlaw.is_empty() && level == 1 {
        return Ok("nuera".to_owned());
    }
    if level < len(&DAUGHTER_LEVEL) {
        level_inlaw(&DAUGHTER_LEVEL, level, inlaw)
    } else if level - 1 < len(&LEVEL_NAME_FEMALE) {
        Ok(format!(
            "{} nieta{inlaw}",
            item(&LEVEL_NAME_FEMALE, level - 1)?
        ))
    } else {
        Ok(format!("{}-ésima nieta{inlaw}", level - 1))
    }
}

/// `_get_parent_unknown`.
fn get_parent_unknown(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    Ok(format!(
        "{} o {}",
        get_father(level, step, inlaw)?,
        get_mother(level, step, inlaw)?
    ))
}

/// `_get_child_unknown`.
fn get_child_unknown(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    Ok(format!(
        "{} o {}",
        get_son(level, step, inlaw)?,
        get_daughter(level, step, inlaw)?
    ))
}

/// `_get_step_aunt`.
fn get_step_aunt(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level < len(&STEP_SISTER_LEVEL) {
        level_inlaw(&STEP_SISTER_LEVEL, level, inlaw)
    } else if level - 2 < len(&LEVEL_NAME_FEMALE) {
        Ok(format!(
            "{} tía abuelastra{inlaw}",
            item(&LEVEL_NAME_FEMALE, level - 2)?
        ))
    } else {
        Ok(format!("{}-ésima tia abuelastra{inlaw}", level - 2))
    }
}

/// `_get_aunt`.
fn get_aunt(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if !step.is_empty() {
        return get_step_aunt(level, inlaw);
    }
    if !inlaw.is_empty() && level == 1 {
        return Ok("cuñada".to_owned());
    }
    if level < len(&SISTER_LEVEL) {
        level_inlaw(&SISTER_LEVEL, level, inlaw)
    } else if level - 2 < len(&LEVEL_NAME_FEMALE) {
        Ok(format!(
            "{} tía abuela{inlaw}",
            item(&LEVEL_NAME_FEMALE, level - 2)?
        ))
    } else {
        Ok(format!("{}-ésima tía abuela{inlaw}", level - 2))
    }
}

/// `_get_distant_aunt`.
fn get_distant_aunt(level: i64, step: &str) -> Result<String, Raise> {
    let base = if step.is_empty() { "tía" } else { "tiastra" };
    if level < len(&LEVEL_NAME_FEMALE) {
        Ok(format!("{base} {}", item(&LEVEL_NAME_FEMALE, level)?))
    } else {
        Ok(format!("{base} {level}-ésima"))
    }
}

/// `_get_step_uncle`.
fn get_step_uncle(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level < len(&STEP_BROTHER_LEVEL) {
        level_inlaw(&STEP_BROTHER_LEVEL, level, inlaw)
    } else if level - 2 < len(&LEVEL_NAME_MALE_A) {
        Ok(format!(
            "{} tío abuelastro{inlaw}",
            item(&LEVEL_NAME_MALE_A, level - 2)?
        ))
    } else {
        Ok(format!("{}-ésimo tío abuelastro{inlaw}", level - 2))
    }
}

/// `_get_uncle`.
fn get_uncle(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if !step.is_empty() {
        return get_step_uncle(level, inlaw);
    }
    if !inlaw.is_empty() && level == 1 {
        return Ok("cuñado".to_owned());
    }
    if level < len(&BROTHER_LEVEL) {
        level_inlaw(&BROTHER_LEVEL, level, inlaw)
    } else if level - 2 < len(&LEVEL_NAME_MALE_A) {
        Ok(format!(
            "{} tío abuelo{inlaw}",
            item(&LEVEL_NAME_MALE_A, level - 2)?
        ))
    } else {
        Ok(format!("{}-ésimo tío abuelo{inlaw}", level - 2))
    }
}

/// `_get_distant_uncle`.
fn get_distant_uncle(level: i64, step: &str) -> Result<String, Raise> {
    let base = if step.is_empty() { "tío" } else { "tiastro" };
    if level < len(&LEVEL_NAME_MALE) {
        Ok(format!("{base} {}", item(&LEVEL_NAME_MALE, level)?))
    } else {
        Ok(format!("{base} {level}-ésimo"))
    }
}

/// `_get_step_nephew`.
fn get_step_nephew(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level < len(&STEP_NEPHEW_LEVEL) {
        level_inlaw(&STEP_NEPHEW_LEVEL, level, inlaw)
    } else if level - 1 < len(&LEVEL_NAME_MALE_A) {
        Ok(format!(
            "{} tío sobrinastro{inlaw}",
            item(&LEVEL_NAME_MALE_A, level - 1)?
        ))
    } else {
        Ok(format!("{}-ésimo tío sobrinastro{inlaw}", level - 1))
    }
}

/// `_get_nephew`.
fn get_nephew(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if !step.is_empty() {
        return get_step_nephew(level, inlaw);
    }
    if level < len(&NEPHEW_LEVEL) {
        level_inlaw(&NEPHEW_LEVEL, level, inlaw)
    } else if level - 1 < len(&LEVEL_NAME_MALE_A) {
        Ok(format!(
            "{} sobrino nieto{inlaw}",
            item(&LEVEL_NAME_MALE_A, level - 1)?
        ))
    } else {
        Ok(format!("{}-ésimo sobrino nieto{inlaw}", level - 1))
    }
}

/// `_get_distant_nephew`.
fn get_distant_nephew(level: i64, step: &str) -> Result<String, Raise> {
    let base = if step.is_empty() {
        "sobrino"
    } else {
        "sobrinastro"
    };
    if level < len(&LEVEL_NAME_MALE) {
        Ok(format!("{base} {}", item(&LEVEL_NAME_MALE, level)?))
    } else {
        Ok(format!("{base} {level}-ésimo"))
    }
}

/// `_get_step_niece`.
fn get_step_niece(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level < len(&STEP_NIECE_LEVEL) {
        level_inlaw(&STEP_NIECE_LEVEL, level, inlaw)
    } else if level - 1 < len(&LEVEL_NAME_FEMALE) {
        Ok(format!(
            "{} tía sobrinastra{inlaw}",
            item(&LEVEL_NAME_FEMALE, level - 1)?
        ))
    } else {
        Ok(format!("{}-ésima tía sobrinastra{inlaw}", level - 1))
    }
}

/// `_get_niece`.
fn get_niece(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if !step.is_empty() {
        return get_step_niece(level, inlaw);
    }
    if level < len(&NIECE_LEVEL) {
        level_inlaw(&NIECE_LEVEL, level, inlaw)
    } else if level - 1 < len(&LEVEL_NAME_FEMALE) {
        Ok(format!(
            "{} sobrina nieta{inlaw}",
            item(&LEVEL_NAME_FEMALE, level - 1)?
        ))
    } else {
        Ok(format!("{}-ésima sobrina nieta{inlaw}", level - 1))
    }
}

/// `_get_distant_niece`.
fn get_distant_niece(level: i64, step: &str) -> Result<String, Raise> {
    let base = if step.is_empty() {
        "sobrina"
    } else {
        "sobrinastra"
    };
    if level < len(&LEVEL_NAME_FEMALE) {
        Ok(format!("{base} {}", item(&LEVEL_NAME_FEMALE, level)?))
    } else {
        Ok(format!("{base} {level}-ésima"))
    }
}

/// `_get_male_cousin`.
fn get_male_cousin(
    level: i64,
    removed: i64,
    lower: bool,
    step: &str,
    inlaw: &str,
    gender_c: Gender,
) -> Result<String, Raise> {
    let prim = if step.is_empty() {
        "primo"
    } else {
        "primastro"
    };
    if removed == 0 {
        if level == 1 {
            Ok(format!("{prim} hermano{inlaw}"))
        } else if level < len(&LEVEL_NAME_MALE) {
            Ok(format!("{prim} {}{inlaw}", item(&LEVEL_NAME_MALE, level)?))
        } else {
            Ok(format!("{prim} {level}-ésimo{inlaw}"))
        }
    } else if removed > 0 && lower {
        let son = get_son(removed, step, inlaw)?;
        if gender_c == FEMALE {
            Ok(format!(
                "{son} de una {}",
                get_female_cousin(level, 0, lower, step, inlaw, gender_c)?
            ))
        } else {
            Ok(format!(
                "{son} de un {}",
                get_male_cousin(level, 0, lower, step, inlaw, gender_c)?
            ))
        }
    } else if removed > 0 && !lower {
        let cousin = get_male_cousin(level, 0, lower, step, inlaw, gender_c)?;
        if gender_c == FEMALE {
            Ok(format!(
                "{cousin} de una {}",
                get_mother(removed, step, inlaw)?
            ))
        } else {
            Ok(format!(
                "{cousin} de un {}",
                get_father(removed, step, inlaw)?
            ))
        }
    } else {
        Ok(format!(
            "{} {step}cousin{inlaw} ({removed}-{})",
            item(&LEVEL_NAME_MALE, level)?,
            i64::from(lower)
        ))
    }
}

/// `_get_female_cousin`.
fn get_female_cousin(
    level: i64,
    removed: i64,
    lower: bool,
    step: &str,
    inlaw: &str,
    gender_c: Gender,
) -> Result<String, Raise> {
    let prim = if step.is_empty() {
        "prima"
    } else {
        "primastra"
    };
    if removed == 0 {
        if level == 1 {
            Ok(format!("{prim} hermana{inlaw}"))
        } else if level < len(&LEVEL_NAME_MALE) {
            Ok(format!(
                "{prim} {}{inlaw}",
                item(&LEVEL_NAME_FEMALE, level)?
            ))
        } else {
            Ok(format!("{prim} {level}-ésima{inlaw}"))
        }
    } else if removed > 0 && lower {
        let daughter = get_daughter(removed, step, inlaw)?;
        if gender_c == FEMALE {
            Ok(format!(
                "{daughter} de una {}",
                get_female_cousin(level, 0, lower, step, inlaw, gender_c)?
            ))
        } else {
            Ok(format!(
                "{daughter} de un {}",
                get_male_cousin(level, 0, lower, step, inlaw, gender_c)?
            ))
        }
    } else if removed > 0 && !lower {
        let cousin = get_female_cousin(level, 0, lower, step, inlaw, gender_c)?;
        if gender_c == FEMALE {
            Ok(format!(
                "{cousin} de una {}",
                get_mother(removed, step, inlaw)?
            ))
        } else {
            Ok(format!(
                "{cousin} de un {}",
                get_father(removed, step, inlaw)?
            ))
        }
    } else {
        Ok(format!(
            "{} {step}prima{inlaw} ({removed}-{})",
            item(&LEVEL_NAME_FEMALE, level)?,
            i64::from(lower)
        ))
    }
}

/// `_get_sibling`.
fn get_sibling(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    Ok(format!(
        "{} o {}",
        get_uncle(level, step, inlaw)?,
        get_aunt(level, step, inlaw)?
    ))
}

/// The gender of the ancestor named by `reltocommon[index]`: `"f"` a father, `"m"` a mother.
fn gender_c(reltocommon: &str, index: i64) -> Result<Gender, Raise> {
    Ok(match char_at(reltocommon, index)? {
        'f' => MALE,
        'm' => FEMALE,
        _ => UNKNOWN,
    })
}

/// `get_plural_relationship_string`.
fn plural(ga: i64, gb: i64, in_law_b: bool) -> Result<String, Raise> {
    let plural_len = len(&LEVEL_NAME_PLURAL);
    let mut rel_str = "parientes lejanos".to_owned();
    if ga == 0 {
        rel_str = if gb < len(&CHILDREN_LEVEL) {
            item(&CHILDREN_LEVEL, gb)?.to_owned()
        } else if gb - 1 < plural_len {
            format!("{} nietos", item(&LEVEL_NAME_PLURAL, gb - 1)?)
        } else {
            format!("{}-ésimos nietos", gb - 1)
        };
    } else if gb == 0 {
        rel_str = if ga < len(&PARENTS_LEVEL) {
            item(&PARENTS_LEVEL, ga)?.to_owned()
        } else if ga - 1 < plural_len {
            format!("{} abuelos", item(&LEVEL_NAME_PLURAL, ga - 1)?)
        } else {
            format!("{}-ésimos abuelos", ga - 1)
        };
    } else if gb == 1 {
        rel_str = if ga < len(&SIBLINGS_LEVEL) {
            item(&SIBLINGS_LEVEL, ga)?.to_owned()
        } else if ga - 1 < plural_len {
            format!("{} tíos abuelos", item(&LEVEL_NAME_PLURAL, ga - 1)?)
        } else {
            format!("{}-ésimos tíos abuelos", ga - 1)
        };
    } else if ga == 1 {
        rel_str = if gb < len(&NEPHEWS_NIECES_LEVEL) {
            item(&NEPHEWS_NIECES_LEVEL, gb)?.to_owned()
        } else if gb - 1 < plural_len {
            format!("{} sobrinos nietos", item(&LEVEL_NAME_PLURAL, gb - 1)?)
        } else {
            format!("{}-ésimos sobrinos nietos", gb - 1)
        };
    } else if ga > 1 && ga == gb {
        rel_str = if ga == 2 {
            "primos hermanos".to_owned()
        } else if ga - 1 < plural_len {
            format!("primos {}", item(&LEVEL_NAME_PLURAL, ga - 1)?)
        } else {
            format!("primos {}-ésimos", ga - 1)
        };
    } else if ga == gb + 1 {
        rel_str = if gb < plural_len {
            format!("tíos {}", item(&LEVEL_NAME_PLURAL, gb)?)
        } else {
            format!("tíos {gb}-ésimos")
        };
    } else if ga + 1 == gb {
        rel_str = if gb - 1 < plural_len {
            format!("sobrinos {}", item(&LEVEL_NAME_PLURAL, gb - 1)?)
        } else {
            format!("sobrinos {}-ésimos", gb - 1)
        };
    } else if (ga > 1 && ga > gb) || (gb > 1 && gb > ga) {
        rel_str = format!("{} de los {}", plural(0, gb, false)?, plural(ga, 0, false)?);
    }
    if in_law_b {
        rel_str = format!("cónyuges de los {rel_str}");
    }
    Ok(rel_str)
}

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
        plural(ga, gb, in_law_b)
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
        let step = if only_birth { "" } else { STEP };
        let inlaw = if in_law_a || in_law_b {
            if gender_b == FEMALE {
                " política"
            } else {
                " político"
            }
        } else {
            ""
        };
        let mut rel_str = format!("{step}pariente{inlaw} lejano");
        if ga == 0 {
            rel_str = if gb == 0 {
                "la misma persona".to_owned()
            } else if gender_b == MALE {
                get_son(gb, step, inlaw)?
            } else if gender_b == FEMALE {
                get_daughter(gb, step, inlaw)?
            } else {
                get_child_unknown(gb, step, inlaw)?
            };
        } else if gb == 0 {
            rel_str = if gender_b == MALE {
                get_father(ga, step, inlaw)?
            } else if gender_b == FEMALE {
                get_mother(ga, step, inlaw)?
            } else {
                get_parent_unknown(ga, step, inlaw)?
            };
        } else if gb == 1 {
            rel_str = if gender_b == MALE {
                get_uncle(ga, step, inlaw)?
            } else if gender_b == FEMALE {
                get_aunt(ga, step, inlaw)?
            } else {
                get_sibling(ga, step, inlaw)?
            };
        } else if ga == 1 {
            rel_str = if gender_b == MALE {
                get_nephew(gb - 1, step, inlaw)?
            } else if gender_b == FEMALE {
                get_niece(gb - 1, step, inlaw)?
            } else {
                format!(
                    "{} o {}",
                    get_nephew(gb - 1, step, inlaw)?,
                    get_niece(gb - 1, step, inlaw)?
                )
            };
        } else if ga == gb {
            rel_str = if gender_b == MALE {
                get_male_cousin(ga - 1, 0, false, step, inlaw, UNKNOWN)?
            } else if gender_b == FEMALE {
                get_female_cousin(ga - 1, 0, false, step, inlaw, UNKNOWN)?
            } else {
                format!(
                    "{} o {}",
                    get_male_cousin(ga - 1, 0, false, step, inlaw, UNKNOWN)?,
                    get_female_cousin(ga - 1, 0, false, step, inlaw, UNKNOWN)?
                )
            };
        } else if ga == gb + 1 {
            rel_str = if gender_b == MALE {
                get_distant_uncle(gb, step)?
            } else if gender_b == FEMALE {
                get_distant_aunt(gb, step)?
            } else {
                format!(
                    "{} o {}",
                    get_distant_uncle(gb, step)?,
                    get_distant_aunt(gb, step)?
                )
            };
        } else if ga + 1 == gb {
            rel_str = if gender_b == MALE {
                get_distant_nephew(gb - 1, step)?
            } else if gender_b == FEMALE {
                get_distant_niece(gb - 1, step)?
            } else {
                format!(
                    "{} o {}",
                    get_distant_nephew(gb - 1, step)?,
                    get_distant_niece(gb - 1, step)?
                )
            };
        } else if ga > gb {
            let gender_c = gender_c(reltocommon_a, ga - gb - 1)?;
            rel_str = if gender_b == MALE {
                get_male_cousin(gb - 1, ga - gb, false, step, inlaw, gender_c)?
            } else if gender_b == FEMALE {
                get_female_cousin(gb - 1, ga - gb, false, step, inlaw, gender_c)?
            } else {
                format!(
                    "{} o {}",
                    get_male_cousin(gb - 1, ga - gb, false, step, inlaw, UNKNOWN)?,
                    get_female_cousin(gb - 1, ga - gb, false, step, inlaw, UNKNOWN)?
                )
            };
        } else if gb > ga {
            let gender_c = gender_c(reltocommon_b, gb - ga - 1)?;
            rel_str = if gender_b == MALE {
                get_male_cousin(ga - 1, gb - ga, true, step, inlaw, gender_c)?
            } else if gender_b == FEMALE {
                get_female_cousin(ga - 1, gb - ga, true, step, inlaw, gender_c)?
            } else {
                format!(
                    "{} o {}",
                    get_male_cousin(ga - 1, gb - ga, true, step, inlaw, UNKNOWN)?,
                    get_female_cousin(ga - 1, gb - ga, true, step, inlaw, UNKNOWN)?
                )
            };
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
        let mut rel_str = String::new();
        if gender_b != FEMALE {
            if sib_type == NORM_SIB || sib_type == UNKNOWN_SIB {
                rel_str = "hermano".to_owned();
            } else if sib_type == HALF_SIB_MOTHER || sib_type == HALF_SIB_FATHER {
                rel_str = "medio hermano".to_owned();
            } else if sib_type == STEP_SIB {
                rel_str = "hermanastro".to_owned();
            }
            if in_law_a || in_law_b {
                rel_str.push_str(" político");
            }
        }
        if gender_b == UNKNOWN {
            rel_str.push_str(" o ");
        }
        if gender_b != MALE {
            if sib_type == NORM_SIB || sib_type == UNKNOWN_SIB {
                rel_str.push_str("hermana");
            } else if sib_type == HALF_SIB_MOTHER || sib_type == HALF_SIB_FATHER {
                rel_str.push_str("medio hermana");
            } else if sib_type == STEP_SIB {
                rel_str.push_str("hermanastra");
            }
            if in_law_a || in_law_b {
                rel_str.push_str(" política");
            }
        }
        Ok(rel_str)
    }
}

/// `_level_name_male`.
const LEVEL_NAME_MALE: [&str; 21] = [
    "",
    "primero",
    "segundo",
    "tercero",
    "cuarto",
    "quinto",
    "sexto",
    "séptimo",
    "octavo",
    "noveno",
    "décimo",
    "undécimo",
    "duodécimo",
    "decimotercero",
    "decimocuarto",
    "decimoquinto",
    "decimosexto",
    "decimoséptimo",
    "decimoctavo",
    "decimonono",
    "vigésimo",
];

/// `_level_name_male_a`.
const LEVEL_NAME_MALE_A: [&str; 21] = [
    "",
    "primer",
    "segundo",
    "tercer",
    "cuarto",
    "quinto",
    "sexto",
    "séptimo",
    "octavo",
    "noveno",
    "décimo",
    "undécimo",
    "duodécimo",
    "decimotercer",
    "decimocuarto",
    "decimoquinto",
    "decimosexto",
    "decimoséptimo",
    "decimoctavo",
    "decimonono",
    "vigésimo",
];

/// `_level_name_female`.
const LEVEL_NAME_FEMALE: [&str; 21] = [
    "",
    "primera",
    "segunda",
    "tercera",
    "cuarta",
    "quinta",
    "sexta",
    "séptima",
    "octava",
    "novena",
    "décima",
    "undécima",
    "duodécima",
    "decimotercera",
    "decimocuarta",
    "decimoquinta",
    "decimosexta",
    "decimoséptima",
    "decimoctava",
    "decimonona",
    "vigésima",
];

/// `_level_name_plural`.
const LEVEL_NAME_PLURAL: [&str; 21] = [
    "",
    "primeros",
    "segundos",
    "terceros",
    "cuartos",
    "quintos",
    "sextos",
    "séptimos",
    "octavos",
    "novenos",
    "décimos",
    "undécimos",
    "duodécimos",
    "decimoterceros",
    "decimocuartos",
    "decimoquintos",
    "decimosextos",
    "decimoséptimos",
    "decimoctavos",
    "decimononos",
    "vigésimos",
];

/// `_parents_level`.
const PARENTS_LEVEL: [&str; 6] = [
    "",
    "padres",
    "abuelos",
    "bisabuelos",
    "tatarabuelos",
    "trastatarabuelos",
];

/// `_father_level`.
const FATHER_LEVEL: [&str; 6] = [
    "",
    "padre%(inlaw)s",
    "abuelo%(inlaw)s",
    "bisabuelo%(inlaw)s",
    "tatarabuelo%(inlaw)s",
    "trastatarabuelo%(inlaw)s",
];

/// `_mother_level`.
const MOTHER_LEVEL: [&str; 6] = [
    "",
    "madre%(inlaw)s",
    "abuela%(inlaw)s",
    "bisabuela%(inlaw)s",
    "tatarabuela%(inlaw)s",
    "trastatarabuela%(inlaw)s",
];

/// `_step_father_level`.
const STEP_FATHER_LEVEL: [&str; 3] = ["", "padrastro%(inlaw)s", "abuelastro%(inlaw)s"];

/// `_step_mother_level`.
const STEP_MOTHER_LEVEL: [&str; 3] = ["", "madrastra%(inlaw)s", "abuelastra%(inlaw)s"];

/// `_son_level`.
const SON_LEVEL: [&str; 7] = [
    "",
    "hijo%(inlaw)s",
    "nieto%(inlaw)s",
    "bisnieto%(inlaw)s",
    "tataranieto%(inlaw)s",
    "chozno%(inlaw)s",
    "bichozno%(inlaw)s",
];

/// `_step_son_level`.
const STEP_SON_LEVEL: [&str; 3] = ["", "hijastro%(inlaw)s", "nietastro%(inlaw)s"];

/// `_daughter_level`.
const DAUGHTER_LEVEL: [&str; 7] = [
    "",
    "hija%(inlaw)s",
    "nieta%(inlaw)s",
    "bisnieta%(inlaw)s",
    "tataranieta%(inlaw)s",
    "chozna%(inlaw)s",
    "bichozna%(inlaw)s",
];

/// `_step_daughter_level`.
const STEP_DAUGHTER_LEVEL: [&str; 3] = ["", "hijastra%(inlaw)s", "nietastra%(inlaw)s"];

/// `_sister_level`.
const SISTER_LEVEL: [&str; 6] = [
    "",
    "hermana%(inlaw)s",
    "tía%(inlaw)s",
    "tía abuela%(inlaw)s",
    "tía bisabuela%(inlaw)s",
    "tía tatarabuela%(inlaw)s",
];

/// `_step_sister_level`.
const STEP_SISTER_LEVEL: [&str; 4] = [
    "",
    "hermanastra%(inlaw)s",
    "tiastra%(inlaw)s",
    "tía abuelastra%(inlaw)s",
];

/// `_brother_level`.
const BROTHER_LEVEL: [&str; 6] = [
    "",
    "hermano%(inlaw)s",
    "tío%(inlaw)s",
    "tío abuelo%(inlaw)s",
    "tío bisabuelo%(inlaw)s",
    "tío tatarabuelo%(inlaw)s",
];

/// `_step_brother_level`.
const STEP_BROTHER_LEVEL: [&str; 4] = [
    "",
    "hermanastro%(inlaw)s",
    "tiastro%(inlaw)s",
    "tío abuelastro%(inlaw)s",
];

/// `_nephew_level`.
const NEPHEW_LEVEL: [&str; 7] = [
    "",
    "sobrino%(inlaw)s",
    "sobrino nieto%(inlaw)s",
    "sobrino bisnieto%(inlaw)s",
    "sobrino tataranieto%(inlaw)s",
    "sobrino chozno%(inlaw)s",
    "sobrino bichozno%(inlaw)s",
];

/// `_step_nephew_level`.
const STEP_NEPHEW_LEVEL: [&str; 3] = ["", "sobrinastro%(inlaw)s", "sobrino nietastro%(inlaw)s"];

/// `_niece_level`.
const NIECE_LEVEL: [&str; 7] = [
    "",
    "sobrina%(inlaw)s",
    "sobrina nieta%(inlaw)s",
    "sobrina bisnieta%(inlaw)s",
    "sobrina tataranieta%(inlaw)s",
    "sobrina chozna%(inlaw)s",
    "sobrina bichozna%(inlaw)s",
];

/// `_step_niece_level`.
const STEP_NIECE_LEVEL: [&str; 3] = ["", "sobrinastra%(inlaw)s", "sobrina nietastra%(inlaw)s"];

/// `_children_level`.
const CHILDREN_LEVEL: [&str; 7] = [
    "",
    "hijos",
    "nietos",
    "bisnietos",
    "tataranietos",
    "choznos",
    "bichoznos",
];

/// `_siblings_level`.
const SIBLINGS_LEVEL: [&str; 7] = [
    "",
    "hermanos/as",
    "tíos/tías",
    "tíos abuelos/tías abuelas",
    "tíos bisabuelos/tías bisabuelas",
    "tíos tatarabuelos/tías tatarabuelas",
    "tíos trastatarabuelos/tías trastatarabuelas",
];

/// `_nephews_nieces_level`.
const NEPHEWS_NIECES_LEVEL: [&str; 8] = [
    "",
    "hermanos/as",
    "sobrinos/as",
    "sobrinos nietos/sobrinas nietas",
    "sobrinos bisnietos/sobrinas bisnietas",
    "sobrinos tataranietos/sobrinas tataranietas",
    "sobrinos choznos/sobrinas choznas",
    "sobrinos bichoznos/sobrinas bichoznas",
];
