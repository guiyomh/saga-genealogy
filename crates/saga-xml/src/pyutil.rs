//! Python behaviours the Gramps XML modules rely on: `str.split`, `str.strip`, `str.splitlines`, `int()`, `bool()` of an attribute, `xml.sax.saxutils.escape`.
//!
//! Not a Gramps module: the semantics of the Python built-ins that `gramps/plugins/importer/importxml.py` and `gramps/plugins/export/exportxml.py` call.

use saga_model::grampstype::is_python_space;

/// `" ".join(text.split())`: `rs` of importxml.py.
pub fn rs(text: &str) -> String {
    text.split(is_python_space)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `str.strip()`.
pub fn strip(text: &str) -> &str {
    text.trim_matches(is_python_space)
}

/// `str.splitlines()`: the line boundaries of Python, ends dropped.
pub fn splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let boundary = matches!(
            c,
            '\n' | '\r'
                | '\u{0b}'
                | '\u{0c}'
                | '\u{1c}'
                | '\u{1d}'
                | '\u{1e}'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        );
        if boundary {
            lines.push(&text[start..i]);
            let mut end = i + c.len_utf8();
            if c == '\r' {
                if let Some(&(j, '\n')) = chars.peek() {
                    chars.next();
                    end = j + 1;
                }
            }
            start = end;
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

/// `int(text)` for a base-10 string: surrounding whitespace, a sign, digits with single underscores between them. `None` where Python raises `ValueError`.
pub fn py_int(text: &str) -> Option<i64> {
    let s = strip(text);
    let (neg, digits) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    if digits.is_empty()
        || digits.starts_with('_')
        || digits.ends_with('_')
        || digits.contains("__")
    {
        return None;
    }
    let mut value: i64 = 0;
    for c in digits.chars().filter(|&c| c != '_') {
        let d = c.to_digit(10)?;
        value = value.checked_mul(10)?.checked_add(i64::from(d))?;
    }
    Some(if neg { -value } else { value })
}

/// `str.isdigit()`, for ASCII and the other Unicode decimal digits Rust knows as numeric.
pub fn isdigit(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || (c.is_numeric() && !c.is_ascii()))
}

/// `bool(attrs.get(key))`: true for any non-empty value, `"0"` included.
pub fn attr_bool(value: Option<&str>) -> bool {
    value.is_some_and(|v| !v.is_empty())
}

/// `xml.sax.saxutils.escape(data, entities)`: `&`, `<` and `>`, then each extra entity.
pub fn escape(data: &str, entities: &[(char, &str)]) -> String {
    let mut out = String::with_capacity(data.len());
    for c in data.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => match entities.iter().find(|(k, _)| *k == c) {
                Some((_, v)) => out.push_str(v),
                None => out.push(c),
            },
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_builtins() {
        assert_eq!(rs("  a \n b\t"), "a b");
        assert_eq!(splitlines("a\r\nb\rc\n"), vec!["a", "b", "c"]);
        assert_eq!(splitlines(""), Vec::<&str>::new());
        assert_eq!(splitlines("abc"), vec!["abc"]);
        assert_eq!(py_int(" -1_000 "), Some(-1000));
        assert_eq!(py_int("1__0"), None);
        assert_eq!(py_int(""), None);
        assert_eq!(py_int("12a"), None);
        assert!(attr_bool(Some("0")));
        assert!(!attr_bool(Some("")));
        assert_eq!(escape("a&<\">", &[('"', "&quot;")]), "a&amp;&lt;&quot;&gt;");
    }
}
