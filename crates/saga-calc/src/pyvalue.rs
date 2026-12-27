//! The Python values of Gramps' preferences.
//!
//! `gramps/gen/utils/configmanager.py` stores any simple Python value as a preference (`bool`, `int`, `float`, `str`, `list`, `tuple`, `dict`, `None`), writes it in the `.ini` file with `repr` and reads it back with `eval`. [`PyValue`] is such a value, with Python's `repr`, `str`, `==` and `type`, and [`PyValue::eval`] reads the literals `repr` writes.
//!
//! Deviations (`port/notes.md`, M6): `eval` reads Python literals only (numbers, strings, `True`, `False`, `None`, lists, tuples, dictionaries, unary signs), where Gramps evaluates any expression; anything else is an error, which Gramps' loader turns into `None` as it does for a failing expression. `repr` of a string escapes the characters Python does not print as they are for the control characters, the separators and the format characters, but not for unassigned code points, which need Unicode tables.

use crate::pyconv::PyException;
use std::fmt::Write as _;

/// A Python value held by a preference.
#[derive(Debug, Clone)]
pub enum PyValue {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<PyValue>),
    Tuple(Vec<PyValue>),
    Dict(Vec<(PyValue, PyValue)>),
}

/// The Python type of a value, as `type(value)` gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PyType {
    NoneType,
    Bool,
    Int,
    Float,
    Str,
    List,
    Tuple,
    Dict,
}

impl PyType {
    /// The type's name, as `type(value).__name__`.
    pub fn name(self) -> &'static str {
        match self {
            PyType::NoneType => "NoneType",
            PyType::Bool => "bool",
            PyType::Int => "int",
            PyType::Float => "float",
            PyType::Str => "str",
            PyType::List => "list",
            PyType::Tuple => "tuple",
            PyType::Dict => "dict",
        }
    }

    /// `str(type(value))`, as Gramps' messages print a type: `<class 'int'>`.
    pub fn class_repr(self) -> String {
        format!("<class '{}'>", self.name())
    }
}

impl From<bool> for PyValue {
    fn from(value: bool) -> Self {
        PyValue::Bool(value)
    }
}

impl From<i64> for PyValue {
    fn from(value: i64) -> Self {
        PyValue::Int(value)
    }
}

impl From<f64> for PyValue {
    fn from(value: f64) -> Self {
        PyValue::Float(value)
    }
}

impl From<&str> for PyValue {
    fn from(value: &str) -> Self {
        PyValue::Str(value.to_owned())
    }
}

impl From<String> for PyValue {
    fn from(value: String) -> Self {
        PyValue::Str(value)
    }
}

impl PyValue {
    /// A list of strings.
    pub fn str_list(items: &[&str]) -> Self {
        PyValue::List(items.iter().map(|s| PyValue::from(*s)).collect())
    }

    /// `type(value)`.
    pub fn py_type(&self) -> PyType {
        match self {
            PyValue::None => PyType::NoneType,
            PyValue::Bool(_) => PyType::Bool,
            PyValue::Int(_) => PyType::Int,
            PyValue::Float(_) => PyType::Float,
            PyValue::Str(_) => PyType::Str,
            PyValue::List(_) => PyType::List,
            PyValue::Tuple(_) => PyType::Tuple,
            PyValue::Dict(_) => PyType::Dict,
        }
    }

    /// The string, for a `str`.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            PyValue::Str(s) => Some(s),
            _ => None,
        }
    }

    /// The integer, for an `int` (not a `bool`).
    pub fn as_int(&self) -> Option<i64> {
        match self {
            PyValue::Int(i) => Some(*i),
            _ => None,
        }
    }

    /// The number, for an `int` or a `float`.
    pub fn as_float(&self) -> Option<f64> {
        match self {
            PyValue::Int(i) => Some(*i as f64),
            PyValue::Float(f) => Some(*f),
            _ => None,
        }
    }

    /// The boolean, for a `bool`.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            PyValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// The items, for a `list` or a `tuple`.
    pub fn as_list(&self) -> Option<&[PyValue]> {
        match self {
            PyValue::List(items) | PyValue::Tuple(items) => Some(items),
            _ => None,
        }
    }

    /// `bool(value)`: Python's truth value.
    pub fn truth(&self) -> bool {
        match self {
            PyValue::None => false,
            PyValue::Bool(b) => *b,
            PyValue::Int(i) => *i != 0,
            PyValue::Float(f) => *f != 0.0,
            PyValue::Str(s) => !s.is_empty(),
            PyValue::List(items) | PyValue::Tuple(items) => !items.is_empty(),
            PyValue::Dict(items) => !items.is_empty(),
        }
    }

    /// A number as Python compares numbers: `bool`, `int` and `float` are equal when their values are.
    fn number(&self) -> Option<f64> {
        match self {
            PyValue::Bool(b) => Some(f64::from(u8::from(*b))),
            PyValue::Int(i) => Some(*i as f64),
            PyValue::Float(f) => Some(*f),
            _ => None,
        }
    }

    /// Python's `==`.
    pub fn py_eq(&self, other: &PyValue) -> bool {
        match (self, other) {
            (PyValue::Int(a), PyValue::Int(b)) => a == b,
            (PyValue::Bool(a), PyValue::Bool(b)) => a == b,
            (PyValue::Bool(a), PyValue::Int(b)) | (PyValue::Int(b), PyValue::Bool(a)) => {
                i64::from(*a) == *b
            }
            (PyValue::None, PyValue::None) => true,
            (PyValue::Str(a), PyValue::Str(b)) => a == b,
            (PyValue::List(a), PyValue::List(b)) | (PyValue::Tuple(a), PyValue::Tuple(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.py_eq(y))
            }
            (PyValue::Dict(a), PyValue::Dict(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .all(|(k, v)| b.iter().any(|(k2, v2)| k.py_eq(k2) && v.py_eq(v2)))
            }
            _ => match (self.number(), other.number()) {
                (Some(a), Some(b)) => a == b,
                _ => false,
            },
        }
    }

    /// `repr(value)`.
    pub fn repr(&self) -> String {
        let mut out = String::new();
        self.write_repr(&mut out);
        out
    }

    /// `str(value)`: the string itself for a `str`, else `repr`.
    pub fn py_str(&self) -> String {
        match self {
            PyValue::Str(s) => s.clone(),
            _ => self.repr(),
        }
    }

    fn write_repr(&self, out: &mut String) {
        match self {
            PyValue::None => out.push_str("None"),
            PyValue::Bool(true) => out.push_str("True"),
            PyValue::Bool(false) => out.push_str("False"),
            PyValue::Int(i) => {
                let _ = write!(out, "{i}");
            }
            PyValue::Float(f) => out.push_str(&float_repr(*f)),
            PyValue::Str(s) => out.push_str(&str_repr(s)),
            PyValue::List(items) => {
                out.push('[');
                write_items(out, items);
                out.push(']');
            }
            PyValue::Tuple(items) => {
                out.push('(');
                write_items(out, items);
                if items.len() == 1 {
                    out.push(',');
                }
                out.push(')');
            }
            PyValue::Dict(items) => {
                out.push('{');
                for (ix, (key, value)) in items.iter().enumerate() {
                    if ix > 0 {
                        out.push_str(", ");
                    }
                    key.write_repr(out);
                    out.push_str(": ");
                    value.write_repr(out);
                }
                out.push('}');
            }
        }
    }

    /// `eval(text, {})` of a Python literal, as `ConfigManager` reads a value from the `.ini` file.
    pub fn eval(text: &str) -> Result<PyValue, PyException> {
        let mut parser = Parser {
            chars: text.chars().collect(),
            pos: 0,
        };
        parser.skip_space();
        let value = parser.expression()?;
        parser.skip_space();
        if parser.pos < parser.chars.len() {
            return Err(format!("invalid syntax at {}", parser.pos).into());
        }
        Ok(value)
    }
}

fn write_items(out: &mut String, items: &[PyValue]) {
    for (ix, item) in items.iter().enumerate() {
        if ix > 0 {
            out.push_str(", ");
        }
        item.write_repr(out);
    }
}

/// `repr(float)`: the shortest digits that read back the same, in fixed notation from 1e-4 to below 1e16, else in scientific notation with a two-digit exponent at least.
pub fn float_repr(f: f64) -> String {
    if f.is_nan() {
        return "nan".to_owned();
    }
    if f.is_infinite() {
        return if f > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    if f == 0.0 {
        return if f.is_sign_negative() { "-0.0" } else { "0.0" }.to_owned();
    }
    // Rust's `{:e}` gives as few digits as read back the same, but not always the nearest of those to the exact value, which Python gives (ties to even): the same number of digits, correctly rounded, is that one whenever it reads back the same.
    let shortest = format!("{:e}", f.abs());
    let n = shortest
        .split_once('e')
        .map_or(0, |(m, _)| m.chars().filter(char::is_ascii_digit).count());
    let rounded = format!("{:.*e}", n.saturating_sub(1), f.abs());
    let sci = if rounded.parse::<f64>() == Ok(f.abs()) {
        rounded
    } else {
        shortest
    };
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let sign = if f < 0.0 { "-" } else { "" };
    if (-4..16).contains(&exp) {
        let n = digits.len() as i32;
        let point = exp + 1; // digits before the decimal point
        let text = if point <= 0 {
            format!("0.{}{digits}", "0".repeat((-point) as usize))
        } else if point >= n {
            format!("{digits}{}.0", "0".repeat((point - n) as usize))
        } else {
            let (int, frac) = digits.split_at(point as usize);
            format!("{int}.{frac}")
        };
        format!("{sign}{text}")
    } else {
        let (first, rest) = digits.split_at(1);
        let mantissa = if rest.is_empty() {
            first.to_owned()
        } else {
            format!("{first}.{rest}")
        };
        let esign = if exp < 0 { '-' } else { '+' };
        format!("{sign}{mantissa}e{esign}{:02}", exp.abs())
    }
}

/// Whether Python's `str.isprintable` holds for a character, but for unassigned code points.
fn is_printable(c: char) -> bool {
    let cp = u32::from(c);
    if c == ' ' {
        return true;
    }
    !(c.is_control()
        || matches!(cp,
            0xA0 | 0xAD | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F | 0x890 | 0x891 | 0x8E2 | 0x1680
            | 0x180E | 0x2000..=0x200F | 0x2028..=0x202F | 0x205F..=0x2064 | 0x2066..=0x206F
            | 0x3000 | 0xD800..=0xDFFF | 0xE000..=0xF8FF | 0xFEFF | 0xFFF9..=0xFFFB
            | 0x110BD | 0x110CD | 0x13430..=0x1343F | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A
            | 0xE0001 | 0xE0020..=0xE007F | 0xF0000..=0xFFFFD | 0x100000..=0x10FFFD))
}

/// `repr(str)`: single quotes, unless the string holds a single quote and no double quote.
pub fn str_repr(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if is_printable(c) => out.push(c),
            c => {
                let cp = u32::from(c);
                let _ = if cp < 0x100 {
                    write!(out, "\\x{cp:02x}")
                } else if cp < 0x10000 {
                    write!(out, "\\u{cp:04x}")
                } else {
                    write!(out, "\\U{cp:08x}")
                };
            }
        }
    }
    out.push(quote);
    out
}

/// A reader of Python literals.
struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn skip_space(&mut self) {
        while matches!(self.peek(), Some(c) if c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\x0c')
        {
            self.pos += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.skip_space();
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    /// An expression: a literal with unary signs, or several separated by commas (a tuple).
    fn expression(&mut self) -> Result<PyValue, PyException> {
        let first = self.unary()?;
        self.skip_space();
        if self.peek() != Some(',') {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.eat(',') {
            self.skip_space();
            if self.peek().is_none() {
                break;
            }
            items.push(self.unary()?);
        }
        Ok(PyValue::Tuple(items))
    }

    fn unary(&mut self) -> Result<PyValue, PyException> {
        self.skip_space();
        match self.peek() {
            Some('-') => {
                self.pos += 1;
                match self.unary()? {
                    PyValue::Int(i) => i.checked_neg().map(PyValue::Int).ok_or("overflow".into()),
                    PyValue::Bool(b) => Ok(PyValue::Int(-i64::from(b))),
                    PyValue::Float(f) => Ok(PyValue::Float(-f)),
                    other => Err(format!(
                        "bad operand type for unary -: {}",
                        other.py_type().name()
                    )
                    .into()),
                }
            }
            Some('+') => {
                self.pos += 1;
                match self.unary()? {
                    PyValue::Bool(b) => Ok(PyValue::Int(i64::from(b))),
                    v @ (PyValue::Int(_) | PyValue::Float(_)) => Ok(v),
                    other => Err(format!(
                        "bad operand type for unary +: {}",
                        other.py_type().name()
                    )
                    .into()),
                }
            }
            _ => self.atom(),
        }
    }

    fn atom(&mut self) -> Result<PyValue, PyException> {
        self.skip_space();
        let Some(c) = self.peek() else {
            return Err("unexpected end of input".into());
        };
        match c {
            '[' => {
                self.pos += 1;
                Ok(PyValue::List(self.items(']')?))
            }
            '(' => {
                self.pos += 1;
                self.skip_space();
                if self.peek() == Some(')') {
                    self.pos += 1;
                    return Ok(PyValue::Tuple(Vec::new()));
                }
                let first = self.unary()?;
                self.skip_space();
                if self.peek() == Some(')') {
                    self.pos += 1;
                    return Ok(first);
                }
                let mut items = vec![first];
                loop {
                    if !self.eat(',') {
                        return Err("expected ',' or ')'".into());
                    }
                    self.skip_space();
                    if self.peek() == Some(')') {
                        self.pos += 1;
                        return Ok(PyValue::Tuple(items));
                    }
                    items.push(self.unary()?);
                    self.skip_space();
                    if self.peek() == Some(')') {
                        self.pos += 1;
                        return Ok(PyValue::Tuple(items));
                    }
                }
            }
            '{' => {
                self.pos += 1;
                let mut items: Vec<(PyValue, PyValue)> = Vec::new();
                loop {
                    self.skip_space();
                    if self.peek() == Some('}') {
                        self.pos += 1;
                        return Ok(PyValue::Dict(items));
                    }
                    let key = self.unary()?;
                    if !self.eat(':') {
                        return Err("expected ':'".into());
                    }
                    let value = self.unary()?;
                    // A later equal key replaces the value, keeping the first key's place.
                    match items.iter_mut().find(|(k, _)| k.py_eq(&key)) {
                        Some(entry) => entry.1 = value,
                        None => items.push((key, value)),
                    }
                    self.skip_space();
                    if self.peek() == Some('}') {
                        continue;
                    }
                    if !self.eat(',') {
                        return Err("expected ',' or '}'".into());
                    }
                }
            }
            '\'' | '"' => {
                let first = self.string(false)?;
                self.concatenate(first)
            }
            c if c.is_ascii_digit() || c == '.' => self.number(),
            c if c.is_alphabetic() || c == '_' => {
                let start = self.pos;
                while matches!(self.peek(), Some(c) if c.is_alphanumeric() || c == '_') {
                    self.pos += 1;
                }
                let word: String = self.chars[start..self.pos].iter().collect();
                let lower = word.to_ascii_lowercase();
                if matches!(self.peek(), Some('\'' | '"'))
                    && matches!(lower.as_str(), "r" | "u" | "b" | "br" | "rb")
                {
                    if lower.contains('b') {
                        return Err("bytes are not supported".into());
                    }
                    let first = self.string(lower == "r")?;
                    return self.concatenate(first);
                }
                match word.as_str() {
                    "True" => Ok(PyValue::Bool(true)),
                    "False" => Ok(PyValue::Bool(false)),
                    "None" => Ok(PyValue::None),
                    _ => Err(format!("name '{word}' is not defined").into()),
                }
            }
            _ => Err(format!("invalid syntax: {c:?}").into()),
        }
    }

    /// Adjacent string literals, which Python joins: `'a' 'b'` is `'ab'`.
    fn concatenate(&mut self, first: PyValue) -> Result<PyValue, PyException> {
        let PyValue::Str(mut text) = first else {
            return Ok(first);
        };
        loop {
            let save = self.pos;
            self.skip_space();
            let prefix_len = self.chars[self.pos..]
                .iter()
                .take_while(|c| matches!(c, 'r' | 'R' | 'u' | 'U'))
                .count();
            if prefix_len <= 1 && matches!(self.chars.get(self.pos + prefix_len), Some('\'' | '"'))
            {
                let raw = prefix_len == 1 && matches!(self.peek(), Some('r' | 'R'));
                self.pos += prefix_len;
                match self.string(raw)? {
                    PyValue::Str(more) => text.push_str(&more),
                    _ => unreachable!("a string literal"),
                }
            } else {
                self.pos = save;
                return Ok(PyValue::Str(text));
            }
        }
    }

    /// The items of a list, up to `close`.
    fn items(&mut self, close: char) -> Result<Vec<PyValue>, PyException> {
        let mut items = Vec::new();
        loop {
            self.skip_space();
            if self.peek() == Some(close) {
                self.pos += 1;
                return Ok(items);
            }
            items.push(self.unary()?);
            self.skip_space();
            if self.peek() == Some(close) {
                continue;
            }
            if !self.eat(',') {
                return Err(format!("expected ',' or '{close}'").into());
            }
        }
    }

    fn number(&mut self) -> Result<PyValue, PyException> {
        let start = self.pos;
        let text_from = |p: &Parser| -> String { p.chars[start..p.pos].iter().collect() };
        if self.peek() == Some('0')
            && matches!(
                self.chars.get(self.pos + 1),
                Some('x' | 'X' | 'o' | 'O' | 'b' | 'B')
            )
        {
            let radix = match self.chars[self.pos + 1].to_ascii_lowercase() {
                'x' => 16,
                'o' => 8,
                _ => 2,
            };
            self.pos += 2;
            let digits_start = self.pos;
            while matches!(self.peek(), Some(c) if c.is_digit(radix) || c == '_') {
                self.pos += 1;
            }
            let digits: String = self.chars[digits_start..self.pos]
                .iter()
                .filter(|c| **c != '_')
                .collect();
            return i64::from_str_radix(&digits, radix)
                .map(PyValue::Int)
                .map_err(|e| PyException(e.to_string()));
        }
        let mut is_float = false;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == '_') {
            self.pos += 1;
        }
        if self.peek() == Some('.') {
            is_float = true;
            self.pos += 1;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == '_') {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            let save = self.pos;
            self.pos += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.pos += 1;
            }
            if matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                is_float = true;
                while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == '_') {
                    self.pos += 1;
                }
            } else {
                self.pos = save;
            }
        }
        let text: String = text_from(self).chars().filter(|c| *c != '_').collect();
        if text == "." {
            return Err("invalid syntax: '.'".into());
        }
        if matches!(self.peek(), Some(c) if c.is_alphanumeric()) {
            return Err("invalid decimal literal".into());
        }
        if is_float {
            text.parse::<f64>()
                .map(PyValue::Float)
                .map_err(|e| PyException(e.to_string()))
        } else {
            if text.len() > 1 && text.starts_with('0') && text.chars().any(|c| c != '0') {
                return Err("leading zeros in decimal integer literals are not permitted".into());
            }
            text.parse::<i64>()
                .map(PyValue::Int)
                .map_err(|e| PyException(e.to_string()))
        }
    }

    /// A string literal, single or triple quoted, raw or not.
    fn string(&mut self, raw: bool) -> Result<PyValue, PyException> {
        let quote = self.peek().ok_or("unexpected end of input")?;
        let triple = self.chars.get(self.pos + 1) == Some(&quote)
            && self.chars.get(self.pos + 2) == Some(&quote);
        self.pos += if triple { 3 } else { 1 };
        let mut out = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err("unterminated string literal".into());
            };
            if c == quote {
                if !triple {
                    self.pos += 1;
                    return Ok(PyValue::Str(out));
                }
                if self.chars.get(self.pos + 1) == Some(&quote)
                    && self.chars.get(self.pos + 2) == Some(&quote)
                {
                    self.pos += 3;
                    return Ok(PyValue::Str(out));
                }
            }
            if c == '\n' && !triple {
                return Err("unterminated string literal".into());
            }
            self.pos += 1;
            if c != '\\' {
                out.push(c);
                continue;
            }
            let Some(e) = self.peek() else {
                return Err("unterminated string literal".into());
            };
            if raw {
                out.push('\\');
                out.push(e);
                self.pos += 1;
                continue;
            }
            self.pos += 1;
            match e {
                '\n' => {}
                '\\' => out.push('\\'),
                '\'' => out.push('\''),
                '"' => out.push('"'),
                'a' => out.push('\x07'),
                'b' => out.push('\x08'),
                'f' => out.push('\x0c'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'v' => out.push('\x0b'),
                'x' | 'u' | 'U' => {
                    let len = match e {
                        'x' => 2,
                        'u' => 4,
                        _ => 8,
                    };
                    let hex: String = self.chars.iter().skip(self.pos).take(len).collect();
                    if hex.len() != len || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                        return Err(format!("truncated \\{e} escape").into());
                    }
                    self.pos += len;
                    let cp =
                        u32::from_str_radix(&hex, 16).map_err(|e| PyException(e.to_string()))?;
                    out.push(char::from_u32(cp).ok_or("illegal Unicode character")?);
                }
                '0'..='7' => {
                    let mut value = e.to_digit(8).unwrap_or(0);
                    for _ in 0..2 {
                        match self.peek().and_then(|c| c.to_digit(8)) {
                            Some(d) => {
                                value = value * 8 + d;
                                self.pos += 1;
                            }
                            None => break,
                        }
                    }
                    out.push(char::from_u32(value).ok_or("illegal character")?);
                }
                other => {
                    // An unknown escape keeps its backslash.
                    out.push('\\');
                    out.push(other);
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::approx_constant)] // 3.1415 is Gramps' test value, not pi.
mod tests {
    use super::*;

    #[test]
    fn repr_matches_python() {
        let cases: &[(PyValue, &str)] = &[
            (PyValue::Float(3.1415), "3.1415"),
            (PyValue::Float(8.6), "8.6"),
            (PyValue::Float(1.0), "1.0"),
            (PyValue::Float(1e16), "1e+16"),
            (PyValue::Float(1e15), "1000000000000000.0"),
            (PyValue::Float(0.0001), "0.0001"),
            (PyValue::Float(0.00001), "1e-05"),
            (PyValue::Float(-2.5e-10), "-2.5e-10"),
            (PyValue::Float(123456789.125), "123456789.125"),
            (PyValue::from("o'malley"), "\"o'malley\""),
            (PyValue::from("a'b\"c"), "'a\\'b\"c'"),
            (PyValue::from(r"c:\drive"), r"'c:\\drive'"),
            (PyValue::from("Raötröme\u{a0}\x01"), "'Raötröme\\xa0\\x01'"),
            (PyValue::Tuple(vec![PyValue::Int(1)]), "(1,)"),
            (
                PyValue::Dict(vec![(PyValue::from("a"), PyValue::from("apple"))]),
                "{'a': 'apple'}",
            ),
        ];
        for (value, want) in cases {
            assert_eq!(value.repr(), *want);
            assert!(PyValue::eval(want).unwrap().py_eq(value), "{want}");
        }
    }

    #[test]
    fn eval_reads_literals() {
        assert!(
            PyValue::eval("[u'a', 'b']")
                .unwrap()
                .py_eq(&PyValue::str_list(&["a", "b"]))
        );
        assert!(PyValue::eval("-1").unwrap().py_eq(&PyValue::Int(-1)));
        assert!(PyValue::eval("0L").is_err());
        assert!(PyValue::eval("inf").is_err());
        assert!(
            PyValue::eval("1, 2")
                .unwrap()
                .py_eq(&PyValue::Tuple(vec![PyValue::Int(1), PyValue::Int(2)]))
        );
        assert!(PyValue::eval("(1)").unwrap().py_eq(&PyValue::Int(1)));
    }
}
