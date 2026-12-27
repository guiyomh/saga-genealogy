//! Port of gramps/plugins/rel/rel_tr.py
//!
//! The Turkish relationship calculator. It overrides `get_single_relationship_string`, `get_plural_relationship_string` and `get_sibling_relationship_string`; the partner strings stay those of the English base class. The single string reads the paths to the common ancestor, `reltocommon_a` and `reltocommon_b`, to tell the father's side from the mother's ("baba tarafından", "anne tarafından") and the male or female line.
//!
//! Gramps' failures are reproduced: `get_single_relationship_string` raises `IndexError` where Gramps indexes a table or a path out of range (a far nephew or niece more than eight generations down reads past `_son_level`, `_daughter_level` or `_child_level`), and would raise `TypeError` where it adds `None` to a string. The helpers return `Option` where Gramps' return `None`: `get_son`, `get_daughter` and `get_child_unknown` past their tables, `get_uncle` and `get_aunt` below level 2 or at level 4 on the father's or mother's side.
//!
//! Deviation: when the single string itself is `None` in Gramps (a descendant seven or more generations down), the port gives the empty string, the `Language` trait returning a `String`.
//!
//! Not ported: the `__main__` test code, replaced by the oracle fixture.

use crate::relationship::{
    FEMALE, INLAW, Language, MALE, NORM_SIB, REL_FATHER, REL_MOTHER, Raise, STEP, UNKNOWN,
    UNKNOWN_SIB,
};
use saga_model::person::Gender;

const LEVEL_NAME: [&str; 42] = [
    "",
    "",
    "ikinci derece",
    "üçüncü derece",
    "dördüncü derece",
    "beşinci derece",
    "altıncı derece",
    "yedinci derece",
    "sekizinci derece",
    "dokuzuncu derece",
    "onuncu derece",
    "on birinci",
    "on ikinci",
    "on üçüncü",
    "on dördüncü",
    "on beşinci",
    "on altıncı",
    "on yedinci",
    "on sekizinci",
    "on dokuzuncu",
    "yirminci",
    "yirmi birinci",
    "yirmi ikinci",
    "yirmi üçüncü",
    "yirmi dördüncü",
    "yirmi beşinci",
    "yirmi altıncı",
    "yirmi yedinci",
    "yirmi sekizinci",
    "yirmi dokuzuncu",
    "otuzuncu",
    "otuz birinci",
    "otuz ikinci",
    "otuz üçüncü",
    "otuz dördüncü",
    "otuz beşinci",
    "otuz altıncı",
    "otuz yedinci",
    "otuz sekizinci",
    "otuz dokuzuncu",
    "kırkıncı",
    "kırk birinci",
];

const LEVEL_NAME_MALE: [&str; 42] = LEVEL_NAME;

const LEVEL_NAME_FEMALE: [&str; 42] = LEVEL_NAME;

const PARENT_LEVEL: [&str; 4] = ["", "", "ebeveynlerinin", "büyük ebeveynlerinin"];

const SON_LEVEL: [&str; 7] = [
    "",
    "oğlu",
    "torunu",
    "torununun oğlu",
    "torununun torunu",
    "torununun torununun oğlu",
    "torununun torununun torunu",
];

const DAUGHTER_LEVEL: [&str; 7] = [
    "",
    "kızı",
    "torunu",
    "torununun kızı",
    "torununun torunu",
    "torununun torununun kızı",
    "torununun torununun torunu",
];

const CHILD_LEVEL: [&str; 7] = [
    "",
    "çocuğu",
    "torunu",
    "torununun çocuğu",
    "torununun torunu",
    "torununun torununun çocuğu",
    "torununun torununun torunu",
];

const FATHER_LEVEL: [&str; 7] = [
    "",
    "babası",
    "dedesi",
    "büyük dedesi",
    "dedesinin dedesi",
    "dedesinin dedesinin babası",
    "dedesinin dedesinin dedesi",
];

const MOTHER_LEVEL: [&str; 7] = [
    "",
    "annesi",
    "ninesi",
    "haminnesi",
    "büyük haminnesi",
    "ninesinin ninesinin annesi",
    "ninesinin ninesinin ninesi",
];

const UNCLE_LEVEL: [&str; 4] = ["", "erkek kardeş", "amca", "büyük amca"];

const AUNT_LEVEL: [&str; 4] = ["", "kız kardeş", "hala", "büyük hala"];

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

/// Python's `path[index]` on a string: a character, counted from the end when negative; out of range raises `IndexError`.
fn char_at(path: &str, index: i64) -> Result<char, Raise> {
    let len = path.chars().count() as i64;
    let i = if index < 0 { index + len } else { index };
    if (0..len).contains(&i) {
        path.chars().nth(i as usize).ok_or(Raise("IndexError"))
    } else {
        Err(Raise("IndexError"))
    }
}

/// Python's `prefix + value` where `value` may be `None`: `TypeError` then.
fn plus(prefix: &str, value: Option<String>) -> Result<String, Raise> {
    value
        .map(|v| format!("{prefix}{v}"))
        .ok_or(Raise("TypeError"))
}

/// `"kayın "` for a relative in law, else nothing.
fn t_inlaw(inlaw: &str) -> &'static str {
    if inlaw.is_empty() { "" } else { "kayın " }
}

/// `get_sword_distaff`: "by male line" or "by female line", specific for Turkish.
fn get_sword_distaff(level: i64, reltocommon: &str, gender: Gender) -> Result<&'static str, Raise> {
    if level <= 1 {
        return Ok("");
    }
    let mut by_line: Option<char> = None;
    for g in reltocommon.chars() {
        if by_line.is_some_and(|b| b != g) {
            by_line = None;
            break;
        }
        by_line = Some(g);
    }
    if by_line == Some(REL_FATHER) && gender == MALE {
        // By male line
        Ok("(erkek hattından) ")
    } else if by_line == Some(REL_MOTHER) && gender == FEMALE {
        // By female line
        Ok("(kadın hattından) ")
    } else {
        let first = char_at(reltocommon, 0)?;
        if first == REL_FATHER {
            // From father's side
            Ok("(baba tarafından) ")
        } else if first == REL_MOTHER {
            // From mother's side
            Ok("(anne tarafından) ")
        } else {
            Ok("")
        }
    }
}

/// `table[level]` with the in-law prefix, `None` past the table: `get_son`, `get_daughter`, `get_child_unknown`.
fn descendant(table: &[&str], level: i64, inlaw: &str) -> Option<String> {
    if level >= 0 && level < table.len() as i64 {
        Some(format!("{}{}", t_inlaw(inlaw), table[level as usize]))
    } else {
        None
    }
}

/// `get_son`.
fn get_son(level: i64, inlaw: &str) -> Option<String> {
    descendant(&SON_LEVEL, level, inlaw)
}

/// `get_daughter`.
fn get_daughter(level: i64, inlaw: &str) -> Option<String> {
    descendant(&DAUGHTER_LEVEL, level, inlaw)
}

/// `get_child_unknown`.
fn get_child_unknown(level: i64, inlaw: &str) -> Option<String> {
    descendant(&CHILD_LEVEL, level, inlaw)
}

/// The shape of `get_father` and `get_mother`.
fn ancestor(
    table: &[&str],
    level: i64,
    reltocommon: &str,
    inlaw: &str,
    gender: Gender,
    deep: &str,
) -> Result<String, Raise> {
    let t_inlaw = t_inlaw(inlaw);
    if level >= 0 && level < table.len() as i64 {
        // If you know exact name of relationship - use it
        if level == 1 {
            Ok(format!("{t_inlaw}{}", table[1]))
        } else {
            Ok(format!(
                "{t_inlaw}{}{}",
                get_sword_distaff(level, reltocommon, gender)?,
                table[level as usize]
            ))
        }
    } else {
        // For deep generations
        let name = at(&LEVEL_NAME, level)?;
        Ok(format!(
            "{t_inlaw}{name} {deep}{}",
            get_sword_distaff(level, reltocommon, gender)?
        ))
    }
}

/// `get_father`.
fn get_father(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    ancestor(&FATHER_LEVEL, level, reltocommon, inlaw, MALE, "dedesi")
}

/// `get_mother`.
fn get_mother(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    ancestor(&MOTHER_LEVEL, level, reltocommon, inlaw, FEMALE, "ninesi")
}

/// `get_parent_unknown`.
fn get_parent_unknown(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    let t_inlaw = t_inlaw(inlaw);
    if level == 1 {
        Ok(format!("{t_inlaw}babası/annesi"))
    } else {
        let name = at(&LEVEL_NAME, level)?;
        Ok(format!(
            "{t_inlaw}{name} dedesi/ninesi{}",
            get_sword_distaff(level, reltocommon, UNKNOWN)?
        ))
    }
}

/// The shape of `get_uncle` and `get_aunt`: `None` where Gramps falls off the end of the function.
fn uncle_aunt(
    table: &[&str],
    level: i64,
    reltocommon: &str,
    father_side: &str,
    mother_side: &str,
    both: &str,
) -> Result<Option<String>, Raise> {
    let first = char_at(reltocommon, 0)?;
    let side = |word: &str, side: &str| -> Result<Option<String>, Raise> {
        if level < table.len() as i64 {
            Ok(match level {
                2 => Some(word.to_owned()),
                3 => Some(format!("({side} tarafından) büyük {word}")),
                4 => Some(format!("({side} tarafından) büyük büyük {word}")),
                _ => None,
            })
        } else {
            Ok(Some(format!(
                "({side} tarafından) {} {word}",
                at(&LEVEL_NAME, level - 1)?
            )))
        }
    };
    if first == REL_FATHER {
        // from Father
        side(father_side, "baba")
    } else if first == REL_MOTHER {
        // from Mother
        side(mother_side, "anne")
    } else if level == 2 {
        Ok(Some(both.to_owned()))
    } else {
        Ok(Some(format!("{} {both}", at(&LEVEL_NAME, level - 1)?)))
    }
}

/// `get_uncle`.
fn get_uncle(level: i64, reltocommon: &str) -> Result<Option<String>, Raise> {
    uncle_aunt(
        &UNCLE_LEVEL,
        level,
        reltocommon,
        "amcası",
        "dayısı",
        "amcası/dayısı",
    )
}

/// `get_aunt`.
fn get_aunt(level: i64, reltocommon: &str) -> Result<Option<String>, Raise> {
    uncle_aunt(
        &AUNT_LEVEL,
        level,
        reltocommon,
        "halası",
        "teyzesi",
        "teyzesi/halası",
    )
}

/// `get_uncle_aunt_unknown`.
fn get_uncle_aunt_unknown(level: i64, reltocommon: &str) -> Result<String, Raise> {
    let first = char_at(reltocommon, 0)?;
    if first == REL_FATHER {
        // from Father
        Ok(match level {
            2 => "babasının kardeşi".to_owned(),
            3 => "dedesi veya babaannesinin kardeşi".to_owned(),
            _ => format!(
                "(baba tarafından) {} üstsoyunun kardeşi",
                at(&LEVEL_NAME, level - 1)?
            ),
        })
    } else if first == REL_MOTHER {
        // from Mother
        Ok(match level {
            2 => "annesinin kardeşi".to_owned(),
            3 => "dedesinin ve anneannesinin kardeşi".to_owned(),
            _ => format!(
                "(anne tarafından) {} üstsoyunun kardeşi",
                at(&LEVEL_NAME, level - 1)?
            ),
        })
    } else if level == 2 {
        Ok("ebeveynlerinin kardeşi".to_owned())
    } else {
        Ok(format!(
            "{} üstsoyunun kardeşi",
            at(&LEVEL_NAME, level - 1)?
        ))
    }
}

/// The shape of `get_nephew` and `get_niece`; `child` is `get_son` or `get_daughter`, `word` "oğlunun" or "kızının".
fn nephew_niece(
    level: i64,
    reltocommon: &str,
    inlaw: &str,
    child: fn(i64, &str) -> Option<String>,
    word: &str,
    middle_level: i64,
) -> Result<String, Raise> {
    let t_inlaw = t_inlaw(inlaw);
    if level == 2 {
        let first = char_at(reltocommon, 0)?;
        Ok(if first == REL_FATHER {
            // Brother's child
            format!("{t_inlaw}(erkek kardeşinden) yeğeni")
        } else if first == REL_MOTHER {
            // Sister's child
            format!("{t_inlaw}(kız kardeşinden) yeğeni")
        } else {
            format!("{t_inlaw}(kardeşinden) yeğeni")
        })
    } else if (2..=6).contains(&level) {
        let sibling = char_at(reltocommon, level - 2)?;
        let sibling_word = if sibling == REL_FATHER {
            "erkek kardeşinin"
        } else if sibling == REL_MOTHER {
            "kız kardeşinin"
        } else {
            return plus("kardeşinin çocuğunun ", child(middle_level, inlaw));
        };
        let next = char_at(reltocommon, level - 3)?;
        let child_word = if next == REL_FATHER {
            "oğlunun"
        } else if next == REL_MOTHER {
            "kızının"
        } else {
            // Currently not used
            "çocuğunun"
        };
        plus(
            &format!("{sibling_word} {child_word} "),
            child(level - 2, inlaw),
        )
    } else {
        let sibling = char_at(reltocommon, level - 2)?;
        Ok(if sibling == REL_FATHER {
            // Brother's child generation
            format!("{t_inlaw}erkek kardeşinin {word} {level} kuşak torunu")
        } else if sibling == REL_MOTHER {
            // Sister's child generation
            format!("{t_inlaw}kız kardeşinin {word} {level} kuşak torunu")
        } else {
            format!("{t_inlaw}kardeşinin {word} {level} kuşak torunu")
        })
    }
}

/// `get_nephew`.
fn get_nephew(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    nephew_niece(level, reltocommon, inlaw, get_son, "oğlunun", level - 2)
}

/// `get_niece`: Gramps' fallback "kardeşinin çocuğunun " takes `get_daughter(level)`, not `level - 2`.
fn get_niece(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    nephew_niece(level, reltocommon, inlaw, get_daughter, "kızının", level)
}

/// `get_nephew_niece_unknown`.
fn get_nephew_niece_unknown(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    let t_inlaw = t_inlaw(inlaw);
    let sibling = char_at(reltocommon, level - 2)?;
    let child = at(&CHILD_LEVEL, level - 1)?;
    Ok(if sibling == REL_FATHER {
        // Brother's descendant
        format!("{t_inlaw}erkek kardeşinin {child}")
    } else if sibling == REL_MOTHER {
        // Sister's descendant
        format!("{t_inlaw}kız kardeşinin {child}")
    } else {
        format!("{t_inlaw}kardeşinin {child}")
    })
}

/// The level table of a gender.
fn level_table(gender: Gender) -> &'static [&'static str; 42] {
    if gender == MALE {
        &LEVEL_NAME_MALE
    } else if gender == FEMALE {
        &LEVEL_NAME_FEMALE
    } else {
        &LEVEL_NAME
    }
}

/// `get_level`: the level name of a gender.
fn get_level(level: i64, gender: Gender) -> Result<String, Raise> {
    let table = level_table(gender);
    if level < table.len() as i64 {
        at(table, level).map(str::to_owned)
    } else {
        Ok(format!("{level}"))
    }
}

/// `get_cousin_level`: the level name of a cousin of a gender.
fn get_cousin_level(level: i64, gender: Gender) -> Result<String, Raise> {
    let table = level_table(gender);
    if level < table.len() as i64 {
        at(table, level - 1).map(str::to_owned)
    } else {
        Ok(format!("{level}"))
    }
}

/// `get_single_relationship_string`, where Gramps' `None` stays `None`.
#[allow(clippy::too_many_arguments)]
fn single(
    ga: i64,
    gb: i64,
    gender_b: Gender,
    reltocommon_a: &str,
    reltocommon_b: &str,
    only_birth: bool,
    in_law_a: bool,
    in_law_b: bool,
) -> Result<Option<String>, Raise> {
    let step = if only_birth { "" } else { STEP };
    let inlaw = if in_law_a || in_law_b { INLAW } else { "" };
    let mut t_inlaw = "";

    let rel_str = if ga == 0 && gb == 0 {
        // b is the same person as a
        Some("aynı kişi".to_owned())
    } else if ga == 0 {
        // b is son/descendant of a
        if gender_b == MALE {
            if !inlaw.is_empty() && gb == 1 && step.is_empty() {
                // Currently not used.
                Some("damadı".to_owned())
            } else {
                get_son(gb, inlaw)
            }
        } else if gender_b == FEMALE {
            if !inlaw.is_empty() && gb == 1 && step.is_empty() {
                // Currently not used.
                Some("gelini".to_owned())
            } else {
                get_daughter(gb, inlaw)
            }
        } else {
            get_child_unknown(gb, inlaw)
        }
    } else if gb == 0 {
        // b is parent/grand parent of a; Gramps' in-law tests on `Gb == 1` never hold here.
        if gender_b == MALE {
            Some(get_father(ga, reltocommon_a, inlaw)?)
        } else if gender_b == FEMALE {
            Some(get_mother(ga, reltocommon_a, inlaw)?)
        } else {
            Some(get_parent_unknown(ga, reltocommon_a, inlaw)?)
        }
    } else if ga == 1 && gb == 1 {
        // Family, brother/sister: not used, get_sibling_relationship_string handles it.
        Some(
            if gender_b == MALE {
                if !inlaw.is_empty() && step.is_empty() {
                    "erkek kardeşi"
                } else {
                    // Currently not used.
                    "üvey erkek kardeşi"
                }
            } else if gender_b == FEMALE {
                if !inlaw.is_empty() && step.is_empty() {
                    "kız kardeşi"
                } else {
                    // Currently not used.
                    "üvey kız kardeşi"
                }
            } else {
                "kardeşi"
            }
            .to_owned(),
        )
    } else if gb == 1 && ga > 1 {
        // b is aunt/uncle of a
        if gender_b == MALE {
            get_uncle(ga, reltocommon_a)?
        } else if gender_b == FEMALE {
            get_aunt(ga, reltocommon_a)?
        } else {
            Some(get_uncle_aunt_unknown(ga, reltocommon_a)?)
        }
    } else if ga == 1 && gb > 1 {
        // b is niece/nephew of a
        if gender_b == MALE {
            Some(get_nephew(gb, reltocommon_b, inlaw)?)
        } else if gender_b == FEMALE {
            Some(get_niece(gb, reltocommon_b, inlaw)?)
        } else {
            Some(get_nephew_niece_unknown(gb, reltocommon_b, inlaw)?)
        }
    } else if ga > 1 && gb > 1 {
        // b is (cousin/far aunt/far uncle/far niece/far nephew) of a
        if !inlaw.is_empty() {
            // Currently not used.
            t_inlaw = " ";
        }
        if ga > gb {
            // b is far aunt/far uncle of a
            let level = ga - gb + 1;
            // Gramps computes `level_name` and does not use it.
            if level >= 3 {
                get_level(gb + 1, gender_b)?;
            } else {
                get_level(gb, gender_b)?;
            }
            let near = if gender_b == MALE {
                level < PARENT_LEVEL.len() as i64
            } else if gender_b == FEMALE {
                level < AUNT_LEVEL.len() as i64
            } else {
                level == 2
            };
            Some(if near {
                format!("{t_inlaw}{} kuzeni(kuşağı)", at(&PARENT_LEVEL, level)?)
            } else {
                format!(
                    "{t_inlaw}{} üstsoyunun kuzeni(kuşağı)",
                    at(&LEVEL_NAME, level - 1)?
                )
            })
        } else if ga < gb {
            // b is far niece/far nephew of a
            let level_name = get_level(ga, gender_b)?;
            let level = gb - ga + 1;
            let table: &[&str] = if gender_b == MALE {
                &SON_LEVEL
            } else if gender_b == FEMALE {
                &DAUGHTER_LEVEL
            } else {
                &CHILD_LEVEL
            };
            Some(if level == 2 {
                format!("{level_name} yeğeni")
            } else {
                format!("{level_name} yeğeninin {}", at(table, level - 2)?)
            })
        } else {
            // b is cousin of a
            let level_name = get_cousin_level(ga, gender_b)?;
            Some(format!("{t_inlaw}{level_name} kuzeni"))
        }
    } else {
        // A program should never goes there, but...
        Some("sonsuz ilişki derecesi".to_owned())
    };
    Ok(rel_str)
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
        // Deviation: Gramps' `None` becomes the empty string.
        Ok(single(
            ga,
            gb,
            gender_b,
            reltocommon_a,
            reltocommon_b,
            only_birth,
            in_law_a,
            in_law_b,
        )?
        .unwrap_or_default())
    }

    /// How far a group of persons is from the main person.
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
        let s = if ga == 0 && gb == 0 {
            "aynı kişi"
        } else if ga == 0 {
            // These are descendants
            match gb {
                1 => "çocukları",
                2 => "torunları",
                3 => "torunlarının çocukları",
                4 => "torunlarının torunları",
                _ => "torunlarının torunlarından altsoya ait torunları",
            }
        } else if gb == 0 {
            // These are parents/grand parents
            match ga {
                1 => "ebeveynleri",
                2 => "dedeleri ve nineleri",
                3 => "büyük dedeleri ve haminneleri",
                4 => "büyük büyük dedeleri ve nineleri",
                _ => "büyük büyük dedeleri ve ninelerinden üstsoya ait ataları",
            }
        } else if ga == 1 && gb == 1 {
            "kardeşleri"
        } else if gb == 1 && ga > 1 {
            "ebeveynlerinin kardeşleri"
        } else if gb > 1 && ga == 1 {
            "yeğenleri"
        } else if ga > 1 && gb > 1 {
            "uzak akrabaları"
        } else {
            "arasındaki ilişki belirsiz"
        };
        Ok(s.to_owned())
    }

    fn get_sibling_relationship_string(
        &self,
        sib_type: i64,
        _gender_a: Gender,
        gender_b: Gender,
        _in_law_a: bool,
        _in_law_b: bool,
    ) -> Result<String, Raise> {
        // Gramps gives the same strings with and without in-law.
        let s = if sib_type == NORM_SIB || sib_type == UNKNOWN_SIB {
            if gender_b == MALE {
                "erkek kardeşi"
            } else if gender_b == FEMALE {
                "kız kardeşi"
            } else {
                "kardeşi"
            }
        } else {
            "arasındaki ilişki belirsiz"
        };
        Ok(s.to_owned())
    }
}
