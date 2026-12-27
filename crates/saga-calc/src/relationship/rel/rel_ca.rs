//! Port of gramps/plugins/rel/rel_ca.py
//!
//! The Catalan relationship calculator: module-level `_get_*` helpers that pick a table by gender and by step ("el padrastre", "la madrastra", …), " polític" as the in-law marker, which the helpers inflect to " política" or " polítics", and the plural strings of the kinship report from tables starting "Els". The partner strings are the base class's.
//!
//! `self.STEP` is the base class's English `"step"`, as in Gramps: only its non-emptiness matters here. A table entry is filled with Python's `entry % inlaw`; the empty entry 0 of a table makes that raise `TypeError`, which no caller reaches.
//!
//! The distant uncle, aunt, nephew and niece helpers pick a table `taula` that they never read; the port leaves it out.
//!
//! Not ported: the `__main__` test code.

use crate::relationship::{
    FEMALE, HALF_SIB_FATHER, HALF_SIB_MOTHER, Language, MALE, NORM_SIB, Raise, STEP, STEP_SIB,
    UNKNOWN, UNKNOWN_SIB,
};
use saga_model::person::Gender;

/// `RelationshipCalculator`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RelationshipCalculator;

/// `RelationshipCalculator.INLAW`.
const INLAW: &str = " polític";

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

/// Python's `len()` of a table.
fn len(table: &[&str]) -> i64 {
    table.len() as i64
}

/// `taula[level] % inlaw`: an entry without `%s` raises `TypeError`, as Python does.
fn entry(taula: &[&str], level: i64, inlaw: &str) -> Result<String, Raise> {
    let template = item(taula, level)?;
    if template.contains("%s") {
        Ok(template.replacen("%s", inlaw, 1))
    } else {
        Err(Raise("TypeError"))
    }
}

/// `inlaw + suffix` if `inlaw` is not empty: "polític" to "política" or "polítics".
fn inflect(inlaw: &str, suffix: &str) -> String {
    if inlaw.is_empty() {
        String::new()
    } else {
        format!("{inlaw}{suffix}")
    }
}

/// `_get_cosi`.
fn get_cosi(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let nom = if step.is_empty() {
        "cosí"
    } else {
        "cosinastre"
    };
    if level == 1 {
        Ok(format!("el {nom} germà{inlaw}"))
    } else if level < len(&LEVEL_NAME) {
        Ok(format!("el {nom} {}{inlaw}", item(&LEVEL_NAME, level)?))
    } else {
        Ok(format!("el {nom} {level}è{inlaw}"))
    }
}

/// `_get_cosina`.
fn get_cosina(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "a");
    let nom = if step.is_empty() {
        "cosina"
    } else {
        "cosinastra"
    };
    if level == 1 {
        Ok(format!("la {nom} germana{inlaw}"))
    } else if level < len(&LEVEL_NAME) {
        Ok(format!("la {nom} {}{inlaw}", item(&LEVEL_NAME_F, level)?))
    } else {
        Ok(format!("la {nom} {level}ena{inlaw}"))
    }
}

/// `_get_cosi_unknown`.
fn get_cosi_unknown(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "s");
    let nom = if step.is_empty() {
        "cosins"
    } else {
        "cosinastres"
    };
    if level == 1 {
        Ok(format!("un dels {nom} germans{inlaw}"))
    } else if level < len(&LEVEL_NAME) {
        Ok(format!(
            "un dels {nom} {}{inlaw}",
            item(&LEVEL_NAME_P, level)?
        ))
    } else {
        Ok(format!("un dels {nom} {level}ens{inlaw}"))
    }
}

/// `_get_father`.
fn get_father(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let (taula, nom): (&[&str], &str) = if step.is_empty() {
        (&FATHER_LEVEL, "avi")
    } else {
        (&FATHER_LEVEL_STP, "aviastre")
    };
    if level < len(taula) {
        entry(taula, level, inlaw)
    } else if level <= len(&LEVEL_NAME) {
        Ok(format!("l'{nom} {}{inlaw}", item(&LEVEL_NAME, level - 1)?))
    } else {
        Ok(format!("l'{nom} {}è{inlaw}", level - 1))
    }
}

/// `_get_mother`.
fn get_mother(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "a");
    let (taula, nom): (&[&str], &str) = if step.is_empty() {
        (&MOTHER_LEVEL, "àvia")
    } else {
        (&MOTHER_LEVEL_STP, "aviastra")
    };
    if level < len(taula) {
        entry(taula, level, &inlaw)
    } else if level <= len(&LEVEL_NAME_F) {
        Ok(format!(
            "l'{nom} {}{inlaw}",
            item(&LEVEL_NAME_F, level - 1)?
        ))
    } else {
        Ok(format!("l'àvia {}ena{inlaw}", level - 1))
    }
}

/// `_get_parent_unknown`.
fn get_parent_unknown(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "s");
    let (taula, nom): (&[&str], &str) = if step.is_empty() {
        (&FATHER_LEVEL_UNK, "avis")
    } else {
        (&FATHER_LEVEL_STPUNK, "aviastres")
    };
    if level < len(taula) {
        entry(taula, level, &inlaw)
    } else if level <= len(&LEVEL_NAME_P) {
        Ok(format!(
            "un dels {nom} {}{inlaw}",
            item(&LEVEL_NAME_P, level - 1)?
        ))
    } else {
        Ok(format!("un dels {nom} {}ens{inlaw}", level - 1))
    }
}

/// `_get_son`.
fn get_son(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let (taula, nom): (&[&str], &str) = if step.is_empty() {
        (&SON_LEVEL, "nét")
    } else {
        (&SON_LEVEL_STP, "netastre")
    };
    if level < len(taula) {
        entry(taula, level, inlaw)
    } else if level <= len(&LEVEL_NAME) {
        Ok(format!("el {nom} {}{inlaw}", item(&LEVEL_NAME, level - 1)?))
    } else {
        Ok(format!("el {nom} {}è{inlaw}", level - 1))
    }
}

/// `_get_sons`.
fn get_sons(level: i64, inlaw: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "s");
    if !inlaw.is_empty() && level == 1 {
        Ok("els gendres i les joves".to_owned())
    } else if level < len(&CHILDREN_LEVEL) {
        Ok(format!("{}{inlaw}", item(&CHILDREN_LEVEL, level)?))
    } else if level < len(&LEVEL_NAME_P) - 1 {
        Ok(format!(
            "els néts{}{inlaw}",
            item(&LEVEL_NAME_P, level - 1)?
        ))
    } else {
        Ok(format!("els néts {}ens{inlaw}", level - 1))
    }
}

/// `_get_daughter`.
fn get_daughter(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let (taula, nom): (&[&str], &str) = if step.is_empty() {
        (&DAUGHTER_LEVEL, "néta")
    } else {
        (&DAUGHTER_LEVEL_STP, "netastra")
    };
    let inlaw = inflect(inlaw, "a");
    if level < len(taula) {
        entry(taula, level, &inlaw)
    } else if level <= len(&LEVEL_NAME_F) {
        Ok(format!(
            "la {nom} {}{inlaw}",
            item(&LEVEL_NAME_F, level - 1)?
        ))
    } else {
        Ok(format!("la {nom} {}ena{inlaw}", level - 1))
    }
}

/// `_get_child_unknown`.
fn get_child_unknown(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "s");
    let (taula, nom): (&[&str], &str) = if step.is_empty() {
        (&SON_LEVEL_UNK, "néts")
    } else {
        (&SON_LEVEL_STPUNK, "netastres")
    };
    if level < len(taula) {
        entry(taula, level, &inlaw)
    } else if level <= len(&LEVEL_NAME_P) {
        Ok(format!(
            "un dels {nom} {}{inlaw}",
            item(&LEVEL_NAME_P, level - 1)?
        ))
    } else {
        Ok(format!("un dels {nom} {}ens{inlaw}", level - 1))
    }
}

/// `_get_sibling_unknown`.
fn get_sibling_unknown(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "s");
    let (taula, nom): (&[&str], &str) = if step.is_empty() {
        (&BROTHER_LEVEL_UNK, "oncles")
    } else {
        (&BROTHER_LEVEL_STPUNK, "onclastres")
    };
    if level < len(taula) {
        entry(taula, level, &inlaw)
    } else if level <= len(&LEVEL_NAME_P) {
        Ok(format!(
            "un dels {nom} {}{inlaw}",
            item(&LEVEL_NAME_P, level - 1)?
        ))
    } else {
        Ok(format!("un dels {nom} {}ens{inlaw}", level - 1))
    }
}

/// `_get_uncle`.
fn get_uncle(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let (taula, nom): (&[&str], &str) = if step.is_empty() {
        (&BROTHER_LEVEL, "oncle")
    } else {
        (&BROTHER_LEVEL_STP, "onclastre")
    };
    if level < len(taula) {
        entry(taula, level, inlaw)
    } else if level <= len(&LEVEL_NAME) {
        Ok(format!("l'{nom} {}{inlaw}", item(&LEVEL_NAME, level - 1)?))
    } else {
        Ok(format!("l'{nom} {}è{inlaw}", level - 1))
    }
}

/// `_get_aunt`.
fn get_aunt(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let (taula, nom): (&[&str], &str) = if step.is_empty() {
        (&SISTER_LEVEL, "tia")
    } else {
        (&SISTER_LEVEL_STP, "tiastra")
    };
    let inlaw = inflect(inlaw, "a");
    if level < len(taula) {
        entry(taula, level, &inlaw)
    } else if level <= len(&LEVEL_NAME_F) {
        Ok(format!(
            "la {nom} {}{inlaw}",
            item(&LEVEL_NAME_F, level - 1)?
        ))
    } else {
        Ok(format!("la {nom} {}ena{inlaw}", level - 1))
    }
}

/// `_get_uncles`.
fn get_uncles(level: i64, inlaw: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "s");
    if !inlaw.is_empty() && level == 1 {
        Ok("els cunyats i les cunyades".to_owned())
    } else if level < len(&SIBLINGS_LEVEL) {
        Ok(format!("{}{inlaw}", item(&SIBLINGS_LEVEL, level)?))
    } else if level <= len(&LEVEL_NAME_P) {
        Ok(format!(
            "els oncles i les ties {}{inlaw}",
            item(&LEVEL_NAME_P, level - 1)?
        ))
    } else {
        Ok(format!("els oncles i les ties {}ens{inlaw}", level - 1))
    }
}

/// `_get_cosins`.
fn get_cosins(level: i64, inlaw: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "s");
    if level == 2 {
        Ok(format!("els cosins germans{inlaw}"))
    } else if level <= len(&LEVEL_NAME_P) {
        Ok(format!(
            "els cosins {}{inlaw}",
            item(&LEVEL_NAME_P, level - 1)?
        ))
    } else {
        Ok(format!("els cosins {}ens{inlaw}", level - 1))
    }
}

/// `_get_nephew`.
fn get_nephew(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let (taula, nom): (&[&str], &str) = if step.is_empty() {
        (&NEPHEW_LEVEL, "nebot")
    } else {
        (&NEPHEW_LEVEL_STP, "nebodastre")
    };
    if level < len(taula) {
        entry(taula, level, inlaw)
    } else if level < len(&LEVEL_NAME) {
        Ok(format!("el {nom} {}{inlaw}", item(&LEVEL_NAME, level)?))
    } else {
        Ok(format!("el {nom} {level}è{inlaw}"))
    }
}

/// `_get_nephew_unk`.
fn get_nephew_unk(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "s");
    let (taula, nom): (&[&str], &str) = if step.is_empty() {
        (&NEPHEW_LEVEL_UNK, "nebots")
    } else {
        (&NEPHEW_LEVEL_STPUNK, "nebodastres")
    };
    if level < len(taula) {
        entry(taula, level, &inlaw)
    } else if level < len(&LEVEL_NAME) {
        Ok(format!(
            "un dels {nom} {}{inlaw}",
            item(&LEVEL_NAME_P, level)?
        ))
    } else {
        Ok(format!("un dels {nom} {level}ens{inlaw}"))
    }
}

/// `_get_niece`.
fn get_niece(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "a");
    let (taula, nom): (&[&str], &str) = if step.is_empty() {
        (&NIECE_LEVEL, "neboda")
    } else {
        (&NIECE_LEVEL_STP, "nebodastra")
    };
    if level < len(taula) {
        entry(taula, level, &inlaw)
    } else if level < len(&LEVEL_NAME_F) {
        Ok(format!("la {nom} {}{inlaw}", item(&LEVEL_NAME_F, level)?))
    } else {
        Ok(format!("la {nom} {level}ena{inlaw}"))
    }
}

/// `_get_nephews`.
fn get_nephews(level: i64, inlaw: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "s");
    if level <= len(&NEPHEWS_NIECES_LEVEL) {
        Ok(format!(
            "{}{inlaw}",
            item(&NEPHEWS_NIECES_LEVEL, level - 1)?
        ))
    } else if level <= len(&LEVEL_NAME_P) {
        Ok(format!(
            "els nebots i les nebodes {}{inlaw}",
            item(&LEVEL_NAME_P, level - 1)?
        ))
    } else {
        Ok(format!("els nebots i les nebodes {}ens{inlaw}", level - 1))
    }
}

/// `_get_distant_uncle`.
fn get_distant_uncle(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let nom = if step.is_empty() {
        "oncle"
    } else {
        "onclastre"
    };
    if level < len(&LEVEL_NAME) {
        Ok(format!("l'{nom} {}{inlaw}", item(&LEVEL_NAME, level)?))
    } else {
        Ok(format!("l'{nom} {level}è{inlaw}"))
    }
}

/// `_get_distant_aunt`.
fn get_distant_aunt(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let nom = if step.is_empty() { "tia" } else { "tiastra" };
    let inlaw = inflect(inlaw, "a");
    if level < len(&LEVEL_NAME_F) {
        Ok(format!("la {nom} {}{inlaw}", item(&LEVEL_NAME_F, level)?))
    } else {
        Ok(format!("la {nom} {level}ena{inlaw}"))
    }
}

/// `_get_distant_nephew`.
fn get_distant_nephew(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let nom = if step.is_empty() {
        "nebot"
    } else {
        "nebodastre"
    };
    if level < len(&LEVEL_NAME) {
        Ok(format!("el {nom} {}{inlaw}", item(&LEVEL_NAME, level)?))
    } else {
        Ok(format!("el {nom} {level}è{inlaw}"))
    }
}

/// `_get_distant_uncles`.
fn get_distant_uncles(level: i64, inlaw: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "s");
    if level < len(&LEVEL_NAME_P) {
        Ok(format!(
            "els oncles i les ties {}{inlaw}",
            item(&LEVEL_NAME_P, level)?
        ))
    } else {
        Ok(format!("els oncles i les ties {level}ens{inlaw}"))
    }
}

/// `_get_distant_niece`.
fn get_distant_niece(level: i64, inlaw: &str, step: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "a");
    let nom = if step.is_empty() {
        "neboda"
    } else {
        "nebodastra"
    };
    if level < len(&LEVEL_NAME_F) {
        Ok(format!("la {nom} {}{inlaw}", item(&LEVEL_NAME_F, level)?))
    } else {
        Ok(format!("la {nom} {level}ena{inlaw}"))
    }
}

/// `_get_distant_nephews`.
fn get_distant_nephews(level: i64, inlaw: &str) -> Result<String, Raise> {
    let inlaw = inflect(inlaw, "s");
    if level < len(&LEVEL_NAME_P) {
        Ok(format!(
            "els nebots i les nebodes {}{inlaw}",
            item(&LEVEL_NAME_P, level)?
        ))
    } else {
        Ok(format!("els nebots i les nebodes {level}ens{inlaw}"))
    }
}

/// The strings of a sibling, by gender of `b`: not in law, then in law.
fn sibling_by_gender(gender_b: Gender, inlaw: bool, plain: [&str; 3]) -> String {
    let words = if inlaw {
        ["el cunyat", "la cunyada", "el cunyat o la cunyada"]
    } else {
        plain
    };
    let i = if gender_b == MALE {
        0
    } else if gender_b == FEMALE {
        1
    } else {
        2
    };
    words[i].to_owned()
}

impl Language for RelationshipCalculator {
    fn get_plural_relationship_string(
        &self,
        ga: i64,
        gb: i64,
        _reltocommon_a: &str,
        _reltocommon_b: &str,
        _only_birth: bool,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let inlaw = if in_law_a || in_law_b { INLAW } else { "" };
        let mut rel_str = "parents llunyans".to_owned();
        if ga == 0 {
            rel_str = get_sons(gb, inlaw)?;
        } else if gb == 0 {
            rel_str = if ga < len(&PARENTS_LEVEL) {
                item(&PARENTS_LEVEL, ga)?.to_owned()
            } else if ga < len(&LEVEL_NAME_P) - 1 {
                format!("els avis {}", item(&LEVEL_NAME_P, ga - 1)?)
            } else {
                format!("els avis {}ens", ga - 1)
            };
        } else if gb == 1 {
            rel_str = get_uncles(ga, inlaw)?;
        } else if ga == 1 {
            rel_str = get_nephews(gb, inlaw)?;
        } else if ga > 1 {
            if ga == gb {
                rel_str = get_cosins(ga, inlaw)?;
            } else if ga > gb {
                rel_str = get_distant_uncles(gb, inlaw)?;
            } else if gb > ga {
                rel_str = get_distant_nephews(ga, inlaw)?;
            }
        } else {
            rel_str = "Error in get_plural_relationship_string()".to_owned();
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
        let has_step = !step.is_empty();
        let has_inlaw = !inlaw.is_empty();
        let mut rel_str = format!("un parent llunyà{inlaw}");
        if ga == 0 {
            rel_str = if gb == 0 {
                "la mateixa persona".to_owned()
            } else if gender_b == MALE {
                if has_inlaw && gb == 1 && !has_step {
                    "el gendre".to_owned()
                } else {
                    get_son(gb, inlaw, step)?
                }
            } else if gender_b == FEMALE {
                if has_inlaw && gb == 1 && !has_step {
                    "la jove".to_owned()
                } else {
                    get_daughter(gb, inlaw, step)?
                }
            } else {
                get_child_unknown(gb, inlaw, step)?
            };
        } else if gb == 0 {
            rel_str = if gender_b == MALE {
                if ga == 1 && has_inlaw && !has_step {
                    "el sogre".to_owned()
                } else {
                    get_father(ga, inlaw, step)?
                }
            } else if gender_b == FEMALE {
                if ga == 1 && has_inlaw && !has_step {
                    "la sogra".to_owned()
                } else {
                    get_mother(ga, inlaw, step)?
                }
            } else {
                get_parent_unknown(ga, inlaw, step)?
            };
        } else if gb == 1 {
            rel_str = if has_inlaw && ga == 1 && !has_step {
                if gender_b == MALE {
                    "el cunyat".to_owned()
                } else if gender_b == FEMALE {
                    "la cunyada".to_owned()
                } else {
                    "un cunyat".to_owned()
                }
            } else if gender_b == MALE {
                get_uncle(ga, inlaw, step)?
            } else if gender_b == FEMALE {
                get_aunt(ga, inlaw, step)?
            } else {
                get_sibling_unknown(ga, inlaw, step)?
            };
        } else if ga == 1 {
            rel_str = if gender_b == MALE {
                get_nephew(gb - 1, inlaw, step)?
            } else if gender_b == FEMALE {
                get_niece(gb - 1, inlaw, step)?
            } else if gender_b == UNKNOWN {
                get_nephew_unk(gb - 1, inlaw, step)?
            } else {
                // Gramps: "This should never get executed".
                format!("un nebot{inlaw} llunyà ({gb}ena generació)")
            };
        } else if ga == gb {
            rel_str = if gender_b == MALE {
                get_cosi(ga - 1, inlaw, step)?
            } else if gender_b == FEMALE {
                get_cosina(ga - 1, inlaw, step)?
            } else if gender_b == UNKNOWN {
                get_cosi_unknown(ga - 1, inlaw, step)?
            } else {
                "error in get_single_relationship_string()".to_owned()
            };
        } else if ga > 1 && ga > gb {
            rel_str = if gender_b == FEMALE {
                get_distant_aunt(gb, inlaw, step)?
            } else {
                get_distant_uncle(gb, inlaw, step)?
            };
        } else if gb > 1 && gb > ga {
            rel_str = if gender_b == FEMALE {
                get_distant_niece(ga, inlaw, step)?
            } else {
                get_distant_nephew(ga, inlaw, step)?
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
        let inlaw = in_law_a || in_law_b;
        if sib_type == NORM_SIB || sib_type == UNKNOWN_SIB {
            Ok(sibling_by_gender(
                gender_b,
                inlaw,
                ["el germà", "la germana", "el germà o germana"],
            ))
        } else if sib_type == HALF_SIB_MOTHER || sib_type == HALF_SIB_FATHER || sib_type == STEP_SIB
        {
            Ok(sibling_by_gender(
                gender_b,
                inlaw,
                [
                    "el germanastre",
                    "la germanastra",
                    "el germanastre o la germanastra",
                ],
            ))
        } else {
            // `rel_str` is never assigned: Python raises `UnboundLocalError`.
            Err(Raise("UnboundLocalError"))
        }
    }
}

/// `_LEVEL_NAME`.
const LEVEL_NAME: [&str; 31] = [
    "",
    "primer",
    "segon",
    "tercer",
    "quart",
    "cinquè",
    "sisè",
    "setè",
    "vuitè",
    "novè",
    "desè",
    "onzè",
    "dotzè",
    "tretzè",
    "catorzè",
    "quinzè",
    "setzè",
    "dissetè",
    "divuitè",
    "dinovè",
    "vintè",
    "vint-i-unè",
    "vint-i-dosè",
    "vint-i-tresè",
    "vint-i-quatrè",
    "vint-i-cinquè",
    "vint-i-sisè",
    "vint-i-setè",
    "vint-i-vuitè",
    "vint-i-novè",
    "trentè",
];

/// `_LEVEL_NAME_F`.
const LEVEL_NAME_F: [&str; 31] = [
    "",
    "primera",
    "segona",
    "tercera",
    "quarta",
    "cinquena",
    "sisena",
    "setena",
    "vuitena",
    "novena",
    "desena",
    "onzena",
    "dotzena",
    "tretzena",
    "catorzena",
    "quinzena",
    "setzena",
    "dissetena",
    "divuitena",
    "dinovena",
    "vintena",
    "vint-i-unena",
    "vint-i-dosena",
    "vint-i-tresena",
    "vint-i-quatrena",
    "vint-i-cinquena",
    "vint-i-sisena",
    "vint-i-setena",
    "vint-i-vuitena",
    "vint-i-novena",
    "trentena",
];

/// `_LEVEL_NAME_P`.
const LEVEL_NAME_P: [&str; 31] = [
    "",
    "",
    "segons",
    "tercers",
    "quarts",
    "cinquens",
    "sisens",
    "setens",
    "vuitens",
    "novens",
    "desens",
    "onzens",
    "dotzens",
    "tretzens",
    "catorzens",
    "quinzens",
    "setzens",
    "dissetens",
    "divuitens",
    "dinovens",
    "vintens",
    "vint-i-unens",
    "vint-i-dosens",
    "vint-i-tresens",
    "vint-i-quatrens",
    "vint-i-cinquens",
    "vint-i-sisens",
    "vint-i-setens",
    "vint-i-vuitens",
    "vint-i-novens",
    "trentens",
];

/// `_FATHER_LEVEL`.
const FATHER_LEVEL: [&str; 6] = [
    "",
    "el pare%s",
    "l'avi%s",
    "el besavi%s",
    "el rebesavi%s",
    "el quadravi%s",
];

/// `_MOTHER_LEVEL`.
const MOTHER_LEVEL: [&str; 6] = [
    "",
    "la mare%s",
    "l'àvia%s",
    "la besàvia%s",
    "la rebesàvia%s",
    "la quadràvia%s",
];

/// `_MOTHER_LEVEL_STP`.
const MOTHER_LEVEL_STP: [&str; 6] = [
    "",
    "la madrastra%s",
    "l'aviastra%s",
    "la besaviastra%s",
    "la rebesaviastra%s",
    "la quadraviastra%s",
];

/// `_FATHER_LEVEL_UNK`.
const FATHER_LEVEL_UNK: [&str; 6] = [
    "",
    "un dels pares%s",
    "un dels avis%s",
    "un dels besavis%s",
    "un dels rebesavis%s",
    "un dels quadravis%s",
];

/// `_FATHER_LEVEL_STP`.
const FATHER_LEVEL_STP: [&str; 6] = [
    "",
    "el padrastre%s",
    "l'aviastre%s",
    "el besaviastre%s",
    "el rebesaviastre%s",
    "el quadraviastre%s",
];

/// `_FATHER_LEVEL_STPUNK`.
const FATHER_LEVEL_STPUNK: [&str; 6] = [
    "",
    "un dels padrastres%s",
    "un dels aviastres%s",
    "un dels besaviastres%s",
    "un dels rebesaviastres%s",
    "un dels quadraviastres%s",
];

/// `_SON_LEVEL`.
const SON_LEVEL: [&str; 6] = [
    "",
    "el fill%s",
    "el nét%s",
    "el besnét%s",
    "el rebesnét%s",
    "el quadrinét%s",
];

/// `_DAUGHTER_LEVEL`.
const DAUGHTER_LEVEL: [&str; 6] = [
    "",
    "la filla%s",
    "la néta%s",
    "la besnéta%s",
    "la rebesnéta%s",
    "la quadrinéta%s",
];

/// `_SON_LEVEL_UNK`.
const SON_LEVEL_UNK: [&str; 6] = [
    "",
    "un dels fills%s",
    "un dels néts%s",
    "un dels besnéts%s",
    "un dels rebesnéts%s",
    "un dels quadrinéts%s",
];

/// `_SON_LEVEL_STP`.
const SON_LEVEL_STP: [&str; 6] = [
    "",
    "el fillastre%s",
    "el netastre%s",
    "el besnetastre%s",
    "el rebesnetastre%s",
    "el quadrinetastre%s",
];

/// `_SON_LEVEL_STPUNK`.
const SON_LEVEL_STPUNK: [&str; 6] = [
    "",
    "un dels fillastres%s",
    "un dels netastres%s",
    "un dels besnetastres%s",
    "un dels rebesnetastres%s",
    "un dels quadrinetastres%s",
];

/// `_DAUGHTER_LEVEL_STP`.
const DAUGHTER_LEVEL_STP: [&str; 6] = [
    "",
    "la fillastra%s",
    "la netastra%s",
    "la besnetastra%s",
    "la rebesnetastra%s",
    "la quadrinetastra%s",
];

/// `_BROTHER_LEVEL`.
const BROTHER_LEVEL: [&str; 6] = [
    "",
    "el germà%s",
    "l'oncle%s",
    "el besoncle%s",
    "el rebesoncle%s",
    "el quadrioncle%s",
];

/// `_SISTER_LEVEL`.
const SISTER_LEVEL: [&str; 6] = [
    "",
    "la germana%s",
    "la tia%s",
    "la bestia%s",
    "la rebestia%s",
    "la quadritia%s",
];

/// `_BROTHER_LEVEL_UNK`.
const BROTHER_LEVEL_UNK: [&str; 6] = [
    "",
    "un dels germans%s",
    "un dels oncles%s",
    "un dels besoncles%s",
    "un dels rebesoncles%s",
    "un dels quadrioncles%s",
];

/// `_BROTHER_LEVEL_STP`.
const BROTHER_LEVEL_STP: [&str; 6] = [
    "",
    "el germanastre%s",
    "l'onclastre%s",
    "el besonclastre%s",
    "el rebesonclastre%s",
    "el quadrionclastre%s",
];

/// `_BROTHER_LEVEL_STPUNK`.
const BROTHER_LEVEL_STPUNK: [&str; 6] = [
    "",
    "un dels germanastres%s",
    "un dels onclastres%s",
    "un dels besonclastres%s",
    "un dels rebesonclastres%s",
    "un dels quadrionclastres%s",
];

/// `_SISTER_LEVEL_STP`.
const SISTER_LEVEL_STP: [&str; 6] = [
    "",
    "la germanastra%s",
    "la tiastra%s",
    "la bestiastra%s",
    "la rebestiastra%s",
    "la quadritiastra%s",
];

/// `_NEPHEW_LEVEL`.
const NEPHEW_LEVEL: [&str; 5] = [
    "",
    "el nebot%s",
    "el besnebot%s",
    "el rebesnebot%s",
    "el quadrinebot%s",
];

/// `_NIECE_LEVEL`.
const NIECE_LEVEL: [&str; 5] = [
    "",
    "la neboda%s",
    "la besneboda%s",
    "la rebesneboda%s",
    "la quadrineboda%s",
];

/// `_NEPHEW_LEVEL_UNK`.
const NEPHEW_LEVEL_UNK: [&str; 5] = [
    "",
    "un dels nebots%s",
    "un dels besnebots%s",
    "un dels rebesnebots%s",
    "un dels quadrinebots%s",
];

/// `_NEPHEW_LEVEL_STP`.
const NEPHEW_LEVEL_STP: [&str; 5] = [
    "",
    "el nebodastre%s",
    "el besnebodastre%s",
    "el rebesnebodastre%s",
    "el quadrinebodastre%s",
];

/// `_NEPHEW_LEVEL_STPUNK`.
const NEPHEW_LEVEL_STPUNK: [&str; 5] = [
    "",
    "un dels nebodastres%s",
    "un dels besnebodastres%s",
    "un dels rebesnebodastres%s",
    "un dels quadrinebodastres%s",
];

/// `_NIECE_LEVEL_STP`.
const NIECE_LEVEL_STP: [&str; 5] = [
    "",
    "la nebodastra%s",
    "la besnebodastra%s",
    "la rebesnebodastra%s",
    "la quadrinebodastra%s",
];

/// `_PARENTS_LEVEL`.
const PARENTS_LEVEL: [&str; 6] = [
    "",
    "Els pares",
    "Els avis",
    "Els besavis",
    "Els rebesavis",
    "Els quadravis",
];

/// `_CHILDREN_LEVEL`.
const CHILDREN_LEVEL: [&str; 6] = [
    "",
    "Els fills",
    "Els néts",
    "Els besnéts",
    "Els rebesnéts",
    "Els quadrinéts",
];

/// `_SIBLINGS_LEVEL`.
const SIBLINGS_LEVEL: [&str; 6] = [
    "",
    "Els germans i les germanes",
    "Els oncles i les ties",
    "Els besoncles i les besties",
    "Els rebesoncles i les rebesties",
    "Els quadrioncles i les quadrities",
];

/// `_NEPHEWS_NIECES_LEVEL`.
const NEPHEWS_NIECES_LEVEL: [&str; 5] = [
    "",
    "Els nebots i les nebodes",
    "Els besnebots i les besnebodes",
    "Els rebesnebots i les rebesnebodes",
    "Els quadrinebots i les quadrinebodes",
];
