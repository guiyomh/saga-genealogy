//! Python's `int()`, `float()` and `str.strip()` on texts, as the ported Gramps code calls them.
//!
//! Not a Gramps file: the conversions the Python language does for Gramps.

use saga_db::pyformat::int_of_digits;

/// Python's `str.isspace()` for one character.
pub fn is_py_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

/// Python's `str.strip()`.
pub fn py_strip(text: &str) -> &str {
    text.trim_matches(is_py_space)
}

/// Python's `str.lstrip()`.
pub fn py_lstrip(text: &str) -> &str {
    text.trim_start_matches(is_py_space)
}

/// Python's `str.rstrip()`.
pub fn py_rstrip(text: &str) -> &str {
    text.trim_end_matches(is_py_space)
}

/// The value of a Unicode decimal digit.
fn digit(c: char) -> Option<u32> {
    if c.is_ascii_digit() {
        return c.to_digit(10);
    }
    if c.is_ascii() {
        return None;
    }
    let mut buf = [0u8; 4];
    int_of_digits(c.encode_utf8(&mut buf)).and_then(|v| u32::try_from(v).ok())
}

/// Replace the Unicode decimal digits by ASCII ones and drop the underscores Python allows between two digits; `None` for a misplaced underscore.
fn normalize_digits(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        if c == '_' {
            let before = i > 0 && digit(chars[i - 1]).is_some();
            let after = chars.get(i + 1).is_some_and(|&n| digit(n).is_some());
            if !(before && after) {
                return None;
            }
            continue;
        }
        match digit(c) {
            Some(d) => out.push(char::from_digit(d, 10).unwrap_or('0')),
            None => out.push(c),
        }
    }
    Some(out)
}

/// Python's `int(text)`: `None` is the `ValueError`. Values beyond `i64` saturate.
pub fn py_int(text: &str) -> Option<i64> {
    let text = py_strip(text);
    let (negative, rest) = match text.chars().next() {
        Some('-') => (true, &text[1..]),
        Some('+') => (false, &text[1..]),
        _ => (false, text),
    };
    if rest.is_empty() || rest.starts_with('_') {
        return None;
    }
    let digits = normalize_digits(rest)?;
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value = digits.bytes().fold(0i64, |acc, b| {
        acc.saturating_mul(10).saturating_add(i64::from(b - b'0'))
    });
    Some(if negative { -value } else { value })
}

/// Python's `float(text)`: `None` is the `ValueError`.
pub fn py_float(text: &str) -> Option<f64> {
    let text = py_strip(text);
    if text.is_empty() {
        return None;
    }
    let normal = normalize_digits(text)?;
    let body = normal.trim_start_matches(['+', '-']);
    if normal.len() - body.len() > 1 {
        return None;
    }
    let lower = body.to_ascii_lowercase();
    if matches!(lower.as_str(), "inf" | "infinity" | "nan") {
        return normal.parse::<f64>().ok();
    }
    // A decimal literal: digits, an optional fraction, an optional exponent, and a digit in the mantissa.
    let bytes = body.as_bytes();
    let mut i = 0;
    let mut mantissa_digits = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        mantissa_digits += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            mantissa_digits += 1;
        }
    }
    if mantissa_digits == 0 {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == start {
            return None;
        }
    }
    if i != bytes.len() {
        return None;
    }
    normal.parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ints_as_python_reads_them() {
        assert_eq!(py_int(" 12 "), Some(12));
        assert_eq!(py_int("-1_000"), Some(-1000));
        assert_eq!(py_int("+٣"), Some(3));
        assert_eq!(py_int("1__0"), None);
        assert_eq!(py_int("_1"), None);
        assert_eq!(py_int("1.0"), None);
        assert_eq!(py_int(""), None);
        assert_eq!(py_int("--1"), None);
    }

    #[test]
    fn floats_as_python_reads_them() {
        assert_eq!(py_float(" 1.5 "), Some(1.5));
        assert_eq!(py_float("1."), Some(1.0));
        assert_eq!(py_float(".5e1"), Some(5.0));
        assert_eq!(py_float("1_0.5"), Some(10.5));
        assert_eq!(py_float("2,5"), None);
        assert_eq!(py_float("."), None);
        assert_eq!(py_float("1e"), None);
        assert_eq!(py_float("-inf"), Some(f64::NEG_INFINITY));
        assert!(py_float("nan").is_some_and(f64::is_nan));
        assert_eq!(py_float("++1"), None);
    }
}
