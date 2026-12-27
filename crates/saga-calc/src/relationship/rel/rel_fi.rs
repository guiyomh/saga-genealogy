//! Port of gramps/plugins/rel/rel_fi.py
//!
//! The Finnish relationship calculator. It names a relationship from the paths to the common ancestor (`reltocommon_a` and `reltocommon_b`, strings like "fmf") as a chain of genitives: every step up the path becomes "isän" or "äidin", every step down "pojan", "tyttären" or "lapsen", and the last word names the person ("isä", "poika", "serkku", …). Only the single and sibling strings are overridden; the plural and partner strings are Gramps' English base class.
//!
//! As in Gramps, going up a step that is not "f" counts as a mother ("äidin"), while going down only "m" is a daughter and any other step ("a", "F", "M") a child ("lapsen"); `only_birth` and the in-law flags are ignored.
//!
//! `get_cousin` and `get_cousin_genitive` return `None` for a negative level in Gramps, which `" ".join` rejects with a `TypeError`: the port returns `Raise("TypeError")` there. The four methods never reach a negative level.
//!
//! Not ported: `get_parents` and its table `_parents_level`, which nothing in Gramps 6 calls (old API), and the `__main__` test code.

use crate::relationship::{FEMALE, Language, MALE, Raise};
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

/// `get_cousin`: `None` in Gramps for a negative level, which the caller's `join` rejects.
fn get_cousin(level: i64) -> Result<String, Raise> {
    match level {
        0 => Ok(String::new()),
        1 => Ok("serkku".to_owned()),
        2 => Ok("pikkuserkku".to_owned()),
        l if l > 2 => Ok(format!("{l}. serkku")),
        _ => Err(Raise("TypeError")),
    }
}

/// `get_cousin_genitive`: `None` in Gramps for a negative level, which the caller's `join` rejects.
fn get_cousin_genitive(level: i64) -> Result<String, Raise> {
    match level {
        0 => Ok(String::new()),
        1 => Ok("serkun".to_owned()),
        2 => Ok("pikkuserkun".to_owned()),
        l if l > 2 => Ok(format!("{l}. serkun")),
        _ => Err(Raise("TypeError")),
    }
}

/// The ancestors of a path but its last step: "isän" or "äidin".
fn ancestors(rel_string: &[char], count: usize) -> Vec<String> {
    rel_string
        .iter()
        .take(count)
        .map(|&rel| if rel == 'f' { "isän" } else { "äidin" }.to_owned())
        .collect()
}

/// A step down: "pojan", "tyttären" or "lapsen".
fn descendant(rel: char) -> String {
    match rel {
        'f' => "pojan",
        'm' => "tyttären",
        _ => "lapsen",
    }
    .to_owned()
}

/// The person at the end of a descent: "poika", "tytär" or "lapsi".
fn child(person: Gender) -> String {
    if person == MALE {
        "poika"
    } else if person == FEMALE {
        "tytär"
    } else {
        "lapsi"
    }
    .to_owned()
}

/// `get_direct_ancestor`.
fn get_direct_ancestor(person: Gender, rel_string: &[char]) -> String {
    let mut result = ancestors(rel_string, rel_string.len().saturating_sub(1));
    result.push(if person == MALE { "isä" } else { "äiti" }.to_owned());
    result.join(" ")
}

/// `get_direct_descendant`.
fn get_direct_descendant(person: Gender, rel_string: &[char]) -> String {
    let mut result: Vec<String> = rel_string
        .iter()
        .rev()
        .skip(1)
        .map(|&rel| descendant(rel))
        .collect();
    result.push(child(person));
    result.join(" ")
}

/// `get_ancestors_cousin`.
fn get_ancestors_cousin(
    rel_string_long: &[char],
    rel_string_short: &[char],
) -> Result<String, Raise> {
    let removed = rel_string_long.len() as i64 - rel_string_short.len() as i64;
    let level = rel_string_short.len() as i64 - 1;
    let mut result = Vec::new();
    for ix in 0..removed {
        result.push(
            if py_at(rel_string_long, ix)? == 'f' {
                "isän"
            } else {
                "äidin"
            }
            .to_owned(),
        );
    }
    result.push(get_cousin(level)?);
    Ok(result.join(" "))
}

/// `get_cousins_descendant`.
fn get_cousins_descendant(
    person: Gender,
    rel_string_long: &[char],
    rel_string_short: &[char],
) -> Result<String, Raise> {
    let removed = rel_string_long.len() as i64 - rel_string_short.len() as i64 - 1;
    let level = rel_string_short.len() as i64 - 1;
    let mut result = Vec::new();
    if level != 0 {
        result.push(get_cousin_genitive(level)?);
    } else if py_at(rel_string_long, removed)? == 'f' {
        result.push("veljen".to_owned());
    } else {
        result.push("sisaren".to_owned());
    }
    for ix in (0..removed).rev() {
        result.push(descendant(py_at(rel_string_long, ix)?));
    }
    result.push(child(person));
    Ok(result.join(" "))
}

/// `get_ancestors_brother`.
fn get_ancestors_brother(rel_string: &[char]) -> String {
    let mut result = ancestors(rel_string, rel_string.len().saturating_sub(1));
    result.push("veli".to_owned());
    result.join(" ")
}

/// `get_ancestors_sister`.
fn get_ancestors_sister(rel_string: &[char]) -> String {
    let mut result = ancestors(rel_string, rel_string.len().saturating_sub(1));
    result.push("sisar".to_owned());
    result.join(" ")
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
            Ok(get_direct_ancestor(other_person, second_rel))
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
        get_ancestors_cousin(second_rel, first_rel)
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
        if gender_b == MALE {
            Ok(get_ancestors_brother(&[]))
        } else {
            Ok(get_ancestors_sister(&[]))
        }
    }
}
