//! Python's reading of text, where Saga follows it: what `str.strip` takes away and what `int` accepts.
//!
//! One version for every crate. Gramps hands texts of files, of preferences and of filter rules to `int()` and `str.strip()`; a port that accepts less, or more, reads another value from the same file.

/// The zero of each block of Unicode decimal digits (general category Nd): Python's `int` reads the digits of any script.
const DECIMAL_ZEROS: [u32; 77] = [
    0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6,
    0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80,
    0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0,
    0xFF10, 0x104A0, 0x10D30, 0x10D40, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450,
    0x114D0, 0x11650, 0x116C0, 0x116D0, 0x116DA, 0x11730, 0x118E0, 0x11950, 0x11BF0, 0x11C50,
    0x11D50, 0x11DA0, 0x11DE0, 0x11F50, 0x16130, 0x16A60, 0x16AC0, 0x16B50, 0x16D70, 0x1CCF0,
    0x1D7CE, 0x1D7D8, 0x1D7E2, 0x1D7EC, 0x1D7F6, 0x1E140, 0x1E2F0, 0x1E4F0, 0x1E5F1, 0x1E950,
    0x1FBF0,
];

/// Python `str.isspace` for one character: Rust white space plus the separators U+001C to U+001F.
pub fn is_python_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// Python `str.strip()`.
pub fn py_strip(text: &str) -> &str {
    text.trim_matches(is_python_space)
}

/// The value of a Unicode decimal digit, as `int()` reads it.
pub fn decimal_value(c: char) -> Option<u32> {
    let code = c as u32;
    DECIMAL_ZEROS
        .iter()
        .find(|&&zero| (zero..zero + 10).contains(&code))
        .map(|zero| code - zero)
}

/// Python's `int(text)` in base 10: white space around, one sign, decimal digits of any script, and single underscores between two digits. `None` is Python's `ValueError`.
///
/// A deviation: Python's integers have no bound; a value beyond `i64` is the nearest one `i64` holds.
pub fn py_int(text: &str) -> Option<i64> {
    let text = py_strip(text);
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let mut value: i64 = 0;
    // What came before: nothing yet, a digit, or an underscore.
    let mut last_was_digit = false;
    for c in digits.chars() {
        if c == '_' {
            if !last_was_digit {
                return None;
            }
            last_was_digit = false;
            continue;
        }
        let digit = i64::from(decimal_value(c)?);
        value = if negative {
            value.saturating_mul(10).saturating_sub(digit)
        } else {
            value.saturating_mul(10).saturating_add(digit)
        };
        last_was_digit = true;
    }
    last_was_digit.then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int_reads_what_python_reads() {
        for (text, value) in [
            ("0", 0),
            ("42", 42),
            ("  42\n", 42),
            ("\u{1f}7\u{1c}", 7),
            ("+7", 7),
            ("-7", -7),
            ("1_000", 1000),
            ("1_0_0", 100),
            ("007", 7),
            ("١٢٣", 123),
            ("१२", 12),
            ("9223372036854775807", i64::MAX),
            ("-9223372036854775808", i64::MIN),
        ] {
            assert_eq!(py_int(text), Some(value), "{text:?}");
        }
    }

    #[test]
    fn int_refuses_what_python_refuses() {
        for text in [
            "", " ", "+", "-", "_1", "1_", "1__0", "+_1", "- 1", "--1", "+-1", "1.0", "1e3",
            "0x10", "²", "①", "1 2", "a",
        ] {
            assert_eq!(py_int(text), None, "{text:?}");
        }
    }

    #[test]
    fn int_beyond_i64_is_the_nearest_value() {
        assert_eq!(py_int("99999999999999999999"), Some(i64::MAX));
        assert_eq!(py_int("-99999999999999999999"), Some(i64::MIN));
    }

    #[test]
    fn strip_takes_python_white_space_away() {
        assert_eq!(py_strip(" \t a b \u{1d}\u{a0}\n"), "a b");
    }
}
