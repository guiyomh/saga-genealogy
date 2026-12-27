//! Port of gramps/plugins/rel/rel_pt.py
//!
//! The Portuguese relationship calculator. Its single and sibling strings go through the module's own `get_relationship(secondRel, firstRel, orig_person_gender, other_person_gender)`, which ignores step and in-law relationships; its plural strings come from the kinship report tables; the partner strings are the base class's.
//!
//! Python's implicit concatenation of adjacent string literals is kept in the tables: the last entry of `_CHILDREN_LEVEL`, `_SIBLINGS_LEVEL` and `_NEPHEWS_NIECES_LEVEL` runs several entries together where Gramps misses a comma, as in Gramps.
//!
//! Not ported: `get_parents` and the table `_parents_level` it reads, which nothing in Gramps 6 calls (old API), and the `__main__` test code.

use crate::relationship::{Language, MALE, Raise};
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

/// Python's `len()` of a table.
fn len(table: &[&str]) -> i64 {
    table.len() as i64
}

/// `get_male_cousin`.
fn get_male_cousin(level: i64) -> Result<String, Raise> {
    if level < len(&LEVEL_NAME_MALE) {
        Ok(format!("{} primo", item(&LEVEL_NAME_MALE, level)?))
    } else {
        Ok(format!("{level}º primo"))
    }
}

/// `get_female_cousin`.
fn get_female_cousin(level: i64) -> Result<String, Raise> {
    if level < len(&LEVEL_NAME_FEMALE) {
        Ok(format!("{} prima", item(&LEVEL_NAME_FEMALE, level)?))
    } else {
        Ok(format!("{level}ª prima"))
    }
}

/// `get_distant_uncle`.
fn get_distant_uncle(level: i64) -> Result<String, Raise> {
    if level < len(&LEVEL_NAME_MALE) {
        Ok(format!("{} tio", item(&LEVEL_NAME_MALE, level)?))
    } else {
        Ok(format!("{level}º tio"))
    }
}

/// `get_distant_aunt`.
fn get_distant_aunt(level: i64) -> Result<String, Raise> {
    if level < len(&LEVEL_NAME_FEMALE) {
        Ok(format!("{} tia", item(&LEVEL_NAME_FEMALE, level)?))
    } else {
        Ok(format!("{level}ª tia"))
    }
}

/// `get_distant_nephew`.
fn get_distant_nephew(level: i64) -> Result<String, Raise> {
    if level < len(&LEVEL_NAME_MALE) {
        Ok(format!("{} sobrinho", item(&LEVEL_NAME_MALE, level)?))
    } else {
        Ok(format!("{level}º sobrinho"))
    }
}

/// `get_distant_niece`.
fn get_distant_niece(level: i64) -> Result<String, Raise> {
    if level < len(&LEVEL_NAME_FEMALE) {
        Ok(format!("{} sobrinha", item(&LEVEL_NAME_FEMALE, level)?))
    } else {
        Ok(format!("{level}ª sobrinha"))
    }
}

/// `level_str` of `get_male_relative`.
fn male_a_or_number(level: i64) -> Result<String, Raise> {
    if level < len(&LEVEL_NAME_MALE_A) {
        Ok(item(&LEVEL_NAME_MALE_A, level)?.to_owned())
    } else {
        Ok(format!("{level}º"))
    }
}

/// `get_male_relative`.
fn get_male_relative(level1: i64, level2: i64) -> Result<String, Raise> {
    let level1_str = male_a_or_number(level1)?;
    let level2_str = male_a_or_number(level2)?;
    let level_str = male_a_or_number(level1 + level2)?;
    Ok(format!(
        "parente em {level_str} grau ({level1_str} com {level2_str})"
    ))
}

/// `get_female_relative`.
fn get_female_relative(level1: i64, level2: i64) -> Result<String, Raise> {
    get_male_relative(level1, level2)
}

/// `get_father`.
fn get_father(level: i64) -> Result<String, Raise> {
    if level < len(&FATHER_LEVEL) {
        Ok(item(&FATHER_LEVEL, level)?.to_owned())
    } else if level - 1 < len(&LEVEL_NAME_MALE_A) {
        Ok(format!("{} avô", item(&LEVEL_NAME_MALE_A, level - 1)?))
    } else {
        Ok(format!("{}º avô", level - 1))
    }
}

/// `get_son`.
fn get_son(level: i64) -> Result<String, Raise> {
    if level < len(&SON_LEVEL) {
        Ok(item(&SON_LEVEL, level)?.to_owned())
    } else if level - 1 < len(&LEVEL_NAME_MALE_A) {
        Ok(format!("{} neto", item(&LEVEL_NAME_MALE_A, level - 1)?))
    } else {
        Ok(format!("{}º neto", level - 1))
    }
}

/// `get_mother`.
fn get_mother(level: i64) -> Result<String, Raise> {
    if level < len(&MOTHER_LEVEL) {
        Ok(item(&MOTHER_LEVEL, level)?.to_owned())
    } else if level - 1 < len(&LEVEL_NAME_FEMALE) {
        Ok(format!("{} avó", item(&LEVEL_NAME_FEMALE, level - 1)?))
    } else {
        Ok(format!("{}ª avó", level - 1))
    }
}

/// `get_daughter`.
fn get_daughter(level: i64) -> Result<String, Raise> {
    if level < len(&DAUGHTER_LEVEL) {
        Ok(item(&DAUGHTER_LEVEL, level)?.to_owned())
    } else if level - 1 < len(&LEVEL_NAME_FEMALE) {
        Ok(format!("{} neta", item(&LEVEL_NAME_FEMALE, level - 1)?))
    } else {
        Ok(format!("{}ª neta", level - 1))
    }
}

/// `get_aunt`.
fn get_aunt(level: i64) -> Result<String, Raise> {
    if level < len(&SISTER_LEVEL) {
        Ok(item(&SISTER_LEVEL, level)?.to_owned())
    } else if level - 2 < len(&LEVEL_NAME_FEMALE) {
        Ok(format!("{} tia avó", item(&LEVEL_NAME_FEMALE, level - 2)?))
    } else {
        Ok(format!("{}ª tia avó", level - 2))
    }
}

/// `get_uncle`.
fn get_uncle(level: i64) -> Result<String, Raise> {
    if level < len(&BROTHER_LEVEL) {
        Ok(item(&BROTHER_LEVEL, level)?.to_owned())
    } else if level - 2 < len(&LEVEL_NAME_MALE_A) {
        Ok(format!("{} tio avô", item(&LEVEL_NAME_MALE_A, level - 2)?))
    } else {
        Ok(format!("{}º tio avô", level - 2))
    }
}

/// `get_nephew`.
fn get_nephew(level: i64) -> Result<String, Raise> {
    if level < len(&NEPHEW_LEVEL) {
        Ok(item(&NEPHEW_LEVEL, level)?.to_owned())
    } else if level - 1 < len(&LEVEL_NAME_MALE_A) {
        Ok(format!(
            "{} sobrinho neto",
            item(&LEVEL_NAME_MALE_A, level - 1)?
        ))
    } else {
        Ok(format!("{}º sobrinho neto", level - 1))
    }
}

/// `get_niece`.
fn get_niece(level: i64) -> Result<String, Raise> {
    if level < len(&NIECE_LEVEL) {
        Ok(item(&NIECE_LEVEL, level)?.to_owned())
    } else if level - 1 < len(&LEVEL_NAME_FEMALE) {
        Ok(format!(
            "{} sobrinha neta",
            item(&LEVEL_NAME_FEMALE, level - 1)?
        ))
    } else {
        Ok(format!("{}ª sobrinha neta", level - 1))
    }
}

/// `get_relationship(secondRel, firstRel, orig_person_gender, other_person_gender)`, the string only: its list of common ancestors is always empty.
fn get_relationship(
    second_rel: i64,
    first_rel: i64,
    other_person_gender: Gender,
) -> Result<String, Raise> {
    let male = other_person_gender == MALE;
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
    } else if first_rel == second_rel && second_rel == 2 {
        if male {
            Ok("primo irmão".to_owned())
        } else {
            Ok("prima irmã".to_owned())
        }
    } else if first_rel == second_rel {
        if male {
            get_male_cousin(first_rel - 1)
        } else {
            get_female_cousin(first_rel - 1)
        }
    } else if first_rel == second_rel + 1 {
        if male {
            get_distant_nephew(second_rel)
        } else {
            get_distant_niece(second_rel)
        }
    } else if first_rel + 1 == second_rel {
        if male {
            get_distant_uncle(first_rel)
        } else {
            get_distant_aunt(first_rel)
        }
    } else if male {
        get_male_relative(first_rel, second_rel)
    } else {
        get_female_relative(first_rel, second_rel)
    }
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
        let mut rel_str = "???".to_owned();
        if ga == 0 {
            rel_str = if gb < len(&CHILDREN_LEVEL) {
                item(&CHILDREN_LEVEL, gb)?.to_owned()
            } else {
                "descendentes".to_owned()
            };
        } else if gb == 0 {
            rel_str = if ga < len(&PARENTS_LEVEL) {
                item(&PARENTS_LEVEL, ga)?.to_owned()
            } else {
                "ancestrais".to_owned()
            };
        } else if gb == 1 {
            rel_str = if ga < len(&SIBLINGS_LEVEL) {
                item(&SIBLINGS_LEVEL, ga)?.to_owned()
            } else {
                "filhos dos ancestrais".to_owned()
            };
        } else if ga == 1 {
            rel_str = if gb < len(&NEPHEWS_NIECES_LEVEL) {
                item(&NEPHEWS_NIECES_LEVEL, gb - 1)?.to_owned()
            } else {
                "sobrinhos sobrinhas".to_owned()
            };
        } else if ga > 1 && ga == gb {
            rel_str = if ga == 2 {
                "primos e primas".to_owned()
            } else if ga <= len(&LEVEL_NAME_PLURAL) {
                format!("{} primos e primas", item(&LEVEL_NAME_PLURAL, ga - 2)?)
            } else {
                "primos e primas".to_owned()
            };
        }
        if in_law_b {
            rel_str = format!("cônjuges dos {rel_str}");
        }
        Ok(rel_str)
    }
}

/// `_level_name_male`.
const LEVEL_NAME_MALE: [&str; 21] = [
    "",
    "primeiro",
    "segundo",
    "terceiro",
    "quarto",
    "quinto",
    "sexto",
    "sétimo",
    "oitavo",
    "nono",
    "décimo",
    "décimo-primeiro",
    "décimo-segundo",
    "décimo-terceiro",
    "décimo-quarto",
    "décimo-quinto",
    "décimo-sexto",
    "décimo-sétimo",
    "décimo-oitavo",
    "décimo-nono",
    "vigésimo",
];

/// `_level_name_male_a`.
const LEVEL_NAME_MALE_A: [&str; 21] = [
    "",
    "primeiro",
    "segundo",
    "terceiro",
    "quarto",
    "quinto",
    "sexto",
    "sétimo",
    "oitavo",
    "nono",
    "décimo",
    "décimo-primeiro",
    "décimo-segundo",
    "décimo-terceiro",
    "décimo-quarto",
    "décimo-quinto",
    "décimo-sexto",
    "décimo-sétimo",
    "décimo-oitavo",
    "décimo-nono",
    "vigésimo",
];

/// `_level_name_female`.
const LEVEL_NAME_FEMALE: [&str; 21] = [
    "",
    "primeira",
    "segunda",
    "terceira",
    "quarta",
    "quinta",
    "sexta",
    "sétima",
    "oitava",
    "nona",
    "décima",
    "décima-primeira",
    "décima-segunda",
    "décima-terceira",
    "décima-quarta",
    "décima-quinta",
    "décima-sexta",
    "décima-sétima",
    "décima-oitava",
    "décima-nona",
    "vigésima",
];

/// `_level_name_plural`.
const LEVEL_NAME_PLURAL: [&str; 21] = [
    "",
    "primeiros",
    "segundos",
    "terceiros",
    "quartos",
    "quintos",
    "sextos",
    "sétimos",
    "oitavos",
    "nonos",
    "décimos",
    "décimos-primeiros",
    "décimos-segundos",
    "décimos-terceiros",
    "décimos-quartos",
    "décimos-quintos",
    "décimos-sextos",
    "décimos-sétimos",
    "décimos-oitavos",
    "décimos-nonos",
    "vigésimos",
];

/// `_father_level`.
const FATHER_LEVEL: [&str; 10] = [
    "", "pai", "avô", "bisavô", "trisavô", "tetravô", "pentavô", "hexavô", "heptavô", "octavô",
];

/// `_mother_level`.
const MOTHER_LEVEL: [&str; 10] = [
    "", "mãe", "avó", "bisavó", "trisavó", "tetravó", "pentavó", "hexavó", "heptavó", "octavó",
];

/// `_son_level`.
const SON_LEVEL: [&str; 10] = [
    "",
    "filho",
    "neto",
    "bisneto",
    "trineto",
    "tetraneto",
    "pentaneto",
    "hexaneto",
    "heptaneto",
    "octaneto",
];

/// `_daughter_level`.
const DAUGHTER_LEVEL: [&str; 10] = [
    "",
    "filha",
    "neta",
    "bisneta",
    "trineta",
    "tetraneta",
    "pentaneta",
    "hexaneta",
    "heptaneta",
    "octaneta",
];

/// `_sister_level`.
const SISTER_LEVEL: [&str; 11] = [
    "",
    "irmã",
    "tia",
    "tia avó",
    "tia bisavó",
    "tia trisavó",
    "tia tetravó",
    "tia pentavó",
    "tia hexavó",
    "tia heptavó",
    "tia octavó",
];

/// `_brother_level`.
const BROTHER_LEVEL: [&str; 11] = [
    "",
    "irmão",
    "tio",
    "tio avô",
    "tio bisavô",
    "tio trisavô",
    "tio tetravô",
    "tio pentavô",
    "tio hexavô",
    "tio heptavô",
    "tio octavô",
];

/// `_nephew_level`.
const NEPHEW_LEVEL: [&str; 10] = [
    "",
    "sobrinho",
    "sobrinho neto",
    "sobrinho bisneto",
    "sobrinho trineto",
    "sobrinho tetraneto",
    "sobrinho pentaneto",
    "sobrinho hexaneto",
    "sobrinho heptaneto",
    "sobrinho octaneto",
];

/// `_niece_level`.
const NIECE_LEVEL: [&str; 10] = [
    "",
    "sobrinha",
    "sobrinha neta",
    "sobrinha bisneta",
    "sobrinha trineta",
    "sobrinha tetraneta",
    "sobrinha pentaneta",
    "sobrinha hexaneta",
    "sobrinha heptaneta",
    "sobrinha octaneta",
];

/// `_PARENTS_LEVEL`.
const PARENTS_LEVEL: [&str; 9] = [
    "",
    "pais",
    "avós",
    "bisavós",
    "tetravós",
    "pentavós",
    "hexavós",
    "heptavós",
    "octavós",
];

/// `_CHILDREN_LEVEL`.
const CHILDREN_LEVEL: [&str; 9] = [
    "",
    "filhos",
    "netos",
    "bisnetos",
    "trinetos",
    "tetranetos",
    "pentanetos",
    "hexanetos",
    "heptanetosoctanetos",
];

/// `_SIBLINGS_LEVEL`.
const SIBLINGS_LEVEL: [&str; 10] = [
    "",
    "irmãos e irmãs",
    "tios e tias",
    "tios avôs e tias avós",
    "tios bisavôs e tias bisavós",
    "tios trisavôs e tias trisavós",
    "tios tetravôs e tias tetravós",
    "tios pentavôs e tias pentavós",
    "tios hexavôs e tias hexavós",
    "tios heptavôs e tias heptavóstios octavôs e tias octavós",
];

/// `_NEPHEWS_NIECES_LEVEL`.
const NEPHEWS_NIECES_LEVEL: [&str; 5] = [
    "",
    "sobrinhos e sobrinhas",
    "sobrinhos netos e sobrinhas netas",
    "sobrinhos bisnetos e sobrinhas bisnetas",
    "sobrinhos trinetos e sobrinhas trinetassobrinhos tetranetos e sobrinhas tetranetassobrinhos pentanetos e sobrinhas pentanetassobrinhos hexanetos e sobrinhas hexanetassobrinhos heptanetos e sobrinhas heptanetassobrinhos octanetos e sobrinhas octanetas",
];
