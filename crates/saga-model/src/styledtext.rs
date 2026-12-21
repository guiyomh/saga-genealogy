//! Port of gramps/gen/lib/styledtext.py
//!
//! Offsets into the string (the tag ranges, `split`, `join`) count characters, as Python indexes `str` by code point.

use std::fmt;

use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::baseobj::{BaseObject, FromState, StateError, read};
use crate::grampstype::{GrampsType, is_python_space};
use crate::styledtexttag::StyledTextTag;
use crate::styledtexttagtype::StyledTextTagType;

/// A Python exception raised by a string operation of `StyledText`, by its class name (`TypeError`, `ValueError`, `KeyError`, `IndexError`). `Unsupported` marks a `%` conversion Saga does not implement (see `port/notes.md`, M2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PyError {
    pub exception: &'static str,
    pub message: String,
}

impl PyError {
    fn new(exception: &'static str, message: impl Into<String>) -> Self {
        Self {
            exception,
            message: message.into(),
        }
    }
}

impl fmt::Display for PyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.exception, self.message)
    }
}

impl std::error::Error for PyError {}

/// A piece of text that `join` accepts: a plain string or a styled text.
#[derive(Debug, Clone, Copy)]
pub enum TextItem<'a> {
    Str(&'a str),
    Styled(&'a StyledText),
}

impl TextItem<'_> {
    fn text(&self) -> &str {
        match self {
            TextItem::Str(s) => s,
            TextItem::Styled(t) => &t.string,
        }
    }
}

/// A value given to the `%` operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModValue {
    Styled(StyledText),
    Str(String),
    Int(i64),
}

/// The right operand of the `%` operation: one value, a tuple, or a mapping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModArgs {
    Single(ModValue),
    Tuple(Vec<ModValue>),
    Map(Vec<(String, ModValue)>),
}

/// `StyledText`: a string with formatting tags.
///
/// Gramps compares tags by identity in `__eq__` (`StyledTextTag` has no `__eq__`); the derived `PartialEq` compares them by value. See `port/notes.md`, M2.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StyledText {
    /// The clear text (Gramps `_string`, read through the `string` property).
    pub string: String,
    /// The formatting tags (Gramps `_tags`, read through the `tags` property).
    pub tags: Vec<StyledTextTag>,
}

impl fmt::Display for StyledText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.string)
    }
}

fn chars_len(s: &str) -> i64 {
    i64::try_from(s.chars().count()).unwrap_or(i64::MAX)
}

/// Python `str.find(sub, start)` on characters, with `start >= 0`.
fn py_find(hay: &[char], needle: &[char], start: i64) -> i64 {
    let len = hay.len() as i64;
    if start > len {
        return -1;
    }
    let start = start.max(0) as usize;
    if needle.is_empty() {
        return start as i64;
    }
    hay[start..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map_or(-1, |p| (start + p) as i64)
}

/// Python `s[a:b]` on characters.
fn py_slice(chars: &[char], a: i64, b: i64) -> String {
    let len = chars.len() as i64;
    let clip = |i: i64| -> usize {
        let i = if i < 0 { i + len } else { i };
        i.clamp(0, len) as usize
    };
    let (a, b) = (clip(a), clip(b));
    if a >= b {
        String::new()
    } else {
        chars[a..b].iter().collect()
    }
}

/// Python `str.split(sep, maxsplit)`, as CPython does it.
fn py_split(s: &str, sep: Option<&str>, maxsplit: i64) -> Result<Vec<String>, PyError> {
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut maxcount = if maxsplit < 0 { i64::MAX } else { maxsplit };
    let mut out = Vec::new();
    match sep {
        None => {
            let mut i = 0;
            while maxcount > 0 {
                maxcount -= 1;
                while i < n && is_python_space(chars[i]) {
                    i += 1;
                }
                if i == n {
                    break;
                }
                let j = i;
                i += 1;
                while i < n && !is_python_space(chars[i]) {
                    i += 1;
                }
                out.push(chars[j..i].iter().collect());
            }
            if i < n {
                while i < n && is_python_space(chars[i]) {
                    i += 1;
                }
                if i != n {
                    out.push(chars[i..n].iter().collect());
                }
            }
        }
        Some(sep) => {
            let sep: Vec<char> = sep.chars().collect();
            if sep.is_empty() {
                return Err(PyError::new("ValueError", "empty separator"));
            }
            let mut i = 0usize;
            while maxcount > 0 {
                maxcount -= 1;
                let pos = py_find(&chars, &sep, i as i64);
                if pos < 0 {
                    break;
                }
                let j = pos as usize;
                out.push(chars[i..j].iter().collect());
                i = j + sep.len();
            }
            out.push(chars[i..].iter().collect());
        }
    }
    Ok(out)
}

impl StyledText {
    /// `StyledText(text, tags)`.
    pub fn new(text: impl Into<String>, tags: Vec<StyledTextTag>) -> Self {
        Self {
            string: text.into(),
            tags,
        }
    }

    /// `__add__` with another `StyledText`. As in Gramps, the ranges of `other`'s tags are shifted in place by the length of this string, hence `&mut`.
    pub fn add(&self, other: &mut StyledText) -> StyledText {
        let offset = chars_len(&self.string);
        for tag in &mut other.tags {
            tag.ranges = tag
                .ranges
                .iter()
                .map(|(s, e)| (s + offset, e + offset))
                .collect();
        }
        let mut tags = self.tags.clone();
        tags.extend(other.tags.iter().cloned());
        StyledText::new(format!("{}{}", self.string, other.string), tags)
    }

    /// `__add__` with a plain string: this text's tags are kept.
    pub fn add_str(&self, other: &str) -> StyledText {
        StyledText::new(format!("{}{other}", self.string), self.tags.clone())
    }

    /// `__lt__`: compares the strings only.
    pub fn lt(&self, other: &StyledText) -> bool {
        self.string < other.string
    }

    /// `__le__`.
    pub fn le(&self, other: &StyledText) -> bool {
        self.lt(other) || self == other
    }

    /// `__gt__`: not `le`.
    pub fn gt(&self, other: &StyledText) -> bool {
        !self.le(other)
    }

    /// `__ge__`.
    pub fn ge(&self, other: &StyledText) -> bool {
        self.gt(other) || self == other
    }

    /// `__mod__`: Python `%` formatting, where a `StyledText` parameter keeps its tags.
    ///
    /// As in Gramps, the whole string is first formatted to raise Python's errors, then each `%` specification is replaced in turn; a `StyledText` parameter is inserted as it is, whatever its specification, and its tags are shifted in place (the values of `other` change, as Gramps' `__add__` changes them). The search for the next `%` resumes at the offset of the previous specification in the string before its replacement, as in Gramps.
    pub fn mod_format(&self, other: &mut ModArgs) -> Result<StyledText, PyError> {
        py_percent(&self.string, other)?;
        let mut result = StyledText::new(self.string.clone(), self.tags.clone());
        let mut start: i64 = 0;
        let mut next_positional = 0usize;
        loop {
            let chars: Vec<char> = result.string.chars().collect();
            let len = chars.len() as i64;
            let idx1 = py_find(&chars, &['%'], start);
            if idx1 < 0 {
                break;
            }
            let at = |i: i64| -> Result<char, PyError> {
                let i = if i < 0 { i + len } else { i };
                if (0..len).contains(&i) {
                    Ok(chars[i as usize])
                } else {
                    Err(PyError::new("IndexError", "string index out of range"))
                }
            };
            let (idx2, param_name) = if at(idx1 + 1)? == '(' {
                let idx2 = py_find(&chars, &[')'], idx1 + 3);
                (idx2, Some(py_slice(&chars, idx1 + 2, idx2)))
            } else {
                (idx1, None)
            };
            let mut end = idx2 + 1;
            for e in (idx2 + 1)..len {
                end = e;
                if "diouxXeEfFgGcrs%".contains(chars[e as usize]) {
                    break;
                }
            }
            let param: &mut ModValue = match (&param_name, &mut *other) {
                (Some(name), ModArgs::Map(map)) => map
                    .iter_mut()
                    .find(|(k, _)| k == name)
                    .map(|(_, v)| v)
                    .ok_or_else(|| PyError::new("KeyError", format!("'{name}'")))?,
                (Some(_), ModArgs::Tuple(_)) => {
                    return Err(PyError::new(
                        "TypeError",
                        "tuple indices must be integers or slices, not str",
                    ));
                }
                (Some(_), ModArgs::Single(ModValue::Str(_))) => {
                    return Err(PyError::new(
                        "TypeError",
                        "string indices must be integers, not 'str'",
                    ));
                }
                (Some(_), ModArgs::Single(_)) => {
                    return Err(PyError::new("TypeError", "object is not subscriptable"));
                }
                (None, ModArgs::Tuple(items)) => {
                    let item = items
                        .get_mut(next_positional)
                        .ok_or_else(|| PyError::new("IndexError", "tuple index out of range"))?;
                    next_positional += 1;
                    item
                }
                (None, ModArgs::Single(value)) => value,
                (None, ModArgs::Map(_)) => {
                    return Err(PyError::new(
                        "Unsupported",
                        "a mapping used as a positional parameter",
                    ));
                }
            };
            let mut inserted = match &*param {
                ModValue::Styled(_) => None,
                plain => {
                    let param_type = format!("%{}", py_slice(&chars, idx2 + 1, end + 1));
                    Some(StyledText::new(
                        py_percent(&param_type, &ModArgs::Single(plain.clone()))?,
                        Vec::new(),
                    ))
                }
            };
            let sep = py_slice(&chars, idx1, end + 1);
            let mut parts = result.split(Some(&sep), 1)?;
            if parts.len() == 2 {
                let styled = match (&mut inserted, param) {
                    (Some(text), _) => text,
                    (None, ModValue::Styled(text)) => text,
                    (None, _) => unreachable!("plain parameters are formatted above"),
                };
                let mut last = parts.pop().expect("two parts");
                result = parts[0].add(styled).add(&mut last);
            }
            start = end + 1;
        }
        Ok(result)
    }

    /// `join`: the items joined with this text, the tags of this text and of the styled items moved to their place.
    pub fn join(&self, seq: &[TextItem<'_>]) -> StyledText {
        let new_string = seq
            .iter()
            .map(TextItem::text)
            .collect::<Vec<_>>()
            .join(&self.string);
        let mut offset = 0;
        let mut not_first = false;
        let mut new_tags = Vec::new();
        let self_len = chars_len(&self.string);
        let shifted = |tag: &StyledTextTag, offset: i64| {
            let mut ntag = tag.clone();
            ntag.ranges = tag
                .ranges
                .iter()
                .map(|(s, e)| (s + offset, e + offset))
                .collect();
            ntag
        };
        for text in seq {
            if not_first {
                for tag in &self.tags {
                    new_tags.push(shifted(tag, offset));
                }
                offset += self_len;
            }
            if let TextItem::Styled(styled) = text {
                for tag in &styled.tags {
                    new_tags.push(shifted(tag, offset));
                }
            }
            offset += chars_len(text.text());
            not_first = true;
        }
        StyledText::new(new_string, new_tags)
    }

    /// `replace`: `new.join(self.split(old, count))`.
    pub fn replace(&self, old: &str, new: &StyledText, count: i64) -> Result<StyledText, PyError> {
        let parts = self.split(Some(old), count)?;
        let items: Vec<TextItem<'_>> = parts.iter().map(TextItem::Styled).collect();
        Ok(new.join(&items))
    }

    /// `split`: Python `str.split`, each part with the pieces of the tags that fall in it. A tag piece keeps the code of the tag's type but not its custom string (`StyledTextTag(int(tag.name), tag.value)`), and each part is found again with `find` from the end of the previous one, as in Gramps.
    pub fn split(&self, sep: Option<&str>, maxsplit: i64) -> Result<Vec<StyledText>, PyError> {
        let string_list = py_split(&self.string, sep, maxsplit)?;
        let chars: Vec<char> = self.string.chars().collect();
        let mut end_string: i64 = 0;
        let mut styledtext_list = Vec::new();
        for string in string_list {
            let piece: Vec<char> = string.chars().collect();
            let start_string = py_find(&chars, &piece, end_string);
            end_string = start_string + piece.len() as i64;
            let mut new_tags = Vec::new();
            for tag in &self.tags {
                let mut new_tag = StyledTextTag::new(
                    StyledTextTagType::from_value(tag.name.value()),
                    tag.value.clone(),
                    Vec::new(),
                );
                for &(start_tag, end_tag) in &tag.ranges {
                    let start = start_string.max(start_tag);
                    let end = end_string.min(end_tag);
                    if start < end {
                        new_tag
                            .ranges
                            .push((start - start_string, end - start_string));
                    }
                }
                if !new_tag.ranges.is_empty() {
                    new_tags.push(new_tag);
                }
            }
            styledtext_list.push(StyledText::new(string, new_tags));
        }
        Ok(styledtext_list)
    }

    pub fn get_tags(&self) -> &Vec<StyledTextTag> {
        &self.tags
    }

    pub fn set_tags(&mut self, tags: Vec<StyledTextTag>) {
        self.tags = tags;
    }

    pub fn get_string(&self) -> &str {
        &self.string
    }

    pub fn set_string(&mut self, string: impl Into<String>) {
        self.string = string.into();
    }
}

impl BaseObject for StyledText {
    fn class_name(&self) -> &'static str {
        "StyledText"
    }

    /// The tags are sorted by their serialized tuples, as Gramps sorts them.
    fn serialize(&self) -> Value {
        let mut tags: Vec<&StyledTextTag> = self.tags.iter().collect();
        tags.sort_by(|a, b| a.serial_cmp(b));
        json!([
            self.string,
            tags.iter().map(|t| t.serialize()).collect::<Vec<_>>()
        ])
    }

    fn get_object_state(&self) -> Value {
        json!({
            "_class": "StyledText",
            "tags": self.tags.iter().map(BaseObject::get_object_state).collect::<Vec<_>>(),
            "string": self.string,
        })
    }
}

impl FromState for StyledText {
    const CLASS_NAME: &'static str = "StyledText";

    /// As in Gramps, the tags read are appended to the tags already there.
    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 2, "StyledText")?;
        let string = read::string(&items[0], "StyledText string")?;
        let mut tags = Vec::new();
        for tag in read::array(&items[1], "StyledText tags")? {
            let mut stt = StyledTextTag::default();
            stt.unserialize(tag)?;
            tags.push(stt);
        }
        self.string = string;
        self.tags.extend(tags);
        Ok(())
    }

    /// `tags` and `string` are both required, as Gramps reads them with `attr_dict[…]`.
    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let tags = state
            .get("tags")
            .ok_or_else(|| StateError("KeyError: 'tags'".to_owned()))?;
        let string = state
            .get("string")
            .ok_or_else(|| StateError("KeyError: 'string'".to_owned()))?;
        let mut new_tags = Vec::new();
        for tag in read::array(tags, "StyledText tags")? {
            let mut stt = StyledTextTag::default();
            stt.set_object_state(tag)?;
            new_tags.push(stt);
        }
        self.string = read::string(string, "StyledText string")?;
        self.tags = new_tags;
        Ok(())
    }

    fn get_schema() -> Value {
        let tr = glocale();
        json!({
            "type": "object",
            "title": tr.gettext("Styled Text", ""),
            "properties": {
                "_class": {"enum": ["StyledText"]},
                "string": {"type": "string", "title": tr.gettext("Text", "")},
                "tags": {
                    "type": "array",
                    "items": StyledTextTag::get_schema(),
                    "title": tr.gettext("Styled Text Tags", ""),
                },
            },
        })
    }
}

/// One `%` specification of a format string.
struct Spec {
    key: Option<String>,
    left: bool,
    plus: bool,
    space: bool,
    alt: bool,
    zero: bool,
    width: Option<usize>,
    precision: Option<usize>,
    conversion: char,
}

/// Python `format % args`, for the conversions `s`, `d`, `i`, `u`, `o`, `x`, `X`, `c` and `%`. `r`, `a` and the floating point conversions are `Unsupported`, as is a mapping used for a specification without a key or with `*`.
fn py_percent(format: &str, args: &ModArgs) -> Result<String, PyError> {
    let chars: Vec<char> = format.chars().collect();
    let n = chars.len();
    let mut out = String::new();
    let mut i = 0;
    let mut argidx = 0usize;
    let mut single_used = false;
    let mut next_arg = |out_of: &mut bool| -> Result<ModValue, PyError> {
        match args {
            ModArgs::Tuple(items) => {
                let item = items.get(argidx).cloned().ok_or_else(|| {
                    PyError::new("TypeError", "not enough arguments for format string")
                })?;
                argidx += 1;
                Ok(item)
            }
            ModArgs::Single(value) => {
                if *out_of {
                    return Err(PyError::new(
                        "TypeError",
                        "not enough arguments for format string",
                    ));
                }
                *out_of = true;
                Ok(value.clone())
            }
            ModArgs::Map(_) => Err(PyError::new(
                "Unsupported",
                "a mapping used as a positional parameter",
            )),
        }
    };
    let stray = || PyError::new("ValueError", "incomplete format");
    while i < n {
        if chars[i] != '%' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let pos = i;
        i += 1;
        if i >= n {
            return Err(stray());
        }
        if chars[i] == '%' {
            out.push('%');
            i += 1;
            continue;
        }
        let mut spec = Spec {
            key: None,
            left: false,
            plus: false,
            space: false,
            alt: false,
            zero: false,
            width: None,
            precision: None,
            conversion: ' ',
        };
        if chars[i] == '(' {
            let mut depth = 1;
            let key_start = i + 1;
            i += 1;
            while i < n && depth > 0 {
                match chars[i] {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                i += 1;
            }
            if depth > 0 {
                return Err(PyError::new("ValueError", "incomplete format key"));
            }
            spec.key = Some(chars[key_start..i - 1].iter().collect());
            if !matches!(args, ModArgs::Map(_)) {
                return Err(PyError::new("TypeError", "format requires a mapping"));
            }
        }
        while i < n {
            match chars[i] {
                '-' => spec.left = true,
                '+' => spec.plus = true,
                ' ' => spec.space = true,
                '#' => spec.alt = true,
                '0' => spec.zero = true,
                _ => break,
            }
            i += 1;
        }
        let mut number = |i: &mut usize| -> Result<Option<usize>, PyError> {
            if *i < n && chars[*i] == '*' {
                *i += 1;
                if spec.key.is_some() {
                    return Err(PyError::new("Unsupported", "'*' with a mapping"));
                }
                return match next_arg(&mut single_used)? {
                    ModValue::Int(v) => Ok(Some(usize::try_from(v.max(0)).unwrap_or(0))),
                    _ => Err(PyError::new("TypeError", "* wants int")),
                };
            }
            let start = *i;
            while *i < n && chars[*i].is_ascii_digit() {
                *i += 1;
            }
            if *i == start {
                return Ok(None);
            }
            let digits: String = chars[start..*i].iter().collect();
            digits
                .parse()
                .map(Some)
                .map_err(|_| PyError::new("ValueError", "width too big"))
        };
        let width = number(&mut i)?;
        let mut precision = None;
        if i < n && chars[i] == '.' {
            i += 1;
            precision = Some(number(&mut i)?.unwrap_or(0));
        }
        if width.is_some_and(|w| spec.left && w > 0) {
            spec.zero = false;
        }
        spec.width = width;
        spec.precision = precision;
        while i < n && matches!(chars[i], 'h' | 'l' | 'L') {
            i += 1;
        }
        if i >= n {
            return Err(stray());
        }
        spec.conversion = chars[i];
        i += 1;
        if spec.conversion == '%' {
            return Err(PyError::new(
                "Unsupported",
                format!("'%' conversion with a specification at position {pos}"),
            ));
        }
        let value = match (&spec.key, args) {
            (Some(key), ModArgs::Map(map)) => map
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
                .ok_or_else(|| PyError::new("KeyError", format!("'{key}'")))?,
            _ => next_arg(&mut single_used)?,
        };
        out.push_str(&convert(&spec, &value)?);
    }
    let unused = match args {
        ModArgs::Tuple(items) => argidx < items.len(),
        ModArgs::Single(_) => !single_used,
        ModArgs::Map(_) => false,
    };
    if unused {
        return Err(PyError::new(
            "TypeError",
            "not all arguments converted during string formatting",
        ));
    }
    Ok(out)
}

fn pad(spec: &Spec, body: String) -> String {
    let len = body.chars().count();
    match spec.width {
        Some(w) if w > len => {
            let fill = " ".repeat(w - len);
            if spec.left {
                body + &fill
            } else {
                fill + &body
            }
        }
        _ => body,
    }
}

fn convert(spec: &Spec, value: &ModValue) -> Result<String, PyError> {
    let kind = |v: &ModValue| match v {
        ModValue::Styled(_) => "StyledText",
        ModValue::Str(_) => "str",
        ModValue::Int(_) => "int",
    };
    match spec.conversion {
        's' => {
            let text = match value {
                ModValue::Styled(t) => t.string.clone(),
                ModValue::Str(s) => s.clone(),
                ModValue::Int(i) => i.to_string(),
            };
            let text = match spec.precision {
                Some(p) => text.chars().take(p).collect(),
                None => text,
            };
            Ok(pad(spec, text))
        }
        'd' | 'i' | 'u' | 'o' | 'x' | 'X' => {
            let ModValue::Int(v) = value else {
                return Err(PyError::new(
                    "TypeError",
                    format!(
                        "%{} format: a real number is required, not {}",
                        spec.conversion,
                        kind(value)
                    ),
                ));
            };
            let abs = v.unsigned_abs();
            let (mut digits, prefix) = match spec.conversion {
                'o' => (format!("{abs:o}"), if spec.alt { "0o" } else { "" }),
                'x' => (format!("{abs:x}"), if spec.alt { "0x" } else { "" }),
                'X' => (format!("{abs:X}"), if spec.alt { "0X" } else { "" }),
                _ => (abs.to_string(), ""),
            };
            if let Some(p) = spec.precision {
                if digits.len() < p {
                    digits = "0".repeat(p - digits.len()) + &digits;
                }
            }
            let sign = if *v < 0 {
                "-"
            } else if spec.plus {
                "+"
            } else if spec.space {
                " "
            } else {
                ""
            };
            let head = format!("{sign}{prefix}");
            match spec.width {
                Some(w) if spec.zero && !spec.left && w > head.len() + digits.len() => Ok(format!(
                    "{head}{}{digits}",
                    "0".repeat(w - head.len() - digits.len())
                )),
                _ => Ok(pad(spec, head + &digits)),
            }
        }
        'c' => match value {
            ModValue::Int(v) => u32::try_from(*v)
                .ok()
                .and_then(char::from_u32)
                .map(|c| pad(spec, c.to_string()))
                .ok_or_else(|| PyError::new("OverflowError", "%c arg not in range(0x110000)")),
            ModValue::Str(s) if s.chars().count() == 1 => Ok(pad(spec, s.clone())),
            _ => Err(PyError::new(
                "TypeError",
                "%c requires an int or a unicode character",
            )),
        },
        'r' | 'a' | 'e' | 'E' | 'f' | 'F' | 'g' | 'G' => match value {
            ModValue::Int(_) | ModValue::Styled(_) if matches!(spec.conversion, 'r' | 'a') => Err(
                PyError::new("Unsupported", format!("%{} conversion", spec.conversion)),
            ),
            ModValue::Str(_) if matches!(spec.conversion, 'r' | 'a') => Err(PyError::new(
                "Unsupported",
                format!("%{} conversion", spec.conversion),
            )),
            ModValue::Int(_) => Err(PyError::new(
                "Unsupported",
                format!("%{} conversion", spec.conversion),
            )),
            _ => Err(PyError::new(
                "TypeError",
                format!("must be real number, not {}", kind(value)),
            )),
        },
        other => Err(PyError::new(
            "ValueError",
            format!("unsupported format character '{other}'"),
        )),
    }
}
