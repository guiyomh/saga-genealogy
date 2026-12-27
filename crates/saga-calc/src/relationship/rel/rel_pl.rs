//! Port of gramps/plugins/rel/rel_pl.py
//!
//! The Polish relationship calculator. It overrides `get_single_relationship_string`, `get_plural_relationship_string` and `get_sibling_relationship_string`, with its own level helpers (`get_son`, `get_father`, …); grandparents get their line "po mieczu" (by the father) or "po kądzieli" (by the mother) from the path to the common ancestor, and uncles, aunts, nephews and nieces get the word of the parent they come through.
//!
//! Gramps' quirks are kept: the conditions joined with `&` read every index of the path, so a path too short raises `IndexError` even where a first test fails; for a nephew or niece, a second `if` chain overrides the first one's names for the children of a brother, so the first chain and its tables are not ported; a great-uncle or great-aunt on the mother's side takes the name of the father's side table.
//!
//! Not ported: the `__main__` test code, replaced by the oracle fixture.

use crate::relationship::{
    FEMALE, HALF_SIB_FATHER, HALF_SIB_MOTHER, INLAW, Language, MALE, NORM_SIB, REL_FATHER,
    REL_MOTHER, Raise, STEP_SIB, UNKNOWN_SIB,
};
use saga_model::person::Gender;

const LEVEL_NAME: [&str; 20] = [
    "pierwszego",
    "drugiego",
    "trzeciego",
    "czwartego",
    "piątego",
    "szóstego",
    "siódmego",
    "ósmego",
    "dziewiątego",
    "dziesiątego",
    "jedenastego",
    "dwunastego",
    "trzynastego",
    "czternastego",
    "piętnastego",
    "szesnastego",
    "siedemnastego",
    "osiemnastego",
    "dziewiętnastego",
    "dwudziestego",
];

const FATHER_LEVEL: [&str; 11] = [
    "",
    "ojciec",
    "dziadek",
    "pradziadek",
    "prapradziadek",
    "praprapradziadek",
    "prapraprapradziadek",
    "praprapraprapradziadek",
    "prapraprapraprapradziadek",
    "praprapraprapraprapradziadek",
    "prapraprapraprapraprapradziadek",
];

const MOTHER_LEVEL: [&str; 11] = [
    "",
    "matka",
    "babcia",
    "prababcia",
    "praprababcia",
    "prapraprababcia",
    "praprapraprababcia",
    "prapraprapraprababcia",
    "praprapraprapraprababcia",
    "prapraprapraprapraprababcia",
    "praprapraprapraprapraprababcia",
];

const SON_LEVEL: [&str; 11] = [
    "",
    "syn",
    "wnuk",
    "prawnuk",
    "praprawnuk",
    "prapraprauwnuk",
    "praprapraprauwnuk",
    "prapraprapraprawnuk",
    "praprapraprapraprawnuk",
    "prapraprapraprapraprawnuk",
    "praprapraprapraprapraprawnuk",
];

const DAUGHTER_LEVEL: [&str; 11] = [
    "",
    "córka",
    "wnuczka",
    "prawnuczka",
    "praprawnuczka",
    "prapraprauwnuczka",
    "praprapraprauwnuczka",
    "prapraprapraprawnuczka",
    "praprapraprapraprawnuczka",
    "prapraprapraprapraprawnuczka",
    "praprapraprapraprapraprawnuczka",
];

const SISTER_LEVEL_OF_MALE: [&str; 12] = [
    "",
    "siostra",
    "ciotka stryjeczna",
    "babcia stryjeczna",
    "prababcia stryjeczna",
    "praprababcia stryjeczna",
    "prapraprababcia stryjeczna",
    "praprapraprababcia stryjeczna",
    "prapraprapraprababcia stryjeczna",
    "praprapraprapraprababcia stryjeczna",
    "prapraprapraprapraprababcia stryjeczna",
    "praprapraprapraprapraprababcia stryjeczna",
];

const SISTER_LEVEL_OF_FEMALE: [&str; 12] = [
    "",
    "siostra",
    "ciotka",
    "babcia cioteczna",
    "prababcia cioteczna",
    "praprababcia cioteczna",
    "prapraprababcia cioteczna",
    "praprapraprababcia cioteczna",
    "prapraprapraprababcia cioteczna",
    "praprapraprapraprababcia cioteczna",
    "prapraprapraprapraprababcia cioteczna",
    "praprapraprapraprapraprababcia cioteczna",
];

const BROTHER_LEVEL_OF_MALE: [&str; 12] = [
    "",
    "brat",
    "stryj",
    "dziadek stryjeczny",
    "pradziadek stryjeczny",
    "prapradziadek stryjeczny",
    "praprapradziadek stryjeczny",
    "prapraprapradziadek stryjeczny",
    "praprapraprapradziadek stryjeczny",
    "prapraprapraprapradziadek stryjeczny",
    "praprapraprapraprapradziadek stryjeczny",
    "prapraprapraprapraprapradziadek stryjeczny",
];

const BROTHER_LEVEL_OF_FEMALE: [&str; 12] = [
    "",
    "brat",
    "wuj",
    "dziadek cioteczny",
    "pradziadek cioteczny",
    "prapradziadek cioteczny",
    "praprapradziadek cioteczny",
    "prapraprapradziadek cioteczny",
    "praprapraprapradziadek cioteczny",
    "prapraprapraprapradziadek cioteczny",
    "praprapraprapraprapradziadek cioteczny",
    "prapraprapraprapraprapradziadek cioteczny",
];

const NEPHEW_LEVEL_OF_SISTERS_SON: [&str; 11] = [
    "",
    "siostrzeniec",
    "syn siostrzeńca",
    "wnuk siostrzeńca",
    "prawnuk siostrzeńca",
    "praprawnuk siostrzeńca",
    "prapraprawnuk siostrzeńca",
    "praprapraprawnuk siostrzeńca",
    "prapraprapraprawnuk siostrzeńca",
    "praprapraprapraprawnuk siostrzeńca",
    "prapraprapraprapraprawnuk siostrzeńca",
];

const NEPHEW_LEVEL_OF_SISTERS_DAUGHTER: [&str; 11] = [
    "",
    "siostrzenica",
    "syn siostrzenicy",
    "wnuk siostrzenicy",
    "prawnuk siostrzenicy",
    "praprawnuk siostrzenicy",
    "prapraprawnuk siostrzenicy",
    "praprapraprawnuk siostrzenicy",
    "prapraprapraprawnuk siostrzenicy",
    "praprapraprapraprawnuk siostrzenicy",
    "prapraprapraprapraprawnuk siostrzenicy",
];

// `_nephew_level_of_brothers_son`, `_nephew_level_of_brothers_daughter` and the `_niece_level_of_*` tables are never read in effect (see the nephews of `get_single_relationship_string`): not ported.

/// Python `s[i]` on characters: out of range raises `IndexError`.
fn char_at(s: &str, i: usize) -> Result<char, Raise> {
    s.chars().nth(i).ok_or(Raise("IndexError"))
}

/// A Python index into a table, in range.
fn at<'t>(table: &[&'t str], i: i64) -> &'t str {
    table.get(i as usize).copied().unwrap_or("")
}

/// `get_son`.
fn get_son(level: i64, inlaw: &str) -> String {
    let t_inlaw = if inlaw.is_empty() { "" } else { "przybrany " };
    let len = SON_LEVEL.len() as i64;
    if level >= 0 && level < len {
        format!("{t_inlaw}{}", at(&SON_LEVEL, level))
    } else if level >= len && level - 1 < LEVEL_NAME.len() as i64 {
        format!(
            "{t_inlaw}potomek męski {} pokolenia",
            at(&LEVEL_NAME, level - 1)
        )
    } else {
        format!("{t_inlaw}potomek męski w {level} pokoleniu")
    }
}

/// `get_daughter`.
fn get_daughter(level: i64, inlaw: &str) -> String {
    let (t_inlaw, t_inlaw_m) = if inlaw.is_empty() {
        ("", "")
    } else {
        ("przybrana ", "przybrany ")
    };
    let len = DAUGHTER_LEVEL.len() as i64;
    if level >= 0 && level < len {
        format!("{t_inlaw}{}", at(&DAUGHTER_LEVEL, level))
    } else if level >= len && level - 1 < LEVEL_NAME.len() as i64 {
        format!(
            "{t_inlaw_m}potomek żeński {} pokolenia",
            at(&LEVEL_NAME, level - 1)
        )
    } else {
        format!("{t_inlaw_m}potomek żeński w {level} pokoleniu")
    }
}

/// `get_child_unknown`.
fn get_child_unknown(level: i64, inlaw: &str) -> String {
    let t_inlaw = if inlaw.is_empty() { "" } else { "przybrany " };
    if level == 1 {
        if inlaw.is_empty() {
            "dziecko".to_owned()
        } else {
            "przybrane dziecko".to_owned()
        }
    } else if level >= 1 && level - 1 < LEVEL_NAME.len() as i64 {
        format!("{t_inlaw}potomek {} pokolenia", at(&LEVEL_NAME, level - 1))
    } else {
        format!("{t_inlaw}potomek w {level} pokoleniu")
    }
}

/// `get_sword_distaff`: the line, by the sword or by the distaff, of a grandparent.
fn get_sword_distaff(level: i64, reltocommon: &str, spacebefore: &str) -> Result<String, Raise> {
    let (f, m) = (REL_FATHER, REL_MOTHER);
    Ok(if level <= 1 {
        String::new()
    } else if level == 2 {
        let r0 = char_at(reltocommon, 0)?;
        if r0 == f {
            format!("{spacebefore}po mieczu")
        } else if r0 == m {
            format!("{spacebefore}po kądzieli")
        } else {
            String::new()
        }
    } else if level == 3 {
        let (r0, r1) = (char_at(reltocommon, 0)?, char_at(reltocommon, 1)?);
        if r0 == f && r1 == f {
            format!("{spacebefore}podwójnego miecza")
        } else if r0 == f && r1 == m {
            format!("{spacebefore}raz po mieczu, dalej po kądzieli")
        } else if r0 == m && r1 == f {
            format!("{spacebefore}raz po kądzieli, dalej po mieczu")
        } else if r0 == m && r1 == m {
            format!("{spacebefore}podwójnej kądzieli")
        } else {
            String::new()
        }
    } else if level == 4 {
        let r0 = char_at(reltocommon, 0)?;
        let r1 = char_at(reltocommon, 1)?;
        let r2 = char_at(reltocommon, 2)?;
        // Gramps tests the father's line twice.
        if r0 == f && r1 == f && r2 == f {
            format!("{spacebefore}potrójnego miecza")
        } else {
            String::new()
        }
    } else {
        String::new()
    })
}

/// `get_father`.
fn get_father(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    let t_inlaw = if inlaw.is_empty() { "" } else { "przybrany " };
    let len = FATHER_LEVEL.len() as i64;
    Ok(if level >= 0 && level < len {
        if (2..=4).contains(&level) {
            format!(
                "{t_inlaw}{}{}",
                at(&FATHER_LEVEL, level),
                get_sword_distaff(level, reltocommon, " ")?
            )
        } else {
            format!("{t_inlaw}{}", at(&FATHER_LEVEL, level))
        }
    } else if level >= len && level - 1 < LEVEL_NAME.len() as i64 {
        format!(
            "{t_inlaw}przodek męski {} pokolenia",
            at(&LEVEL_NAME, level - 1)
        )
    } else {
        format!("{t_inlaw}przodek męski w {level} pokoleniu")
    })
}

/// `get_mother`.
fn get_mother(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    let t_inlaw = if inlaw.is_empty() { "" } else { "przybrana " };
    let len = MOTHER_LEVEL.len() as i64;
    Ok(if level >= 0 && level < len {
        if (2..=4).contains(&level) {
            format!(
                "{t_inlaw}{}{}",
                at(&MOTHER_LEVEL, level),
                get_sword_distaff(level, reltocommon, " ")?
            )
        } else {
            format!("{t_inlaw}{}", at(&MOTHER_LEVEL, level))
        }
    } else if level >= len && level - 1 < LEVEL_NAME.len() as i64 {
        format!(
            "{t_inlaw}przodek żeński {} pokolenia",
            at(&LEVEL_NAME, level - 1)
        )
    } else {
        format!("{t_inlaw}przodek żeński w {level} pokoleniu")
    })
}

/// `get_parent_unknown`.
fn get_parent_unknown(level: i64, inlaw: &str) -> String {
    let t_inlaw = if inlaw.is_empty() { "" } else { "przybrany " };
    if level == 1 {
        format!("{t_inlaw}rodzic")
    } else if level > 1 && level - 1 < LEVEL_NAME.len() as i64 {
        format!("{t_inlaw}przodek {} pokolenia", at(&LEVEL_NAME, level - 1))
    } else {
        format!("{t_inlaw}przodek w {level} pokoleniu")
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
        reltocommon_a: &str,
        reltocommon_b: &str,
        only_birth: bool,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let step = !only_birth;
        let inlaw = if in_law_a || in_law_b { INLAW } else { "" };
        let has_inlaw = !inlaw.is_empty();
        let (f, m) = (REL_FATHER, REL_MOTHER);
        let male = gender_b == MALE;
        let female = gender_b == FEMALE;
        let rel_str = if ga == 0 && gb == 0 {
            "ta sama osoba".to_owned()
        } else if ga == 0 {
            if male {
                if has_inlaw && gb == 1 && !step {
                    "zięć".to_owned()
                } else {
                    get_son(gb, inlaw)
                }
            } else if female {
                if has_inlaw && gb == 1 && !step {
                    "synowa".to_owned()
                } else {
                    get_daughter(gb, inlaw)
                }
            } else {
                get_child_unknown(gb, inlaw)
            }
        } else if gb == 0 {
            // Gramps tests `Gb == 1` here, never true: "teść" and "teściowa" are never given.
            if male {
                get_father(ga, reltocommon_a, inlaw)?
            } else if female {
                get_mother(ga, reltocommon_a, inlaw)?
            } else {
                get_parent_unknown(ga, inlaw)
            }
        } else if ga == 1 && gb == 1 {
            if male {
                if has_inlaw && !step {
                    "brat przyrodni".to_owned()
                } else {
                    "brat rodzony".to_owned()
                }
            } else if female {
                if has_inlaw && !step {
                    "siostra przyrodnia".to_owned()
                } else {
                    "siostra rodzony".to_owned()
                }
            } else {
                "brat/siostra".to_owned()
            }
        } else if gb == 1 && ga > 1 {
            if ga == 2 {
                let r0 = char_at(reltocommon_a, 0)?;
                if male && r0 == f {
                    "stryj".to_owned()
                } else if female && r0 == f {
                    "ciotka (tzw. stryjna)".to_owned()
                } else if male && r0 == m {
                    "wuj (wujek)".to_owned()
                } else if female && r0 == m {
                    "ciotka".to_owned()
                } else {
                    "brat lub siostra rodzica".to_owned()
                }
            } else if ga == 3 {
                let r0 = char_at(reltocommon_a, 0)?;
                let r1 = char_at(reltocommon_a, 1)?;
                let by_gender = |male_s: &str, female_s: &str| -> String {
                    if male {
                        male_s.to_owned()
                    } else if female {
                        female_s.to_owned()
                    } else {
                        "rodzeństwo przodka w 2 pokoleniu".to_owned()
                    }
                };
                if r0 == f && (r1 == f || r1 == m) {
                    by_gender(
                        "dziadek stryjeczny (tzw przestryj, stary stryj)",
                        "babcia stryjeczna",
                    )
                } else if r0 == m && r1 == f {
                    by_gender(
                        "dziadek cioteczny (starop. prapociot)",
                        "babcia cioteczna (starop. praciota)",
                    )
                } else if r0 == m && r1 == m {
                    by_gender(
                        "dziadek cioteczny (starop. prapociot)",
                        "babcia cioteczna  (starop. praciota)",
                    )
                } else {
                    by_gender("rodzeństwo dziadka", "rodzeństwo babci")
                }
            } else if ga > 3 {
                let r0 = char_at(reltocommon_a, 0)?;
                let in_range = |len: usize| ga >= 0 && ga < len as i64;
                if male && r0 == f {
                    if in_range(BROTHER_LEVEL_OF_MALE.len()) {
                        at(&BROTHER_LEVEL_OF_MALE, ga).to_owned()
                    } else {
                        format!("rodzeństwo przodka męskiego {ga} pokolenia")
                    }
                } else if female && r0 == f {
                    if in_range(SISTER_LEVEL_OF_MALE.len()) {
                        at(&SISTER_LEVEL_OF_MALE, ga).to_owned()
                    } else {
                        format!("rodzeństwo przodka żeńskiego {ga} pokolenia")
                    }
                } else if male && r0 == m {
                    // Gramps reads the father's side table here.
                    if in_range(BROTHER_LEVEL_OF_FEMALE.len()) {
                        at(&BROTHER_LEVEL_OF_MALE, ga).to_owned()
                    } else {
                        format!("rodzeństwo przodka męskiego {ga} pokolenia")
                    }
                } else if female && r0 == m {
                    // Gramps reads the father's side table here.
                    if in_range(SISTER_LEVEL_OF_FEMALE.len()) {
                        at(&SISTER_LEVEL_OF_MALE, ga).to_owned()
                    } else {
                        format!("rodzeństwo przodka żeńskiego {ga} pokolenia")
                    }
                } else {
                    format!("rodzeństwo przodka {ga} pokolenia")
                }
            } else {
                "Relacja nie określona".to_owned()
            }
        } else if ga == 1 && gb > 1 {
            let r0 = char_at(reltocommon_b, 0)?;
            // Gramps' first `if` chain names the children of a brother (`_nephew_level_of_brothers_son`, `_nephew_level_of_brothers_daughter`), but the second chain below always assigns and overrides it, so its names are never given and the chain is not ported.
            if male && r0 == m {
                if gb < NEPHEW_LEVEL_OF_SISTERS_SON.len() as i64 {
                    at(&NEPHEW_LEVEL_OF_SISTERS_SON, gb).to_owned()
                } else {
                    format!("męski potomek w {gb} pokoleniu brata")
                }
            } else if female && r0 == m {
                if gb < NEPHEW_LEVEL_OF_SISTERS_DAUGHTER.len() as i64 {
                    at(&NEPHEW_LEVEL_OF_SISTERS_DAUGHTER, gb).to_owned()
                } else {
                    format!("żeński potomek w {gb} pokoleniu brata")
                }
            } else if r0 == f || r0 == m {
                format!("potomek w {gb} pokoleniu brata")
            } else {
                format!("potomek w {gb} pokoleniu rodzeństwa")
            }
        } else if ga > 1 && gb > 1 {
            let cousins = ga == 2 && gb == 2;
            let degree = ga + gb;
            if male {
                if cousins {
                    "kuzyn".to_owned()
                } else {
                    format!("daleki kuzyn ({degree}. stopień pokrewieństwa)")
                }
            } else if female {
                if cousins {
                    "kuzynka".to_owned()
                } else {
                    format!("daleka kuzynka ({degree}. stopień pokrewieństwa)")
                }
            } else if cousins {
                "kuzyn(ka)".to_owned()
            } else {
                format!("daleki członek rodziny ({degree}. stopień pokrewieństwa)")
            }
        } else {
            "nieokreślony stopień pokrewieństwa".to_owned()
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
        _in_law_b: bool,
    ) -> Result<String, Raise> {
        let rel_str = if ga == 0 && gb == 0 {
            "ta sama osoba"
        } else if ga == 0 {
            match gb {
                1 => "Dzieci",
                2 => "Wnuki",
                3 => "Prawnuki",
                4 => "Praprawnuki",
                _ => "Praprapra(n)wnuki",
            }
        } else if gb == 0 {
            match ga {
                1 => "Rodzice",
                2 => "Dziadkowie",
                3 => "Pradziadkowie",
                4 => "Praprapradziadkowie",
                _ => "Praprapra(n)dziadkowie",
            }
        } else if ga == 1 && gb == 1 {
            "Rodzeństwo"
        } else if gb == 1 && ga > 1 {
            "Wujowie/stryjowie i ciocie"
        } else if gb > 1 && ga == 1 {
            "bratankowie(ice)/siostrzeńcy(nice)"
        } else if ga > 1 && gb > 1 {
            "dalsza rodzina"
        } else {
            "relacja nieznana"
        };
        Ok(rel_str.to_owned())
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
        let by_gender = |male: &str, female: &str, unknown: &str| -> String {
            if gender_b == MALE {
                male.to_owned()
            } else if gender_b == FEMALE {
                female.to_owned()
            } else {
                unknown.to_owned()
            }
        };
        Ok(match sib_type {
            NORM_SIB if !inlaw => by_gender(
                "brat (rodzony)",
                "siostra (rodzona)",
                "brat lub siostra (rodzeni)",
            ),
            NORM_SIB => by_gender(
                "brat (pasierb)",
                "siostra (pasierbica)",
                "brat lub siostra (pasierb/pasierbica)",
            ),
            UNKNOWN_SIB if !inlaw => by_gender("brat", "siostra", "brat lub siostra"),
            UNKNOWN_SIB => by_gender(
                "brat (brat/szwagier)",
                "siostra (bratowa/szwagierka)",
                "brat lub siostra (szwagier/szagierka)",
            ),
            HALF_SIB_FATHER | HALF_SIB_MOTHER => by_gender(
                "brat przyrodni",
                "siostra przyrodnia",
                "brat/siostra przyrodni",
            ),
            STEP_SIB => by_gender(
                "brat przyrodni",
                "siostra przyrodnia",
                "brat lub siostra przyrodnia",
            ),
            _ => "nieokreślona relacja rodzeństwa".to_owned(),
        })
    }
}
