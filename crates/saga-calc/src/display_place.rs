//! Port of gramps/gen/display/place.py
//!
//! `PlaceDisplay` names a place from its hierarchy, per a format: the levels to keep, the language of the names, how a street number joins its street, and the order. The formats are kept in `place_formats.xml` in the user's configuration directory; the preferences `preferences.place-auto` and `preferences.place-format` are read at each display, as Gramps does.
//!
//! `crates/saga-gedcom/src/displayplace.rs` is the subset the GEDCOM import and export use, on `DbGeneric`; it merges into this one after stage 5 (`port/notes.md`, M6).

use std::fmt;
use std::sync::{Mutex, MutexGuard, OnceLock};

use saga_date::date::Date;
use saga_db::DbError;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::grampstype::GrampsType;
use saga_model::place::Place;
use saga_model::placetype::PlaceType;

use crate::config::{config, user_dirs};
use crate::dbread::ReadDb;
use crate::location::get_location_list;

/// `PlaceFormat`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceFormat {
    pub name: String,
    pub levels: String,
    pub language: String,
    pub street: i64,
    pub reverse: bool,
}

impl PlaceFormat {
    /// `PlaceFormat(name, levels, language, street, reverse)`.
    pub fn new(name: &str, levels: &str, language: &str, street: i64, reverse: bool) -> Self {
        PlaceFormat {
            name: name.to_owned(),
            levels: levels.to_owned(),
            language: language.to_owned(),
            street,
            reverse,
        }
    }
}

/// What Gramps raises from `display`: a database error, or the `IndexError` of a format number that does not exist.
#[derive(Debug)]
pub enum PlaceDisplayError {
    Db(DbError),
    /// `self.place_formats[fmt]` out of range.
    Index(i64),
}

impl fmt::Display for PlaceDisplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlaceDisplayError::Db(err) => write!(f, "{err}"),
            PlaceDisplayError::Index(_) => f.write_str("list index out of range"),
        }
    }
}

impl std::error::Error for PlaceDisplayError {}

impl From<DbError> for PlaceDisplayError {
    fn from(err: DbError) -> Self {
        PlaceDisplayError::Db(err)
    }
}

/// Why `load_formats` failed: the file cannot be read, or a `<format>` lacks an attribute or has a `street` that is not an integer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError(pub String);

/// `PLACE_FORMATS` of gramps/gen/const.py: `place_formats.xml` in `USER_CONFIG`.
pub fn place_formats_path() -> String {
    std::path::Path::new(&user_dirs().user_config)
        .join("place_formats.xml")
        .to_string_lossy()
        .into_owned()
}

/// `PlaceDisplay`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceDisplay {
    pub place_formats: Vec<PlaceFormat>,
    /// `config.get("preferences.place-format")` when the displayer was made. `display` reads the preference again.
    pub default_format: i64,
}

impl Default for PlaceDisplay {
    fn default() -> Self {
        Self::new()
    }
}

impl PlaceDisplay {
    /// `PlaceDisplay()`: the formats of `PLACE_FORMATS`, else the built-in "Full" one.
    pub fn new() -> Self {
        Self::from_file(&place_formats_path())
    }

    /// `PlaceDisplay()` with the formats file at `path`.
    pub fn from_file(path: &str) -> Self {
        let mut pd = PlaceDisplay {
            place_formats: Vec::new(),
            default_format: config()
                .get("preferences.place-format")
                .ok()
                .and_then(|v| v.as_int())
                .unwrap_or(0),
        };
        if std::path::Path::new(path).exists() {
            // Gramps prints `Error in '%s' file: cannot load.` and goes on with the formats read before the error.
            if pd.load_formats_from(path).is_ok() {
                return pd;
            }
        }
        pd.place_formats
            .push(PlaceFormat::new(&tr("Full"), ":", "", 0, false));
        pd
    }

    /// `display_event`: the place of an event, at the event's date.
    pub fn display_event(
        &self,
        db: &dyn ReadDb,
        event: Option<&Event>,
        fmt: i64,
    ) -> Result<String, PlaceDisplayError> {
        let Some(event) = event else {
            return Ok(String::new());
        };
        if event.place.is_empty() {
            return Ok(String::new());
        }
        let place = db.get_place_from_handle(&event.place)?;
        self.display(db, Some(&place), Some(event.get_date_object()), fmt)
    }

    /// `display`: the place's name per the format `fmt`, `-1` for the one of the preferences.
    pub fn display(
        &self,
        db: &dyn ReadDb,
        place: Option<&Place>,
        date: Option<&Date>,
        fmt: i64,
    ) -> Result<String, PlaceDisplayError> {
        let Some(place) = place else {
            return Ok(String::new());
        };
        let (auto, preferred) = {
            let cfg = config();
            (
                cfg.get("preferences.place-auto")
                    .map(|v| v.truth())
                    .unwrap_or(true),
                cfg.get("preferences.place-format")
                    .ok()
                    .and_then(|v| v.as_int())
                    .unwrap_or(0),
            )
        };
        if !auto {
            return Ok(place.title.clone());
        }
        let fmt = if fmt == -1 { preferred } else { fmt };
        let pf = py_index(self.place_formats.len(), fmt)
            .map(|i| &self.place_formats[i])
            .ok_or(PlaceDisplayError::Index(fmt))?;
        let all_places = get_location_list(db, place, date, &pf.language)?;

        // Apply format string to place list
        let index = find_populated_place(&all_places);
        let mut places: Vec<(String, PlaceType)> = Vec::new();
        for slice in pf.levels.split(',') {
            let parts: Vec<&str> = slice.split(':').collect();
            if parts.len() == 1 {
                if let Some(offset) = get_offset(parts[0], index)
                    && let Some(i) = py_index(all_places.len(), offset)
                {
                    places.push(all_places[i].clone());
                }
            } else if parts.len() == 2 {
                let start = get_offset(parts[0], index);
                let end = get_offset(parts[1], index);
                let len = all_places.len();
                let lo = py_bound(len, start, 0);
                let hi = py_bound(len, end, len);
                if lo < hi {
                    places.extend_from_slice(&all_places[lo..hi]);
                }
            }
        }

        if pf.street != 0 {
            let idx = places
                .iter()
                .position(|item| item.1.value() == PlaceType::NUMBER);
            if let Some(idx) = idx
                && places.len() > idx + 1
            {
                let combined = if pf.street == 1 {
                    (
                        format!("{} {}", places[idx].0, places[idx + 1].0),
                        places[idx + 1].1.clone(),
                    )
                } else {
                    (
                        format!("{} {}", places[idx + 1].0, places[idx].0),
                        places[idx + 1].1.clone(),
                    )
                };
                let mut joined = places[..idx].to_vec();
                joined.push(combined);
                joined.extend_from_slice(&places[idx + 2..]);
                places = joined;
            }
        }

        let mut names: Vec<String> = places.into_iter().map(|item| item.0).collect();
        if pf.reverse {
            names.reverse();
        }
        Ok(names.join(", "))
    }

    /// `get_formats`.
    pub fn get_formats(&self) -> &[PlaceFormat] {
        &self.place_formats
    }

    /// `set_formats`.
    pub fn set_formats(&mut self, formats: Vec<PlaceFormat>) {
        self.place_formats = formats;
    }

    /// `load_formats`: append the formats of `PLACE_FORMATS`.
    pub fn load_formats(&mut self) -> Result<(), LoadError> {
        self.load_formats_from(&place_formats_path())
    }

    /// `load_formats` from the file at `path`. Formats read before an error stay appended, as in Gramps.
    pub fn load_formats_from(&mut self, path: &str) -> Result<(), LoadError> {
        let text = std::fs::read_to_string(path).map_err(|e| LoadError(e.to_string()))?;
        let body = element_body(&text, "place_formats")
            .ok_or_else(|| LoadError("no place_formats element".to_owned()))?;
        for attrs in start_tags(body, "format")? {
            let get = |name: &str| {
                attrs
                    .iter()
                    .find(|(k, _)| k == name)
                    .map(|(_, v)| v.clone())
                    .ok_or_else(|| LoadError(format!("KeyError: '{name}'")))
            };
            let name = get("name")?;
            let levels = get("levels")?;
            let language = get("language")?;
            let street_text = get("street")?;
            let street = py_int(&street_text).ok_or_else(|| {
                LoadError(format!(
                    "invalid literal for int() with base 10: {}",
                    crate::pyvalue::str_repr(&street_text)
                ))
            })?;
            let reverse = get("reverse")? == "True";
            self.place_formats.push(PlaceFormat {
                name,
                levels,
                language,
                street,
                reverse,
            });
        }
        Ok(())
    }

    /// `save_formats`: write the formats to `PLACE_FORMATS`.
    pub fn save_formats(&self) -> std::io::Result<()> {
        self.save_formats_to(&place_formats_path())
    }

    /// `save_formats` to the file at `path`, as `xml.dom.minidom` writes it.
    pub fn save_formats_to(&self, path: &str) -> std::io::Result<()> {
        std::fs::write(path, self.formats_xml())
    }

    /// The text `save_formats` writes: `Document.writexml(f, addindent="  ", newl="\n", encoding="utf-8")`.
    pub fn formats_xml(&self) -> String {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
        if self.place_formats.is_empty() {
            out.push_str("<place_formats/>\n");
            return out;
        }
        out.push_str("<place_formats>\n");
        for fmt in &self.place_formats {
            let reverse = if fmt.reverse { "True" } else { "False" };
            out.push_str(&format!(
                "  <format name=\"{}\" levels=\"{}\" language=\"{}\" street=\"{}\" reverse=\"{}\"/>\n",
                escape_attr(&fmt.name),
                escape_attr(&fmt.levels),
                escape_attr(&fmt.language),
                fmt.street,
                reverse
            ));
        }
        out.push_str("</place_formats>\n");
        out
    }
}

/// `gettext` of this module.
fn tr(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}

/// `displayer`: the place displayer of the process.
pub fn displayer() -> MutexGuard<'static, PlaceDisplay> {
    static DISPLAYER: OnceLock<Mutex<PlaceDisplay>> = OnceLock::new();
    DISPLAYER
        .get_or_init(|| Mutex::new(PlaceDisplay::new()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Python's index of a list of `len` items: negative counts from the end; `None` is the `IndexError`.
fn py_index(len: usize, offset: i64) -> Option<usize> {
    let len = len as i64;
    let index = if offset < 0 { offset + len } else { offset };
    (0..len).contains(&index).then_some(index as usize)
}

/// Python's slice bound of a list of `len` items.
fn py_bound(len: usize, offset: Option<i64>, default: usize) -> usize {
    let len_i = len as i64;
    match offset {
        None => default,
        Some(o) if o < 0 => (o + len_i).max(0) as usize,
        Some(o) => o.min(len_i) as usize,
    }
}

/// `int(text)` with base 10: surrounding white space, a sign, and digits of any script, with single underscores between them.
pub(crate) fn py_int(text: &str) -> Option<i64> {
    let text = crate::configmanager::py_strip(text);
    let (negative, rest) = match text.chars().next() {
        Some('-') => (true, &text[1..]),
        Some('+') => (false, &text[1..]),
        _ => (false, text),
    };
    if rest.is_empty() || rest.starts_with('_') || rest.ends_with('_') || rest.contains("__") {
        return None;
    }
    let mut value: i64 = 0;
    for c in rest.chars().filter(|c| *c != '_') {
        let digit = decimal_value(c)?;
        value = value.saturating_mul(10).saturating_add(i64::from(digit));
    }
    Some(if negative { -value } else { value })
}

/// The value of a decimal digit (Unicode category Nd), which Python's `int` reads in any script.
fn decimal_value(c: char) -> Option<u32> {
    if c.is_ascii() {
        return c.to_digit(10);
    }
    let mut buf = [0u8; 4];
    saga_db::pyformat::int_of_digits(c.encode_utf8(&mut buf)).and_then(|v| u32::try_from(v).ok())
}

/// `_get_offset`.
fn get_offset(value: &str, index: Option<usize>) -> Option<i64> {
    match index {
        Some(index) if value.starts_with('p') => {
            Some(py_int(&value[1..]).unwrap_or(0) + index as i64)
        }
        _ => py_int(value),
    }
}

/// `_find_populated_place`: the index of the last hamlet, village, town or city.
fn find_populated_place(places: &[(String, PlaceType)]) -> Option<usize> {
    let mut populated_place = None;
    for (index, item) in places.iter().enumerate() {
        if [
            PlaceType::HAMLET,
            PlaceType::VILLAGE,
            PlaceType::TOWN,
            PlaceType::CITY,
        ]
        .contains(&item.1.value())
        {
            populated_place = Some(index);
        }
    }
    populated_place
}

/// minidom's escaping of an attribute value.
fn escape_attr(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\r' => out.push_str("&#13;"),
            '\n' => out.push_str("&#10;"),
            '\t' => out.push_str("&#9;"),
            _ => out.push(c),
        }
    }
    out
}

/// The text between `<tag ...>` and `</tag>`, or empty for `<tag/>`.
fn element_body<'t>(text: &'t str, tag: &str) -> Option<&'t str> {
    let open = format!("<{tag}");
    let mut from = 0;
    while let Some(pos) = text[from..].find(&open) {
        let start = from + pos;
        let after = &text[start + open.len()..];
        if after.starts_with(|c: char| c == '>' || c == '/' || c.is_whitespace()) {
            let end = after.find('>')?;
            if after[..end].ends_with('/') {
                return Some("");
            }
            let body = &after[end + 1..];
            let close = body.find(&format!("</{tag}"))?;
            return Some(&body[..close]);
        }
        from = start + open.len();
    }
    None
}

/// The attributes of each `<tag .../>` or `<tag ...>` in `text`, in order.
fn start_tags(text: &str, tag: &str) -> Result<Vec<Vec<(String, String)>>, LoadError> {
    let open = format!("<{tag}");
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(pos) = rest.find(&open) {
        let after = &rest[pos + open.len()..];
        if !after.starts_with(|c: char| c == '>' || c == '/' || c.is_whitespace()) {
            rest = after;
            continue;
        }
        let end = after
            .find('>')
            .ok_or_else(|| LoadError("unclosed tag".to_owned()))?;
        found.push(parse_attrs(after[..end].trim_end_matches('/'))?);
        rest = &after[end + 1..];
    }
    Ok(found)
}

/// `name="value"` pairs, the values unescaped and their white space normalised as an XML parser does.
fn parse_attrs(text: &str) -> Result<Vec<(String, String)>, LoadError> {
    let bad = || LoadError(format!("not well-formed: {text}"));
    let mut attrs = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let eq = rest.find('=').ok_or_else(bad)?;
        let name = rest[..eq].trim().to_owned();
        let value_part = rest[eq + 1..].trim_start();
        let quote = value_part.chars().next().ok_or_else(bad)?;
        if quote != '"' && quote != '\'' {
            return Err(bad());
        }
        let close = value_part[1..].find(quote).ok_or_else(bad)?;
        let raw = &value_part[1..1 + close];
        attrs.push((name, unescape(raw).ok_or_else(bad)?));
        rest = value_part[close + 2..].trim_start();
    }
    Ok(attrs)
}

/// Entity and character references; a literal tab or line end is a space.
fn unescape(raw: &str) -> Option<String> {
    let raw = raw.replace("\r\n", "\n");
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        match c {
            '&' => {
                let mut name = String::new();
                loop {
                    let n = chars.next()?;
                    if n == ';' {
                        break;
                    }
                    name.push(n);
                }
                let ch = match name.as_str() {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    _ => {
                        let code = if let Some(hex) = name.strip_prefix("#x") {
                            u32::from_str_radix(hex, 16).ok()?
                        } else {
                            name.strip_prefix('#')?.parse().ok()?
                        };
                        char::from_u32(code)?
                    }
                };
                out.push(ch);
            }
            '\t' | '\n' | '\r' => out.push(' '),
            '<' => return None,
            _ => out.push(c),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_file_round_trip() {
        let dir = std::env::temp_dir().join(format!("saga-place-formats-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("place_formats.xml").to_string_lossy().into_owned();
        let mut pd = PlaceDisplay::from_file(&path);
        assert_eq!(
            pd.place_formats,
            vec![PlaceFormat::new("Full", ":", "", 0, false)]
        );
        pd.place_formats
            .push(PlaceFormat::new("A & \"B\" <c>\n", "p:-1,0", "fr", 2, true));
        pd.save_formats_to(&path).unwrap();
        let back = PlaceDisplay::from_file(&path);
        assert_eq!(back.place_formats, pd.place_formats);
        std::fs::write(
            &path,
            "<place_formats><format name='x' levels=':'/></place_formats>",
        )
        .unwrap();
        let broken = PlaceDisplay::from_file(&path);
        assert_eq!(
            broken.place_formats,
            vec![PlaceFormat::new("Full", ":", "", 0, false)]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn int_like_python() {
        assert_eq!(py_int(" -1_0 "), Some(-10));
        assert_eq!(py_int("\u{0663}"), Some(3));
        assert_eq!(py_int("1__0"), None);
        assert_eq!(py_int("p"), None);
        assert_eq!(py_int(""), None);
    }
}
