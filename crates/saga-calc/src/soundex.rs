//! Port of gramps/gen/soundex.py: the soundex code of a surname.

use icu_normalizer::DecomposingNormalizerBorrowed;

use crate::configmanager::py_strip;

/// `IGNORE`.
const IGNORE: &str = "HW~!@#$%^&*()_+=-`[]\\|;:'/?.,<>\" \t\x0c\x0b";

/// `TABLE`: the digit of each letter; any other character is kept.
fn table(c: char) -> char {
    const FROM: &str = "ABCDEFGIJKLMNOPQRSTUVXYZ";
    const TO: &[u8] = b"012301202245501262301202";
    FROM.find(c).map_or(c, |ix| char::from(TO[ix]))
}

/// `soundex`: the soundex value of a string.
pub fn soundex(strval: &str) -> String {
    let upper = strval.to_uppercase();
    let normalized = DecomposingNormalizerBorrowed::new_nfkd().normalize(py_strip(&upper));
    // `.encode("ASCII", "ignore")`.
    let ascii: String = normalized.chars().filter(char::is_ascii).collect();
    let Some(first) = ascii.chars().next() else {
        return "Z000".to_owned();
    };
    let mut str2 = String::from(first);
    let coded: Vec<char> = ascii
        .chars()
        .filter(|c| !IGNORE.contains(*c))
        .map(table)
        .collect();
    let Some(&prev) = coded.first() else {
        return "Z000".to_owned();
    };
    let mut prev = prev;
    for &character in &coded[1..] {
        if character != prev && character != '0' {
            str2.push(character);
        }
        prev = character;
    }
    str2.push_str("0000");
    str2.chars().take(4).collect()
}

/// `compare`: whether two strings have the same soundex value.
pub fn compare(str1: &str, str2: &str) -> bool {
    soundex(str1) == soundex(str2)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values Gramps 6.0.8 gives.
    #[test]
    fn soundex_of_names() {
        let cases = [
            ("Robert", "R163"),
            ("Rupert", "R163"),
            ("Ashcraft", "A261"),
            ("Müller", "M460"),
            ("  ", "Z000"),
            ("---", "Z000"),
            ("O'Brien", "O165"),
            ("1abc", "1120"),
            ("ß", "S000"),
            ("\u{fb01}sh", "F200"),
            ("Ωmega", "M200"),
            ("Łukasz", "U220"),
        ];
        for (name, code) in cases {
            assert_eq!(soundex(name), code, "{name}");
        }
        assert!(compare("Smith", "Smyth"));
    }
}
