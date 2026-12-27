//! Port of gramps/plugins/rel/rel_uk.py
//!
//! The Ukrainian relationship calculator. It overrides `get_single_relationship_string`, `get_plural_relationship_string` and `get_sibling_relationship_string`, with its own level helpers (`get_son`, `get_father`, `get_uncle`, …) that read the path to the common ancestor: the line (" по батькові", " по матері", " по чоловічій лінії") and, for nephews and nieces, the brother or sister they descend from.
//!
//! As in Gramps, `get_single_relationship_string` raises `TypeError` for a person b of unknown gender farther from the common ancestor than person a, both at least two generations from it (`"%s пра(пра)внук(а) у %d поколінні" % level` lacks an argument): it returns `Err(Raise("TypeError"))` there. A path shorter than the helpers read raises `IndexError`, as in Gramps.
//!
//! Not ported: the `__main__` test code, replaced by the oracle fixture.

use crate::relationship::{
    FEMALE, HALF_SIB_FATHER, HALF_SIB_MOTHER, INLAW, Language, MALE, NORM_SIB, REL_FATHER,
    REL_MOTHER, Raise, STEP_SIB, UNKNOWN, UNKNOWN_SIB,
};
use saga_model::person::Gender;

const LEVEL_NAME: [&str; 21] = [
    "",
    "рідний(-на)",
    "двоюрідний(-на)",
    "троюрідний(-на)",
    "чотириюрідний(-на)",
    "п'ятиюрідний(-на)",
    "шестиюрідний(-на)",
    "семиюрідний(-на)",
    "восьмиюрідний(-на)",
    "дев'ятиюрідний(-на)",
    "десятиюрідний(-на)",
    "одинадцятиюрідний(-на)",
    "дванадцятиюрідний(-на)",
    "тринадцятиюрідний(-на)",
    "чотирнадцятиюрідний(-на)",
    "п'ятнадцятиюрідний(-на)",
    "шістнадцятиюрідний(-на)",
    "сімнадцятиюрідний(-на)",
    "вісімнадцятиюрідний(-на)",
    "дев'ятнадцятиюрідний(-на)",
    "двадцятиюрідний(-на)",
];

const LEVEL_NAME_MALE: [&str; 21] = [
    "",
    "рідний",
    "двоюрідний",
    "троюрідний",
    "чотириюрідний",
    "п'ятиюрідний",
    "шестиюрідний",
    "семиюрідний",
    "восьмиюрідний",
    "дев'ятиюрідний",
    "десятиюрідний",
    "одинадцятиюрідний",
    "дванадцятиюрідний",
    "тринадцятиюрідний",
    "чотирнадцятиюрідний",
    "п'ятнадцятиюрідний",
    "шістнадцятиюрідний",
    "сімнадцятиюрідний",
    "вісімнадцятиюрідний",
    "дев'ятнадцятиюрідний",
    "двадцятиюрідний",
];

const LEVEL_NAME_FEMALE: [&str; 21] = [
    "",
    "рідна",
    "двоюрідна",
    "троюрідна",
    "чотириюріднa",
    "п'ятиюрідна",
    "шестиюрідна",
    "семиюрідна",
    "восьмиюрідна",
    "дев'ятиюрідна",
    "десятиюрідна",
    "одинадцятиюрідна",
    "дванадцятиюрідна",
    "тринадцятиюрідна",
    "чотирнадцятиюрідна",
    "п'ятнадцятиюрідна",
    "шістнадцятиюрідна",
    "сімнадцятиюрідна",
    "вісімнадцятиюрідна",
    "дев'ятнадцятиюрідна",
    "двадцятиюрідна",
];

const SON_LEVEL: [&str; 5] = ["", "син", "внук", "правнук", "праправнук"];

const DAUGHTER_LEVEL: [&str; 5] = ["", "дочка", "онука", "правнучка", "праправнучка"];

const FATHER_LEVEL: [&str; 5] = ["", "батько", "дід", "прадід", "прапрадід"];

const MOTHER_LEVEL: [&str; 5] = ["", "мати", "баба", "прабаба", "прапрабаба"];

const UNCLE_LEVEL: [&str; 6] = ["", "брат", "дядько", "дід", "прадід", "прапрадід"];

const AUNT_LEVEL: [&str; 6] = ["", "сестра", "тітка", "баба", "прабаба", "прапрабаба"];

/// Python `s[i]` on characters: a negative index counts from the end, out of range raises `IndexError`.
fn char_at(s: &str, i: i64) -> Result<char, Raise> {
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len() as i64;
    let i = if i < 0 { i + len } else { i };
    if i < 0 {
        return Err(Raise("IndexError"));
    }
    chars.get(i as usize).copied().ok_or(Raise("IndexError"))
}

/// A Python index into a table, in range.
fn level_at<'t>(table: &[&'t str], level: i64) -> &'t str {
    table.get(level as usize).copied().unwrap_or("")
}

/// `get_sword_distaff`: the line, by father or by mother, of an ancestor.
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
    Ok(if by_line == Some(REL_FATHER) && gender == MALE {
        " по чоловічій лінії"
    } else if by_line == Some(REL_MOTHER) && gender == FEMALE {
        " по жіночій лінії"
    } else {
        let first = char_at(reltocommon, 0)?;
        if first == REL_FATHER {
            " по батькові"
        } else if first == REL_MOTHER {
            " по матері"
        } else {
            ""
        }
    })
}

/// `get_son`.
fn get_son(level: i64, inlaw: &str) -> String {
    let t_inlaw = if inlaw.is_empty() {
        ""
    } else {
        "названий "
    };
    if level >= 0 && level < SON_LEVEL.len() as i64 {
        format!("{t_inlaw}{}", level_at(&SON_LEVEL, level))
    } else {
        format!("{t_inlaw}пра(пра)внук у {} поколінні", level + 1)
    }
}

/// `get_daughter`.
fn get_daughter(level: i64, inlaw: &str) -> String {
    let t_inlaw = if inlaw.is_empty() {
        ""
    } else {
        "названа "
    };
    if level >= 0 && level < DAUGHTER_LEVEL.len() as i64 {
        format!("{t_inlaw}{}", level_at(&DAUGHTER_LEVEL, level))
    } else {
        format!("{t_inlaw}пра(пра)внучка у {} поколінні", level + 1)
    }
}

/// `get_child_unknown`.
fn get_child_unknown(level: i64, inlaw: &str) -> String {
    let t_inlaw = if inlaw.is_empty() {
        ""
    } else {
        "названий(на) "
    };
    if level == 1 {
        format!("{t_inlaw}внук(а)")
    } else {
        format!("{t_inlaw}пра(пра)внук(а) у {} поколінні", level + 1)
    }
}

/// `get_father`.
fn get_father(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    let t_inlaw = if inlaw.is_empty() {
        ""
    } else {
        "названий "
    };
    Ok(if level >= 0 && level < FATHER_LEVEL.len() as i64 {
        if level == 1 {
            format!("{t_inlaw}{}", level_at(&FATHER_LEVEL, level))
        } else {
            format!(
                "{t_inlaw}{}{}",
                level_at(&FATHER_LEVEL, level),
                get_sword_distaff(level, reltocommon, MALE)?
            )
        }
    } else {
        format!(
            "{t_inlaw}пра(пра)дід у {} поколінні{}",
            level + 1,
            get_sword_distaff(level, reltocommon, MALE)?
        )
    })
}

/// `get_mother`.
fn get_mother(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    let t_inlaw = if inlaw.is_empty() {
        ""
    } else {
        "названа "
    };
    Ok(if level >= 0 && level < MOTHER_LEVEL.len() as i64 {
        if level == 1 {
            format!("{t_inlaw}{}", level_at(&MOTHER_LEVEL, level))
        } else {
            format!(
                "{t_inlaw}{}{}",
                level_at(&MOTHER_LEVEL, level),
                get_sword_distaff(level, reltocommon, FEMALE)?
            )
        }
    } else {
        format!(
            "{t_inlaw}пра(пра)баба у {} поколінні{}",
            level + 1,
            get_sword_distaff(level, reltocommon, FEMALE)?
        )
    })
}

/// `get_parent_unknown`.
fn get_parent_unknown(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    let t_inlaw = if inlaw.is_empty() {
        ""
    } else {
        "названий "
    };
    Ok(if level == 1 {
        format!("{t_inlaw}батько/мати")
    } else {
        format!(
            "{t_inlaw}пра(пра)- дід/баба у {} поколінні{}",
            level + 1,
            get_sword_distaff(level, reltocommon, UNKNOWN)?
        )
    })
}

/// `get_uncle`.
fn get_uncle(level: i64, reltocommon: &str) -> Result<String, Raise> {
    let first = char_at(reltocommon, 0)?;
    let in_table = level < UNCLE_LEVEL.len() as i64;
    Ok(if first == REL_FATHER {
        if in_table {
            if level == 2 {
                format!("{} (стрийко)", level_at(&UNCLE_LEVEL, level))
            } else {
                format!("двоюрідний {} по батькові", level_at(&UNCLE_LEVEL, level))
            }
        } else {
            format!("двоюрідний пра(пра)дід в {level} поколінні по батькові")
        }
    } else if first == REL_MOTHER {
        if in_table {
            if level == 2 {
                format!("{} (вуйко)", level_at(&UNCLE_LEVEL, level))
            } else {
                format!("двоюрідний {} по матері", level_at(&UNCLE_LEVEL, level))
            }
        } else {
            format!("двоюрідний пра(пра)дід в {level} поколінні по матері")
        }
    } else if level == 2 {
        "дядько (стрийко/вуйко)".to_owned()
    } else {
        format!("двоюрідний пра(пра)дід в {level} поколінні")
    })
}

/// `get_aunt`.
fn get_aunt(level: i64, reltocommon: &str) -> Result<String, Raise> {
    let first = char_at(reltocommon, 0)?;
    let in_table = level < AUNT_LEVEL.len() as i64;
    Ok(if first == REL_FATHER {
        if in_table {
            if level == 2 {
                format!("{} (стрийна)", level_at(&AUNT_LEVEL, level))
            } else {
                format!("двоюрідна {} по батькові", level_at(&AUNT_LEVEL, level))
            }
        } else {
            format!("двоюрідна пра(пра)баба в {level} поколінні по батькові")
        }
    } else if first == REL_MOTHER {
        if in_table {
            if level == 2 {
                format!("{} (вуйна)", level_at(&AUNT_LEVEL, level))
            } else {
                format!("двоюрідна {} по матері", level_at(&AUNT_LEVEL, level))
            }
        } else {
            format!("двоюрідна пра(пра)баба в {level} поколінні по матері")
        }
    } else if level == 2 {
        "тітка (стрийна/вуйна)".to_owned()
    } else {
        format!("двоюрідна пра(пра)баба в {level} поколінні")
    })
}

/// `get_uncle_aunt_unknown`.
fn get_uncle_aunt_unknown(level: i64, reltocommon: &str) -> Result<String, Raise> {
    let first = char_at(reltocommon, 0)?;
    Ok(if first == REL_FATHER {
        if level == 2 {
            "дядько/тітка (стрийко)".to_owned()
        } else {
            format!("двоюрідний дід/баба в {level} поколінні по батькові")
        }
    } else if first == REL_MOTHER {
        if level == 2 {
            "дядько/тітка (вуйко)".to_owned()
        } else {
            format!("двоюрідний дід/баба в {level} поколінні по матері")
        }
    } else if level == 2 {
        "дядько/тітка".to_owned()
    } else {
        format!("двоюрідний дід/баба в {level} поколінні")
    })
}

/// `get_nephew`.
fn get_nephew(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    let t_inlaw = if inlaw.is_empty() {
        ""
    } else {
        "названий "
    };
    if level == 2 {
        let first = char_at(reltocommon, 0)?;
        return Ok(if first == REL_FATHER {
            format!("{t_inlaw}небіж (братанець)")
        } else if first == REL_MOTHER {
            format!("{t_inlaw}небіж (сестринець)")
        } else {
            format!("{t_inlaw}небіж (братанець/сестринець)")
        });
    }
    let line = char_at(reltocommon, level - 2)?;
    if (2..=6).contains(&level) {
        let son = get_son(level - 2, inlaw);
        if line == REL_FATHER {
            let child = char_at(reltocommon, level - 3)?;
            Ok(if child == REL_FATHER {
                format!("{son} небожа по брату")
            } else if child == REL_MOTHER {
                format!("{son} небоги по брату")
            } else {
                format!("{son} небожа/небоги по брату")
            })
        } else if line == REL_MOTHER {
            let child = char_at(reltocommon, level - 3)?;
            Ok(if child == REL_FATHER {
                format!("{son} небожа по сестрі")
            } else if child == REL_MOTHER {
                format!("{son} небоги по сестрі")
            } else {
                format!("{son} небожа/небоги по сестрі")
            })
        } else {
            Ok(format!("{son} небожа/небоги"))
        }
    } else if line == REL_FATHER {
        Ok(format!(
            "{t_inlaw}чоловічий нащадок у {level} поколінні брата"
        ))
    } else if line == REL_MOTHER {
        Ok(format!(
            "{t_inlaw}чоловічий нащадок у {level} поколінні сестри"
        ))
    } else {
        Ok(format!(
            "{t_inlaw}чоловічий нащадок у {level} поколінні брата/сестри"
        ))
    }
}

/// `get_niece`.
fn get_niece(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    let t_inlaw = if inlaw.is_empty() {
        ""
    } else {
        "названий "
    };
    if level == 2 {
        let first = char_at(reltocommon, 0)?;
        return Ok(if first == REL_FATHER {
            format!("{t_inlaw}небога (братанка)")
        } else if first == REL_MOTHER {
            format!("{t_inlaw}небога (сестрениця)")
        } else {
            format!("{t_inlaw}небога (братанка/сестрениця)")
        });
    }
    let line = char_at(reltocommon, level - 2)?;
    if (2..=6).contains(&level) {
        let daughter = get_daughter(level - 2, inlaw);
        if line == REL_FATHER {
            let child = char_at(reltocommon, level - 3)?;
            Ok(if child == REL_FATHER {
                format!("{daughter} небожа по брату")
            } else if child == REL_MOTHER {
                format!("{daughter} небоги по брату")
            } else {
                format!("{daughter} небожа/небоги по брату")
            })
        } else if line == REL_MOTHER {
            let child = char_at(reltocommon, level - 3)?;
            Ok(if child == REL_FATHER {
                format!("{daughter} небожа по сестрі")
            } else if child == REL_MOTHER {
                format!("{daughter} небоги по сестрі")
            } else {
                format!("{daughter} небожа/небоги по сестрі")
            })
        } else {
            // Gramps uses `level` here, not `level - 2`.
            Ok(format!("{} небожа/небоги", get_daughter(level, inlaw)))
        }
    } else if line == REL_FATHER {
        Ok(format!(
            "{t_inlaw}жіночий нащадок у {level} поколінні брата"
        ))
    } else if line == REL_MOTHER {
        Ok(format!(
            "{t_inlaw}жіночий нащадок у {level} поколінні сестри"
        ))
    } else {
        Ok(format!(
            "{t_inlaw}жіночий нащадок у {level} поколінні брата/сестри"
        ))
    }
}

/// `get_nephew_niece_unknown`.
fn get_nephew_niece_unknown(level: i64, reltocommon: &str, inlaw: &str) -> Result<String, Raise> {
    let t_inlaw = if inlaw.is_empty() {
        ""
    } else {
        "названий "
    };
    let line = char_at(reltocommon, level - 2)?;
    Ok(if line == REL_FATHER {
        format!("{t_inlaw}нащадок в {level} поколінні брата")
    } else if line == REL_MOTHER {
        format!("{t_inlaw}нащадок в {level} поколінні сестри")
    } else {
        format!("{t_inlaw}нащадок в {level} поколінні брата aбо сестри")
    })
}

/// `get_level`.
fn get_level(level: i64, gender: Gender) -> String {
    let (table, suffix) = if gender == MALE {
        (&LEVEL_NAME_MALE, "юрідний")
    } else if gender == FEMALE {
        (&LEVEL_NAME_FEMALE, "юрідна")
    } else {
        (&LEVEL_NAME, "юрідний(на)")
    };
    if level < table.len() as i64 {
        level_at(table, level).to_owned()
    } else {
        format!("{level}-{suffix}")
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
        let rel_str = if ga == 0 && gb == 0 {
            "та сама особа".to_owned()
        } else if ga == 0 {
            if gender_b == MALE {
                if has_inlaw && gb == 1 && !step {
                    "зять".to_owned()
                } else {
                    get_son(gb, inlaw)
                }
            } else if gender_b == FEMALE {
                if has_inlaw && gb == 1 && !step {
                    "невістка".to_owned()
                } else {
                    get_daughter(gb, inlaw)
                }
            } else {
                get_child_unknown(gb, inlaw)
            }
        } else if gb == 0 {
            // Gramps tests `Gb == 1` here, never true: "тесть" and "теща" are never given.
            if gender_b == MALE {
                get_father(ga, reltocommon_a, inlaw)?
            } else if gender_b == FEMALE {
                get_mother(ga, reltocommon_a, inlaw)?
            } else {
                get_parent_unknown(ga, reltocommon_a, inlaw)?
            }
        } else if ga == 1 && gb == 1 {
            if gender_b == MALE {
                if has_inlaw && !step {
                    "рідний брат".to_owned()
                } else {
                    "напів рідний брат".to_owned()
                }
            } else if gender_b == FEMALE {
                if has_inlaw && !step {
                    "рідна сестра".to_owned()
                } else {
                    "напів рідна сестра".to_owned()
                }
            } else {
                "брат/сестра".to_owned()
            }
        } else if gb == 1 && ga > 1 {
            if gender_b == MALE {
                get_uncle(ga, reltocommon_a)?
            } else if gender_b == FEMALE {
                get_aunt(ga, reltocommon_a)?
            } else {
                get_uncle_aunt_unknown(ga, reltocommon_a)?
            }
        } else if ga == 1 && gb > 1 {
            if gender_b == MALE {
                get_nephew(gb, reltocommon_b, inlaw)?
            } else if gender_b == FEMALE {
                get_niece(gb, reltocommon_b, inlaw)?
            } else {
                get_nephew_niece_unknown(gb, reltocommon_b, inlaw)?
            }
        } else if ga > 1 && gb > 1 {
            if ga > gb {
                let level = ga - gb + 1;
                let level_name = if level >= 3 {
                    get_level(gb + 1, gender_b)
                } else {
                    get_level(gb, gender_b)
                };
                if gender_b == MALE {
                    let t_inlaw = if has_inlaw { "названий " } else { "" };
                    if level < UNCLE_LEVEL.len() as i64 {
                        format!("{t_inlaw}{level_name} {}", level_at(&UNCLE_LEVEL, level))
                    } else {
                        format!("{t_inlaw}{level_name} пра(пра)дід в {level} поколінні")
                    }
                } else if gender_b == FEMALE {
                    let t_inlaw = if has_inlaw { "названа " } else { "" };
                    if level < AUNT_LEVEL.len() as i64 {
                        format!("{t_inlaw}{level_name} {}", level_at(&AUNT_LEVEL, level))
                    } else {
                        format!("{t_inlaw}{level_name} пра(пра)баба в {level} поколінні")
                    }
                } else {
                    let t_inlaw = if has_inlaw {
                        "названий(на) "
                    } else {
                        ""
                    };
                    if level == 2 {
                        format!("{t_inlaw}{level_name} дядько/тітка")
                    } else {
                        format!("{t_inlaw}{level_name} пра(пра)- дід/баба в {level} поколінні")
                    }
                }
            } else if ga < gb {
                let level_name = get_level(ga, gender_b);
                let level = gb - ga + 1;
                if gender_b == MALE {
                    if level == 2 {
                        format!("{level_name} небіж")
                    } else {
                        format!("{level_name} пра(пра)внук у {level} поколінні")
                    }
                } else if gender_b == FEMALE {
                    if level == 2 {
                        format!("{level_name} небога")
                    } else {
                        format!("{level_name} пра(пра)внучка у {level} поколінні")
                    }
                } else {
                    // `"%s пра(пра)внук(а) у %d поколінні" % level`: not enough arguments.
                    return Err(Raise("TypeError"));
                }
            } else {
                let level_name = get_level(ga, gender_b);
                if gender_b == MALE {
                    let t_inlaw = if has_inlaw { "названий " } else { "" };
                    format!("{t_inlaw}{level_name} брат")
                } else if gender_b == FEMALE {
                    let t_inlaw = if has_inlaw { "названа " } else { "" };
                    format!("{t_inlaw}{level_name} сестра")
                } else {
                    let t_inlaw = if has_inlaw {
                        "названий(на) "
                    } else {
                        ""
                    };
                    format!("{t_inlaw}{level_name} брат/сестра")
                }
            }
        } else {
            "невизначений ступінь спорідненості".to_owned()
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
            "та сама особа"
        } else if ga == 0 {
            match gb {
                1 => "діти",
                2 => "внуки",
                3 => "правнуки",
                4 => "праправнуки",
                _ => "прапрапра(n)внуки",
            }
        } else if gb == 0 {
            match ga {
                1 => "батьки",
                2 => "діди/баби",
                3 => "прадіди/прабаби",
                4 => "прапращури",
                _ => "прапрапра(n)щури",
            }
        } else if ga == 1 && gb == 1 {
            "батьки"
        } else if gb == 1 && ga > 1 {
            "дядьки (вуйки, стрийки) і тітки"
        } else if gb > 1 && ga == 1 {
            "небожі по братові і сестрі"
        } else if ga > 1 && gb > 1 {
            "дальня родина"
        } else {
            "відносини невідомі"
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
            NORM_SIB if !inlaw => {
                by_gender("рідний брат", "рідна сестра", "рідний(а) брат або сестра")
            }
            NORM_SIB => by_gender(
                "названий брат",
                "названа сестра",
                "названий(а) брат або сестра",
            ),
            UNKNOWN_SIB if !inlaw => by_gender("брат", "сестра", "брат або сестра"),
            UNKNOWN_SIB => by_gender("швагро", "братова", "швагро або братова"),
            HALF_SIB_FATHER | HALF_SIB_MOTHER => by_gender(
                "єдинокровний(напіврідний) брат",
                "єдинокровна(напіврідна) сестра",
                "напіврідний(а) брат/сестра",
            ),
            STEP_SIB => by_gender(
                "зведений брат",
                "зведена сестра",
                "зведений брат або сестра",
            ),
            _ => "невизначена ступінь родинних відносин".to_owned(),
        })
    }
}
