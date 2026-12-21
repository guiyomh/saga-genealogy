//! Port of gramps/gen/lib/media.py

use saga_date::Date;
use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::attrbase::AttributeRootBase;
use crate::attribute::Attribute;
use crate::baseobj::{BaseObject, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::CitationBase;
use crate::datebase::DateBase;
use crate::locationbase::state_map;
use crate::notebase::NoteBase;
use crate::primaryobj::BasicPrimaryObject;
use crate::privacybase::PrivacyBase;
use crate::tableobj::TableObject;
use crate::tagbase::TagBase;
use crate::url::url_scheme;

/// `Media`: a media file (image, document…), with its path, MIME type and description. Its fields are in the order of the Gramps instance dictionary (`PrimaryObject`, `CitationBase`, `NoteBase`, `DateBase`, `AttributeBase`, then `Media`), which `get_object_state` follows. `Media(source)` is `clone`.
#[derive(Debug, Clone, PartialEq)]
pub struct Media {
    pub handle: Option<Handle>,
    pub change: i64,
    pub private: bool,
    pub tag_list: Vec<Handle>,
    pub gramps_id: Option<String>,
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
    pub date: Date,
    pub attribute_list: Vec<Attribute>,
    pub path: String,
    pub mime: String,
    pub desc: String,
    pub checksum: String,
    /// Not serialized; Gramps sets it to `None` and never changes it.
    pub thumb: Option<String>,
}

impl Default for Media {
    fn default() -> Self {
        Self::new()
    }
}

/// `posixpath.normpath`: "." and empty components dropped, ".." resolved where it can be, one leading "/" kept (two when the path starts with exactly two); "." for an empty result.
pub(crate) fn normpath(path: &str) -> String {
    if path.is_empty() {
        return ".".to_owned();
    }
    let initial_slashes = if path.starts_with("//") && !path.starts_with("///") {
        2
    } else if path.starts_with('/') {
        1
    } else {
        0
    };
    let mut comps: Vec<&str> = Vec::new();
    for comp in path.split('/') {
        if comp.is_empty() || comp == "." {
            continue;
        }
        if comp != ".." || (initial_slashes == 0 && comps.is_empty()) || comps.last() == Some(&"..")
        {
            comps.push(comp);
        } else if !comps.is_empty() {
            comps.pop();
        }
    }
    let result = format!("{}{}", "/".repeat(initial_slashes), comps.join("/"));
    if result.is_empty() {
        ".".to_owned()
    } else {
        result
    }
}

impl Media {
    pub fn new() -> Self {
        Self {
            handle: None,
            change: 0,
            private: false,
            tag_list: Vec::new(),
            gramps_id: None,
            citation_list: Vec::new(),
            note_list: Vec::new(),
            date: Date::new(),
            attribute_list: Vec::new(),
            path: String::new(),
            mime: String::new(),
            desc: String::new(),
            checksum: String::new(),
            thumb: None,
        }
    }

    /// `serialize(no_text_date)`: the tuple, with the date's text left out when asked.
    pub fn serialize_with(&self, no_text_date: bool) -> Value {
        json!([
            self.handle,
            self.gramps_id,
            self.path,
            self.mime,
            self.desc,
            self.checksum,
            self.serialize_attribute_list(),
            self.citation_list,
            self.note_list,
            self.change,
            self.serialize_date(no_text_date),
            self.tag_list,
            self.private,
        ])
    }

    /// `merge`: privacy, attributes, notes, citations and tags. Lost: the handle, ID, file and date of `acquisition`.
    pub fn merge(&mut self, acquisition: &Media) {
        self.merge_privacy(acquisition);
        self.merge_attribute_list(acquisition);
        self.merge_note_list(acquisition);
        self.merge_citation_list(acquisition);
        self.merge_tag_list(acquisition);
    }

    pub fn set_mime_type(&mut self, mime_type: String) {
        self.mime = mime_type;
    }

    pub fn get_mime_type(&self) -> &String {
        &self.mime
    }

    /// `set_path`: a local path (no scheme, or `file:`) is normalized, a URL is kept as given. The scheme is that of `urlparse`, as `Url` reads it (`url::url_scheme`).
    ///
    /// Gramps normalizes with `os.path.normpath`, which is `ntpath` on Windows; Saga always uses the POSIX rules. See `port/notes.md`, M2.
    pub fn set_path(&mut self, path: &str) {
        let scheme = url_scheme(path);
        if scheme.is_empty() || scheme == "file" {
            self.path = normpath(path);
        } else {
            self.path = path.to_owned();
        }
    }

    pub fn get_path(&self) -> &String {
        &self.path
    }

    pub fn set_description(&mut self, text: String) {
        self.desc = text;
    }

    pub fn get_description(&self) -> &String {
        &self.desc
    }

    pub fn set_checksum(&mut self, text: String) {
        self.checksum = text;
    }

    pub fn get_checksum(&self) -> &String {
        &self.checksum
    }
}

impl BaseObject for Media {
    fn class_name(&self) -> &'static str {
        Self::CLASS_NAME
    }

    fn serialize(&self) -> Value {
        self.serialize_with(false)
    }

    fn get_object_state(&self) -> Value {
        json!({
            "handle": self.handle,
            "change": self.change,
            "private": self.private,
            "tag_list": self.tag_list,
            "gramps_id": self.gramps_id,
            "citation_list": self.citation_list,
            "note_list": self.note_list,
            "date": self.date.get_object_state(),
            "attribute_list": self.attribute_list_state(),
            "path": self.path,
            "mime": self.mime,
            "desc": self.desc,
            "checksum": self.checksum,
            "thumb": self.thumb,
            "_class": Self::CLASS_NAME,
        })
    }

    /// The path, MIME type, description and Gramps ID; a missing ID (Gramps `None`) is "".
    fn get_text_data_list(&self) -> Vec<String> {
        vec![
            self.path.clone(),
            self.mime.clone(),
            self.desc.clone(),
            self.gramps_id.clone().unwrap_or_default(),
        ]
    }

    fn get_text_data_child_list(&self) -> Vec<&dyn BaseObject> {
        self.attribute_list
            .iter()
            .map(|a| a as &dyn BaseObject)
            .collect()
    }

    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_tag_handles());
        ret.extend(self.get_referenced_citation_handles());
        ret
    }

    fn get_handle_referents(&self) -> Vec<&dyn BaseObject> {
        self.attribute_list
            .iter()
            .map(|a| a as &dyn BaseObject)
            .collect()
    }
}

impl FromState for Media {
    const CLASS_NAME: &'static str = "Media";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 13, Self::CLASS_NAME)?;
        self.handle = read::opt_string(&items[0], "handle")?;
        self.gramps_id = read::opt_string(&items[1], "gramps_id")?;
        self.path = read::string(&items[2], "path")?;
        self.mime = read::string(&items[3], "mime")?;
        self.desc = read::string(&items[4], "desc")?;
        self.checksum = read::string(&items[5], "checksum")?;
        self.change = read::int(&items[9], "change")?;
        self.private = read::bool(&items[12], "private")?;
        self.unserialize_attribute_list(&items[6])?;
        self.citation_list = read::handles(&items[7], "citation_list")?;
        self.note_list = read::handles(&items[8], "note_list")?;
        self.unserialize_date(&items[10])?;
        self.tag_list = read::handles(&items[11], "tag_list")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state_map(state, Self::CLASS_NAME)?;
        if let Some(v) = state.get("handle") {
            self.handle = read::opt_string(v, "handle")?;
        }
        if let Some(v) = state.get("change") {
            self.change = read::int(v, "change")?;
        }
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "private")?;
        }
        if let Some(v) = state.get("tag_list") {
            self.tag_list = read::handles(v, "tag_list")?;
        }
        if let Some(v) = state.get("gramps_id") {
            self.gramps_id = read::opt_string(v, "gramps_id")?;
        }
        if let Some(v) = state.get("citation_list") {
            self.citation_list = read::handles(v, "citation_list")?;
        }
        if let Some(v) = state.get("note_list") {
            self.note_list = read::handles(v, "note_list")?;
        }
        if let Some(v) = state.get("date") {
            let mut date = Date::new();
            date.set_object_state(v)?;
            self.date = date;
        }
        if let Some(v) = state.get("attribute_list") {
            self.attribute_list_from_state(v)?;
        }
        if let Some(v) = state.get("path") {
            self.path = read::string(v, "path")?;
        }
        if let Some(v) = state.get("mime") {
            self.mime = read::string(v, "mime")?;
        }
        if let Some(v) = state.get("desc") {
            self.desc = read::string(v, "desc")?;
        }
        if let Some(v) = state.get("checksum") {
            self.checksum = read::string(v, "checksum")?;
        }
        if let Some(v) = state.get("thumb") {
            self.thumb = read::opt_string(v, "thumb")?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Media"),
            "properties": {
                "_class": {"enum": [Self::CLASS_NAME]},
                "handle": {
                    "type": "string",
                    "maxLength": 50,
                    "title": tr("Handle"),
                },
                "gramps_id": {"type": "string", "title": tr("Gramps ID")},
                "path": {"type": "string", "title": tr("Path")},
                "mime": {"type": "string", "title": tr("MIME")},
                "desc": {"type": "string", "title": tr("Description")},
                "checksum": {"type": "string", "title": tr("Checksum")},
                "attribute_list": {
                    "type": "array",
                    "items": Attribute::get_schema(),
                    "title": tr("Attributes"),
                },
                "citation_list": {
                    "type": "array",
                    "items": {"type": "string", "maxLength": 50},
                    "title": tr("Citations"),
                },
                "note_list": {
                    "type": "array",
                    "items": {"type": "string"},
                    "title": tr("Notes"),
                },
                "change": {"type": "integer", "title": tr("Last changed")},
                "date": Date::get_schema(),
                "tag_list": {
                    "type": "array",
                    "items": {"type": "string", "maxLength": 50},
                    "title": tr("Tags"),
                },
                "private": {"type": "boolean", "title": tr("Private")},
            },
        })
    }
}

impl TableObject for Media {
    fn handle(&self) -> Option<&Handle> {
        self.handle.as_ref()
    }
    fn handle_mut(&mut self) -> &mut Option<Handle> {
        &mut self.handle
    }
    fn change(&self) -> i64 {
        self.change
    }
    fn change_mut(&mut self) -> &mut i64 {
        &mut self.change
    }
}

impl PrivacyBase for Media {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl TagBase for Media {
    fn tag_list(&self) -> &Vec<Handle> {
        &self.tag_list
    }
    fn tag_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.tag_list
    }
}

impl CitationBase for Media {
    fn citation_list(&self) -> &Vec<Handle> {
        &self.citation_list
    }
    fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.citation_list
    }
    /// The attributes.
    fn get_citation_child_list(&self) -> Vec<&dyn CitationBase> {
        self.attribute_list
            .iter()
            .map(|a| a as &dyn CitationBase)
            .collect()
    }
    fn get_citation_child_list_mut(&mut self) -> Vec<&mut dyn CitationBase> {
        self.attribute_list
            .iter_mut()
            .map(|a| a as &mut dyn CitationBase)
            .collect()
    }
}

impl NoteBase for Media {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
    /// The attributes.
    fn get_note_child_list(&self) -> Vec<&dyn NoteBase> {
        self.attribute_list
            .iter()
            .map(|a| a as &dyn NoteBase)
            .collect()
    }
    fn get_note_child_list_mut(&mut self) -> Vec<&mut dyn NoteBase> {
        self.attribute_list
            .iter_mut()
            .map(|a| a as &mut dyn NoteBase)
            .collect()
    }
}

impl DateBase for Media {
    fn date(&self) -> &Date {
        &self.date
    }
    fn date_mut(&mut self) -> &mut Date {
        &mut self.date
    }
}

impl AttributeRootBase for Media {
    type Attr = Attribute;

    fn attribute_list(&self) -> &Vec<Attribute> {
        &self.attribute_list
    }
    fn attribute_list_mut(&mut self) -> &mut Vec<Attribute> {
        &mut self.attribute_list
    }
}

impl BasicPrimaryObject for Media {
    fn gramps_id(&self) -> Option<&String> {
        self.gramps_id.as_ref()
    }
    fn gramps_id_mut(&mut self) -> &mut Option<String> {
        &mut self.gramps_id
    }

    fn as_citation_base(&self) -> Option<&dyn CitationBase> {
        Some(self)
    }
    fn as_citation_base_mut(&mut self) -> Option<&mut dyn CitationBase> {
        Some(self)
    }
    fn as_note_base_mut(&mut self) -> Option<&mut dyn NoteBase> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::normpath;

    #[test]
    fn normpath_follows_posixpath() {
        assert_eq!(normpath(""), ".");
        assert_eq!(normpath("a/../b//c.png"), "b/c.png");
        assert_eq!(normpath("//a/./b/"), "//a/b");
        assert_eq!(normpath("///a/../.."), "/");
        assert_eq!(normpath("../a/.."), "..");
    }
}
