//! Port of gramps/plugins/rel/rel_sk.py
//!
//! The Slovak relationship calculator. It overrides `get_plural_relationship_string`, `get_single_relationship_string` and `get_sibling_relationship_string` with its own level tables and its own `INLAW`, " (m. zväzok)"; the partner strings stay those of the English base class. Gramps' quirks are kept: `self.STEP_SIB` is a true constant, so a parent-in-law is always "svokor" or "svokra"; `get_son` and `get_daughter` are called without the in-law suffix; the format `" na %-u generáciu"` writes the bare number. `get_sibling_relationship_string` raises `UnboundLocalError` for a sibling type outside the five known ones, as Gramps does on its unassigned `rel_str`.
//!
//! Deviation: Gramps' `get_cousin` and `get_cousine` return `None` when `level < removed`; the port keeps that `None` as an `Option` and gives the empty string at the trait boundary, the `Language` trait returning a `String`. The single string only calls them with `removed == 0`, so the case never arises.
//!
//! Not ported: `get_parents`, which nothing calls, and the `__main__` test code, replaced by the oracle fixture.

use crate::relationship::{
    FEMALE, HALF_SIB_FATHER, HALF_SIB_MOTHER, Language, MALE, NORM_SIB, Raise, STEP, STEP_SIB,
    UNKNOWN, UNKNOWN_SIB,
};
use saga_model::person::Gender;

/// `RelationshipCalculator.INLAW`.
const INLAW: &str = " (m. zväzok)";

const LEVEL_NAME: [&str; 30] = [
    "prvého",
    "druhého",
    "tretieho",
    "štvrtého",
    "piateho",
    "šiesteho",
    "siedmeho",
    "ôsmeho",
    "deviateho",
    "desiateho",
    "jedenásteho",
    "dvanásteho",
    "trinásteho",
    "štrnásteho",
    "pätnásteho",
    "šestnásteho",
    "sedemnásteho",
    "osemnásteho",
    "devätnásteho",
    "dvadsiateho",
    "dvadsiatehoprvého",
    "dvadsiatehodruhého",
    "dvadsiatehotretieho",
    "dvadsiatehoštvrtého",
    "dvadsiatehopiateho",
    "dvadsiatehošiesteho",
    "dvadsiatehosiedmeho",
    "dvadsiatehoôsmeho",
    "dvadsiatehodeviateho",
    "tridsiateho",
];

const REMOVED_LEVEL: [&str; 30] = LEVEL_NAME;

const FATHER_LEVEL: [&str; 5] = [
    "",
    "otec%s",
    "starý otec%s",
    "prastarý otec%s",
    "prapredok%s",
];

const MOTHER_LEVEL: [&str; 5] = [
    "",
    "matka%s",
    "stará matka%s",
    "prastará matka%s",
    "prapredok%s",
];

const SON_LEVEL: [&str; 4] = ["", "syn%s", "vnuk%s", "pravnuk%s"];

const DAUGHTER_LEVEL: [&str; 4] = ["", "dcéra%s", "vnučka%s", "pravnučka%s"];

const SISTER_LEVEL: [&str; 5] = ["", "sestra%s", "teta%s", "prateta%s", "praprateta%s"];

const BROTHER_LEVEL: [&str; 5] = ["", "brat%s", "strýko%s", "prastrýko%s", "praprastrýko%s"];

const NEPHEW_LEVEL: [&str; 4] = ["", "synovec%s", "prasynovec%s", "praprasynovec%s"];

const NIECE_LEVEL: [&str; 4] = ["", "neter%s", "praneter%s", "prapraneter%s"];

// kinship report

const PARENTS_LEVEL: [&str; 5] = [
    "",
    "rodičia",
    "starí rodičia",
    "prastarí rodičia",
    "predkovia",
];

const CHILDREN_LEVEL: [&str; 5] = ["", "deti", "vnúčatá", "pravnúčatá", "pra-pravnúčatá"];

const SIBLINGS_LEVEL: [&str; 5] = [
    "",
    "bratia a sestry",
    "strýkovia a tety",
    "prastrýkovia a pratety",
    "pra-prastrýkovia a pra-pratety",
];

const NEPHEWS_NIECES_LEVEL: [&str; 4] = [
    "",
    "synovci a netere",
    "prasynovci a pranetere",
    "pra-prasynovci a pra-pranetere",
];

/// Python's `table[index]`: a negative index counts from the end; out of range raises `IndexError`.
fn at<'t>(table: &[&'t str], index: i64) -> Result<&'t str, Raise> {
    let len = table.len() as i64;
    let i = if index < 0 { index + len } else { index };
    if (0..len).contains(&i) {
        Ok(table[i as usize])
    } else {
        Err(Raise("IndexError"))
    }
}

/// `table[level] % inlaw`.
fn level_inlaw(table: &[&str], level: i64, inlaw: &str) -> Result<String, Raise> {
    Ok(at(table, level)?.replacen("%s", inlaw, 1))
}

/// `len(table) - 1`.
fn last(table: &[&str]) -> i64 {
    table.len() as i64 - 1
}

/// `get_cousin`.
fn get_cousin(level: i64, removed: i64, inlaw: &str) -> Result<Option<String>, Raise> {
    if removed == 0 && level < LEVEL_NAME.len() as i64 {
        Ok(Some(format!(
            "bratranec {} {inlaw}stupňa",
            at(&REMOVED_LEVEL, level - 1)?
        )))
    } else if level < removed {
        // Gramps assigns `rel_str = self.get_uncle(level - 1, inlaw)` and returns `None`.
        get_uncle(level - 1, inlaw)?;
        Ok(None)
    } else {
        // limitation gen = 29
        Ok(Some(format!(
            "vzdialený bratranec, spojený s {} generáciou",
            at(&LEVEL_NAME, removed)?
        )))
    }
}

/// `get_cousine`.
fn get_cousine(level: i64, removed: i64, inlaw: &str) -> Result<Option<String>, Raise> {
    if removed == 0 && level < LEVEL_NAME.len() as i64 {
        Ok(Some(format!(
            "sesternica {} {inlaw}stupňa",
            at(&LEVEL_NAME, level - 1)?
        )))
    } else if level < removed {
        // Gramps assigns `rel_str = self.get_aunt(level - 1, inlaw)` and returns `None`.
        get_aunt(level - 1, inlaw)?;
        Ok(None)
    } else {
        Ok(Some(format!(
            "vzdialená sesternica, spojená s {} generáciou",
            at(&LEVEL_NAME, removed)?
        )))
    }
}

/// `get_father`.
fn get_father(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level > last(&FATHER_LEVEL) {
        Ok(format!(
            "vzdialený predok z {} generácie",
            at(&LEVEL_NAME, level)?
        ))
    } else {
        level_inlaw(&FATHER_LEVEL, level, inlaw)
    }
}

/// `get_mother`.
fn get_mother(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level > last(&MOTHER_LEVEL) {
        Ok(format!(
            "vzdialený príbuzný, predok z {} generácie",
            at(&LEVEL_NAME, level)?
        ))
    } else {
        level_inlaw(&MOTHER_LEVEL, level, inlaw)
    }
}

/// `get_parent_unknown`.
fn get_parent_unknown(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level > last(&LEVEL_NAME) {
        Ok(format!(
            "vzdialený príbuzný, predok z {} generácie",
            at(&LEVEL_NAME, level)?
        ))
    } else {
        Ok(format!("vzdialený príbuzný{inlaw}"))
    }
}

/// `get_son`.
fn get_son(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level > last(&SON_LEVEL) {
        Ok(format!(
            "vzdialený potomok z {} generácie",
            at(&LEVEL_NAME, level + 1)?
        ))
    } else {
        level_inlaw(&SON_LEVEL, level, inlaw)
    }
}

/// `get_daughter`.
fn get_daughter(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level > last(&DAUGHTER_LEVEL) {
        Ok(format!(
            "vzdialený potomok z {} generácie",
            at(&LEVEL_NAME, level + 1)?
        ))
    } else {
        level_inlaw(&DAUGHTER_LEVEL, level, inlaw)
    }
}

/// `get_child_unknown`.
fn get_child_unknown(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level > last(&LEVEL_NAME) {
        Ok(format!(
            "vzdialený potomok z {} generácie",
            at(&LEVEL_NAME, level + 1)?
        ))
    } else {
        Ok(format!("vzdialený potomok{inlaw}"))
    }
}

/// `get_sibling_unknown`.
fn get_sibling_unknown(inlaw: &str) -> String {
    format!("vzdialený príbuzný{inlaw}")
}

/// `get_uncle`.
fn get_uncle(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level > last(&BROTHER_LEVEL) {
        Ok(format!(
            "vzdialený strýko z {} generácie",
            at(&LEVEL_NAME, level)?
        ))
    } else {
        level_inlaw(&BROTHER_LEVEL, level, inlaw)
    }
}

/// `get_aunt`.
fn get_aunt(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level > last(&SISTER_LEVEL) {
        Ok(format!(
            "vzdialená teta z {} generácie",
            at(&LEVEL_NAME, level)?
        ))
    } else {
        level_inlaw(&SISTER_LEVEL, level, inlaw)
    }
}

/// `get_nephew`.
fn get_nephew(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level > last(&NEPHEW_LEVEL) {
        Ok(format!(
            "vzdialený synovec z {} generácie",
            at(&LEVEL_NAME, level)?
        ))
    } else {
        level_inlaw(&NEPHEW_LEVEL, level, inlaw)
    }
}

/// `get_niece`.
fn get_niece(level: i64, inlaw: &str) -> Result<String, Raise> {
    if level > last(&NIECE_LEVEL) {
        Ok(format!(
            "vzdialená neter z {} generácie",
            at(&LEVEL_NAME, level)?
        ))
    } else {
        level_inlaw(&NIECE_LEVEL, level, inlaw)
    }
}

/// `" z %s do %s stupňa (kan.)"` and `" a do %s stupňa (civ.)"` of the cousins in different generations.
fn can_civ(ga: i64, gb: i64) -> Result<String, Raise> {
    let can = format!(
        " z {} do {} stupňa (kan.)",
        at(&REMOVED_LEVEL, gb)?,
        at(&REMOVED_LEVEL, ga)?
    );
    let civ = format!(" a do {} stupňa (civ.)", at(&REMOVED_LEVEL, ga + gb + 1)?);
    Ok(can + &civ)
}

/// `get_single_relationship_string`, where Gramps' `None` stays `None`.
fn single(
    ga: i64,
    gb: i64,
    gender_b: Gender,
    only_birth: bool,
    in_law_a: bool,
    in_law_b: bool,
) -> Result<Option<String>, Raise> {
    let step = if only_birth { "" } else { STEP };
    let inlaw = if in_law_a || in_law_b { INLAW } else { "" };
    let level_len = LEVEL_NAME.len() as i64;
    let removed_len = REMOVED_LEVEL.len() as i64;

    let mut rel_str = format!("vzdialený príbuznýs{inlaw}");
    let bygen = |n: i64| format!(" z {n} generácie");
    if ga == 0 {
        // b is descendant of a
        if gb == 0 {
            rel_str = "tá istá osoba".to_owned();
        } else if gender_b == MALE && gb < SON_LEVEL.len() as i64 {
            // spouse of daughter
            rel_str = if !inlaw.is_empty() && gb == 1 && step.is_empty() {
                "zať".to_owned()
            } else {
                get_son(gb, "")?
            };
        } else if gender_b == FEMALE && gb < DAUGHTER_LEVEL.len() as i64 {
            // spouse of son
            rel_str = if !inlaw.is_empty() && gb == 1 && step.is_empty() {
                "nevesta".to_owned()
            } else {
                get_daughter(gb, "")?
            };
        // don't display inlaw
        } else if gb < level_len && gender_b == MALE {
            rel_str = format!("vzdialený potomok ({} generácia)", gb + 1);
        } else if gb < level_len && gender_b == FEMALE {
            rel_str = format!("vzdialený potomok(žena) ({} generácia)", gb + 1);
        } else {
            return get_child_unknown(gb, "").map(Some);
        }
    } else if gb == 0 {
        // b is parents/grand parent of a
        if gender_b == MALE && ga < FATHER_LEVEL.len() as i64 {
            // other spouse of father (new parent); `self.STEP_SIB` is always true
            rel_str = if ga == 1 && !inlaw.is_empty() {
                "svokor".to_owned()
            } else {
                get_father(ga, inlaw)?
            };
        } else if gender_b == FEMALE && ga < MOTHER_LEVEL.len() as i64 {
            // other spouse of mother (new parent); `self.STEP_SIB` is always true
            rel_str = if ga == 1 && !inlaw.is_empty() {
                "svokra".to_owned()
            } else {
                get_mother(ga, inlaw)?
            };
        } else if ga < level_len && gender_b == MALE {
            rel_str = format!("vzdialený predok{inlaw} ({} generácia)", ga + 1);
        } else if ga < level_len && gender_b == FEMALE {
            rel_str = format!("vzdialený predok(žena){inlaw} ({} generácia)", ga + 1);
        } else {
            return get_parent_unknown(ga, inlaw).map(Some);
        }
    } else if gb == 1 {
        // b is sibling/aunt/uncle of a
        if gender_b == MALE && ga < BROTHER_LEVEL.len() as i64 {
            rel_str = get_uncle(ga, inlaw)?;
        } else if gender_b == FEMALE && ga < SISTER_LEVEL.len() as i64 {
            rel_str = get_aunt(ga, inlaw)?;
        // don't display inlaw
        } else if gender_b == MALE {
            rel_str = format!("vzdialený strýko{}", bygen(ga + 1));
        } else if gender_b == FEMALE {
            rel_str = format!("vzdialená teta{}", bygen(ga + 1));
        } else if gender_b == UNKNOWN {
            rel_str = get_sibling_unknown(inlaw);
        } else {
            return Ok(Some(rel_str));
        }
    } else if ga == 1 {
        // b is niece/nephew of a
        if gender_b == MALE && gb < NEPHEW_LEVEL.len() as i64 {
            rel_str = get_nephew(gb - 1, inlaw)?;
        } else if gender_b == FEMALE && gb < NIECE_LEVEL.len() as i64 {
            rel_str = get_niece(gb - 1, inlaw)?;
        } else if gender_b == MALE {
            rel_str = format!("vzdialený synovec{inlaw} ({gb} generácia)");
        } else if gender_b == FEMALE {
            rel_str = format!("vzdialená neter{inlaw} ({gb} generácia)");
        } else if gender_b == UNKNOWN {
            rel_str = get_sibling_unknown(inlaw);
        } else {
            return Ok(Some(rel_str));
        }
    } else if ga == gb {
        // a and b cousins in the same generation
        if gender_b == MALE {
            return get_cousin(ga - 1, 0, inlaw);
        } else if gender_b == FEMALE {
            return get_cousine(ga - 1, 0, inlaw);
        } else if gender_b == UNKNOWN {
            rel_str = get_sibling_unknown(inlaw);
        } else {
            return Ok(Some(rel_str));
        }
    } else if ga > 1 && ga > gb {
        // These are cousins in different generations with the second person being in a higher generation from the common ancestor than the first person.
        if ga == 3 && gb == 2 {
            if gender_b == MALE {
                let desc = " (bratranec niektorého z rodičov)";
                rel_str = format!("strýko z druhého kolena{desc}");
            } else if gender_b == FEMALE {
                let desc = " (sesternica niektorého z rodičov)";
                rel_str = format!("teta z druhého kolena{desc}");
            } else if gender_b == UNKNOWN {
                return Ok(Some(get_sibling_unknown(inlaw)));
            } else {
                return Ok(Some(rel_str));
            }
        } else if gb <= level_len && (ga - gb) < removed_len && (ga + gb + 1) < removed_len {
            let can_civ = can_civ(ga, gb)?;
            if gender_b == MALE {
                rel_str = format!("strýko{can_civ}");
            } else if gender_b == FEMALE {
                rel_str = format!("teta{can_civ}");
            } else if gender_b == UNKNOWN {
                rel_str = get_sibling_unknown(inlaw);
            } else {
                return Ok(Some(rel_str));
            }
        } else if gender_b == MALE {
            rel_str = get_uncle(ga, inlaw)?;
        } else if gender_b == FEMALE {
            rel_str = get_aunt(ga, inlaw)?;
        } else if gender_b == UNKNOWN {
            rel_str = get_sibling_unknown(inlaw);
        } else {
            return Ok(Some(rel_str));
        }
    } else if gb > 1 && gb > ga {
        // These are cousins in different generations with the second person being in a lower generation from the common ancestor than the first person.
        if ga == 2 && gb == 3 {
            let info = " (potomok bratranca/sesternice)";
            if gender_b == MALE {
                rel_str = format!("synovec z druhého kolena{info}");
            } else if gender_b == FEMALE {
                rel_str = format!("neter z druhého kolena{info}");
            } else if gender_b == UNKNOWN {
                rel_str = get_sibling_unknown(inlaw);
            } else {
                return Ok(Some(rel_str));
            }
        } else if ga <= level_len && (gb - ga) < removed_len && (ga + gb + 1) < removed_len {
            let can_civ = can_civ(ga, gb)?;
            // Gramps writes `if MALE … if FEMALE … elif UNKNOWN … else: return`, so a male falls into the `else` and returns the string just built.
            if gender_b == MALE {
                rel_str = format!("synovec{can_civ}");
            }
            if gender_b == FEMALE {
                rel_str = format!("neter{can_civ}");
            } else if gender_b == UNKNOWN {
                rel_str = get_sibling_unknown(inlaw);
            } else {
                return Ok(Some(rel_str));
            }
        } else if ga > level_len {
            return Ok(Some(rel_str));
        } else if gender_b == MALE {
            rel_str = get_nephew(ga, inlaw)?;
        } else if gender_b == FEMALE {
            rel_str = get_niece(ga, inlaw)?;
        } else if gender_b == UNKNOWN {
            rel_str = get_sibling_unknown(inlaw);
        } else {
            return Ok(Some(rel_str));
        }
    }
    Ok(Some(rel_str))
}

/// `RelationshipCalculator`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RelationshipCalculator;

impl Language for RelationshipCalculator {
    /// Kinship report.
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
        let level_len = LEVEL_NAME.len() as i64;
        let removed_len = REMOVED_LEVEL.len() as i64;
        let mut rel_str = "vzdialení príbuzní".to_owned();
        let generation = |n: i64| format!(" z {n}-ej generácie");
        let bygen = |n: i64| format!(" na {n} generáciu");
        let cmt = format!(" (bratia alebo sestry predka{})", generation(ga));
        if ga == 0 {
            // These are descendants
            rel_str = if gb < CHILDREN_LEVEL.len() as i64 {
                at(&CHILDREN_LEVEL, gb)?.to_owned()
            } else {
                format!("potomkovia{}", generation(gb + 1))
            };
        } else if gb == 0 {
            // These are parents/grand parents
            rel_str = if ga < PARENTS_LEVEL.len() as i64 {
                at(&PARENTS_LEVEL, ga)?.to_owned()
            } else {
                format!("predkovia{}", generation(ga + 1))
            };
        } else if gb == 1 {
            // These are siblings/aunts/uncles
            rel_str = if ga < SIBLINGS_LEVEL.len() as i64 {
                at(&SIBLINGS_LEVEL, ga)?.to_owned()
            } else {
                format!("deti predka{}{cmt}", generation(ga + 1))
            };
        } else if ga == 1 {
            // These are nieces/nephews
            rel_str = if gb < NEPHEWS_NIECES_LEVEL.len() as i64 {
                at(&NEPHEWS_NIECES_LEVEL, gb - 1)?.to_owned()
            } else {
                format!("synovci a netere{}", generation(gb))
            };
        } else if ga > 1 && ga == gb {
            // These are cousins in the same generation
            if ga == 2 {
                rel_str = "vlastní bratranci a sesternice".to_owned();
            } else if ga <= level_len {
                // %ss for plural
                rel_str = format!(" {}s bratranci a sesternice", at(&LEVEL_NAME, ga - 2)?);
            } else {
                // security
                rel_str = "bratranci a sesternice".to_owned();
            }
        } else if ga > 1 && ga > gb {
            // These are cousins in different generations with the second person being in a higher generation from the common ancestor than the first person.
            if ga == 3 && gb == 2 {
                let desc = " (vlastní bratranci niektorého z rodičov)";
                rel_str = format!("strýkovia a tety z ďalšieho kolena{desc}");
            } else if gb <= level_len && (ga - gb) < removed_len && (ga + gb + 1) < removed_len {
                rel_str = format!("strýkovia a tety{}", can_civ(ga, gb)?);
            } else if ga < level_len {
                rel_str = format!("prastrýkovia a pratety{}", bygen(ga + 1));
            }
        } else if gb > 1 && gb > ga {
            // These are cousins in different generations with the second person being in a lower generation from the common ancestor than the first person.
            if ga == 2 && gb == 3 {
                let info = " (potomok bratranca-sesternice)";
                rel_str = format!("synovci a netere z ďalšieho kolena{info}");
            } else if ga <= level_len && (gb - ga) < removed_len && (ga + gb + 1) < removed_len {
                rel_str = format!("synovci a netere{}", can_civ(ga, gb)?);
            } else if ga < level_len {
                rel_str = format!("synovci a netere{}", bygen(gb));
            }
        }
        if in_law_b {
            // TODO: Translate this! (as in Gramps)
            rel_str = format!("spouses of {rel_str}");
        }
        Ok(rel_str)
    }

    /// Quick report.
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
        // Deviation: Gramps' `None` becomes the empty string.
        Ok(single(ga, gb, gender_b, only_birth, in_law_a, in_law_b)?.unwrap_or_default())
    }

    /// RelCalc tool, status bar.
    fn get_sibling_relationship_string(
        &self,
        sib_type: i64,
        _gender_a: Gender,
        gender_b: Gender,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let inlaw = in_law_a || in_law_b;
        let by_gender = |male: &str, female: &str, other: &str| {
            if gender_b == MALE {
                male.to_owned()
            } else if gender_b == FEMALE {
                female.to_owned()
            } else {
                other.to_owned()
            }
        };
        let rel_str = if sib_type == NORM_SIB {
            if !inlaw {
                by_gender(
                    "brat (vlastný)",
                    "sestra (vlastná)",
                    "vlastný brat alebo sestra",
                )
            } else {
                by_gender("švagor", "švagriná", "švagor alebo švagriná")
            }
        } else if sib_type == UNKNOWN_SIB {
            if !inlaw {
                by_gender("brat", "sestra", "brat alebo sestra")
            } else {
                by_gender("švagor", "švagriná", "švagor alebo švagriná")
            }
        } else if sib_type == HALF_SIB_MOTHER {
            // common father, rev.
            by_gender(
                "nevlastný brat -spoloč.otec",
                "nevlastná sestra -spoloč.otec",
                "nevlastný brat alebo sestra -spoloč.otec",
            )
        } else if sib_type == HALF_SIB_FATHER {
            // common mother, rev.
            by_gender(
                "nevlastný brat -spoloč.matka",
                "nevlastná sestra -spoloč.matka",
                "nevlastný brat alebo sestra -spoloč.matka",
            )
        } else if sib_type == STEP_SIB {
            by_gender(
                "nevlastný brat",
                "nevlastná sestra",
                "nevlastný brat alebo sestra",
            )
        } else {
            // Gramps raises `UnboundLocalError` (a `NameError`) on `rel_str` for any other type.
            return Err(Raise("UnboundLocalError"));
        };
        Ok(rel_str)
    }
}
