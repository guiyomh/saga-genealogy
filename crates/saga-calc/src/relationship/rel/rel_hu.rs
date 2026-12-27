//! Port of gramps/plugins/rel/rel_hu.py
//!
//! The Hungarian relationship calculator. It overrides `get_single_relationship_string` and `get_sibling_relationship_string`, which both go through the module's own `get_relationship(secondRel, firstRel, orig_person, other_person, in_law_a, in_law_b)`; the plural and partner strings stay those of the English base class. Gramps' quirks are kept: the in-law test reads `in_law_a or in_law_a`, so `in_law_b` never counts, and `get_age_comp` always answers 0, so a sibling is always "testvére".
//!
//! Deviation: Gramps' `get_daughter` returns `None` for a level of 2 or more (its last branch tests `level <= len([level])`, that is `level <= 1`), so the single string of a female or unknown descendant two or more generations down is `None` in Gramps. The `Language` trait returns a `String`, so the port gives the empty string there; `get_relationship` keeps the `None` as an `Option` up to the trait boundary.
//!
//! Not ported: `get_parents`, `is_fathermother_in_law` and `is_brothersister_in_law`, which nothing calls (old API), and the `__main__` test code, replaced by the oracle fixture.

use crate::relationship::{FEMALE, Language, MALE, Raise};
use saga_model::person::Gender;

/// `get_father`.
fn get_father(level: i64) -> String {
    match level {
        0 => String::new(),
        1 => "apja".to_owned(),
        2 => "nagyapja".to_owned(),
        3 => "dédapja".to_owned(),
        4 => "ükapja".to_owned(),
        _ => format!("{level}. ükapja"),
    }
}

/// `get_mother`.
fn get_mother(level: i64) -> String {
    match level {
        0 => String::new(),
        1 => "anyja".to_owned(),
        2 => "nagyanyja".to_owned(),
        3 => "dédanyja".to_owned(),
        4 => "ükanyja".to_owned(),
        _ => format!("{level}. ükanyja"),
    }
}

/// `get_son`.
fn get_son(level: i64) -> String {
    match level {
        0 => String::new(),
        1 => "fia".to_owned(),
        2 => "unokája".to_owned(),
        3 => "dédunokája".to_owned(),
        4 => "ükunokája".to_owned(),
        _ => format!("{level}. unokája"),
    }
}

/// `get_daughter`: `None` past the first level, as in Gramps, where `level <= len([level])` holds only for `level <= 1`.
fn get_daughter(level: i64) -> Option<String> {
    if level == 0 {
        Some(String::new())
    } else if level == 1 {
        Some("lánya".to_owned())
    } else if level <= 1 {
        Some(get_son(level))
    } else {
        None
    }
}

/// `get_uncle`.
fn get_uncle(level: i64) -> String {
    match level {
        0 => String::new(),
        1 => "testvére".to_owned(),
        2 => "nagybátyja".to_owned(),
        _ => format!("{level}. nagybátyja"),
    }
}

/// `get_aunt`.
fn get_aunt(level: i64) -> String {
    match level {
        0 => String::new(),
        1 => "testvére".to_owned(),
        2 => "nagynénje".to_owned(),
        _ => format!("{level}. nagynénje"),
    }
}

/// `get_nephew`.
fn get_nephew(level: i64) -> String {
    match level {
        0 => String::new(),
        1 => "unokája".to_owned(),
        _ => format!("{level}. unokája"),
    }
}

/// `get_niece`.
fn get_niece(level: i64) -> String {
    get_nephew(level)
}

/// `get_male_cousin`.
fn get_male_cousin(level: i64) -> String {
    match level {
        0 => String::new(),
        1 => "unokatestvére".to_owned(),
        _ => format!("{level}. unokatestvére"),
    }
}

/// `get_female_cousin`.
fn get_female_cousin(level: i64) -> String {
    get_male_cousin(level)
}

/// `get_age_comp`: in the 3.x API the ages of the persons are unknown.
fn get_age_comp() -> i64 {
    0
}

/// `get_age_brother`.
fn get_age_brother(level: i64) -> String {
    match level {
        0 => "testvére",
        1 => "öccse",
        _ => "bátyja",
    }
    .to_owned()
}

/// `get_age_sister`.
fn get_age_sister(level: i64) -> String {
    match level {
        0 => "testvére",
        1 => "húga",
        _ => "nővére",
    }
    .to_owned()
}

/// `get_relationship(...)[0]`; `orig_person` and `other_person` are genders.
fn get_relationship(
    second_rel: i64,
    first_rel: i64,
    orig_person: Gender,
    other_person: Gender,
    in_law_a: bool,
) -> Option<String> {
    // Gramps tests `in_law_a or in_law_a`.
    if in_law_a {
        if first_rel == 0 && second_rel == 0 {
            return Some(
                if other_person == MALE {
                    "apósa"
                } else if other_person == FEMALE {
                    "anyósa"
                } else {
                    "apósa vagy anyósa"
                }
                .to_owned(),
            );
        } else if second_rel == 0 {
            return Some(
                if orig_person == MALE {
                    "veje"
                } else if orig_person == FEMALE {
                    "menye"
                } else {
                    "veje vagy menye"
                }
                .to_owned(),
            );
        } else if first_rel == 1 {
            return Some(
                if other_person == MALE {
                    "sógora"
                } else if other_person == FEMALE {
                    "sógornője"
                } else {
                    "sógora vagy sógornője"
                }
                .to_owned(),
            );
        }
    }

    if first_rel == 0 {
        if second_rel == 0 {
            Some(String::new())
        } else if other_person == MALE {
            Some(get_father(second_rel))
        } else {
            Some(get_mother(second_rel))
        }
    } else if second_rel == 0 {
        if other_person == MALE {
            Some(get_son(first_rel))
        } else {
            get_daughter(first_rel)
        }
    } else if first_rel == 1 {
        if other_person == MALE {
            if second_rel == 1 {
                Some(get_age_brother(get_age_comp()))
            } else {
                Some(get_uncle(second_rel))
            }
        } else if second_rel == 1 {
            Some(get_age_sister(get_age_comp()))
        } else {
            Some(get_aunt(second_rel))
        }
    } else if second_rel == 1 {
        if other_person == MALE {
            Some(get_nephew(first_rel - 1))
        } else {
            Some(get_niece(first_rel - 1))
        }
    } else if other_person == MALE {
        Some(get_male_cousin(first_rel - 1))
    } else {
        Some(get_female_cousin(first_rel - 1))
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
        gender_a: Gender,
        gender_b: Gender,
        _reltocommon_a: &str,
        _reltocommon_b: &str,
        _only_birth: bool,
        in_law_a: bool,
        _in_law_b: bool,
    ) -> Result<String, Raise> {
        // Deviation: Gramps' `None` becomes the empty string.
        Ok(get_relationship(ga, gb, gender_a, gender_b, in_law_a).unwrap_or_default())
    }

    fn get_sibling_relationship_string(
        &self,
        _sib_type: i64,
        gender_a: Gender,
        gender_b: Gender,
        in_law_a: bool,
        _in_law_b: bool,
    ) -> Result<String, Raise> {
        Ok(get_relationship(1, 1, gender_a, gender_b, in_law_a).unwrap_or_default())
    }
}
