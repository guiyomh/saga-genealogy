//! A date, which 5.5.1 and 7.0 write in the same words but for the calendars and the years before our era.

use super::words::is_number;
use crate::libgedcom::tables::{FMONTH, HMONTH, MONTH};

/// The calendars: the escape of 5.5.1, the word of 7.0, and the months.
const CALENDARS: [(&str, &str, &[&str]); 4] = [
    ("@#DGREGORIAN@", "GREGORIAN", MONTH),
    ("@#DJULIAN@", "JULIAN", MONTH),
    ("@#DFRENCH R@", "FRENCH_R", FMONTH),
    ("@#DHEBREW@", "HEBREW", HMONTH),
];

/// The words before a date, those of two dates with the word between.
const SHAPES: [(&str, Option<&str>); 8] = [
    ("BET ", Some(" AND ")),
    ("FROM ", Some(" TO ")),
    ("FROM ", None),
    ("TO ", None),
    ("ABT ", None),
    ("CAL ", None),
    ("EST ", None),
    ("BEF ", None),
];

/// The same date, each of its parts put in the words of the other version by `part`. `None` when one of them is not a date.
fn convert(text: &str, part: impl Fn(&str) -> Option<String>) -> Option<String> {
    for (before, between) in SHAPES.iter().chain(&[("AFT ", None), ("", None)]) {
        let Some(rest) = text.strip_prefix(before) else {
            continue;
        };
        match between {
            Some(between) => {
                if let Some((first, second)) = rest.split_once(between) {
                    return Some(format!(
                        "{before}{}{between}{}",
                        part(first)?,
                        part(second)?
                    ));
                }
            }
            None => return Some(format!("{before}{}", part(rest)?)),
        }
    }
    None
}

/// Whether the text is "12 MAR 1850", without the day, or without the month either.
fn is_day(text: &str, months: &[&str]) -> bool {
    let words: Vec<&str> = text.split(' ').collect();
    let is_month = |word: &str| !word.is_empty() && months.contains(&word);
    let is_year = |word: &str| is_number(word) && word.bytes().any(|b| b != b'0');
    match words[..] {
        [year] => is_year(year),
        [month, year] => is_month(month) && is_year(year),
        [day, month, year] => is_year(day) && is_month(month) && is_year(year),
        _ => false,
    }
}

/// A date of 5.5.1 as 7.0 writes it; `None` when 7.0 cannot say it.
pub(super) fn to_seven(text: &str) -> Option<String> {
    convert(text, |part| {
        let found = CALENDARS.iter().find(|(c, _, _)| part.starts_with(c));
        let (rest, before, months) = match found {
            Some((escape, word, months)) => (
                part[escape.len()..].trim_start(),
                format!("{word} "),
                *months,
            ),
            None => (part, String::new(), MONTH),
        };
        let (day, era) = match rest.strip_suffix(" B.C.") {
            Some(day) if months == MONTH => (day, " BCE"),
            _ => (rest, ""),
        };
        is_day(day, months).then(|| format!("{before}{day}{era}"))
    })
}

/// A date of 7.0 as 5.5.1 writes it; `None` when it has a calendar that is not one of the standard.
pub(super) fn from_seven(text: &str) -> Option<String> {
    convert(text.trim(), |part| {
        let (first, rest) = part.split_once(' ').unwrap_or((part, ""));
        let found = CALENDARS.iter().find(|(_, word, _)| *word == first);
        let (rest, before, months) = match found {
            Some((_, "GREGORIAN", months)) => (rest, String::new(), *months),
            Some((escape, _, months)) => (rest, format!("{escape} "), *months),
            None => (part, String::new(), MONTH),
        };
        let (day, era) = match rest.strip_suffix(" BCE") {
            Some(day) if months == MONTH => (day, " B.C."),
            _ => (rest, ""),
        };
        is_day(day, months).then(|| format!("{before}{day}{era}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_goes_to_seven_and_back() {
        for (five, seven) in [
            ("12 MAR 1850", "12 MAR 1850"),
            (
                "BET @#DJULIAN@ 1 JAN 1700 AND 1710",
                "BET JULIAN 1 JAN 1700 AND 1710",
            ),
            (
                "FROM @#DFRENCH R@ 3 VEND 2 TO @#DFRENCH R@ 4",
                "FROM FRENCH_R 3 VEND 2 TO FRENCH_R 4",
            ),
            ("TO 1900", "TO 1900"),
            ("EST @#DHEBREW@ 2 TVT 5758", "EST HEBREW 2 TVT 5758"),
            ("BEF 50 B.C.", "BEF 50 BCE"),
        ] {
            assert_eq!(to_seven(five).as_deref(), Some(seven));
            assert_eq!(from_seven(seven).as_deref(), Some(five));
        }
    }

    #[test]
    fn what_is_not_a_date_is_left() {
        for text in ["(MAR)", "1700-03-02 (swedish)", "1648/49", "", "EST BEF 50"] {
            assert_eq!(to_seven(text), None, "{text}");
        }
        assert_eq!(from_seven("_MAYA 3 POP 12"), None);
    }
}
