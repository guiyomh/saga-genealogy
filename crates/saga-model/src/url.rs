//! Port of gramps/gen/lib/url.py

use serde_json::{Value, json};

use saga_i18n::glocale;

use crate::baseobj::{BaseObject, Equivalence, FromState, StateError, read};
use crate::grampstype::GrampsType;
use crate::locationbase::state_map;
use crate::privacybase::PrivacyBase;
use crate::secondaryobj::SecondaryObject;
use crate::urltype::UrlType;

/// `Url`: an internet resource, with its type and description.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Url {
    pub private: bool,
    pub path: String,
    pub desc: String,
    pub r#type: UrlType,
}

impl PrivacyBase for Url {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl Url {
    /// `Url()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `merge`: private if either is.
    pub fn merge(&mut self, acquisition: &Url) {
        self.merge_privacy(acquisition);
    }

    pub fn set_path(&mut self, path: String) {
        self.path = path;
    }

    pub fn get_path(&self) -> &str {
        &self.path
    }

    pub fn set_description(&mut self, description: String) {
        self.desc = description;
    }

    pub fn get_description(&self) -> &str {
        &self.desc
    }

    /// `set_type`, with a value of the type (Gramps `self.type.set(the_type)` also takes an integer, a string or a tuple: use the `UrlType` constructors).
    pub fn set_type(&mut self, the_type: UrlType) {
        self.r#type = the_type;
    }

    pub fn get_type(&self) -> &UrlType {
        &self.r#type
    }

    /// `are_equal`, deprecated in Gramps: `is_equal`.
    pub fn are_equal(&self, other: &Url) -> bool {
        self.is_equal(other)
    }

    /// The `scheme` of `parse_path` (`urllib.parse.urlparse(self.path)`), lower case, or "" when there is none.
    pub fn parse_path_scheme(&self) -> String {
        url_scheme(&self.path)
    }

    /// `get_full_path`: the path with a scheme: "mailto:" for an e-mail, "ftp://" for FTP, "http://" when the path has none.
    pub fn get_full_path(&self) -> String {
        if self.r#type == UrlType::EMAIL && !self.path.starts_with("mailto:") {
            return format!("mailto:{}", self.path);
        }
        if self.r#type == UrlType::WEB_FTP && !self.path.starts_with("ftp://") {
            return format!("ftp://{}", self.path);
        }
        if self.parse_path_scheme().is_empty() {
            return format!("http://{}", self.path);
        }
        self.path.clone()
    }
}

/// The scheme `urllib.parse.urlsplit` finds in `url` (Python 3.9 and later): leading C0 controls and spaces stripped, tabs and line breaks removed, then the text before the first colon if it starts with an ASCII letter and has only ASCII letters, digits, "+", "-" and ".".
///
/// Gramps' `urlparse` also raises `ValueError` for a malformed network location ("Invalid IPv6 URL"…); the scheme alone never fails here. See `port/notes.md`, M2.
pub fn url_scheme(url: &str) -> String {
    let url: String = url
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();
    let Some(i) = url.find(':') else {
        return String::new();
    };
    let candidate = &url[..i];
    let Some(first) = candidate.chars().next() else {
        return String::new();
    };
    if first.is_ascii_alphabetic()
        && candidate
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        candidate.to_ascii_lowercase()
    } else {
        String::new()
    }
}

impl BaseObject for Url {
    fn class_name(&self) -> &'static str {
        "Url"
    }

    fn serialize(&self) -> Value {
        let (value, string) = GrampsType::serialize(&self.r#type);
        json!([self.private, self.path, self.desc, [value, string]])
    }

    fn get_object_state(&self) -> Value {
        json!({
            "private": self.private,
            "path": self.path,
            "desc": self.desc,
            "type": GrampsType::get_object_state(&self.r#type),
            "_class": "Url",
        })
    }

    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.path.clone(), self.desc.clone()]
    }
}

/// A serialized Gramps type: `[value, string]`.
pub(crate) fn read_type<T: GrampsType>(value: &Value, what: &str) -> Result<T, StateError> {
    let items = read::tuple(value, 2, what)?;
    let code = i32::try_from(read::int(&items[0], what)?)
        .map_err(|_| StateError(format!("{what}: code out of range")))?;
    let string = read::string(&items[1], what)?;
    Ok(T::unserialize((code, &string)))
}

/// A Gramps type from its state.
pub(crate) fn read_type_state<T: GrampsType>(value: &Value, what: &str) -> Result<T, StateError> {
    T::from_object_state(value).ok_or_else(|| StateError(format!("{what}: bad type state {value}")))
}

impl FromState for Url {
    const CLASS_NAME: &'static str = "Url";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 4, "Url")?;
        self.private = read::bool(&items[0], "private")?;
        self.path = read::string(&items[1], "path")?;
        self.desc = read::string(&items[2], "desc")?;
        self.r#type = read_type(&items[3], "type")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state_map(state, "Url")?;
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "private")?;
        }
        if let Some(v) = state.get("path") {
            self.path = read::string(v, "path")?;
        }
        if let Some(v) = state.get("desc") {
            self.desc = read::string(v, "desc")?;
        }
        if let Some(v) = state.get("type") {
            self.r#type = read_type_state(v, "type")?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Url"),
            "properties": {
                "_class": {"enum": ["Url"]},
                "private": {"type": "boolean", "title": tr("Private")},
                "path": {"type": "string", "title": tr("Path")},
                "desc": {"type": "string", "title": tr("Description")},
                "type": UrlType::get_schema(),
            },
        })
    }
}

impl SecondaryObject for Url {
    /// `DIFFERENT` when the type, the full path or the description differ; `EQUAL` when only the privacy does.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if !self.r#type.eq_type(&other.r#type)
            || self.get_full_path() != other.get_full_path()
            || self.desc != other.desc
        {
            return Equivalence::Different;
        }
        if self.get_privacy() != other.get_privacy() {
            return Equivalence::Equal;
        }
        Equivalence::Identical
    }
}
