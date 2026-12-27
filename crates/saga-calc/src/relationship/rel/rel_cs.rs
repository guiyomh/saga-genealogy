//! Port of gramps/plugins/rel/rel_cs.py
//!
//! The Czech relationship calculator. It overrides `get_single_relationship_string` and `get_sibling_relationship_string`, which both go through the module's own `get_relationship(secondRel, firstRel, …)` with its own level tables; the plural and partner strings stay those of the English base class.
//!
//! Not ported: `get_parents`, which nothing calls, and the `__main__` test code, replaced by the oracle fixture.

use crate::relationship::{Language, MALE, Raise};
use saga_model::person::Gender;

const LEVEL_NAME: [&str; 31] = [
    "",
    "prvního",
    "druhého",
    "třetího",
    "čtvrtého",
    "pátého",
    "šestého",
    "sedmého",
    "osmého",
    "devátého",
    "desátého",
    "jedenáctého",
    "dvanáctého",
    "třináctého",
    "čtrnáctého",
    "patnáctého",
    "šestnáctého",
    "sedemnáctého",
    "osmnáctého",
    "devatenáctého",
    "dvacátého",
    "dvacátého prvního",
    "dvacátého druhého",
    "dvacátého třetího",
    "dvacátého čtvrtého",
    "dvacátého pátého",
    "dvacátého šestého",
    "dvacátého sedmého",
    "dvacátého osmého",
    "dvacátého devátého",
    "třicátého",
];

const FATHER_LEVEL: [&str; 5] = ["", "otec", "děd", "praděd", "prapředek"];

const MOTHER_LEVEL: [&str; 5] = ["", "matka", "babička", "prababička", "prapředek"];

const SON_LEVEL: [&str; 4] = ["", "syn", "vnuk", "pravnuk"];

const DAUGHTER_LEVEL: [&str; 4] = ["", "dcera", "vnučka", "pravnučka"];

const SISTER_LEVEL: [&str; 5] = ["", "sestra", "teta", "prateta", "praprateta"];

const BROTHER_LEVEL: [&str; 5] = ["", "bratr", "strýc", "prastrýc", "praprastrýc"];

const NEPHEW_LEVEL: [&str; 4] = ["", "synovec", "prasynovec", "praprasynovec"];

const NIECE_LEVEL: [&str; 4] = ["", "neteř", "praneteř", "prapraneteř"];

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

/// `level > len(table) - 1`, else `table[level]`.
fn level_or(table: &[&'static str], level: i64, distant: &'static str) -> Result<String, Raise> {
    if level > table.len() as i64 - 1 {
        Ok(distant.to_owned())
    } else {
        at(table, level).map(str::to_owned)
    }
}

fn get_male_cousin(level: i64) -> Result<String, Raise> {
    if level > LEVEL_NAME.len() as i64 - 1 {
        Ok("vzdálený příbuzný".to_owned())
    } else {
        Ok(format!("bratranec {} stupně", at(&LEVEL_NAME, level)?))
    }
}

fn get_female_cousin(level: i64) -> Result<String, Raise> {
    if level > LEVEL_NAME.len() as i64 - 1 {
        Ok("vzdálená příbuzná".to_owned())
    } else {
        Ok(format!("sestřenice {} stupně", at(&LEVEL_NAME, level)?))
    }
}

fn get_father(level: i64) -> Result<String, Raise> {
    level_or(&FATHER_LEVEL, level, "vzdálený příbuzný")
}

fn get_son(level: i64) -> Result<String, Raise> {
    level_or(&SON_LEVEL, level, "vzdálený potomek")
}

fn get_mother(level: i64) -> Result<String, Raise> {
    level_or(&MOTHER_LEVEL, level, "vzdálený předek")
}

fn get_daughter(level: i64) -> Result<String, Raise> {
    level_or(&DAUGHTER_LEVEL, level, "vzdálený potomek")
}

fn get_aunt(level: i64) -> Result<String, Raise> {
    level_or(&SISTER_LEVEL, level, "vzdálený předek")
}

fn get_uncle(level: i64) -> Result<String, Raise> {
    level_or(&BROTHER_LEVEL, level, "vzdálený předek")
}

fn get_nephew(level: i64) -> Result<String, Raise> {
    level_or(&NEPHEW_LEVEL, level, "vzdálený potomek")
}

fn get_niece(level: i64) -> Result<String, Raise> {
    level_or(&NIECE_LEVEL, level, "vzdálený potomek")
}

/// `get_relationship(secondRel, firstRel, orig_person_gender, other_person_gender)[0]`.
fn get_relationship(
    second_rel: i64,
    first_rel: i64,
    other_gender: Gender,
) -> Result<String, Raise> {
    let male = other_gender == MALE;
    if first_rel == 0 {
        if second_rel == 0 {
            Ok(String::new())
        } else if male {
            get_father(second_rel)
        } else {
            get_mother(second_rel)
        }
    } else if second_rel == 0 {
        if male {
            get_son(first_rel)
        } else {
            get_daughter(first_rel)
        }
    } else if first_rel == 1 {
        if male {
            get_uncle(second_rel)
        } else {
            get_aunt(second_rel)
        }
    } else if second_rel == 1 {
        if male {
            get_nephew(first_rel - 1)
        } else {
            get_niece(first_rel - 1)
        }
    } else if first_rel == 2 && second_rel == 2 {
        Ok(if male {
            "vlastní bratranec"
        } else {
            "vlastní sestřenice"
        }
        .to_owned())
    } else if (first_rel == 3 && second_rel == 2) || (first_rel == 2 && second_rel == 3) {
        Ok(if male {
            "bratranec druhého stupně"
        } else {
            "sestřenice druhého stupně"
        }
        .to_owned())
    } else if male {
        if first_rel + second_rel > LEVEL_NAME.len() as i64 - 1 {
            get_male_cousin(first_rel + second_rel)
        } else {
            Ok("vzdálený bratranec".to_owned())
        }
    } else if first_rel + second_rel > LEVEL_NAME.len() as i64 - 1 {
        get_female_cousin(first_rel + second_rel)
    } else {
        Ok("vzdálená sestřenice".to_owned())
    }
}

/// `RelationshipCalculator`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RelationshipCalculator;

impl Language for RelationshipCalculator {
    fn get_single_relationship_string(
        &self,
        ga: i64,
        gb: i64,
        _gender_a: Gender,
        gender_b: Gender,
        _reltocommon_a: &str,
        _reltocommon_b: &str,
        _only_birth: bool,
        _in_law_a: bool,
        _in_law_b: bool,
    ) -> Result<String, Raise> {
        get_relationship(ga, gb, gender_b)
    }

    fn get_sibling_relationship_string(
        &self,
        _sib_type: i64,
        _gender_a: Gender,
        gender_b: Gender,
        _in_law_a: bool,
        _in_law_b: bool,
    ) -> Result<String, Raise> {
        get_relationship(1, 1, gender_b)
    }
}
