//! Port of gramps/plugins/rel/rel_is.py
//!
//! The Icelandic relationship calculator. It names a relationship from the paths to the common ancestor (`reltocommon_a` and `reltocommon_b`, strings like "fmf"): every step up the path becomes "faðir" or "móðir" (or "föður", "móður" before a sibling), every step down "sonur" or "dóttir", and `pair_up` joins the words two by two into compounds with a genitive "s" between the compounds. Cousins get the "-menningur" terms of `COUSIN_LEVEL`. Only the single and sibling strings are overridden; the plural and partner strings are Gramps' English base class.
//!
//! As in Gramps, a step that is not "f" counts as a mother: a family step ("a") or a non-birth step ("F", "M") reads "móðir", "dóttir" or "systir", and `only_birth` and the in-law flags are ignored. Gramps' own quirks are kept: `get_two_way_rel` steps down with the Danish words "sønne" and "datter", and `get_cousins_descendant` writes "fændi" for "frændi".
//!
//! Not ported: `get_parents`, which nothing in Gramps 6 calls (old API), and the `__main__` test code.

use crate::relationship::{Language, MALE, Raise};
use saga_model::person::Gender;

/// `_cousin_level`.
const COUSIN_LEVEL: [&str; 20] = [
    "",
    "", // brother/sister, frændi/frænka -- these are taken care of separately
    "þremenningur",
    "fjórmenningur",
    "fimmmenningur",
    "sexmenningur",
    "sjömenningur",
    "áttmenningur",
    "nímenningur",
    "tímenningur",
    "ellefumenningur",
    "tólfmenningur",
    "þrettánmenningur",
    "fjórtánmenningur",
    "fimtánmenningur",
    "sekstenmenning",
    "syttenmenning",
    "attenmenning",
    "nittenmenning",
    "tyvemenning",
];

/// `_cousin_terms`: `_cousin_level` plus "frændi" and "frænka".
fn is_cousin_term(word: &str) -> bool {
    COUSIN_LEVEL.contains(&word) || word == "frændi" || word == "frænka"
}

/// `RelationshipCalculator`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RelationshipCalculator;

/// The steps of a path, so that indexes count characters as Python does.
fn steps(path: &str) -> Vec<char> {
    path.chars().collect()
}

/// Python's `seq[index]`: a negative index counts from the end, out of range raises `IndexError`.
fn py_at(seq: &[char], index: i64) -> Result<char, Raise> {
    let len = seq.len() as i64;
    let i = if index < 0 { index + len } else { index };
    if (0..len).contains(&i) {
        Ok(seq[i as usize])
    } else {
        Err(Raise("IndexError"))
    }
}

/// `get_cousin`.
fn get_cousin(level: i64) -> &'static str {
    if level > COUSIN_LEVEL.len() as i64 - 1 {
        "fjarskyldur ættingi"
    } else {
        COUSIN_LEVEL[level as usize]
    }
}

/// `pair_up`.
fn pair_up(rel_list: &[&str]) -> String {
    let mut result: Vec<String> = Vec::new();
    let mut item = String::new();
    for &word in rel_list {
        if word.is_empty() {
            continue;
        }
        if is_cousin_term(word) {
            if !item.is_empty() {
                result.push(std::mem::take(&mut item));
            }
            result.push(word.to_owned());
            continue;
        }
        if !item.is_empty() {
            let word = if word == "synir" { "sonur" } else { word };
            result.push(format!("{item}{word}"));
            item.clear();
        } else {
            item = word.to_owned();
        }
    }
    if !item.is_empty() {
        result.push(item);
    }
    join_genitive(result)
}

/// `" ".join([item + "s" for item in result[0:-1]] + result[-1:])`.
fn join_genitive(mut result: Vec<String>) -> String {
    let Some(last) = result.pop() else {
        return String::new();
    };
    let mut words: Vec<String> = result.into_iter().map(|w| w + "s").collect();
    words.push(last);
    words.join(" ")
}

/// `get_direct_ancestor`.
fn get_direct_ancestor(rel_string: &[char]) -> String {
    let result: Vec<&str> = rel_string
        .iter()
        .map(|&rel| if rel == 'f' { "faðir" } else { "móðir" })
        .collect();
    pair_up(&result)
}

/// `get_direct_descendant`.
fn get_direct_descendant(person: Gender, rel_string: &[char]) -> String {
    let mut result: Vec<&str> = Vec::new();
    for &rel in rel_string.iter().rev().skip(1) {
        result.push(if rel == 'f' { "synir" } else { "dætur" });
    }
    result.push(if person == MALE { "sonur" } else { "dóttir" });
    pair_up(&result)
}

/// `get_ancestors_cousin`.
fn get_ancestors_cousin(
    person: Gender,
    rel_string_long: &[char],
    rel_string_short: &[char],
) -> Result<String, Raise> {
    let mut result: Vec<&str> = Vec::new();
    let removed = rel_string_long.len() as i64 - rel_string_short.len() as i64;
    let level = rel_string_short.len() as i64 - 1;
    for ix in 0..removed {
        result.push(if py_at(rel_string_long, ix)? == 'f' {
            "faðir"
        } else {
            "móðir"
        });
    }
    if level > 1 {
        result.push(get_cousin(level));
    } else if person == MALE {
        result.push("frændi");
    } else {
        result.push("frænka");
    }
    let main_string = get_two_way_rel(person, rel_string_short, rel_string_long)?;
    let aux_string = pair_up(&result);
    Ok(format!("{main_string} ({aux_string})"))
}

/// `get_cousins_descendant`.
fn get_cousins_descendant(
    person: Gender,
    rel_string_long: &[char],
    rel_string_short: &[char],
) -> Result<String, Raise> {
    let mut result: Vec<&str> = Vec::new();
    let mut aux_string = String::new();
    let removed = rel_string_long.len() as i64 - rel_string_short.len() as i64 - 1;
    let level = rel_string_short.len() as i64 - 1;
    if level > 1 {
        result.push(get_cousin(level));
    } else if level == 1 {
        result.push(if py_at(rel_string_long, removed)? == 'f' {
            "fændi"
        } else {
            "frænka"
        });
    } else if py_at(rel_string_long, removed)? == 'f' {
        result.push("bróðir");
    } else {
        result.push("systir");
    }
    for ix in (0..removed).rev() {
        result.push(if py_at(rel_string_long, ix)? == 'f' {
            "sonur"
        } else {
            "dóttir"
        });
    }
    result.push(if person == MALE { "sonur" } else { "dóttir" });
    let main_string = get_two_way_rel(person, rel_string_long, rel_string_short)?;
    if level != 0 {
        aux_string = format!(" ({})", pair_up(&result));
    }
    Ok(format!("{main_string}{aux_string}"))
}

/// `get_ancestors_brother`.
fn get_ancestors_brother(rel_string: &[char]) -> String {
    get_ancestors_sibling(rel_string, "bróðir")
}

/// `get_ancestors_sister`.
fn get_ancestors_sister(rel_string: &[char]) -> String {
    get_ancestors_sibling(rel_string, "systir")
}

/// The common body of `get_ancestors_brother` and `get_ancestors_sister`: the ancestors of the path, then `last`.
fn get_ancestors_sibling(rel_string: &[char], last: &'static str) -> String {
    let mut result: Vec<&str> = rel_string
        .iter()
        .take(rel_string.len().saturating_sub(1))
        .map(|&rel| if rel == 'f' { "föður" } else { "móður" })
        .collect();
    result.push(last);
    pair_up(&result)
}

/// `get_two_way_rel`.
fn get_two_way_rel(
    person: Gender,
    first_rel_string: &[char],
    second_rel_string: &[char],
) -> Result<String, Raise> {
    let mut result: Vec<&str> = second_rel_string
        .iter()
        .take(second_rel_string.len().saturating_sub(1))
        .map(|&rel| if rel == 'f' { "föður" } else { "móður" })
        .collect();
    if first_rel_string.len() > 1 {
        result.push(if py_at(first_rel_string, -2)? == 'f' {
            "bróðir"
        } else {
            "systir"
        });
        let len = first_rel_string.len() as i64;
        for ix in (0..len - 2).rev() {
            result.push(if py_at(first_rel_string, ix)? == 'f' {
                "sønne"
            } else {
                "datter"
            });
        }
        result.push(if person == MALE { "sonur" } else { "dóttir" });
    } else {
        result.push(if person == MALE { "bróðir" } else { "systir" });
    }
    Ok(pair_up(&result))
}

/// `get_relationship`: the relationship string, without the unused `common`.
fn get_relationship(
    second_rel: &[char],
    first_rel: &[char],
    other_person: Gender,
) -> Result<String, Raise> {
    if first_rel.is_empty() {
        if second_rel.is_empty() {
            Ok(String::new())
        } else {
            Ok(get_direct_ancestor(second_rel))
        }
    } else if second_rel.is_empty() {
        Ok(get_direct_descendant(other_person, first_rel))
    } else if first_rel.len() == 1 {
        if other_person == MALE {
            Ok(get_ancestors_brother(second_rel))
        } else {
            Ok(get_ancestors_sister(second_rel))
        }
    } else if second_rel.len() >= first_rel.len() {
        get_ancestors_cousin(other_person, second_rel, first_rel)
    } else {
        get_cousins_descendant(other_person, first_rel, second_rel)
    }
}

impl Language for RelationshipCalculator {
    fn get_single_relationship_string(
        &self,
        _ga: i64,
        _gb: i64,
        _gender_a: Gender,
        gender_b: Gender,
        reltocommon_a: &str,
        reltocommon_b: &str,
        _only_birth: bool,
        _in_law_a: bool,
        _in_law_b: bool,
    ) -> Result<String, Raise> {
        get_relationship(&steps(reltocommon_a), &steps(reltocommon_b), gender_b)
    }

    fn get_sibling_relationship_string(
        &self,
        _sib_type: i64,
        _gender_a: Gender,
        gender_b: Gender,
        _in_law_a: bool,
        _in_law_b: bool,
    ) -> Result<String, Raise> {
        get_two_way_rel(gender_b, &[], &[])
    }
}
