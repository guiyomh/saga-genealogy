//! Port of gramps/plugins/rel/rel_sl.py
//!
//! The Slovenian relationship calculator. It overrides `get_single_relationship_string`, `get_sibling_relationship_string` and `get_plural_relationship_string` with its own level tables and the "n-krat-pra-" forms of distant generations; the partner strings stay those of the English base class.
//!
//! Not ported: the `__main__` test code, replaced by the oracle fixture.

use crate::relationship::{
    FEMALE, HALF_SIB_FATHER, HALF_SIB_MOTHER, Language, MALE, Raise, STEP_SIB,
};
use saga_model::person::Gender;

const ANCESTORS: [&str; 4] = ["", "starš", "stari starš", "prastari starš"];
const FATHERS: [&str; 5] = ["", "oče", "ded", "praded", "prapraded"];
const MOTHERS: [&str; 5] = ["", "mati", "babica", "prababica", "praprababica"];
const DESCENDANTS: [&str; 5] = [
    "",
    "otrok",
    "vnuk(inja)",
    "pravnuk(inja)",
    "prapravnuk(inja)",
];
const SONS: [&str; 5] = ["", "sin", "vnuk", "pravnuk", "prapravnuk"];
const DAUGHTERS: [&str; 5] = ["", "hči", "vnukinja", "pravnukinja", "prapravnukinja"];
const MALE_COUSINS: [&str; 4] = ["", "brat", "bratranec", "mali bratranec"];
const FEMALE_COUSINS: [&str; 4] = ["", "sestra", "sestrična", "mala sestrična"];
const SOME_COUSINS: [&str; 4] = [
    "",
    "brat ali sestra",
    "bratranec ali sestrična",
    "mali bratranec ali mala sestrična",
];
const AUNTS: [&str; 5] = ["", "teta", "stara teta", "prateta", "praprateta"];
const UNCLES: [&str; 5] = ["", "stric", "stari stric", "prastric", "praprastric"];
const NIECES: [&str; 4] = ["", "nečakinja", "pranečakinja", "prapranečakinja"];
const NEPHEWS: [&str; 4] = ["", "nečak", "pranečak", "prapranečak"];

// plural
const CHILDREN: [&str; 5] = ["", "otroci", "vnuki", "pravnuki", "prapravnuki"];
const PARENTS: [&str; 5] = ["", "starši", "stari starši", "prastarši", "praprastarši"];
const SIBLINGS: [&str; 6] = [
    "",
    "sorojenci",
    "strici",
    "stari strici",
    "prastrici",
    "praprastrici",
];
const NEPH_NIEC: [&str; 4] = ["", "nečaki", "pranečaki", "prapranečaki"];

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

/// The shape of `getAncestor`, `getFather`, …: `table[level]`, else `"%s-krat-pra-<word>" % (level - 2)`.
fn by_level(table: &[&'static str], level: i64, word: &str) -> Result<String, Raise> {
    if level > table.len() as i64 - 1 {
        Ok(format!("{}-krat-pra-{word}", level - 2))
    } else {
        at(table, level).map(str::to_owned)
    }
}

/// The shape of `getMaleCousin`, …: `table[level]`, else `"<word> v %s. kolenu" % (level * 2)`.
fn cousin(table: &[&'static str], level: i64, word: &str) -> Result<String, Raise> {
    if level > table.len() as i64 - 1 {
        Ok(format!("{word} v {}. kolenu", level * 2))
    } else {
        at(table, level).map(str::to_owned)
    }
}

/// `getSuffix`.
fn get_suffix(distance: i64, level: i64) -> String {
    // distance-level = 2Gb <=> Gb=1
    if distance - level == 2 || distance < 6 {
        String::new()
    } else {
        format!(" v {distance}. kolenu")
    }
}

/// The shape of `getAunt`, `getUncle`, `getNiece` and `getNephew`.
fn collateral(
    table: &[&'static str],
    distance: i64,
    level: i64,
    small: &str,
    word: &str,
    shift: i64,
) -> Result<String, Raise> {
    if distance == 5 && level == 1 {
        Ok(small.to_owned())
    } else if level > table.len() as i64 - 1 {
        Ok(format!(
            "{}-krat-pra-{word}{}",
            level - shift,
            get_suffix(distance, level)
        ))
    } else {
        Ok(format!(
            "{}{}",
            at(table, level)?,
            get_suffix(distance, level)
        ))
    }
}

/// `getAncestor`.
fn get_ancestor(level: i64) -> Result<String, Raise> {
    by_level(&ANCESTORS, level, "prednik")
}

/// `getFather`.
fn get_father(level: i64) -> Result<String, Raise> {
    by_level(&FATHERS, level, "ded")
}

/// `getMother`.
fn get_mother(level: i64) -> Result<String, Raise> {
    by_level(&MOTHERS, level, "babica")
}

/// `getSon`.
fn get_son(level: i64) -> Result<String, Raise> {
    by_level(&SONS, level, "vnuk")
}

/// `getDaughter`.
fn get_daughter(level: i64) -> Result<String, Raise> {
    by_level(&DAUGHTERS, level, "vnukinja")
}

/// `getDescendant`.
fn get_descendant(level: i64) -> Result<String, Raise> {
    by_level(&DESCENDANTS, level, "vnuk(inja)")
}

/// `getMaleCousin`.
fn get_male_cousin(level: i64) -> Result<String, Raise> {
    cousin(&MALE_COUSINS, level, "bratranec")
}

/// `getFemaleCousin`.
fn get_female_cousin(level: i64) -> Result<String, Raise> {
    cousin(&FEMALE_COUSINS, level, "sestrična")
}

/// `getSomeCousin`.
fn get_some_cousin(level: i64) -> Result<String, Raise> {
    cousin(&SOME_COUSINS, level, "bratranec ali sestrična")
}

/// `getAunt`.
fn get_aunt(distance: i64, level: i64) -> Result<String, Raise> {
    collateral(&AUNTS, distance, level, "mala teta", "teta", 2)
}

/// `getUncle`.
fn get_uncle(distance: i64, level: i64) -> Result<String, Raise> {
    collateral(&UNCLES, distance, level, "mali stric", "stric", 2)
}

/// `getNiece`.
fn get_niece(distance: i64, level: i64) -> Result<String, Raise> {
    collateral(&NIECES, distance, level, "mala nečakinja", "nečakinja", 1)
}

/// `getNephew`.
fn get_nephew(distance: i64, level: i64) -> Result<String, Raise> {
    collateral(&NEPHEWS, distance, level, "mali nečak", "nečak", 1)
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
        if gb == 0 {
            if ga == 0 {
                Ok("ista oseba".to_owned())
            } else if gender_b == MALE {
                get_father(ga)
            } else if gender_b == FEMALE {
                get_mother(ga)
            } else {
                get_ancestor(ga)
            }
        } else if ga == 0 {
            if gender_b == MALE {
                get_son(gb)
            } else if gender_b == FEMALE {
                get_daughter(gb)
            } else {
                get_descendant(gb)
            }
        } else if ga == gb {
            if gender_b == MALE {
                get_male_cousin(gb)
            } else if gender_b == FEMALE {
                get_female_cousin(gb)
            } else {
                get_some_cousin(gb)
            }
        } else if ga > gb {
            if gender_b == FEMALE {
                get_aunt(ga + gb, ga - gb)
            } else {
                // we'll use male for unknown sex
                get_uncle(ga + gb, ga - gb)
            }
        } else if gender_b == FEMALE {
            get_niece(ga + gb, gb - ga)
        } else {
            // we'll use male for unknown sex
            get_nephew(ga + gb, gb - ga)
        }
    }

    fn get_sibling_relationship_string(
        &self,
        sib_type: i64,
        _gender_a: Gender,
        gender_b: Gender,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let gender = gender_b; // we don't need gender_a
        let inlaw = in_law_a || in_law_b;
        let prefix = if sib_type == HALF_SIB_MOTHER || sib_type == HALF_SIB_FATHER {
            "pol"
        } else {
            ""
        };
        let rel_str = if sib_type < STEP_SIB {
            // ie. NORM_SIB or one of HALF_SIBs
            if !inlaw {
                if gender == MALE {
                    format!("{prefix}brat")
                } else if gender == FEMALE {
                    format!("{prefix}sestra")
                } else {
                    format!("{prefix}brat ali {prefix}sestra")
                }
            } else if gender == MALE {
                format!("{prefix}svak")
            } else if gender == FEMALE {
                format!("{prefix}svakinja")
            } else {
                format!("{prefix}svak ali {prefix}svakinja")
            }
        } else {
            String::new()
        };
        Ok(rel_str)
    }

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
        let distance = ga + gb;
        let mut rel_str;
        if ga == 0 {
            // These are descendants
            rel_str = if gb < CHILDREN.len() as i64 {
                at(&CHILDREN, gb)?.to_owned()
            } else {
                format!("{}-krat-pra-vnuki", gb - 2)
            };
        } else if gb == 0 {
            // These are parents/grand parents
            rel_str = if ga < PARENTS.len() as i64 {
                at(&PARENTS, ga)?.to_owned()
            } else {
                format!("{}-krat-pra-starši", ga - 2)
            };
        } else if gb == 1 {
            // These are siblings/aunts/uncles
            rel_str = if ga < SIBLINGS.len() as i64 {
                at(&SIBLINGS, ga)?.to_owned()
            } else {
                format!("{}-krat-pra-strici", ga - 2)
            };
        } else if ga == 1 {
            // These are nieces/nephews
            rel_str = if gb < NEPH_NIEC.len() as i64 {
                at(&NEPH_NIEC, gb)?.to_owned()
            } else {
                format!("{}-krat-pra-nečaki", gb - 1)
            };
        } else if ga == gb {
            // These are cousins in the same generation
            rel_str = if ga == 2 {
                "bratranci".to_owned()
            } else if ga == 3 {
                "mali bratranci".to_owned()
            } else {
                format!("bratranci v {distance}. kolenu")
            };
        } else if ga > gb {
            // These are cousins in different generations with the second person being in a higher generation from the common ancestor than the first person.
            let level = ga - gb;
            rel_str = if distance == 5 {
                "mali strici".to_owned()
            } else if level < SIBLINGS.len() as i64 - 1 {
                // len-1 and level+1 to skip the siblings in uncles' levels
                format!("{} v {distance}. kolenu", at(&SIBLINGS, level + 1)?)
            } else {
                format!("{}-krat-pra-strici v {distance}. kolenu", level - 2)
            };
        } else {
            // These are cousins in different generations with the second person being in a lower generation from the common ancestor than the first person.
            let level = gb - ga;
            rel_str = if distance == 5 {
                "mali nečaki".to_owned()
            } else if level < NEPH_NIEC.len() as i64 {
                format!("{} v {distance}. kolenu", at(&NEPH_NIEC, level)?)
            } else {
                format!("{}-krat-pra-nečaki v {distance}. kolenu", level - 1)
            };
        }
        if in_law_b {
            rel_str = format!("zakonci, ki jih imajo {rel_str}");
        }
        Ok(rel_str)
    }
}
