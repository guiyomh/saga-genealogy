//! Port of gramps/plugins/rel/rel_hr.py
//!
//! The Croatian relationship calculator. It overrides only `get_plural_relationship_string`, which declines Croatian ordinal numbers with `HrDeclination.get_ordnum`; the single, sibling and partner strings stay those of the English base class.
//!
//! `HrDeclination` becomes the free function `get_ordnum` (Gramps' module-level `HRDN`) and its dictionary `numdcl` the two lookups `numdcl_num` and `numdcl_suffix`. The `gen` parameter of `_get_uncles` is `generation`, `gen` being a reserved word in Rust. Gramps' quirk for an ordinal above 20 that is not a multiple of ten, which takes the tens word from `(num % 10) * 10`, is kept. A suffix key missing from `numdcl` raises `KeyError` as in Gramps.
//!
//! Not ported: the `__main__` test code, replaced by the oracle fixture.

use crate::relationship::{Language, Raise};

const PARENTS: [&str; 5] = [
    "",
    "otac i majka",
    "djedovi i bake",
    "pradjedovi i prabake",
    "%s pradjedovi i %s prabake",
];
const CHILDS: [&str; 5] = ["", "djeca", "unučad", "praunučad", "%s praunučad"];
const CHILDS_SP: [&str; 5] = [
    "",
    "snahe i zetovi",
    "prasnahe i prazetovi",
    "supružnici praunučadi",
    "supružnici %s praunučadi",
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

/// The number words of `HrDeclination.numdcl`.
fn numdcl_num(num: i64) -> Result<&'static str, Raise> {
    Ok(match num {
        1 => "prv",
        2 => "drug",
        3 => "treć",
        4 => "četvrt",
        5 => "pet",
        6 => "šest",
        7 => "sedm",
        8 => "osm",
        9 => "devet",
        10 => "deset",
        11 => "jedanaest",
        12 => "dvanaest",
        13 => "trinaest",
        14 => "četrnaest",
        15 => "petnaest",
        16 => "šestnaest",
        17 => "sedamnaest",
        18 => "osamnaest",
        19 => "devetnaest",
        20 => "dvadeset",
        30 => "trideset",
        40 => "četrdeset",
        50 => "pedeset",
        60 => "šesdeset",
        70 => "sedamdeset",
        80 => "osamdeset",
        90 => "devedeset",
        _ => return Err(Raise("KeyError")),
    })
}

/// The suffixes of `HrDeclination.numdcl`, keyed by `(gender, number, case)`.
fn numdcl_suffix(key: (i64, i64, i64)) -> Result<&'static str, Raise> {
    Ok(match key {
        (1, 1, 1) | (1, 1, 5) | (1, 2, 1) | (1, 2, 5) => "i",
        (1, 1, 2) | (1, 1, 4) | (2, 1, 2) => "og",
        (1, 1, 3) | (1, 1, 6) | (0, 1, 7) | (2, 1, 3) | (2, 1, 6) | (2, 2, 7) => "om",
        (1, 1, 7)
        | (2, 1, 7)
        | (1, 2, 3)
        | (1, 2, 6)
        | (1, 2, 7)
        | (0, 2, 3)
        | (0, 2, 6)
        | (0, 2, 7) => "im",
        (0, 1, 1) | (0, 1, 5) | (2, 2, 1) | (2, 2, 5) => "a",
        (0, 1, 2) | (0, 1, 4) | (1, 2, 4) | (0, 2, 1) | (0, 2, 4) | (0, 2, 5) => "e",
        (2, 1, 1) | (2, 1, 4) | (2, 1, 5) => "o",
        (0, 1, 3) | (0, 1, 6) | (2, 2, 3) | (2, 2, 6) => "oj",
        (0, 2, 2) | (1, 2, 2) | (2, 2, 2) => "ih",
        (2, 2, 4) => "u",
        _ => return Err(Raise("KeyError")),
    })
}

/// `HrDeclination.get_ordnum` (`HRDN`): the declination of an ordinal number.
///
/// gender: 0 = feminine, 1 = masculine, 2 = neuter; case: 1 = nominative, 2 = genitive, 3 = dative, 4 = accusative, 5 = vocative, 6 = locative, 7 = instrumental; number: 1 = single, 2 = plural.
fn get_ordnum(num: i64, gender: i64, number: i64, case: i64) -> Result<String, Raise> {
    if 0 < num && num < 100 {
        let mut lres: Vec<String> = Vec::new();
        if num < 21 || num % 10 == 0 {
            lres.push(numdcl_num(num)?.to_owned());
        } else {
            lres.push(numdcl_num((num % 10) * 10)?.to_owned());
            lres.push(numdcl_num(num % 10)?.to_owned());
        }
        let mut sufix = numdcl_suffix((gender, number, case))?.to_owned();
        if num % 10 == 3 && gender != 0 && sufix != "oj" {
            sufix = sufix.replace('o', "e");
        }
        if let Some(last) = lres.last_mut() {
            last.push_str(&sufix);
        }
        Ok(lres.join(" "))
    } else {
        Ok(format!("{num}. "))
    }
}

/// `_get_childs`: children, grandchildren et.
fn get_childs(level: i64, inlaw: bool) -> Result<String, Raise> {
    if level < CHILDS.len() as i64 - 1 {
        let table = if !inlaw { &CHILDS } else { &CHILDS_SP };
        at(table, level).map(str::to_owned)
    } else if !inlaw {
        Ok(CHILDS[4].replacen("%s", &get_ordnum(level - 2, 0, 1, 1)?, 1))
    } else {
        Ok(CHILDS_SP[4].replacen("%s", &get_ordnum(level - 2, 0, 2, 1)?, 1))
    }
}

/// `_get_parents`: parents, grandparents.
fn get_parents(level: i64) -> Result<String, Raise> {
    if level < 4 {
        at(&PARENTS, level).map(str::to_owned)
    } else {
        Ok(PARENTS[4]
            .replacen("%s", &get_ordnum(level - 2, 1, 1, 1)?, 1)
            .replacen("%s", &get_ordnum(level - 2, 0, 2, 1)?, 1))
    }
}

/// `_get_uncles`: in general, uncles and aunts.
fn get_uncles(generation: i64, inlaw: bool) -> Result<String, Raise> {
    Ok(if generation == 2 {
        if !inlaw {
            "stričevi, ujaci i tetke".to_owned()
        } else {
            "strine, ujne i tetci".to_owned()
        }
    } else if generation == 3 {
        if !inlaw {
            "prastričevi, praujaci i pratetke".to_owned()
        } else {
            "prastrine, praujne i pratetci".to_owned()
        }
    } else if !inlaw {
        format!(
            "{} prastričevi, {} praujaci i {} pratetke",
            get_ordnum(generation - 2, 1, 2, 1)?,
            get_ordnum(generation - 2, 1, 2, 1)?,
            get_ordnum(generation - 2, 0, 2, 1)?
        )
    } else {
        "prastrine, praujne i pratetci".to_owned()
    })
}

/// `RelationshipCalculator`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RelationshipCalculator;

impl Language for RelationshipCalculator {
    /// Kinship terms for groups of persons.
    fn get_plural_relationship_string(
        &self,
        gena: i64,
        genb: i64,
        _reltocommon_a: &str,
        _reltocommon_b: &str,
        _only_birth: bool,
        _in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let mut rel_str = if !in_law_b {
            format!(
                "potomci {} generacije predaka u {} koljenu: ",
                get_ordnum(gena, 0, 1, 2)?,
                get_ordnum(genb, 2, 1, 6)?
            )
        } else {
            format!(
                "supružnici potomaka {} generacije predaka u {} koljenu: ",
                get_ordnum(gena, 0, 1, 2)?,
                get_ordnum(genb, 2, 1, 6)?
            )
        };
        if genb == 0 {
            // These are ancestors
            rel_str = format!(
                "{} generacija predaka: {}",
                get_ordnum(gena, 0, 1, 1)?,
                get_parents(gena)?
            );
        } else if gena == 0 {
            // These are descendants
            rel_str = if !in_law_b {
                format!(
                    "{} generacija potomaka: {}",
                    get_ordnum(genb, 0, 1, 1)?,
                    get_childs(genb, in_law_b)?
                )
            } else {
                format!(
                    "supružnici {} generacije potomaka: {}",
                    get_ordnum(genb, 0, 2, 1)?,
                    get_childs(genb, in_law_b)?
                )
            };
        } else if gena == 1 && genb == 1 {
            // These are siblings
            if !in_law_b {
                rel_str.push_str("braća i sestre");
            } else {
                rel_str = "supružnici braće i sestara".to_owned();
            }
        } else if genb == 1 {
            // These are aunts/uncles
            rel_str.push_str(&get_uncles(gena, in_law_b)?);
        }
        Ok(rel_str)
    }
}
