//! The words of a GeneWeb file: its encoding, its fields and its dates.

use std::sync::LazyLock;

use regex::{Captures, Regex};
use saga_date::date::{Calendar, Date, DateVal, Modifier, Quality, SetArgs};
use saga_model::sagatype::py_strip;

use crate::htmlentities::NAME2CODEPOINT;
use crate::libgedcom::readers::decode_cp1252;

/// `~12/3/1850`, `1850..1855`, `1850|1851`, `12/2/3F`: a sign, a date, its calendar, and maybe a second date.
static DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^([~?<>])?(-?\d+(?:/-?\d+){0,2})([GJFH])?(?:(\.\.|\|)(-?\d+(?:/-?\d+){0,2})([GJFH])?)?$",
    )
    .expect("regex")
});
/// `0(in the spring)`: a date in words.
static DATE_IN_WORDS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^0\((.*)\)$").expect("regex"));
/// `&eacute;`, `&#233;`, `&#xE9;`.
static REFERENCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"&(?:#([0-9]+)|#x([0-9a-fA-F]+)|([a-zA-Z0-9]+));").expect("regex")
});

/// The lines of a file, whatever its encoding. A file of GeneWeb is in Latin-1 unless it says otherwise, and many in UTF-8 say nothing: what is not UTF-8 is read as Windows writes Latin-1.
pub(super) fn lines(data: &[u8]) -> Vec<String> {
    let mut text = String::with_capacity(data.len());
    for chunk in data.utf8_chunks() {
        text.push_str(chunk.valid());
        text.push_str(&decode_cp1252(chunk.invalid()));
    }
    let text = text.trim_start_matches('\u{feff}');
    text.split('\n')
        .map(|line| line.trim_end_matches('\r').to_owned())
        .collect()
}

/// The fields of a line, as they are written.
pub(super) fn fields(line: &str) -> Vec<String> {
    let words = line.split([' ', '\t']).filter(|word| !word.is_empty());
    words.map(str::to_owned).collect()
}

/// A field in clear: `_` is a space, `\` keeps the next character as it is, and accents may be written as in a web page. A reference that means nothing stays as it is.
pub fn decode(field: &str) -> String {
    let mut text = String::with_capacity(field.len());
    let mut chars = field.chars();
    while let Some(c) = chars.next() {
        match c {
            '_' => text.push(' '),
            '\\' => text.push(chars.next().unwrap_or('\\')),
            c => text.push(c),
        }
    }
    let decoded = REFERENCE.replace_all(&text, |caps: &Captures| {
        let code = if let Some(digits) = caps.get(1) {
            digits.as_str().parse().ok()
        } else if let Some(digits) = caps.get(2) {
            u32::from_str_radix(digits.as_str(), 16).ok()
        } else {
            let known = NAME2CODEPOINT.iter().find(|(name, _)| *name == &caps[3]);
            known.map(|(_, code)| *code)
        };
        match code.and_then(char::from_u32) {
            Some(c) => c.to_string(),
            None => caps[0].to_owned(),
        }
    });
    py_strip(&decoded).to_owned()
}

/// Whether a field is written as a date.
pub(super) fn is_date(field: &str) -> bool {
    let rest = field.trim_start_matches(['~', '?', '<', '>', '-']);
    rest.starts_with(|c: char| c.is_ascii_digit())
}

fn calendar(letter: Option<&str>) -> Calendar {
    match letter {
        Some("J") => Calendar::Julian,
        Some("H") => Calendar::Hebrew,
        Some("F") => Calendar::French,
        _ => Calendar::Gregorian,
    }
}

/// Beyond it, a number is no year.
const FAR_YEAR: i64 = 99_999;

/// Day, month and year of `12/3/1850`, `3/1850` or `1850`.
fn day_month_year(text: &str) -> Option<[i64; 3]> {
    let mut date = [0; 3];
    for (value, part) in date.iter_mut().rev().zip(text.split('/').rev()) {
        *value = part
            .parse()
            .ok()
            .filter(|n| (-FAR_YEAR..=FAR_YEAR).contains(n))?;
    }
    Some(date)
}

/// The dates that a file means by these figures: in a Hebrew year of twelve months, Adar is the sixth for some and the seventh for others.
fn spellings(calendar: Calendar, date: [i64; 3]) -> Vec<[i64; 3]> {
    let [day, month, year] = date;
    match (calendar, month) {
        (Calendar::Hebrew, 6 | 7) => vec![date, [day, 13 - month, year]],
        _ => vec![date],
    }
}

/// The date of a field, `None` when it is unknown (`0`). What is no date, or one that does not exist, is kept as written.
pub fn parse_date(field: &str) -> Option<Date> {
    if let Some(caps) = DATE_IN_WORDS.captures(field) {
        return Some(in_words(&decode(&caps[1])));
    }
    let as_written = || Some(in_words(&decode(field)));
    let Some(caps) = DATE.captures(field) else {
        return as_written();
    };
    let part = |i: usize| caps.get(i).map(|m| m.as_str());
    let second = match part(5) {
        Some(text) => day_month_year(text).map(Some),
        None => Some(None),
    };
    let (Some(first), Some(second)) = (part(2).and_then(day_month_year), second) else {
        return as_written();
    };
    const UNKNOWN: [i64; 3] = [0; 3];
    let known = |date: [i64; 3]| date != UNKNOWN;
    let calendar = calendar(part(3).or(part(6)));
    let mut quality = Quality::None;
    let (modifier, first, second) = match (first, second) {
        (UNKNOWN, None | Some(UNKNOWN)) => {
            return (part(2)? != "0").then(|| in_words(&decode(field)));
        }
        (first, Some(UNKNOWN)) => (Modifier::From, first, None),
        (UNKNOWN, Some(second)) => (Modifier::To, second, None),
        (first, Some(second)) => (Modifier::Range, first, Some(second)),
        (first, None) => {
            let modifier = match part(1) {
                Some("~") => Modifier::About,
                Some("<") => Modifier::Before,
                Some(">") => Modifier::After,
                Some("?") => {
                    quality = Quality::Estimated;
                    Modifier::None
                }
                _ => Modifier::None,
            };
            (modifier, first, None)
        }
    };
    debug_assert!(known(first));
    let seconds = match second {
        Some(second) => spellings(calendar, second).into_iter().map(Some).collect(),
        None => vec![None],
    };
    for first in spellings(calendar, first) {
        for second in &seconds {
            let [d, m, y] = first;
            let value = match second {
                Some([d2, m2, y2]) => DateVal::compound(d, m, y, false, *d2, *m2, *y2, false),
                None => DateVal::single(d, m, y, false),
            };
            let mut date = Date::new();
            let args = SetArgs {
                quality: Some(quality),
                modifier: Some(modifier),
                calendar: Some(calendar),
                value: Some(value),
                ..SetArgs::default()
            };
            if date.set(args).is_ok() {
                return Some(date);
            }
        }
    }
    as_written()
}

fn in_words(text: &str) -> Date {
    let mut date = Date::new();
    date.set_as_text(text.to_owned());
    date.set_modifier(Modifier::TextOnly);
    date
}

/// The time between two dates, for a title held from one to the other.
pub(super) fn period(start: Option<Date>, end: Option<Date>) -> Option<Date> {
    let plain = |date: &Date| date.get_modifier() == Modifier::None;
    match (start, end) {
        (Some(start), Some(end))
            if plain(&start) && plain(&end) && start.get_calendar() == end.get_calendar() =>
        {
            let ((y, m, d), (y2, m2, d2)) = (start.get_ymd(), end.get_ymd());
            let mut date = Date::new();
            let args = SetArgs {
                modifier: Some(Modifier::Span),
                calendar: Some(start.get_calendar()),
                value: Some(DateVal::compound(d, m, y, false, d2, m2, y2, false)),
                ..SetArgs::default()
            };
            Some(if date.set(args).is_ok() { date } else { start })
        }
        (None, Some(mut end)) => {
            if plain(&end) {
                end.set_modifier(Modifier::To);
            }
            Some(end)
        }
        (start, _) => start,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ParseDateTest of gramps/plugins/importer/test/importgeneweb_test.py.
    #[test]
    fn test_regular_date_parsed_dmy() {
        let d = parse_date("28/2/1876").unwrap();
        assert_eq!(d.get_ymd(), (1876, 2, 28));
    }

    #[test]
    fn test_invalid_date_stays_verbatim_text() {
        let text = "29/2/1875";
        let d = parse_date(text).unwrap();
        assert_eq!(d.get_modifier(), Modifier::TextOnly);
        assert_eq!(d.get_text(), text);
    }

    #[test]
    fn fields_are_decoded() {
        assert_eq!(decode("a_b&#233;&#xe9;&eacute;"), "a bééé");
        assert_eq!(decode("&zzz;&eacute;&#xFFFFFFFF;"), "&zzz;é&#xFFFFFFFF;");
        assert_eq!(decode(r"a\_b\\c_"), r"a_b\c");
    }
}
