//! Port of gramps/plugins/rel/rel_da.py
//!
//! The Danish relationship calculator. It names a relationship from the paths to the common ancestor (`reltocommon_a` and `reltocommon_b`, strings like "fmf"): every step up the path becomes "far" or "mor", every step down "søn" or "datter", and `pair_up` joins the words two by two into compounds ("farmor", "sønnesøn", "morbror", "farster") with a genitive "s" between the compounds. Only the single and sibling strings are overridden; the plural and partner strings are Gramps' English base class.
//!
//! As in Gramps, a step that is not "f" counts as a mother: a family step ("a") or a non-birth step ("F", "M") reads "mor", "datter" or "søster", and `only_birth` and the in-law flags are ignored.
//!
//! Not ported: `get_parents`, which nothing in Gramps 6 calls (old API), the `__main__` test code, and the module tables `_level_name`, `_parents_level`, `_father_level`, `_mother_level`, `_son_level`, `_daughter_level`, `_sister_level`, `_brother_level`, `_nephew_level` and `_niece_level`, which only `get_parents` reads or nothing reads at all.

use crate::relationship::{Language, MALE, Raise};
use saga_model::person::Gender;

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

/// `pair_up`.
fn pair_up(rel_list: &[&str]) -> String {
    let mut result: Vec<String> = Vec::new();
    let mut item = String::new();
    for &word in rel_list {
        if word.is_empty() {
            continue;
        }
        if !item.is_empty() {
            let mut word = word;
            if word == "søster" {
                // `item = item[0:-1]`
                item.pop();
                word = "ster";
            } else if word == "sønne" {
                word = "søn";
            }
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
        .map(|&rel| if rel == 'f' { "far" } else { "mor" })
        .collect();
    pair_up(&result)
}

/// `get_direct_descendant`.
fn get_direct_descendant(person: Gender, rel_string: &[char]) -> String {
    let mut result: Vec<&str> = Vec::new();
    for &rel in rel_string.iter().rev().skip(1) {
        result.push(if rel == 'f' { "sønne" } else { "datter" });
    }
    result.push(if person == MALE { "søn" } else { "datter" });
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
        .map(|&rel| if rel == 'f' { "far" } else { "mor" })
        .collect();
    if first_rel_string.len() > 1 {
        result.push(if py_at(first_rel_string, -2)? == 'f' {
            "bror"
        } else {
            "søster"
        });
        let len = first_rel_string.len() as i64;
        for ix in (0..len - 2).rev() {
            result.push(if py_at(first_rel_string, ix)? == 'f' {
                "sønne"
            } else {
                "datter"
            });
        }
        result.push(if person == MALE { "søn" } else { "datter" });
    } else {
        result.push(if person == MALE { "bror" } else { "søster" });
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
    } else {
        get_two_way_rel(other_person, first_rel, second_rel)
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
