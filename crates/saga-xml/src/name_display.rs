//! Port of gramps/gen/display/name.py, as far as the Gramps XML import uses it
//!
//! The importer names people in the descriptions it gives old events (`EVENT_PERSON_STR`, `family_name`) and in its list of merge candidates: `displayer.display(person)` with the standard formats. The full displayer (custom formats, the raw-data functions, the format editor) comes with the user interface; see `port/notes.md`, M3.
//!
//! Ported: `cleanup_name`, `_raw_full_surname` and `__format_raw_surname`, and `display`/`display_name` for the standard formats "Surname, Given Suffix" (the default), "Given" and "Given Surname Suffix", as the generated functions of `_make_fn` compute them. Not ported: the format "Main Surnames, Given Patronymic Suffix Prefix" and custom formats, which fall back to the default here.

use saga_i18n::glocale;
use saga_model::name::Name;
use saga_model::person::Person;
use saga_model::surname::Surname;

/// `ARABIC_COMMA` of gramps/gen/const.py.
const ARABIC_COMMA: &str = "\u{060C}";
/// `ARABIC_SEMICOLON` of gramps/gen/const.py.
const ARABIC_SEMICOLON: &str = "\u{061B}";

/// `cleanup_name`: collapse white space; a lone comma, semicolon or colon sticks to the word before it.
pub fn cleanup_name(namestring: &str) -> String {
    let mut parts = namestring.split_whitespace();
    let Some(first) = parts.next() else {
        return String::new();
    };
    let mut result = first.to_owned();
    for val in parts {
        if [",", ";", ":", ARABIC_COMMA, ARABIC_SEMICOLON].contains(&val) {
            result.push_str(val);
        } else {
            result.push(' ');
            result.push_str(val);
        }
    }
    result
}

/// `__format_raw_surname`: prefix, surname and connector; a hyphen connector is not padded.
fn format_surname(surname: &Surname) -> String {
    let mut result = surname.prefix.clone();
    if !result.is_empty() {
        result.push(' ');
    }
    result.push_str(&surname.surname);
    if !result.is_empty() && surname.connector != "-" {
        result.push_str(&format!(" {} ", surname.connector));
    } else {
        result.push_str(&surname.connector);
    }
    result
}

/// `_raw_full_surname`: every surname, formatted, then stripped.
pub fn full_surname(surnames: &[Surname]) -> String {
    let result: String = surnames.iter().map(format_surname).collect();
    crate::pyutil::strip(&result).to_owned()
}

/// `ifNotEmpty` of the generated functions.
fn if_not_empty(text: &str, prefix: &str, suffix: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!("{prefix}{text}{suffix}")
    }
}

/// `NameDisplay.display_name`: the name in its display format, the default format when that is not a standard active one.
pub fn display_name(name: &Name) -> String {
    let surname = full_surname(&name.surname_list);
    match name.display_as {
        Name::FN => cleanup_name(&name.first_name),
        Name::FNLN => cleanup_name(&format!("{} {} {}", name.first_name, surname, name.suffix)),
        // LNFN, the default format of a new configuration ("%l, %f %s"; the comma is translated).
        _ => {
            let comma = glocale().gettext(",", "");
            cleanup_name(&format!(
                "{}{} {}",
                surname,
                if_not_empty(&name.first_name, &format!("{comma} "), ""),
                name.suffix
            ))
        }
    }
}

/// `NameDisplay.display`: the primary name of a person.
pub fn display(person: &Person) -> String {
    display_name(&person.primary_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(first: &str, surnames: &[(&str, &str, &str)], suffix: &str, display_as: i64) -> Name {
        let mut name = Name {
            first_name: first.to_owned(),
            suffix: suffix.to_owned(),
            display_as,
            ..Default::default()
        };
        for (prefix, surname, connector) in surnames {
            name.surname_list.push(Surname {
                prefix: (*prefix).to_owned(),
                surname: (*surname).to_owned(),
                connector: (*connector).to_owned(),
                ..Default::default()
            });
        }
        name
    }

    #[test]
    fn standard_formats() {
        let n = name(
            "Jan",
            &[("van", "Dijk", ""), ("", "Smit", "-"), ("", "Jansen", "")],
            "Jr",
            0,
        );
        assert_eq!(display_name(&n), "van Dijk Smit-Jansen, Jan Jr");
        let mut n2 = n.clone();
        n2.display_as = Name::LNFN;
        assert_eq!(display_name(&n2), display_name(&n));
        n2.display_as = Name::FNLN;
        assert_eq!(display_name(&n2), "Jan van Dijk Smit-Jansen Jr");
        n2.display_as = Name::FN;
        assert_eq!(display_name(&n2), "Jan");
        // `Name.PTFN` (3) is an inactive format: the default.
        n2.display_as = Name::PTFN;
        assert_eq!(display_name(&n2), display_name(&n));
        assert_eq!(
            display_name(&name("", &[("", "Smith", "")], "", 0)),
            "Smith"
        );
        assert_eq!(display_name(&name("Ann", &[], "", 0)), ", Ann");
        assert_eq!(cleanup_name("  a  ,  b "), "a, b");
    }
}
