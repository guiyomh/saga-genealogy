//! Port of gramps/gen/display/name.py
//!
//! `NameDisplay` writes a name per a format: the built-in formats, and the formats the user writes with `%` codes or keywords (`%l, %f %s`, `Surname, Given Suffix`). Gramps turns each format into Python source and runs it with `exec`; Saga compiles the format to the same steps ([`Compiled`]): the keyword replacement and the punctuation patterns of `_make_fn`, the generated `ifNotEmpty` calls, Python's `%` formatting, and `cleanup_name`.
//!
//! The "raw" functions of Gramps read a name's serialized data; Saga has none and reads the [`Name`] itself, so `format_str_raw`, `raw_sorted_name`, `raw_display_name` and `name_grouping_data` take a `Name`. They keep their own behaviour where it differs from the other functions: the hand-written raw functions of the formats "Surname, Given Suffix", "Given Surname Suffix" and "Given" join words without `cleanup_name`. `crates/saga-xml/src/name_display.rs` is the subset the XML import uses; it merges into this one after stage 5. See `port/notes.md`, M6.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use saga_model::name::Name;
use saga_model::nameorigintype::NameOriginType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surname::Surname;

use crate::config::config;
use crate::configmanager::py_strip;
use crate::dbread::ReadDb;
use crate::pyconv::{PyException, is_py_space};
use crate::sagalocale::SagaLocale;

/// `ARABIC_COMMA` of gramps/gen/const.py.
const ARABIC_COMMA: &str = "\u{060C}";
/// `ARABIC_SEMICOLON` of gramps/gen/const.py.
const ARABIC_SEMICOLON: &str = "\u{061B}";

const ORIGINPATRO: i32 = NameOriginType::PATRONYMIC;
const ORIGINMATRO: i32 = NameOriginType::MATRONYMIC;
const ACT: bool = true;
const INA: bool = false;

/// `NameDisplayError`, and the other exceptions a format string raises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameDisplayError {
    pub value: String,
}

impl NameDisplayError {
    fn new(value: impl Into<String>) -> Self {
        NameDisplayError {
            value: value.into(),
        }
    }
}

impl fmt::Display for NameDisplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.value)
    }
}

impl std::error::Error for NameDisplayError {}

/// `sgettext` of this module.
fn tr(msgid: &str, context: &str) -> String {
    saga_i18n::glocale().sgettext(msgid, context)
}

/// Python's `str.split()`.
fn py_split(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_py_space).filter(|w| !w.is_empty())
}

/// `" ".join(text.split())`.
fn join_split(text: &str) -> String {
    py_split(text).collect::<Vec<_>>().join(" ")
}

fn is_patro(surname: &Surname) -> bool {
    let value = surname.origintype.value();
    value == ORIGINPATRO || value == ORIGINMATRO
}

/// `__format_raw_surname`: prefix, surname and connector; a hyphen connector is not padded.
fn format_raw_surname(surname: &Surname) -> String {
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

/// `_raw_full_surname`: the `l` code.
pub fn raw_full_surname(surnames: &[Surname]) -> String {
    let result: String = surnames.iter().map(format_raw_surname).collect();
    py_strip(&result).to_owned()
}

/// The first primary surname, or `None` when there is none or when the only surname is a pa/matronymic that does not count as a surname.
fn primary_of(surnames: &[Surname], pat_as_surn: bool) -> Option<Option<&Surname>> {
    let nrsur = surnames.len();
    let surname = surnames.iter().find(|s| s.primary)?;
    if !pat_as_surn && nrsur == 1 && is_patro(surname) {
        return Some(None);
    }
    Some(Some(surname))
}

/// `_raw_primary_surname`: the `m` code.
pub fn raw_primary_surname(surnames: &[Surname], pat_as_surn: bool) -> String {
    match primary_of(surnames, pat_as_surn) {
        Some(Some(s)) => py_strip(&format_raw_surname(s)).to_owned(),
        _ => String::new(),
    }
}

/// `_raw_primary_surname_only`: the `1m` code.
pub fn raw_primary_surname_only(surnames: &[Surname], pat_as_surn: bool) -> String {
    match primary_of(surnames, pat_as_surn) {
        Some(Some(s)) => s.surname.clone(),
        _ => String::new(),
    }
}

/// `_raw_primary_prefix_only`: the `0m` code.
pub fn raw_primary_prefix_only(surnames: &[Surname], pat_as_surn: bool) -> String {
    match primary_of(surnames, pat_as_surn) {
        Some(Some(s)) => s.prefix.clone(),
        _ => String::new(),
    }
}

/// `_raw_primary_conn_only`: the `2m` code.
pub fn raw_primary_conn_only(surnames: &[Surname], pat_as_surn: bool) -> String {
    match primary_of(surnames, pat_as_surn) {
        Some(Some(s)) => s.connector.clone(),
        _ => String::new(),
    }
}

/// `_raw_patro_surname`: the `y` code.
pub fn raw_patro_surname(surnames: &[Surname]) -> String {
    surnames
        .iter()
        .find(|s| is_patro(s))
        .map(|s| py_strip(&format_raw_surname(s)).to_owned())
        .unwrap_or_default()
}

/// `_raw_patro_surname_only`: the `1y` code.
pub fn raw_patro_surname_only(surnames: &[Surname]) -> String {
    surnames
        .iter()
        .find(|s| is_patro(s))
        .map(|s| join_split(&s.surname))
        .unwrap_or_default()
}

/// `_raw_patro_prefix_only`: the `0y` code.
pub fn raw_patro_prefix_only(surnames: &[Surname]) -> String {
    surnames
        .iter()
        .find(|s| is_patro(s))
        .map(|s| join_split(&s.prefix))
        .unwrap_or_default()
}

/// `_raw_patro_conn_only`: the `2y` code.
pub fn raw_patro_conn_only(surnames: &[Surname]) -> String {
    surnames
        .iter()
        .find(|s| is_patro(s))
        .map(|s| join_split(&s.connector))
        .unwrap_or_default()
}

/// `_raw_nonpatro_surname`: the `o` code, the surnames that are neither primary nor pa/matronymic.
pub fn raw_nonpatro_surname(surnames: &[Surname]) -> String {
    let result: String = surnames
        .iter()
        .filter(|s| !s.primary && !is_patro(s))
        .map(format_raw_surname)
        .collect();
    py_strip(&result).to_owned()
}

/// `_raw_nonprimary_surname`: the `r` code.
pub fn raw_nonprimary_surname(surnames: &[Surname]) -> String {
    let result: String = surnames
        .iter()
        .filter(|s| !s.primary)
        .map(format_raw_surname)
        .collect();
    py_strip(&result).to_owned()
}

/// `_raw_prefix_surname`: the `p` code.
pub fn raw_prefix_surname(surnames: &[Surname]) -> String {
    let result: String = surnames.iter().map(|s| format!("{} ", s.prefix)).collect();
    join_split(&result)
}

/// `_raw_single_surname`: the `q` code.
pub fn raw_single_surname(surnames: &[Surname]) -> String {
    let result: String = surnames.iter().map(|s| format!("{} ", s.surname)).collect();
    join_split(&result)
}

/// `cleanup_name`: collapse white space; a lone comma, semicolon or colon sticks to the word before it.
pub fn cleanup_name(namestring: &str) -> String {
    let mut parts = py_split(namestring);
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

/// The format codes of `_gen_raw_func` and `_gen_cooked_func`, in their order: code, keyword, and the msgid and context of the translated keyword.
const CODES: [(&str, &str, (&str, &str)); 21] = [
    ("t", "title", ("title", "Person")),
    ("f", "given", ("given", "")),
    ("l", "surname", ("surname", "")),
    ("s", "suffix", ("suffix", "")),
    ("c", "call", ("call", "Name")),
    ("x", "common", ("common", "Name")),
    ("i", "initials", ("initials", "")),
    ("m", "primary", ("primary", "Name")),
    ("0m", "primary[pre]", ("primary[pre]", "")),
    ("1m", "primary[sur]", ("primary[sur]", "")),
    ("2m", "primary[con]", ("primary[con]", "")),
    ("y", "patronymic", ("patronymic", "")),
    ("0y", "patronymic[pre]", ("patronymic[pre]", "")),
    ("1y", "patronymic[sur]", ("patronymic[sur]", "")),
    ("2y", "patronymic[con]", ("patronymic[con]", "")),
    ("o", "notpatronymic", ("notpatronymic", "")),
    ("r", "rest", ("rest", "Remaining names")),
    ("p", "prefix", ("prefix", "")),
    ("q", "rawsurnames", ("rawsurnames", "")),
    ("n", "nickname", ("nickname", "")),
    ("g", "familynick", ("familynick", "")),
];

/// The value of the code `CODES[code]` for a name: the expression of the dictionary `d` of `_gen_cooked_func`.
fn field(code: usize, name: &Name, pat_as_surn: bool) -> String {
    let surnames = &name.surname_list;
    match CODES[code].0 {
        "t" => name.title.clone(),
        "f" => name.first_name.clone(),
        "l" => raw_full_surname(surnames),
        "s" => name.suffix.clone(),
        "c" => name.call.clone(),
        "x" => {
            if !name.nick.is_empty() {
                name.nick.clone()
            } else if !name.call.is_empty() {
                name.call.clone()
            } else {
                name.first_name.split(' ').next().unwrap_or("").to_owned()
            }
        }
        // ''.join([word[0] + '.' for word in ('. ' + first).split()][1:])
        "i" => {
            let joined = format!(". {}", name.first_name);
            py_split(&joined)
                .skip(1)
                .filter_map(|w| w.chars().next())
                .map(|c| format!("{c}."))
                .collect()
        }
        "m" => raw_primary_surname(surnames, pat_as_surn),
        "0m" => raw_primary_prefix_only(surnames, pat_as_surn),
        "1m" => raw_primary_surname_only(surnames, pat_as_surn),
        "2m" => raw_primary_conn_only(surnames, pat_as_surn),
        "y" => raw_patro_surname(surnames),
        "0y" => raw_patro_prefix_only(surnames),
        "1y" => raw_patro_surname_only(surnames),
        "2y" => raw_patro_conn_only(surnames),
        "o" => raw_nonpatro_surname(surnames),
        "r" => raw_nonprimary_surname(surnames),
        "p" => raw_prefix_surname(surnames),
        "q" => raw_single_surname(surnames),
        "n" => name.nick.clone(),
        _ => name.famnick.clone(),
    }
}

/// A value of the generated `fn`'s `%` tuple.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Param {
    /// Index in `CODES`.
    code: usize,
    /// The code was upper case: `.upper()`.
    upper: bool,
    /// `ifNotEmpty(field, p, s)`, for a code matched with punctuation.
    around: Option<(String, String)>,
}

/// A format string made ready, as `_make_fn` makes a Python function of it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Compiled {
    /// `cleanup_name(template % (params))`.
    Fn {
        template: String,
        params: Vec<Param>,
    },
    /// The generated source does not compile: `errfn`, which gives an error message for any name.
    ErrFn,
    /// `_make_fn` itself raises (a `KeyError` or `ValueError` from a pattern holding two `%`).
    Raise(String),
}

/// Python's `str.title()`.
fn py_title(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_cased = false;
    for c in text.chars() {
        if prev_cased {
            out.extend(c.to_lowercase());
        } else {
            out.extend(c.to_uppercase());
        }
        prev_cased = c.is_lowercase() || c.is_uppercase();
    }
    out
}

/// Python's `\w` for one character.
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The code `%x` at `chars[at]`: its index in `CODES`, whether it is upper case, and its length with the `%`.
fn code_at(chars: &[char], at: usize) -> Option<(usize, bool, usize)> {
    if chars.get(at) != Some(&'%') {
        return None;
    }
    let first = *chars.get(at + 1)?;
    // The regular expression lists the lower case codes, then the upper case ones; at most one matches.
    let two: Option<String> = chars.get(at + 2).map(|c| [first, *c].iter().collect());
    for upper in [false, true] {
        for (i, (code, _, _)) in CODES.iter().enumerate() {
            let code = if upper {
                code.to_uppercase()
            } else {
                (*code).to_owned()
            };
            let matches = if code.chars().count() == 1 {
                code.starts_with(first)
            } else {
                two.as_deref() == Some(code.as_str())
            };
            if matches {
                return Some((i, upper, 1 + code.chars().count()));
            }
        }
    }
    None
}

/// The patterns of `_make_fn` tried at `start`, in order; the first that matches gives its end.
fn match_at(chars: &[char], start: usize, verbatim: bool) -> Option<usize> {
    let code_end = |at: usize| code_at(chars, at).map(|(_, _, len)| at + len);
    let enclosed = |at: usize, open: char, close: char| -> Option<usize> {
        if chars.get(at) != Some(&open) {
            return None;
        }
        let end = code_end(at + 1)?;
        (chars.get(end) == Some(&close)).then_some(end + 1)
    };
    if !verbatim {
        if chars[start] == ',' {
            // `,\W*`: the longest run of non-word characters first, as the greedy star backtracks.
            let run = chars[start + 1..]
                .iter()
                .take_while(|c| !is_word(**c))
                .count();
            let tails: [&dyn Fn(usize) -> Option<usize>; 3] = [
                &|at| enclosed(at, '"', '"'),
                &|at| enclosed(at, '(', ')'),
                &|at| code_end(at),
            ];
            for tail in tails {
                for k in (0..=run).rev() {
                    if let Some(end) = tail(start + 1 + k) {
                        return Some(end);
                    }
                }
            }
        }
        for (open, close) in [('"', '"'), ('_', '_'), ('(', ')')] {
            if let Some(end) = enclosed(start, open, close) {
                return Some(end);
            }
        }
    }
    code_end(start)
}

/// `re.split("%(.)", text)`.
fn split_percent(text: &[char]) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut i = 0;
    while i < text.len() {
        if text[i] == '%' && i + 1 < text.len() && text[i + 1] != '\n' {
            parts.push(std::mem::take(&mut current));
            parts.push(text[i + 1].to_string());
            i += 2;
        } else {
            current.push(text[i]);
            i += 1;
        }
    }
    parts.push(current);
    parts
}

/// Whether a text would break the Python source `_make_fn` writes it into: a line end ends a string literal, and a quote or a backslash in the punctuation of `ifNotEmpty` changes the literal.
fn breaks_source(text: &str, in_quotes: bool) -> bool {
    text.contains(['\n', '\r', '\0']) || (in_quotes && text.contains(['\'', '\\']))
}

/// `_make_fn`: the steps of the function Gramps generates for a format string.
fn make_fn(format_str: &str) -> Compiled {
    let mut format_str = format_str.to_owned();
    let quoted = |s: &str| {
        let chars: Vec<char> = s.chars().collect();
        chars.len() > 2 && chars[0] == '"' && chars[chars.len() - 1] == '"'
    };
    // First the translated keywords, then the English ones, longest first.
    if !quoted(&format_str) {
        let mut d_keys: Vec<(usize, String)> = CODES
            .iter()
            .enumerate()
            .map(|(i, (_, _, (msgid, ctx)))| (i, tr(msgid, ctx)))
            .collect();
        d_keys.sort_by(|a, b| (b.1.chars().count(), &b.1).cmp(&(a.1.chars().count(), &a.1)));
        for (i, ikeyword) in d_keys {
            let code = CODES[i].0;
            format_str = format_str.replace(&ikeyword, &format!("%{code}"));
            format_str = format_str.replace(&py_title(&ikeyword), &format!("%{code}"));
            format_str = format_str.replace(
                &ikeyword.to_uppercase(),
                &format!("%{}", code.to_uppercase()),
            );
        }
    }
    if !quoted(&format_str) {
        let mut d_keys: Vec<(usize, &str)> =
            CODES.iter().enumerate().map(|(i, c)| (i, c.1)).collect();
        d_keys.sort_by(|a, b| (b.1.chars().count(), b.1).cmp(&(a.1.chars().count(), a.1)));
        for (i, keyword) in d_keys {
            let code = CODES[i].0;
            format_str = format_str.replace(keyword, &format!("%{code}"));
            format_str = format_str.replace(&py_title(keyword), &format!("%{code}"));
            format_str = format_str.replace(
                &keyword.to_uppercase(),
                &format!("%{}", code.to_uppercase()),
            );
        }
    }
    // A leading "!" keeps the punctuation verbatim.
    let verbatim = format_str.starts_with('!');
    if verbatim {
        format_str.remove(0);
    }
    let chars: Vec<char> = format_str.chars().collect();
    let mut new_fmt = String::new();
    let mut params = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match match_at(&chars, i, verbatim) {
            Some(end) => {
                new_fmt.push_str("%s");
                let parts = split_percent(&chars[i..end]);
                if parts.len() != 3 {
                    return Compiled::Raise(format!(
                        "ValueError: too many values to unpack (expected 3, got {})",
                        parts.len()
                    ));
                }
                let (p, mut code, mut s) = (parts[0].clone(), parts[1].clone(), parts[2].clone());
                if "0123456789".contains(code.as_str()) {
                    let Some(first) = s.chars().next() else {
                        return Compiled::Raise("IndexError: string index out of range".into());
                    };
                    code.push(first);
                    s.remove(0);
                }
                let lower = code.to_lowercase();
                let Some(index) = CODES.iter().position(|c| c.0 == lower) else {
                    return Compiled::Raise(format!(
                        "KeyError: {}",
                        crate::pyvalue::str_repr(&lower)
                    ));
                };
                let upper =
                    code.chars().any(char::is_uppercase) && !code.chars().any(char::is_lowercase);
                let around = if p.is_empty() && s.is_empty() {
                    None
                } else {
                    if breaks_source(&p, true) || breaks_source(&s, true) {
                        return Compiled::ErrFn;
                    }
                    Some((p, s))
                };
                params.push(Param {
                    code: index,
                    upper,
                    around,
                });
                i = end;
            }
            None => {
                new_fmt.push(chars[i]);
                i += 1;
            }
        }
    }
    let template = if quoted(&new_fmt) {
        let n = new_fmt.chars().count();
        new_fmt.chars().skip(1).take(n - 2).collect()
    } else {
        new_fmt
    };
    if breaks_source(&template, false) {
        return Compiled::ErrFn;
    }
    Compiled::Fn { template, params }
}

/// Python's `template % args`, every argument a `str`; the error is Python's message.
fn py_percent(template: &str, args: &[String]) -> Result<String, PyException> {
    let chars: Vec<char> = template.chars().collect();
    let mut out = String::new();
    let mut next = 0usize;
    let mut i = 0;
    let incomplete = || "ValueError: incomplete format".to_owned();
    while i < chars.len() {
        if chars[i] != '%' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        i += 1;
        if chars.get(i) == Some(&'(') {
            return Err("TypeError: format requires a mapping".into());
        }
        let mut left = false;
        while let Some(&c) = chars.get(i) {
            match c {
                '-' => left = true,
                '+' | ' ' | '#' | '0' => {}
                _ => break,
            }
            i += 1;
        }
        let mut width = 0usize;
        if chars.get(i) == Some(&'*') {
            return Err("TypeError: * wants int".into());
        }
        while let Some(d) = chars.get(i).and_then(|c| c.to_digit(10)) {
            width = width.saturating_mul(10).saturating_add(d as usize);
            i += 1;
        }
        let mut precision = None;
        if chars.get(i) == Some(&'.') {
            i += 1;
            if chars.get(i) == Some(&'*') {
                return Err("TypeError: * wants int".into());
            }
            let mut p = 0usize;
            while let Some(d) = chars.get(i).and_then(|c| c.to_digit(10)) {
                p = p.saturating_mul(10).saturating_add(d as usize);
                i += 1;
            }
            precision = Some(p);
        }
        if matches!(chars.get(i), Some('h' | 'l' | 'L')) {
            i += 1;
        }
        let Some(&conv) = chars.get(i) else {
            return Err(incomplete().into());
        };
        i += 1;
        if conv == '%' {
            out.push('%');
            continue;
        }
        let arg = args
            .get(next)
            .ok_or_else(|| "TypeError: not enough arguments for format string".to_owned())?;
        next += 1;
        let mut text = match conv {
            's' => arg.clone(),
            'r' => crate::pyvalue::str_repr(arg),
            'a' => crate::pyvalue::str_repr(arg)
                .chars()
                .map(|c| {
                    let code = c as u32;
                    if c.is_ascii() {
                        c.to_string()
                    } else if code <= 0xff {
                        format!("\\x{code:02x}")
                    } else if code <= 0xffff {
                        format!("\\u{code:04x}")
                    } else {
                        format!("\\U{code:08x}")
                    }
                })
                .collect(),
            'c' => {
                if arg.chars().count() == 1 {
                    arg.clone()
                } else {
                    return Err("TypeError: %c requires an int or a unicode character, not a string of length 0 or more".into());
                }
            }
            'd' | 'i' | 'u' | 'o' | 'x' | 'X' | 'e' | 'E' | 'f' | 'F' | 'g' | 'G' => {
                return Err(format!(
                    "TypeError: %{conv} format: a real number is required, not str"
                )
                .into());
            }
            _ => {
                return Err(format!(
                    "ValueError: unsupported format character '{conv}' (0x{:x}) at index {}",
                    conv as u32,
                    i - 1
                )
                .into());
            }
        };
        if let Some(p) = precision
            && matches!(conv, 's' | 'r' | 'a')
        {
            text = text.chars().take(p).collect();
        }
        let len = text.chars().count();
        if len < width {
            let pad = " ".repeat(width - len);
            text = if left {
                format!("{text}{pad}")
            } else {
                format!("{pad}{text}")
            };
        }
        out.push_str(&text);
    }
    if next < args.len() {
        return Err("TypeError: not all arguments converted during string formatting".into());
    }
    Ok(out)
}

/// The raw function of a format: Gramps' hand-written ones for three built-in formats, else the format string.
#[derive(Debug, Clone, PartialEq, Eq)]
enum RawFn {
    Lnfn,
    Fnln,
    Fn,
    Format(String),
}

/// An entry of `name_formats`: `(name, fmt_str, act, func, func_raw)`; `func` is `format_str` with a format string.
#[derive(Debug, Clone, PartialEq, Eq)]
struct FormatEntry {
    name: String,
    fmt_str: String,
    act: bool,
    func: String,
    raw: RawFn,
}

/// A name format as `get_name_format` lists it: `(index, name, fmt_str, act)`.
pub type NameFormat = (i64, String, String, bool);

/// The name formats a tree keeps in its metadata (`DbGeneric.name_formats`, lists of number, name, format string and activity), as `set_name_format` takes them; an entry of another shape is skipped, and a missing activity is `True`.
pub fn name_formats_of_db(formats: &[serde_json::Value]) -> Vec<NameFormat> {
    formats
        .iter()
        .filter_map(|f| {
            let f = f.as_array()?;
            Some((
                f.first()?.as_i64()?,
                f.get(1)?.as_str()?.to_owned(),
                f.get(2)?.as_str()?.to_owned(),
                f.get(3)
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(true),
            ))
        })
        .collect()
}

/// `NameDisplay`.
#[derive(Debug)]
pub struct NameDisplay {
    /// `STANDARD_FORMATS`.
    pub standard_formats: Vec<NameFormat>,
    /// `LNFN_STR`, with the translated comma between the surname and the given name.
    lnfn_comma: String,
    /// `name_formats`: a Python `dict`, so an ordered list.
    name_formats: Vec<(i64, FormatEntry)>,
    default_format: i64,
    /// `PAT_AS_SURN`: a single pa/matronymic counts as the surname.
    pat_as_surn: bool,
    /// `format_funcs`: the compiled format strings.
    funcs: Mutex<HashMap<String, Arc<Compiled>>>,
}

impl Default for NameDisplay {
    fn default() -> Self {
        Self::new(None)
    }
}

impl NameDisplay {
    /// `NameDisplay(xlocale)`: the comma of the built-in formats is the one of `xlocale`, the process locale by default.
    pub fn new(xlocale: Option<&SagaLocale>) -> Self {
        let commaglyph = match xlocale {
            Some(locale) => locale.translation.gettext(",", ""),
            None => crate::sagalocale::saga_locale()
                .translation
                .gettext(",", ""),
        };
        let standard_formats = vec![
            (
                Name::DEF,
                saga_i18n::own("Default format (defined by Gramps preferences)"),
                String::new(),
                ACT,
            ),
            (
                Name::LNFN,
                tr("Surname, Given Suffix", ""),
                format!("%l{commaglyph} %f %s"),
                ACT,
            ),
            (Name::FN, tr("Given", ""), "%f".to_owned(), ACT),
            (
                Name::FNLN,
                tr("Given Surname Suffix", ""),
                "%f %l %s".to_owned(),
                ACT,
            ),
            (
                Name::LNFNP,
                tr("Main Surnames, Given Patronymic Suffix Prefix", ""),
                format!("%1m %2m %o{commaglyph} %f %1y %s %0m"),
                ACT,
            ),
            (
                Name::PTFN,
                tr("Patronymic, Given", ""),
                format!("%y{commaglyph} %s %f"),
                INA,
            ),
        ];
        let (default_format, pat_as_surn) = {
            let mut cfg = config();
            let mut default_format = cfg
                .get("preferences.name-format")
                .ok()
                .and_then(|v| v.as_int())
                .unwrap_or(Name::LNFN);
            if default_format == 0 {
                default_format = Name::LNFN;
                // Gramps writes the corrected preference back.
                let _ = cfg.set("preferences.name-format", default_format);
            }
            let pat = cfg
                .get("preferences.patronimic-surname")
                .map(|v| v.truth())
                .unwrap_or(false);
            (default_format, pat)
        };
        let mut nd = NameDisplay {
            standard_formats: standard_formats.clone(),
            lnfn_comma: commaglyph,
            name_formats: Vec::new(),
            default_format,
            pat_as_surn,
            funcs: Mutex::new(HashMap::new()),
        };
        nd.set_name_format(&standard_formats);
        nd
    }

    /// `change_pa_sur`: read `preferences.patronimic-surname` again.
    pub fn change_pa_sur(&mut self) {
        self.pat_as_surn = config()
            .get("preferences.patronimic-surname")
            .map(|v| v.truth())
            .unwrap_or(false);
    }

    /// `get_pat_as_surn`.
    pub fn get_pat_as_surn(&self) -> bool {
        self.pat_as_surn
    }

    /// Set `PAT_AS_SURN` without the preferences.
    pub fn set_pat_as_surn(&mut self, value: bool) {
        self.pat_as_surn = value;
    }

    fn entry(&self, num: i64) -> Option<&FormatEntry> {
        self.name_formats
            .iter()
            .find(|(n, _)| *n == num)
            .map(|(_, e)| e)
    }

    /// `self.name_formats[num] = entry`: a new key goes last.
    fn put(&mut self, num: i64, entry: FormatEntry) {
        match self.name_formats.iter_mut().find(|(n, _)| *n == num) {
            Some(slot) => slot.1 = entry,
            None => self.name_formats.push((num, entry)),
        }
    }

    /// `_raw_lnfn`.
    fn raw_lnfn(&self, name: &Name) -> String {
        join_split(&format!(
            "{}{} {} {}",
            raw_full_surname(&name.surname_list),
            self.lnfn_comma,
            name.first_name,
            name.suffix
        ))
    }

    /// `clear_custom_formats`: drop the formats of negative number.
    pub fn clear_custom_formats(&mut self) {
        self.name_formats.retain(|(num, _)| *num >= 0);
    }

    /// `set_name_format`: add or replace formats given as `(number, name, format string, active)`.
    pub fn set_name_format(&mut self, formats: &[NameFormat]) {
        for (num, name, fmt_str, act) in formats {
            let raw = match *num {
                Name::LNFN => RawFn::Lnfn,
                Name::FNLN => RawFn::Fnln,
                Name::FN => RawFn::Fn,
                _ => RawFn::Format(fmt_str.clone()),
            };
            self.put(
                *num,
                FormatEntry {
                    name: name.clone(),
                    fmt_str: fmt_str.clone(),
                    act: *act,
                    func: fmt_str.clone(),
                    raw,
                },
            );
        }
        self.set_default_format(self.get_default_format());
    }

    /// `add_name_format`: the number of a format whose name or format string is `fmt_str`, else a new custom format.
    pub fn add_name_format(&mut self, name: &str, fmt_str: &str) -> i64 {
        // `fmt_str in self.name_formats.get(num)`: a test on the whole tuple, so on the name too.
        for (num, entry) in &self.name_formats {
            if entry.name == fmt_str || entry.fmt_str == fmt_str {
                return *num;
            }
        }
        let mut num = -1;
        while self.entry(num).is_some() {
            num -= 1;
        }
        self.set_name_format(&[(num, name.to_owned(), fmt_str.to_owned(), ACT)]);
        num
    }

    /// `edit_name_format`.
    pub fn edit_name_format(&mut self, num: i64, name: &str, fmt_str: &str) {
        self.set_name_format(&[(num, name.to_owned(), fmt_str.to_owned(), ACT)]);
        if self.default_format == num {
            self.set_default_format(num);
        }
    }

    /// `del_name_format`.
    pub fn del_name_format(&mut self, num: i64) {
        self.name_formats.retain(|(n, _)| *n != num);
    }

    /// `set_default_format`: an unknown format, or the default one, means "Surname, Given Suffix".
    pub fn set_default_format(&mut self, num: i64) {
        let mut num = num;
        if self.entry(num).is_none() {
            num = Name::LNFN;
        }
        if num == Name::DEF {
            num = Name::LNFN;
        }
        self.default_format = num;
        let (Some(def), Some(target)) = (self.entry(Name::DEF), self.entry(num)) else {
            return;
        };
        let entry = FormatEntry {
            name: def.name.clone(),
            fmt_str: def.fmt_str.clone(),
            act: def.act,
            func: target.func.clone(),
            raw: target.raw.clone(),
        };
        self.put(Name::DEF, entry);
    }

    /// `get_default_format`.
    pub fn get_default_format(&self) -> i64 {
        self.default_format
    }

    /// `set_format_inactive`.
    pub fn set_format_inactive(&mut self, num: i64) {
        if let Some((_, entry)) = self.name_formats.iter_mut().find(|(n, _)| *n == num) {
            entry.act = INA;
        }
    }

    /// `get_name_format`: the built-in formats, then the custom ones, each by number.
    pub fn get_name_format(
        &self,
        also_default: bool,
        only_custom: bool,
        only_active: bool,
    ) -> Vec<NameFormat> {
        let listed = |keep: &dyn Fn(i64) -> bool| {
            let mut formats: Vec<NameFormat> = self
                .name_formats
                .iter()
                .filter(|(num, e)| keep(*num) && (!only_active || e.act))
                .map(|(num, e)| (*num, e.name.clone(), e.fmt_str.clone(), e.act))
                .collect();
            formats.sort();
            formats
        };
        let custom_formats = listed(&|num| num < 0);
        if only_custom {
            return custom_formats;
        }
        let mut standard_formats = listed(&|num| num >= 0 && (also_default || num != 0));
        standard_formats.extend(custom_formats);
        standard_formats
    }

    /// `_is_format_valid`: the format, or the default one when it is unknown or inactive.
    fn is_format_valid(&self, num: i64) -> i64 {
        match self.entry(num) {
            Some(entry) if entry.act => num,
            _ => 0,
        }
    }

    fn compiled(&self, format_str: &str) -> Arc<Compiled> {
        let mut funcs = self
            .funcs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        funcs
            .entry(format_str.to_owned())
            .or_insert_with(|| Arc::new(make_fn(format_str)))
            .clone()
    }

    /// Run a compiled format on a name; the error is Python's message.
    fn run(&self, name: &Name, format_str: &str) -> Result<String, PyException> {
        match &*self.compiled(format_str) {
            Compiled::Fn { template, params } => {
                let values: Vec<String> = params
                    .iter()
                    .map(|param| {
                        let mut value = field(param.code, name, self.pat_as_surn);
                        if param.upper {
                            value = value.to_uppercase();
                        }
                        match &param.around {
                            Some((p, s)) if !value.is_empty() => format!("{p}{value}{s}"),
                            Some(_) => String::new(),
                            None => value,
                        }
                    })
                    .collect();
                py_percent(template, &values).map(|text| cleanup_name(&text))
            }
            Compiled::ErrFn => Ok(tr("ERROR, Edit Name format in Preferences", "")),
            Compiled::Raise(err) => Err(PyException(err.clone())),
        }
    }

    /// `format_str`: the name per a format string. An error in the format is `NameDisplayError("Incomplete format string")`.
    pub fn format_str(&self, name: &Name, format_str: &str) -> Result<String, NameDisplayError> {
        if let Compiled::Raise(err) = &*self.compiled(format_str) {
            return Err(NameDisplayError::new(err.clone()));
        }
        self.run(name, format_str)
            .map_err(|_| NameDisplayError::new("Incomplete format string"))
    }

    /// `format_str_raw`: as `format_str`, but Python's own error is given.
    pub fn format_str_raw(
        &self,
        name: &Name,
        format_str: &str,
    ) -> Result<String, NameDisplayError> {
        self.run(name, format_str)
            .map_err(|PyException(text)| NameDisplayError::new(text))
    }

    fn apply(&self, num: i64, name: &Name) -> Result<String, NameDisplayError> {
        let entry = self
            .entry(num)
            .ok_or_else(|| NameDisplayError::new(format!("KeyError: {num}")))?;
        self.format_str(name, &entry.func)
    }

    fn apply_raw(&self, num: i64, name: &Name) -> Result<String, NameDisplayError> {
        let entry = self
            .entry(num)
            .ok_or_else(|| NameDisplayError::new(format!("KeyError: {num}")))?;
        Ok(match &entry.raw {
            RawFn::Lnfn => self.raw_lnfn(name),
            RawFn::Fnln => join_split(&format!(
                "{} {} {}",
                name.first_name,
                raw_full_surname(&name.surname_list),
                name.suffix
            )),
            RawFn::Fn => join_split(&name.first_name),
            RawFn::Format(fmt) => return self.format_str_raw(name, fmt),
        })
    }

    /// `primary_surname`: the primary surname, empty when the only surname is a pa/matronymic that does not count.
    pub fn primary_surname(&self, name: &Name) -> String {
        let nrsur = name.surname_list.len();
        let default = Surname::default();
        // `get_primary_surname`, which adds an empty surname to a name that has none; Saga reads the name without changing it.
        let sur = name
            .surname_list
            .iter()
            .find(|s| s.primary)
            .or(name.surname_list.first())
            .unwrap_or(&default);
        if !self.pat_as_surn && nrsur <= 1 && is_patro(sur) {
            return String::new();
        }
        sur.surname.clone()
    }

    /// `sort_string`: `"%-25s%-30s%s"` of the primary surname, the given name and the suffix.
    pub fn sort_string(&self, name: &Name) -> String {
        format!(
            "{:<25}{:<30}{}",
            self.primary_surname(name),
            name.first_name,
            name.suffix
        )
    }

    /// `sorted`: the primary name of a person, in its sort format.
    pub fn sorted(&self, person: &Person) -> Result<String, NameDisplayError> {
        self.sorted_name(&person.primary_name)
    }

    /// `sorted_name`.
    pub fn sorted_name(&self, name: &Name) -> Result<String, NameDisplayError> {
        self.apply(self.is_format_valid(name.sort_as), name)
    }

    /// `truncate`: cut a name after `max_length` characters, at the last space after them when there is one.
    pub fn truncate(&self, full_name: &str, max_length: usize, elipsis: &str) -> String {
        let chars: Vec<char> = full_name.chars().collect();
        if chars.len() <= max_length {
            return full_name.to_owned();
        }
        // `full_name.rfind(" ", max_length)` looks from `max_length` on.
        let last_space = chars[max_length..]
            .iter()
            .rposition(|c| *c == ' ')
            .map(|p| p + max_length);
        let mut name_out: String = match last_space {
            Some(at) => chars[..at].iter().collect(),
            None => chars[..max_length].iter().collect(),
        };
        name_out.push(' ');
        name_out.push_str(elipsis);
        name_out
    }

    /// `raw_sorted_name`.
    pub fn raw_sorted_name(&self, name: &Name) -> Result<String, NameDisplayError> {
        self.apply_raw(self.is_format_valid(name.sort_as), name)
    }

    /// `display`: the primary name of a person, in its display format.
    pub fn display(&self, person: &Person) -> Result<String, NameDisplayError> {
        self.display_name(Some(&person.primary_name))
    }

    /// `display_format`: the primary name of a person in the format `num`.
    pub fn display_format(&self, person: &Person, num: i64) -> Result<String, NameDisplayError> {
        self.apply(num, &person.primary_name)
    }

    /// `display_formal`: as `display`.
    pub fn display_formal(&self, person: &Person) -> Result<String, NameDisplayError> {
        self.display_name(Some(&person.primary_name))
    }

    /// `display_name`: empty for no name.
    pub fn display_name(&self, name: Option<&Name>) -> Result<String, NameDisplayError> {
        let Some(name) = name else {
            return Ok(String::new());
        };
        self.apply(self.is_format_valid(name.display_as), name)
    }

    /// `raw_display_name`.
    pub fn raw_display_name(&self, name: &Name) -> Result<String, NameDisplayError> {
        self.apply_raw(self.is_format_valid(name.display_as), name)
    }

    /// `display_given`.
    pub fn display_given(&self, person: &Person) -> Result<String, NameDisplayError> {
        self.format_str(&person.primary_name, "%f")
    }

    /// `name_grouping`: the group of a person's primary name.
    pub fn name_grouping(&self, db: &dyn ReadDb, person: &Person) -> String {
        self.name_grouping_name(db, &person.primary_name)
    }

    /// `name_grouping_name`: the name's group, else the group of its primary surname.
    pub fn name_grouping_name(&self, db: &dyn ReadDb, pn: &Name) -> String {
        if !pn.group_as.is_empty() {
            return pn.group_as.clone();
        }
        let surname = pn
            .surname_list
            .iter()
            .find(|s| s.primary)
            .or(pn.surname_list.first())
            .map(|s| s.surname.as_str())
            .unwrap_or("");
        db.get_name_group_mapping(surname)
    }

    /// `name_grouping_data`: as `name_grouping_name`, with the pa/matronymic as the surname of a name that has only that.
    pub fn name_grouping_data(&self, db: &dyn ReadDb, pn: &Name) -> String {
        if !pn.group_as.is_empty() {
            return pn.group_as.clone();
        }
        let mut name = String::new();
        // The last pa/matronymic surname.
        let surname: Vec<Surname> = pn
            .surname_list
            .iter()
            .rfind(|s| is_patro(s))
            .cloned()
            .into_iter()
            .collect();
        let name1 = raw_patro_surname_only(&surname);
        if !name1.is_empty() && pn.surname_list.len() == 1 {
            name = db.get_name_group_mapping(&name1);
        }
        if name.is_empty() {
            name = db.get_name_group_mapping(&raw_primary_surname_only(
                &pn.surname_list,
                self.pat_as_surn,
            ));
        }
        name
    }
}

/// `displayer`: the name displayer of the process.
pub fn displayer() -> MutexGuard<'static, NameDisplay> {
    static DISPLAYER: OnceLock<Mutex<NameDisplay>> = OnceLock::new();
    DISPLAYER
        .get_or_init(|| Mutex::new(NameDisplay::default()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_like_python() {
        let a = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(py_percent("%s, %s", &a(&["a", "b"])).unwrap(), "a, b");
        assert_eq!(
            py_percent("%-4s|%3s|%%|%.1s", &a(&["a", "b", "xyz"])).unwrap(),
            "a   |  b|%|x"
        );
        assert!(py_percent("%s", &a(&[])).is_err());
        assert!(py_percent("x", &a(&["a"])).is_err());
        assert!(py_percent("%d", &a(&["a"])).is_err());
        assert!(py_percent("%", &a(&[])).is_err());
        assert_eq!(py_percent("%r", &a(&["a'"])).unwrap(), "\"a'\"");
    }

    #[test]
    fn title_like_python() {
        assert_eq!(py_title("primary[pre]"), "Primary[Pre]");
        assert_eq!(py_title("rawsurnames"), "Rawsurnames");
    }

    #[test]
    fn make_fn_patterns() {
        let Compiled::Fn { template, params } = make_fn("%l, %f (%c) \"%n\"") else {
            panic!()
        };
        assert_eq!(template, "%s%s %s %s");
        assert_eq!(params.len(), 4);
        assert_eq!(params[1].around, Some((", ".to_owned(), String::new())));
        assert_eq!(params[2].around, Some(("(".to_owned(), ")".to_owned())));
        assert_eq!(make_fn("%l\n%f"), Compiled::ErrFn);
        assert!(matches!(make_fn("%l, %%f"), Compiled::Raise(_)));
    }
}
