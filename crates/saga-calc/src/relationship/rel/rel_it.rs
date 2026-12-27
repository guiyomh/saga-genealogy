//! Port of gramps/plugins/rel/rel_it.py
//!
//! The Italian relationship calculator: articles in the strings ("il padre", "la zia"), " adottivo"/" adottiva" as the step marker and " acquisito"/" acquisita" as the in-law marker, both filled with the gender ending in a second `% {"gen": …}` formatting pass, and cousins named by degree. The plural and partner strings are the base class's.
//!
//! Kept as in Gramps: in `get_single_relationship_string`, the brother-in-law strings of the `Gb == 1` branch ("il cognato", …) are overwritten by the uncle/aunt string just after, so they never show; `get_male_cousin` and `get_female_cousin` have no space between "grado" and the parenthesis.
//!
//! Not ported: the old API `get_relationship(db, orig_person, other_person)`, which calls `get_relationship_distance_new` with the database and which nothing in Gramps 6 calls (none of the four strings methods reaches it); `get_parents`, which nothing calls either; the table `_level_m`, which nothing reads; and the `__main__` test code.

use crate::relationship::{
    FEMALE, HALF_SIB_FATHER, HALF_SIB_MOTHER, Language, MALE, NORM_SIB, Raise, STEP_SIB,
    UNKNOWN_SIB, fill,
};
use saga_model::person::Gender;

/// `RelationshipCalculator`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RelationshipCalculator;

/// `RelationshipCalculator.INLAW`.
const INLAW: &str = " acquisit%(gen)s";

/// `RelationshipCalculator.STEP`.
const STEP: &str = " adottiv%(gen)s";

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

/// The second formatting pass, `% {"gen": gen}`; `ending` is Gramps' `gen`, a reserved word in Rust 2024.
fn gen_fill(s: &str, ending: &str) -> String {
    s.replace("%(gen)s", ending)
}

/// `table[level] % {"step": step, "inlaw": inlaw} % {"gen": gen}`.
fn level_fill(
    table: &[&str],
    level: i64,
    step: &str,
    inlaw: &str,
    ending: &str,
) -> Result<String, Raise> {
    Ok(gen_fill(&fill(item(table, level)?, step, inlaw), ending))
}

/// `get_father`.
fn get_father(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    let ending = "o";
    if level < len(&FATHER_LEVEL) {
        level_fill(&FATHER_LEVEL, level, step, inlaw, ending)
    } else if level < len(&LEVEL) {
        let level_f = item(&LEVEL_F, level)?;
        Ok(gen_fill(
            &format!("il nonno{step}{inlaw} della {level_f} generazione"),
            ending,
        ))
    } else {
        Ok(gen_fill(
            &format!("l'avo{step}{inlaw} ({level} generazioni)"),
            ending,
        ))
    }
}

/// `get_mother`.
fn get_mother(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    let ending = "a";
    if level < len(&FATHER_LEVEL) {
        level_fill(&MOTHER_LEVEL, level, step, inlaw, ending)
    } else if level < len(&LEVEL) {
        let level_f = item(&LEVEL_F, level)?;
        Ok(gen_fill(
            &format!("la nonna{step}{inlaw} della {level_f} generazione"),
            ending,
        ))
    } else {
        Ok(gen_fill(
            &format!("l'ava{step}{inlaw} ({level} generazioni)"),
            ending,
        ))
    }
}

/// `get_parent_unknown`.
fn get_parent_unknown(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    let ending = "o/a";
    if level == 1 {
        Ok(gen_fill(&format!("uno dei genitori{step}{inlaw}"), ending))
    } else if level < len(&FATHER_LEVEL) {
        level_fill(&MOTHER_LEVEL, level, step, inlaw, ending)
    } else if level < len(&LEVEL) {
        let level_f = item(&LEVEL_F, level)?;
        Ok(gen_fill(
            &format!("nonno/a{step}{inlaw} della {level_f} generazione"),
            ending,
        ))
    } else {
        Ok(gen_fill(
            &format!("l'ava{step}{inlaw} ({level} generazioni)"),
            ending,
        ))
    }
}

/// `get_son`.
fn get_son(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    let ending = "o";
    if level < len(&SON_LEVEL) {
        level_fill(&SON_LEVEL, level, step, inlaw, ending)
    } else if level < len(&LEVEL) {
        let level_f = item(&LEVEL_F, level)?;
        Ok(gen_fill(
            &format!("il nipote{step}{inlaw} diretto della {level_f} generazione"),
            ending,
        ))
    } else {
        Ok(gen_fill(
            &format!("il discendente{step}{inlaw} diretto ({level} generazioni)"),
            ending,
        ))
    }
}

/// `get_daughter`.
fn get_daughter(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    let ending = "a";
    if level < len(&DAUGHTER_LEVEL) {
        level_fill(&DAUGHTER_LEVEL, level, step, inlaw, ending)
    } else if level < len(&LEVEL) {
        let level_f = item(&LEVEL_F, level)?;
        Ok(gen_fill(
            &format!("la nipote{step}{inlaw} diretta della {level_f} generazione"),
            ending,
        ))
    } else {
        Ok(gen_fill(
            &format!("la discendente{step}{inlaw} diretta ({level} generazioni)"),
            ending,
        ))
    }
}

/// `get_uncle`.
fn get_uncle(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    let ending = "o";
    if level < len(&BROTHER_LEVEL) {
        level_fill(&BROTHER_LEVEL, level, step, inlaw, ending)
    } else if level < len(&LEVEL) {
        let level_f = item(&LEVEL_F, level)?;
        Ok(gen_fill(
            &format!("lo zio{step}{inlaw} della {level_f} generazione"),
            ending,
        ))
    } else {
        Ok(gen_fill(
            &format!("uno zio{step}{inlaw} lontano ({level} generazioni)"),
            ending,
        ))
    }
}

/// `get_aunt`.
fn get_aunt(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    let ending = "a";
    if level < len(&BROTHER_LEVEL) {
        level_fill(&SISTER_LEVEL, level, step, inlaw, ending)
    } else if level < len(&LEVEL) {
        let level_f = item(&LEVEL_F, level)?;
        Ok(gen_fill(
            &format!("la zia{step}{inlaw} della {level_f} generazione"),
            ending,
        ))
    } else {
        Ok(gen_fill(
            &format!("una zia{step}{inlaw} lontana ({level} generazioni)"),
            ending,
        ))
    }
}

/// `get_nephew`.
fn get_nephew(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    let ending = "o";
    if level < len(&NEPHEW_LEVEL) {
        level_fill(&NEPHEW_LEVEL, level, step, inlaw, ending)
    } else if level < len(&LEVEL) {
        let level_f = item(&LEVEL_F, level)?;
        Ok(gen_fill(
            &format!("il nipote{step}{inlaw} della {level_f} generazione"),
            ending,
        ))
    } else {
        Ok(gen_fill(
            &format!("un nipote{step}{inlaw} lontano ({level} generazioni)"),
            ending,
        ))
    }
}

/// `get_niece`.
fn get_niece(level: i64, step: &str, inlaw: &str) -> Result<String, Raise> {
    let ending = "a";
    if level < len(&NEPHEW_LEVEL) {
        level_fill(&NIECE_LEVEL, level, step, inlaw, ending)
    } else if level < len(&LEVEL) {
        let level_f = item(&LEVEL_F, level)?;
        Ok(gen_fill(
            &format!("la nipote{step}{inlaw} della {level_f} generazione"),
            ending,
        ))
    } else {
        Ok(gen_fill(
            &format!("una nipote{step}{inlaw} lontana ({level} generazioni)"),
            ending,
        ))
    }
}

/// `get_male_cousin`.
fn get_male_cousin(level_a: i64, level_b: i64, step: &str, inlaw: &str) -> String {
    let level = level_a + level_b - 1;
    gen_fill(
        &format!("il cugino{step}{inlaw} di {level}° grado({level_a}-{level_b})"),
        "o",
    )
}

/// `get_female_cousin`.
fn get_female_cousin(level_a: i64, level_b: i64, step: &str, inlaw: &str) -> String {
    let level = level_a + level_b - 1;
    gen_fill(
        &format!("la cugina{step}{inlaw} di {level}° grado({level_a}-{level_b})"),
        "a",
    )
}

impl Language for RelationshipCalculator {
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
        // Gramps first sets a default "un parente lontano", which every branch below overwrites.
        let has_inlaw = !inlaw.is_empty();
        let has_step = !step.is_empty();
        let rel_str = if gb == 0 {
            if ga == 0 {
                "la stessa persona".to_owned()
            } else if ga == 1 && has_inlaw && !has_step {
                if gender_b == MALE {
                    "il suocero".to_owned()
                } else if gender_b == FEMALE {
                    "la suocera".to_owned()
                } else {
                    "uno dei suoceri".to_owned()
                }
            } else if ga == 1 && !has_inlaw && has_step {
                if gender_b == MALE {
                    "il patrigno".to_owned()
                } else if gender_b == FEMALE {
                    "la matrigna".to_owned()
                } else {
                    "uno dei genitori adottivi".to_owned()
                }
            } else if gender_b == MALE {
                get_father(ga, step, inlaw)?
            } else if gender_b == FEMALE {
                get_mother(ga, step, inlaw)?
            } else {
                get_parent_unknown(ga, step, inlaw)?
            }
        } else if ga == 0 {
            if gb == 1 && has_inlaw && !has_step {
                if gender_b == MALE {
                    "il genero".to_owned()
                } else if gender_b == FEMALE {
                    "la nuora".to_owned()
                } else {
                    "genero/nuora".to_owned()
                }
            } else if gender_b == MALE {
                get_son(gb, step, inlaw)?
            } else {
                get_daughter(gb, step, inlaw)?
            }
        } else if gb == 1 {
            // Gramps sets the brother-in-law strings here when `Ga == 1`, then overwrites them at once.
            if gender_b == MALE {
                get_uncle(ga, step, inlaw)?
            } else {
                get_aunt(ga, step, inlaw)?
            }
        } else if ga == 1 {
            if gender_b == MALE {
                get_nephew(gb - 1, step, inlaw)?
            } else {
                get_niece(gb - 1, step, inlaw)?
            }
        } else if gender_b == MALE {
            get_male_cousin(gb - 1, ga - 1, step, inlaw)
        } else {
            get_female_cousin(gb - 1, ga - 1, step, inlaw)
        };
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
            if !inlaw {
                if gender_b == MALE {
                    get_uncle(1, "", "")
                } else {
                    get_aunt(1, "", "")
                }
            } else if gender_b == MALE {
                Ok("il cognato".to_owned())
            } else if gender_b == FEMALE {
                Ok("la cognata".to_owned())
            } else {
                Ok("il cognato/a".to_owned())
            }
        } else if sib_type == HALF_SIB_FATHER || sib_type == HALF_SIB_MOTHER || sib_type == STEP_SIB
        {
            // Italian has no difference between half and step sibling.
            let rel_str = if !inlaw {
                if gender_b == MALE {
                    "il fratellastro"
                } else if gender_b == FEMALE {
                    "la sorellastra"
                } else {
                    "il fratellastro/sorellastra"
                }
            } else if gender_b == MALE {
                "il fratellastro acquisito"
            } else if gender_b == FEMALE {
                "la sorellastra acquisita"
            } else {
                "il fratellastro/sorellastra acquisito/a"
            };
            Ok(rel_str.to_owned())
        } else {
            // `rel_str` is never assigned: Python raises `UnboundLocalError`.
            Err(Raise("UnboundLocalError"))
        }
    }
}

/// `_level`.
const LEVEL: [&str; 21] = [
    "",
    "prim%(gen)s",
    "second%(gen)s",
    "terz%(gen)s",
    "quart%(gen)s",
    "quint%(gen)s",
    "sest%(gen)s",
    "settim%(gen)s",
    "ottav%(gen)s",
    "non%(gen)s",
    "decim%(gen)s",
    "undicesim%(gen)s",
    "dodicesim%(gen)s",
    "tredicesim%(gen)s",
    "quattordicesim%(gen)s",
    "quindicesim%(gen)s",
    "sedicesim%(gen)s",
    "diciasettesim%(gen)s",
    "diciottesim%(gen)s",
    "diciannovesim%(gen)s",
    "ventesim%(gen)s",
];

/// `_level_f`.
const LEVEL_F: [&str; 21] = [
    "",
    "prima",
    "seconda",
    "terza",
    "quarta",
    "quinta",
    "sesta",
    "settima",
    "ottava",
    "nona",
    "decima",
    "undicesima",
    "dodicesima",
    "tredicesima",
    "quattordicesima",
    "quindicesima",
    "sedicesima",
    "diciasettesima",
    "diciottesima",
    "diciannovesima",
    "ventesima",
];

/// `_father_level`.
const FATHER_LEVEL: [&str; 5] = [
    "",
    "il padre%(step)s%(inlaw)s",
    "il nonno%(step)s%(inlaw)s",
    "il bisnonno%(step)s%(inlaw)s",
    "il trisnonno%(step)s%(inlaw)s",
];

/// `_mother_level`.
const MOTHER_LEVEL: [&str; 5] = [
    "",
    "la madre%(step)s%(inlaw)s",
    "la nonna%(step)s%(inlaw)s",
    "la bisnonna%(step)s%(inlaw)s",
    "la trisnonna%(step)s%(inlaw)s",
];

/// `_son_level`.
const SON_LEVEL: [&str; 4] = [
    "",
    "il figlio%(step)s%(inlaw)s",
    "il nipote%(step)s%(inlaw)s diretto",
    "il pronipote%(step)s%(inlaw)s diretto",
];

/// `_daughter_level`.
const DAUGHTER_LEVEL: [&str; 4] = [
    "",
    "la figlia%(step)s%(inlaw)s",
    "la nipote%(step)s%(inlaw)s diretta",
    "la pronipote%(step)s%(inlaw)s diretta",
];

/// `_brother_level`.
const BROTHER_LEVEL: [&str; 4] = [
    "",
    "il fratello%(step)s%(inlaw)s",
    "lo zio%(step)s%(inlaw)s",
    "il prozio%(step)s%(inlaw)s",
];

/// `_sister_level`.
const SISTER_LEVEL: [&str; 4] = [
    "",
    "la sorella%(step)s%(inlaw)s",
    "la zia%(step)s%(inlaw)s",
    "la prozia%(step)s%(inlaw)s",
];

/// `_nephew_level`.
const NEPHEW_LEVEL: [&str; 3] = [
    "",
    "il nipote%(step)s%(inlaw)s",
    "il pronipote%(step)s%(inlaw)s",
];

/// `_niece_level`.
const NIECE_LEVEL: [&str; 3] = [
    "",
    "la nipote%(step)s%(inlaw)s",
    "la pronipote%(step)s%(inlaw)s",
];
