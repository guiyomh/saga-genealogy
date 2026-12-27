//! Port of gramps/plugins/rel/rel_he.py
//!
//! The Hebrew relationship calculator: its level tables, the Hebrew versions of the base helpers (`_get_father`, `_get_cousin`, …) with their `DIST_*` templates, the class constants `STEP`, `STEP_F`, `HALF` and `INLAW`, and the overrides of the four string methods. Its `get_partner_relationship_string` returns fixed Hebrew words, not translated ones, so the port ignores `trans`. Every string method strips the result (`str.strip`), except the partner one.
//!
//! Like Gramps, `_get_son` and `_get_daughter` raise `ValueError` beyond their tables: `DIST_SON` and `DIST_DAUGHTER` carry a malformed `%(step) %` placeholder. The port returns `Raise("ValueError")` there. `DIST_MOTHER` carries `%(inlaw) s`, which Python reads as `%(inlaw)s` with a space flag: the port writes the plain value.
//!
//! Deviations:
//! - A `sib_type` outside the five sibling types makes Gramps raise `UnboundLocalError` (`typestr` is never bound); the port returns `Raise("UnboundLocalError")`.
//!
//! Not ported: the `__main__` test code (replaced by the oracle fixture). `STEP_M` is never read.

use crate::relationship::{
    FEMALE, HALF_SIB_FATHER, HALF_SIB_MOTHER, Language, MALE, NORM_SIB, PARTNER_CIVIL_UNION,
    PARTNER_EX_CIVIL_UNION, PARTNER_EX_MARRIED, PARTNER_EX_UNMARRIED, PARTNER_MARRIED,
    PARTNER_UNKNOWN_REL, PARTNER_UNMARRIED, Raise, STEP_SIB, UNKNOWN_SIB, fill,
};
use saga_i18n::Translation;
use saga_model::person::Gender;

const LEVEL_NAME: [&str; 12] = [
    "",
    "מרמה ראשונה",
    "מרמה שניה",
    "מרמה שלישית",
    "מרמה רביעית",
    "מרמה חמישית",
    "מרמה שישית",
    "מרמה שביעית",
    "מרמה שמינית",
    "מרמה תשיעית",
    "מרמה עשירית",
    "מרמה אחת עשרה",
];

const REMOVED_LEVEL: [&str; 12] = [
    "",
    "מדרגה שניה",
    "פעמיים מדרגה שניה",
    "שלוש פעמים מדרגה שניה",
    "ארבע פעמים מדרגה שניה",
    "חמש פעמים מדרגה שניה",
    "שש פעמים מדרגה שניה",
    "שבע פעמים מדרגה שניה",
    "שמונה פעמים מדרגה שניה",
    "תשע פעמים מדרגה שניה",
    "עשר פעמים מדרגה שניה",
    "אחת עשרה פעמים מדרגה שניה",
];

const PARENTS_LEVEL: [&str; 16] = [
    "",
    "הורים",
    "סבים",
    "סבות",
    "סב גדול",
    "סבה גדולה",
    "סב וסבה גדולים",
    "סב וסבה מרמה שלישית",
    "סב וסבה מרמה רביעית",
    "סב וסבה מרמה חמישית",
    "סב וסבה מרמה שישית",
    "סב וסבה מרמה שביעית",
    "סב וסבה מרמה שמינית",
    "סב וסבה מרמה תשיעית",
    "סב וסבה מרמה עשירית",
    "סב וסבה מרמה אחת עשרה",
];

const FATHER_LEVEL: [&str; 12] = [
    "",
    "סב %(step)s %(inlaw)s",
    "סב גדול %(step)s %(inlaw)s",
    "סב מרמה שלישית %(step)s %(inlaw)s",
    "סב מרמה רביעית %(step)s %(inlaw)s",
    "סב מרמה חמישית %(step)s %(inlaw)s",
    "סב מרמה שישית %(step)s %(inlaw)s",
    "סב מרמה שביעית %(step)s %(inlaw)s",
    "סב מרמה שמינית %(step)s %(inlaw)s",
    "סב מרמה תשיעית %(step)s %(inlaw)s",
    "סב מרמה עשירית %(step)s %(inlaw)s",
    "סב מרמה אחת עשרה %(step)s %(inlaw)s",
];

const MOTHER_LEVEL: [&str; 12] = [
    "",
    "סבה %(step)s %(inlaw)s",
    "סבה גדולה %(step)s %(inlaw)s",
    "סבה מרמה שלישית %(step)s %(inlaw)s",
    "סבה מרמה רביעית %(step)s %(inlaw)s",
    "סבה מרמה חמישית %(step)s %(inlaw)s",
    "סבה מרמה שישית %(step)s %(inlaw)s",
    "סבה מרמה שביעית %(step)s %(inlaw)s",
    "סבה מרמה שמינית %(step)s %(inlaw)s",
    "סבה מרמה תשיעית %(step)s %(inlaw)s",
    "סבה מרמה עשירית %(step)s %(inlaw)s",
    "סבה מרמה אחת עשרה %(step)s %(inlaw)s",
];

const SON_LEVEL: [&str; 30] = [
    "",
    "בן %(step)s %(inlaw)s",
    "נכד %(step)s %(inlaw)s",
    "נין %(step)s %(inlaw)s",
    "חימש %(step)s %(inlaw)s",
    "נכד מרמה חמישית %(step)s %(inlaw)s",
    "נכד מרמה שישית %(step)s %(inlaw)s",
    "נכד מרמה שביעית %(step)s %(inlaw)s",
    "נכד מרמה שמינית %(step)s %(inlaw)s",
    "נכד מרמה תשיעית %(step)s %(inlaw)s",
    "נכד מרמה עשירית %(step)s %(inlaw)s",
    "נכד מרמה אחת עשרה %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
    "נכד רחוק %(step)s %(inlaw)s",
];

const DAUGHTER_LEVEL: [&str; 30] = [
    "",
    "בת %(step)s %(inlaw)s",
    "נכדה %(step)s %(inlaw)s",
    "נינה %(step)s %(inlaw)s",
    "חימשה %(step)s %(inlaw)s",
    "נכדה מרמה חמישית %(step)s %(inlaw)s",
    "נכדה מרמה שישית %(step)s %(inlaw)s",
    "נכדה מרמה שביעית %(step)s %(inlaw)s",
    "נכדה מרמה שמינית %(step)s %(inlaw)s",
    "נכדה מרמה תשיעית %(step)s %(inlaw)s",
    "נכדה מרמה עשירית %(step)s %(inlaw)s",
    "נכדה מרמה אחת עשרה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
    "נכדה רחוקה %(step)s %(inlaw)s",
];

const SISTER_LEVEL: [&str; 13] = [
    "",
    "אחות %(step)s %(inlaw)s",
    "דודה %(step)s %(inlaw)s",
    "דודה גדולה %(step)s %(inlaw)s",
    "דודה מרמה שלישית %(step)s %(inlaw)s",
    "דודה מרמה רביעית %(step)s %(inlaw)s",
    "דודה מרמה חמישית %(step)s %(inlaw)s",
    "דודה מרמה שישית %(step)s %(inlaw)s",
    "דודה מרמה שביעית %(step)s %(inlaw)s",
    "דודה מרמה שמינית %(step)s %(inlaw)s",
    "דודה מרמה תשיעיתית %(step)s %(inlaw)s",
    "דודה מרמה עשירית %(step)s %(inlaw)s",
    "דודה מרמה אחת עשרה%(step)s %(inlaw)s",
];

const BROTHER_LEVEL: [&str; 13] = [
    "",
    "אח %(step)s %(inlaw)s",
    "דוד %(step)s %(inlaw)s",
    "דוד גדול %(step)s %(inlaw)s",
    "דוד מרמה שלישית %(step)s %(inlaw)s",
    "דוד מרמה רביעית %(step)s %(inlaw)s",
    "דוד מרמה חמישית %(step)s %(inlaw)s",
    "דוד מרמה שישית %(step)s %(inlaw)s",
    "דוד מרמה שביעית %(step)s %(inlaw)s",
    "דוד מרמה שמינית %(step)s %(inlaw)s",
    "דוד מרמה תשיעית %(step)s %(inlaw)s",
    "דוד מרמה עשירית %(step)s %(inlaw)s",
    "דוד מרמה אחת עשרה %(step)s %(inlaw)s",
];

const NEPHEW_LEVEL: [&str; 13] = [
    "",
    "אחיין %(step)s %(inlaw)s",
    "נכדן %(step)s %(inlaw)s",
    "אחיין גדול %(step)s %(inlaw)s",
    "אחיין מרמה שלישית %(step)s %(inlaw)s",
    "אחיין מרמה רביעית %(step)s %(inlaw)s",
    "אחיין מרמה חמישית %(step)s %(inlaw)s",
    "אחיין מרמה שישית %(step)s %(inlaw)s",
    "אחיין מרמה שביעית %(step)s %(inlaw)s",
    "אחיין מרמה שמינית %(step)s %(inlaw)s",
    "אחיין מרמה תשיעית %(step)s %(inlaw)s",
    "אחיין מרמה עשירית %(step)s %(inlaw)s",
    "אחיין מרמה אחת עשרה %(step)s %(inlaw)s",
];

const NIECE_LEVEL: [&str; 13] = [
    "",
    "אחיינית %(step)s %(inlaw)s",
    "נכדנית %(step)s %(inlaw)s",
    "אחיינית גדולה %(step)s %(inlaw)s",
    "אחיינית מרמה שלישית %(step)s %(inlaw)s",
    "אחיינית מרמה רביעית %(step)s %(inlaw)s",
    "אחיינית מרמה חמישית %(step)s %(inlaw)s",
    "אחיינית מרמה שישית %(step)s %(inlaw)s",
    "אחיינית מרמה שביעית %(step)s %(inlaw)s",
    "אחיינית מרמה שמינית %(step)s %(inlaw)s",
    "אחיינית מרמה תשיעית %(step)s %(inlaw)s",
    "אחיינית מרמה עשירית %(step)s %(inlaw)s",
    "אחיינית מרמה אחת עשרה %(step)s %(inlaw)s",
];

const CHILDREN_LEVEL: [&str; 12] = [
    "",
    "ילדים",
    "נכדים",
    "נינים",
    "חימשים",
    "נכדים מרמה חמישית",
    "נכדים מרמה שישית",
    "נכדים מרמה שביעית",
    "נכדים מרמה שמינית",
    "נכדים מרמה תשיעית",
    "נכדים מרמה עשירית",
    "נכדים מרמה אחת עשרה",
];

const SIBLINGS_LEVEL: [&str; 13] = [
    "",
    "אחאים",
    "דוד/דודה",
    "דוד/דודה גדולים",
    "דוד/דודה מרמה שלישית",
    "דוד/דודה מרמה רביעית",
    "דוד/דודה מרמה חמישית",
    "דוד/דודה מרמה שישית",
    "דוד/דודה מרמה שביעית",
    "דוד/דודה מרמה שמינית",
    "דוד/דודה מרמה תשיעית",
    "דוד/דודה מרמה עשירית",
    "דוד/דודה מרמה אחת עשרה",
];

const SIBLING_LEVEL: [&str; 13] = [
    "",
    "אחאים %(step)s %(inlaw)s",
    "דוד/דודה %(step)s %(inlaw)s",
    "דוד/דודה גדולים %(step)s %(inlaw)s",
    "דוד/דודה מרמה שלישית %(step)s %(inlaw)s",
    "דוד/דודה מרמה רביעית %(step)s %(inlaw)s",
    "דוד/דודה מרמה חמישית %(step)s %(inlaw)s",
    "דוד/דודה מרמה שישית %(step)s %(inlaw)s",
    "דוד/דודה מרמה שביעית %(step)s %(inlaw)s",
    "דוד/דודה מרמה שמינית %(step)s %(inlaw)s",
    "דוד/דודה מרמה תשיעית %(step)s %(inlaw)s",
    "דוד/דודה מרמה עשירית %(step)s %(inlaw)s",
    "דוד/דודה מרמה אחת עשרה %(step)s %(inlaw)s",
];

const NEPHEWS_NIECES_LEVEL: [&str; 14] = [
    "",
    "אחאים",
    "אחיין/אחיינית",
    "נכדן/נכדנית",
    "אחיין/אחיינית גדולים",
    "אחיין/אחיינית שלישית",
    "אחיין/אחיינית רביעית",
    "אחיין/אחיינית חמישית",
    "אחיין/אחיינית מרמה שישית",
    "אחיין/אחיינית מרמה שביעית",
    "אחיין/אחיינית מרמה שמינית",
    "אחיין/אחיינית מרמה תשיעית",
    "אחיין/אחיינית מרמה עשירית",
    "אחיין/אחיינית מרמה אחת עשרה",
];

/// The class constant `STEP`, for a man or an unknown gender.
const STEP: &str = "שלוב";
/// The class constant `STEP_F`, for a woman.
const STEP_F: &str = "שלובה";
/// The class constant `HALF`.
const HALF: &str = "למחצה";
/// The class constant `INLAW`.
const INLAW: &str = "מחיתון";

fn len(table: &[&str]) -> i64 {
    table.len() as i64
}

/// `table[level] % {"step": step, "inlaw": inlaw}`, for an index the caller checked.
fn level_at(table: &[&str], level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    let len = table.len() as i64;
    let i = if level < 0 { level + len } else { level };
    if (0..len).contains(&i) {
        Ok(fill(table[i as usize], step, inlaw))
    } else {
        Err(Raise("IndexError"))
    }
}

/// `_get_father`.
fn get_father(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if level > len(&FATHER_LEVEL) - 1 {
        Ok(format!("אב־קדמון רחוק {step} {inlaw} ({level} דורות)"))
    } else {
        level_at(&FATHER_LEVEL, level, step, inlaw)
    }
}

/// `_get_son`. `DIST_SON` is malformed: Python raises `ValueError` when it formats it.
fn get_son(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if level > len(&SON_LEVEL) - 1 {
        Err(Raise("ValueError"))
    } else {
        level_at(&SON_LEVEL, level, step, inlaw)
    }
}

/// `_get_mother`.
fn get_mother(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if level > len(&MOTHER_LEVEL) - 1 {
        Ok(format!("אם־קדמונית רחוקה {step} {inlaw}({level} דורות)"))
    } else {
        level_at(&MOTHER_LEVEL, level, step, inlaw)
    }
}

/// `_get_daughter`. `DIST_DAUGHTER` is malformed: Python raises `ValueError` when it formats it.
fn get_daughter(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if level > len(&DAUGHTER_LEVEL) - 1 {
        Err(Raise("ValueError"))
    } else {
        level_at(&DAUGHTER_LEVEL, level, step, inlaw)
    }
}

/// `_get_parent_unknown`.
fn get_parent_unknown(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if level < len(&LEVEL_NAME) {
        Ok(format!(
            "אב־קדמון {step} {inlaw}{}",
            level_at(&LEVEL_NAME, level, "", "")?
        ))
    } else {
        Ok(format!("אב־קדמון רחוק {step} {inlaw} ({level} דורות)"))
    }
}

/// `_get_child_unknown`.
fn get_child_unknown(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if level < len(&LEVEL_NAME) {
        Ok(format!(
            "צאצא {step} {inlaw}{}",
            level_at(&LEVEL_NAME, level, "", "")?
        ))
    } else {
        Ok(format!("צאצא רחוק {step} ({level} דורות)"))
    }
}

/// `_get_aunt`.
fn get_aunt(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if level > len(&SISTER_LEVEL) - 1 {
        Ok(format!("דודה רחוקה {step} {inlaw}"))
    } else {
        level_at(&SISTER_LEVEL, level, step, inlaw)
    }
}

/// `_get_uncle`.
fn get_uncle(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if level > len(&BROTHER_LEVEL) - 1 {
        Ok(format!("דוד רחוק {step} {inlaw}"))
    } else {
        level_at(&BROTHER_LEVEL, level, step, inlaw)
    }
}

/// `_get_nephew`.
fn get_nephew(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if level > len(&NEPHEW_LEVEL) - 1 {
        Ok(format!("אחיין רחוק {step} {inlaw}"))
    } else {
        level_at(&NEPHEW_LEVEL, level, step, inlaw)
    }
}

/// `_get_niece`.
fn get_niece(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if level > len(&NIECE_LEVEL) - 1 {
        Ok(format!("אחיינית רחוקה {step} {inlaw}"))
    } else {
        level_at(&NIECE_LEVEL, level, step, inlaw)
    }
}

/// `_get_cousin`.
fn get_cousin(
    level: i64,
    removed: i64,
    dir: &str,
    step: &str,
    inlaw: &str,
) -> Result<String, Raise> {
    if removed == 0 && level < len(&LEVEL_NAME) {
        Ok(format!(
            "בן־דוד {step} {inlaw} {}",
            level_at(&LEVEL_NAME, level, "", "")?
        ))
    } else if removed > len(&REMOVED_LEVEL) - 1 || level > len(&LEVEL_NAME) - 1 {
        Ok(format!("קרוב־משפחה רחוק {step} {inlaw}"))
    } else {
        Ok(format!(
            "בן־דוד/בת־דודה {step} {inlaw} {} {} {dir}",
            level_at(&LEVEL_NAME, level, "", "")?,
            level_at(&REMOVED_LEVEL, removed, "", "")?
        ))
    }
}

/// `_get_sibling`.
fn get_sibling(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    if level < len(&SIBLING_LEVEL) {
        level_at(&SIBLING_LEVEL, level, step, inlaw)
    } else {
        Ok(format!("דוד/דודה רחוקים {step} {inlaw}"))
    }
}

/// `str.strip()`.
fn strip(s: &str) -> String {
    s.trim().to_owned()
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
        let name = |table: &[&str], i: i64| level_at(table, i, "", "");
        let mut rel_str = "קרובי־משפחה רחוקים".to_owned();
        if ga == 0 {
            rel_str = if gb < len(&CHILDREN_LEVEL) {
                name(&CHILDREN_LEVEL, gb)?
            } else {
                "צאצאים רחוקים".to_owned()
            };
        } else if gb == 0 {
            rel_str = if ga < len(&PARENTS_LEVEL) {
                name(&PARENTS_LEVEL, ga)?
            } else {
                "אבות־קדמונים רחוקים".to_owned()
            };
        } else if gb == 1 {
            rel_str = if ga < len(&SIBLINGS_LEVEL) {
                name(&SIBLINGS_LEVEL, ga)?
            } else {
                "דודים/דודות רחוקים".to_owned()
            };
        } else if ga == 1 {
            rel_str = if gb < len(&NEPHEWS_NIECES_LEVEL) {
                name(&NEPHEWS_NIECES_LEVEL, gb)?
            } else {
                "אחיינים/אחייניות רחוקים".to_owned()
            };
        } else if ga > 1 && ga == gb {
            rel_str = if ga <= len(&LEVEL_NAME) {
                format!("בני דודים {}  ", name(&LEVEL_NAME, ga - 1)?)
            } else {
                "בני דודים רחוקים".to_owned()
            };
        } else if ga > 1 && ga > gb {
            rel_str = if gb <= len(&LEVEL_NAME) && (ga - gb) < len(&REMOVED_LEVEL) {
                format!(
                    " {} {} (עולה)",
                    name(&LEVEL_NAME, gb - 1)?,
                    name(&REMOVED_LEVEL, ga - gb)?
                )
            } else {
                "בני דודים רחוקים".to_owned()
            };
        } else if gb > 1 && gb > ga {
            rel_str = if ga <= len(&LEVEL_NAME) && (gb - ga) < len(&REMOVED_LEVEL) {
                format!(
                    " בני דודים{} {} (יורד)",
                    name(&LEVEL_NAME, ga - 1)?,
                    name(&REMOVED_LEVEL, gb - ga)?
                )
            } else {
                "בני דודים רחוקים".to_owned()
            };
        }
        if in_law_b {
            rel_str = format!("זוג של {rel_str}");
        }
        Ok(strip(&rel_str))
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
        let step = if only_birth {
            ""
        } else if gender_b == FEMALE {
            STEP_F
        } else {
            STEP
        };
        let inlaw = if in_law_a || in_law_b { INLAW } else { "" };
        let mut rel_str = format!("קרוב־משפחה רחוק {step}{inlaw}");
        if ga == 0 {
            rel_str = if gb == 0 {
                "האדם".to_owned()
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
            } else if gb < len(&NIECE_LEVEL) && gb < len(&NEPHEW_LEVEL) {
                format!(
                    "{}או {}",
                    get_nephew(gb - 1, step, inlaw)?,
                    get_niece(gb - 1, step, inlaw)?
                )
            } else {
                format!("אחיין/אחיינית רחוקים {step} {inlaw}")
            };
        } else if ga == gb {
            rel_str = get_cousin(ga - 1, 0, "", step, inlaw)?;
        } else if ga > gb {
            rel_str = get_cousin(gb - 1, ga - gb, " (עולה)", step, inlaw)?;
        } else if gb > ga {
            rel_str = get_cousin(ga - 1, gb - ga, " (יורד)", step, inlaw)?;
        }
        Ok(strip(&rel_str))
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
            HALF_SIB_MOTHER | HALF_SIB_FATHER => HALF,
            STEP_SIB => STEP,
            _ => return Err(Raise("UnboundLocalError")),
        };
        let inlaw = if in_law_a || in_law_b { INLAW } else { "" };
        let rel_str = if gender_b == MALE {
            get_uncle(1, typestr, inlaw)?
        } else if gender_b == FEMALE {
            get_aunt(1, typestr, inlaw)?
        } else {
            get_sibling(1, typestr, inlaw)?
        };
        Ok(strip(&rel_str))
    }

    fn get_partner_relationship_string(
        &self,
        spouse_type: i64,
        _gender_a: Gender,
        gender_b: Gender,
        _trans: &dyn Translation,
    ) -> Result<String, Raise> {
        let gender = gender_b;
        if spouse_type == 0 {
            return Ok(String::new());
        }
        let by_gender = |male: &str, female: &str, unknown: &str| {
            Ok(if gender == MALE {
                male
            } else if gender == FEMALE {
                female
            } else {
                unknown
            }
            .to_owned())
        };
        match spouse_type {
            PARTNER_MARRIED => by_gender("בעל", "רעיה", "זוג"),
            PARTNER_EX_MARRIED => by_gender("בעל לשעבר", "רעיה לשעבר", "זוג לשעבר"),
            PARTNER_UNMARRIED | PARTNER_CIVIL_UNION | PARTNER_UNKNOWN_REL => {
                by_gender("שותף", "שותפה", "שותף")
            }
            PARTNER_EX_UNMARRIED => by_gender("שותף לשעבר", "שותפה לשעבר", "שותף לשעבר"),
            PARTNER_EX_CIVIL_UNION => by_gender("שותף קודם", "שותפה קודמת", "שותף קודם"),
            _ => by_gender("שותף קודם", "שותפה קודמת", "שותף קודם"),
        }
    }
}
