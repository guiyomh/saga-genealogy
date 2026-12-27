//! Port of gramps/plugins/rel/rel_sv.py
//!
//! The Swedish relationship calculator. It names a relationship from the paths to the common ancestor (`reltocommon_a` and `reltocommon_b`, strings like "fmf"): every step up the path becomes "far" or "mor", every step down "son" or "dotter", and `pair_up` joins the words two by two into compounds ("farmor", "dotterson", "faster", "brorsdotter") with a genitive "s" between the compounds. Cousins get the "-männing" terms of `COUSIN_LEVEL`. A step relationship is marked with "styv" or " [styv]", an in-law one with "svär", "svåger", "svägerska" or "ingift". The single, plural and sibling strings are overridden; the partner string is Gramps' English base class.
//!
//! The class constants `STEP`, `HALF` and `INLAW` ("styv", "halv", "ingift ") shadow the English ones of the base class; they are the module constants `STEP`, `HALF` and `INLAW` here.
//!
//! As in Gramps, a step that is not "f" counts as a mother, so a family step ("a") or a non-birth step ("F", "M") reads "mor", "dotter" or "syster". `pair_up` adds " [styv]" only when the joined string starts with " [styv]" (Gramps tests `not gen_result.rfind(" [styv]")`, true only for an index of 0), which never happens: the port keeps the test as written.
//!
//! Where Gramps raises, the port returns the same exception: `IndexError` when `result[-1]` is set on an empty list (a person of a gender other than male, female or unknown at the end of a descent, with an in-law) or when `get_plural_relationship_string` reads `_level_name[Gb]` for `Gb` = 21; `UnboundLocalError` when `get_sibling_relationship_string` gets a sibling type outside `NORM_SIB`..`UNKNOWN_SIB`. The four methods reach none of them on the fixture.
//!
//! Not ported: the `__main__` test code.

use crate::relationship::{
    FEMALE, HALF_SIB_FATHER, HALF_SIB_MOTHER, Language, MALE, NORM_SIB, Raise, STEP_SIB, UNKNOWN,
    UNKNOWN_SIB,
};
use saga_model::person::Gender;

/// `_cousin_level`.
const COUSIN_LEVEL: [&str; 30] = [
    "",
    "kusin",
    "tremänning",
    "fyrmänning",
    "femmänning",
    "sexmänning",
    "sjumänning",
    "åttamänning",
    "niomänning",
    "tiomänning",
    "elvammänning",
    "tolvmänning",
    "trettonmänning",
    "fjortonmänning",
    "femtonmänning",
    "sextonmänning",
    "sjuttonmänning",
    "artonmänning",
    "nittonmänning",
    "tjugomänning",
    "tjugoettmänning",
    "tjugotvåmänning",
    "tjugotremänning",
    "tjugofyramänning",
    "tjugofemmänning",
    "tjugoexmänning",
    "tjugosjumänning",
    "tjugoåttamänning",
    "tjugoniomänning",
    "trettiomänning",
];

/// `_children_level`.
const CHILDREN_LEVEL: i64 = 20;

/// `_level_name`.
const LEVEL_NAME: [&str; 21] = [
    "",
    "första",
    "andra",
    "tredje",
    "fjärde",
    "femte",
    "sjätte",
    "sjunde",
    "åttonde",
    "nionde",
    "tionde",
    "elfte",
    "tolfte",
    "trettonde",
    "fjortonde",
    "femtonde",
    "sextonde",
    "sjuttonde",
    "artonde",
    "nittonde",
    "tjugonde",
];

/// `RelationshipCalculator.STEP`.
const STEP: &str = "styv";
/// `RelationshipCalculator.HALF`.
const HALF: &str = "halv";
/// `RelationshipCalculator.INLAW`.
const INLAW: &str = "ingift ";

/// `RelationshipCalculator`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RelationshipCalculator;

/// The steps of a path, so that indexes count characters as Python does.
fn steps(path: &str) -> Vec<char> {
    path.chars().collect()
}

/// Python's `seq[index]`: a negative index counts from the end, out of range raises `IndexError`.
fn py_at<T: Copy>(seq: &[T], index: i64) -> Result<T, Raise> {
    let len = seq.len() as i64;
    let i = if index < 0 { index + len } else { index };
    if (0..len).contains(&i) {
        Ok(seq[i as usize])
    } else {
        Err(Raise("IndexError"))
    }
}

/// Python's `result[-1] = f(result[-1])`: `IndexError` on an empty list.
fn set_last(result: &mut [String], f: impl FnOnce(&str) -> String) -> Result<(), Raise> {
    match result.last_mut() {
        Some(last) => {
            *last = f(last);
            Ok(())
        }
        None => Err(Raise("IndexError")),
    }
}

/// The ancestors of a path: "far" or "mor" for its first `count` steps.
fn ancestors(rel_string: &[char], count: usize) -> Vec<String> {
    rel_string
        .iter()
        .take(count)
        .map(|&rel| if rel == 'f' { "far" } else { "mor" }.to_owned())
        .collect()
}

/// The common tail of the `_get_*` methods: the step prefix on a single word, the in-law prefix "svär", and the genitive of the next-to-last word.
fn step_inlaw_genitive(
    result: &mut [String],
    person_gender: Gender,
    step: &str,
    inlaw: &str,
) -> Result<(), Raise> {
    if !step.is_empty() && result.len() == 1 {
        result[0] = format!("{STEP}{}", result[0]);
    }
    if !inlaw.is_empty() {
        // Preceed with inlaw prefix
        set_last(result, |last| format!("svär{last}"))?;
    }
    genitive(result, person_gender == UNKNOWN || !inlaw.is_empty());
    Ok(())
}

/// `result[-2] = result[-2] + "s "` when the list has an even length above one and `cond` holds.
fn genitive(result: &mut [String], cond: bool) {
    let len = result.len();
    if len > 1 && len % 2 == 0 && cond {
        result[len - 2].push_str("s ");
    }
}

/// `_get_cousin`; `step` is its truth value.
fn get_cousin(level: i64, step: bool, inlaw: &str) -> Result<String, Raise> {
    if level > COUSIN_LEVEL.len() as i64 - 1 {
        Ok("avlägset släkt".to_owned())
    } else {
        let mut result = format!("{inlaw}{}", py_at(&COUSIN_LEVEL, level)?);
        if step {
            result.push_str(" [styv]");
        }
        Ok(result)
    }
}

/// `pair_up`.
fn pair_up(rel_list: &[String], step: &str) -> String {
    let mut result: Vec<String> = Vec::new();
    let mut item = String::new();
    for word in rel_list {
        if word.is_empty() {
            continue;
        }
        if COUSIN_LEVEL.contains(&word.replace(" [styv]", "").as_str()) {
            if !item.is_empty() {
                result.push(std::mem::take(&mut item));
            }
            result.push(word.clone());
            continue;
        }
        if !item.is_empty() {
            let mut word = word.as_str();
            if word == "syster" {
                // `item = item[0:-1]`
                item.pop();
                word = "ster";
            } else if word == "dotter" && item == "bror" {
                item = "brors".to_owned();
            }
            result.push(format!("{item}{word}"));
            item.clear();
        } else {
            item = word.clone();
        }
    }
    if !item.is_empty() {
        result.push(item);
    }
    let mut gen_result = match result.pop() {
        None => String::new(),
        Some(last) => {
            let mut words: Vec<String> = result.into_iter().map(|w| w + "s").collect();
            words.push(last);
            words.join(" ")
        }
    };
    // `not gen_result.rfind(" [styv]")`: true only when the last " [styv]" is at index 0.
    if rel_list.len() > 1 && !step.is_empty() && gen_result.rfind(" [styv]") == Some(0) {
        gen_result.push_str(" [styv]");
    }
    gen_result
}

/// `_get_direct_ancestor`.
fn get_direct_ancestor(
    person_gender: Gender,
    rel_string: &[char],
    step: &str,
    inlaw: &str,
) -> Result<String, Raise> {
    let mut result = ancestors(rel_string, rel_string.len());
    if person_gender == MALE {
        set_last(&mut result, |_| "far".to_owned())?;
    }
    if person_gender == FEMALE {
        set_last(&mut result, |_| "mor".to_owned())?;
    }
    if person_gender == UNKNOWN {
        set_last(&mut result, |_| "förälder".to_owned())?;
    }
    step_inlaw_genitive(&mut result, person_gender, step, inlaw)?;
    Ok(pair_up(&result, step))
}

/// The person at the end of a descent: "son", "dotter", "barn" or "-son/dotter", or nothing for another gender.
fn push_child(result: &mut Vec<String>, person_gender: Gender, inlaw: &str) {
    if person_gender == MALE {
        result.push("son".to_owned());
    } else if person_gender == FEMALE {
        result.push("dotter".to_owned());
    } else {
        if person_gender == UNKNOWN && inlaw.is_empty() {
            result.push("barn".to_owned());
        }
        if person_gender == UNKNOWN && !inlaw.is_empty() {
            result.push("-son/dotter".to_owned());
        }
    }
}

/// A step down: "son" or "dotter".
fn descendant(rel: char) -> String {
    if rel == 'f' { "son" } else { "dotter" }.to_owned()
}

/// `_get_direct_descendant`.
fn get_direct_descendant(
    person_gender: Gender,
    rel_string: &[char],
    step: &str,
    inlaw: &str,
) -> Result<String, Raise> {
    let mut result: Vec<String> = rel_string
        .iter()
        .rev()
        .skip(1)
        .map(|&rel| descendant(rel))
        .collect();
    push_child(&mut result, person_gender, inlaw);
    step_inlaw_genitive(&mut result, person_gender, step, inlaw)?;
    Ok(pair_up(&result, step))
}

/// `_get_ancestors_cousin`.
fn get_ancestors_cousin(
    rel_string_long: &[char],
    rel_string_short: &[char],
    step: &str,
    inlaw: &str,
) -> Result<String, Raise> {
    let removed = rel_string_long.len() as i64 - rel_string_short.len() as i64;
    let level = rel_string_short.len() as i64 - 1;
    let mut result = Vec::new();
    for ix in 0..removed {
        result.push(
            if py_at(rel_string_long, ix)? == 'f' {
                "far"
            } else {
                "mor"
            }
            .to_owned(),
        );
    }
    let inlaw = if inlaw.is_empty() {
        inlaw
    } else {
        "s ingifta "
    };
    result.push(get_cousin(level, !step.is_empty(), inlaw)?);
    if !step.is_empty() && result.len() == 1 {
        result[0] = format!("{STEP}{}", result[0]);
    }
    Ok(pair_up(&result, step))
}

/// `_get_cousins_descendant`.
fn get_cousins_descendant(
    person_gender: Gender,
    rel_string_long: &[char],
    rel_string_short: &[char],
    step: &str,
    inlaw: &str,
) -> Result<String, Raise> {
    let removed = rel_string_long.len() as i64 - rel_string_short.len() as i64 - 1;
    let level = rel_string_short.len() as i64 - 1;
    let mut result = Vec::new();
    if level != 0 {
        result.push(get_cousin(level, !step.is_empty(), inlaw)?);
    } else if py_at(rel_string_long, removed)? == 'f' {
        result.push("bror".to_owned());
    } else {
        result.push("syster".to_owned());
    }
    for ix in (0..removed).rev() {
        result.push(descendant(py_at(rel_string_long, ix)?));
    }
    push_child(&mut result, person_gender, inlaw);
    step_inlaw_genitive(&mut result, person_gender, step, inlaw)?;
    Ok(pair_up(&result, step))
}

/// `_get_ancestors_brother`.
fn get_ancestors_brother(
    rel_string: &[char],
    person_gender: Gender,
    step: &str,
    inlaw: &str,
) -> Result<String, Raise> {
    let mut result = ancestors(rel_string, rel_string.len().saturating_sub(1));
    result.push("bror".to_owned());
    if person_gender == UNKNOWN {
        set_last(&mut result, |_| "syskon".to_owned())?;
    }
    if !step.is_empty() && result.len() == 1 {
        result[0] = format!("{STEP}{}", result[0]);
    }
    if !inlaw.is_empty() {
        // Preceed with inlaw prefix
        set_last(&mut result, |_| "svåger".to_owned())?;
    }
    if !inlaw.is_empty() && person_gender == UNKNOWN {
        // Preceed with inlaw prefix
        set_last(&mut result, |_| "svåger/svägerska".to_owned())?;
    }
    genitive(&mut result, person_gender == UNKNOWN || !inlaw.is_empty());
    Ok(pair_up(&result, step))
}

/// `_get_ancestors_sister`.
fn get_ancestors_sister(rel_string: &[char], step: &str, inlaw: &str) -> Result<String, Raise> {
    let mut result = ancestors(rel_string, rel_string.len().saturating_sub(1));
    result.push("syster".to_owned());
    if !step.is_empty() && result.len() == 1 {
        result[0] = format!("{STEP}{}", result[0]);
    }
    if !inlaw.is_empty() {
        // Preceed with inlaw prefix
        set_last(&mut result, |_| "svägerska".to_owned())?;
    }
    genitive(&mut result, !inlaw.is_empty());
    Ok(pair_up(&result, step))
}

/// `_get_cousin_kinship`.
fn get_cousin_kinship(ga: i64) -> Result<String, Raise> {
    let rel_str = get_cousin(ga - 1, false, "")?;
    if ga == 2 {
        Ok(rel_str + "er")
    } else {
        Ok(rel_str + "ar")
    }
}

/// `["barn"] * count` as `range(count)` builds it: nothing for a negative count.
fn barn(count: i64) -> impl Iterator<Item = String> {
    (0..count).map(|_| "barn".to_owned())
}

impl Language for RelationshipCalculator {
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
        let mut rel_str = "avlägsna släktingar".to_owned();
        if ga == 0 {
            // These are descendants
            if gb < CHILDREN_LEVEL {
                let result: Vec<String> = barn(gb).collect();
                rel_str = pair_up(&result, "");
            } else {
                rel_str = "avlägsna ättlingar".to_owned();
            }
        } else if gb == 0 {
            // These are parents/grand parents
            if ga < level_len {
                if ga == 1 {
                    rel_str = "föräldrar".to_owned();
                } else {
                    rel_str = format!(
                        "far- och morföräldrar i {} generationen",
                        py_at(&LEVEL_NAME, ga)?
                    );
                }
            } else {
                rel_str = "avlägsna förfäder".to_owned();
            }
        } else if gb == 1 {
            // These are siblings/aunts/uncles
            if ga < level_len {
                if ga == 1 {
                    rel_str = "syskon".to_owned();
                } else {
                    rel_str = format!(
                        "förfäders syskon i {} generationen",
                        py_at(&LEVEL_NAME, ga - 1)?
                    );
                }
            } else {
                rel_str = "avlägsna farbröder/morbröder/fastrar/mostrar".to_owned();
            }
        } else if ga == 1 {
            // These are nieces/nephews
            if gb < level_len {
                let mut result = vec!["syskonbarn".to_owned()];
                result.extend(barn(gb - 2));
                rel_str = pair_up(&result, "");
            } else {
                rel_str = "avlägsna brorsöner/systersöner/brorsdöttrar/systerdöttrar".to_owned();
            }
        } else if ga > 1 && ga == gb {
            // These are cousins in the same generation
            rel_str = get_cousin_kinship(ga)?;
        } else if ga > 1 && ga > gb {
            if gb <= level_len {
                let kinship = get_cousin_kinship(ga)?;
                rel_str = format!(
                    "förfäders {kinship} i {} generationen",
                    py_at(&LEVEL_NAME, gb)?
                );
            } else {
                rel_str = "avlägsna kusiner".to_owned();
            }
        } else if gb > 1 && gb > ga {
            if ga <= level_len {
                let mut result = vec![get_cousin(ga - 1, false, "")?];
                result.extend(barn(gb - ga));
                rel_str = pair_up(&result, "");
            } else {
                rel_str = "avlägsna kusiner".to_owned();
            }
        }
        if in_law_b {
            rel_str = format!("makar till {rel_str}");
        }
        Ok(rel_str)
    }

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
        let step = if only_birth { "" } else { STEP };
        let inlaw = if in_law_a || in_law_b { INLAW } else { "" };
        let rel_a = steps(reltocommon_a);
        let rel_b = steps(reltocommon_b);
        let mut rel_str = format!("avlägsen {step}-släkting eller {inlaw} släkting");
        if ga == 0 {
            // b is descendant of a
            if gb == 0 {
                rel_str = "samma person".to_owned();
            } else {
                rel_str = get_direct_descendant(gender_b, &rel_b, step, inlaw)?;
            }
        } else if gb == 0 {
            // b is parents/grand parent of a
            rel_str = get_direct_ancestor(gender_b, &rel_a, step, inlaw)?;
        } else if gb == 1 {
            // b is sibling/aunt/uncle of a
            if gender_b == MALE || gender_b == UNKNOWN {
                rel_str = get_ancestors_brother(&rel_a, gender_b, step, inlaw)?;
            } else if gender_b == FEMALE {
                rel_str = get_ancestors_sister(&rel_a, step, inlaw)?;
            }
        } else if ga == gb {
            // a and b cousins in the same generation
            rel_str = get_cousin(ga - 1, !step.is_empty(), inlaw)?;
        } else if ga > gb {
            rel_str = get_ancestors_cousin(&rel_a, &rel_b, step, inlaw)?;
        } else if gb > ga {
            rel_str = get_cousins_descendant(gender_b, &rel_b, &rel_a, step, inlaw)?;
        }
        Ok(rel_str)
    }

    fn get_sibling_relationship_string(
        &self,
        sib_type: i64,
        _gender_a: Gender,
        gender_b: Gender,
        _in_law_a: bool,
        _in_law_b: bool,
    ) -> Result<String, Raise> {
        let typestr = if sib_type == NORM_SIB || sib_type == UNKNOWN_SIB {
            ""
        } else if sib_type == HALF_SIB_MOTHER || sib_type == HALF_SIB_FATHER {
            HALF
        } else if sib_type == STEP_SIB {
            STEP
        } else {
            return Err(Raise("UnboundLocalError"));
        };
        let rel_str = if gender_b == MALE {
            "bror"
        } else if gender_b == FEMALE {
            "syster"
        } else {
            "syskon"
        };
        Ok(format!("{typestr}{rel_str}"))
    }
}
