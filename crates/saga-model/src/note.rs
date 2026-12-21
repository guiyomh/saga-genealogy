//! Port of gramps/gen/lib/note.py

use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::baseobj::{BaseObject, FromState, Handle, HandleRef, StateError, read};
use crate::grampstype::GrampsType;
use crate::notetype::NoteType;
use crate::primaryobj::BasicPrimaryObject;
use crate::privacybase::PrivacyBase;
use crate::styledtext::StyledText;
use crate::styledtexttagtype::{StyleValue, StyledTextTagType};
use crate::tableobj::TableObject;
use crate::tagbase::TagBase;

/// `Note`: a text note, with formatting. A `BasicPrimaryObject`, not a `PrimaryObject`: it handles its references itself, through the links of its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub handle: Option<Handle>,
    pub change: i64,
    pub private: bool,
    pub tag_list: Vec<Handle>,
    pub gramps_id: Option<String>,
    pub text: StyledText,
    pub format: i64,
    pub r#type: NoteType,
}

impl Default for Note {
    fn default() -> Self {
        Self::new("")
    }
}

/// The parts of a `gramps://` link: `value[9:].split("/", 2)`. Gramps raises `ValueError` when there are fewer than three parts; Saga skips such a link. See `port/notes.md`, M2.
fn gramps_link(value: &str) -> Option<(&str, &str, &str)> {
    let rest = value.strip_prefix("gramps://")?;
    let mut parts = rest.splitn(3, '/');
    Some((parts.next()?, parts.next()?, parts.next()?))
}

/// The value of a link tag, when it is a text. Gramps calls `startswith` on it and raises `AttributeError` for another value; Saga skips the tag.
fn link_value(tag: &crate::styledtexttag::StyledTextTag) -> Option<&str> {
    if tag.name.value() != StyledTextTagType::LINK {
        return None;
    }
    match &tag.value {
        Some(StyleValue::Str(s)) => Some(s),
        _ => None,
    }
}

impl Note {
    /// `Note.FLOWED`.
    pub const FLOWED: i64 = 0;
    /// `Note.FORMATTED`.
    pub const FORMATTED: i64 = 1;

    /// `Note(text)`.
    pub fn new(text: &str) -> Self {
        Self {
            handle: None,
            change: 0,
            private: false,
            tag_list: Vec::new(),
            gramps_id: None,
            text: StyledText::new(text, Vec::new()),
            format: Self::FLOWED,
            r#type: NoteType::new(),
        }
    }

    /// `merge`: privacy and tags; the rest of `acquisition` is lost.
    pub fn merge(&mut self, acquisition: &Note) {
        self.merge_privacy(acquisition);
        self.merge_tag_list(acquisition);
    }

    /// `set`: the clear text, without formatting.
    pub fn set(&mut self, text: &str) {
        self.text = StyledText::new(text, Vec::new());
    }

    /// `get`: the clear text.
    pub fn get(&self) -> String {
        self.text.string.clone()
    }

    pub fn set_styledtext(&mut self, text: StyledText) {
        self.text = text;
    }

    pub fn get_styledtext(&self) -> &StyledText {
        &self.text
    }

    /// `append` of a `StyledText`; its tags are shifted in place, as `StyledText.__add__` does.
    pub fn append(&mut self, text: &mut StyledText) {
        self.text = self.text.add(text);
    }

    /// `append` of a plain string.
    pub fn append_str(&mut self, text: &str) {
        self.text = self.text.add_str(text);
    }

    pub fn set_format(&mut self, note_format: i64) {
        self.format = note_format;
    }

    pub fn get_format(&self) -> i64 {
        self.format
    }

    /// `set_type`: Gramps calls `self.type.set(the_type)`; the caller builds the value with one of the `GrampsType` constructors.
    pub fn set_type(&mut self, the_type: NoteType) {
        self.r#type = the_type;
    }

    pub fn get_type(&self) -> &NoteType {
        &self.r#type
    }

    /// `get_links`: (domain, type, property, value) of each link of the text: `("gramps", "Person", "handle", "…")` or `("external", "www", "url", "…")`.
    pub fn get_links(&self) -> Vec<(String, String, String, String)> {
        let mut retval = Vec::new();
        for tag in self.text.get_tags() {
            let Some(value) = link_value(tag) else {
                continue;
            };
            if value.starts_with("gramps://") {
                if let Some((object_class, prop, value)) = gramps_link(value) {
                    retval.push((
                        "gramps".to_owned(),
                        object_class.to_owned(),
                        prop.to_owned(),
                        value.to_owned(),
                    ));
                }
            } else {
                retval.push((
                    "external".to_owned(),
                    "www".to_owned(),
                    "url".to_owned(),
                    value.to_owned(),
                ));
            }
        }
        retval
    }
}

impl BaseObject for Note {
    fn class_name(&self) -> &'static str {
        "Note"
    }

    fn serialize(&self) -> Value {
        let (type_value, type_string) = GrampsType::serialize(&self.r#type);
        json!([
            self.handle,
            self.gramps_id,
            self.text.serialize(),
            self.format,
            [type_value, type_string],
            self.change,
            self.tag_list,
            self.private,
        ])
    }

    /// The instance dictionary in `__init__` order (`TableObject`, `PrivacyBase`, `TagBase`, then `Note`), followed by `_class`.
    fn get_object_state(&self) -> Value {
        json!({
            "handle": self.handle,
            "change": self.change,
            "private": self.private,
            "tag_list": self.tag_list,
            "gramps_id": self.gramps_id,
            "text": self.text.get_object_state(),
            "format": self.format,
            "type": GrampsType::get_object_state(&self.r#type),
            "_class": "Note",
        })
    }

    /// The clear text and the Gramps ID; a missing ID (Gramps `None`) is "".
    fn get_text_data_list(&self) -> Vec<String> {
        vec![
            self.text.string.clone(),
            self.gramps_id.clone().unwrap_or_default(),
        ]
    }

    /// The `gramps://…/handle/…` links of the text, then the tags.
    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut reflist: Vec<HandleRef> = self
            .get_links()
            .into_iter()
            .filter(|(dom, _, prop, _)| dom == "gramps" && prop == "handle")
            .map(|(_, obj, _, hndl)| (obj, hndl))
            .collect();
        reflist.extend(self.get_referenced_tag_handles());
        reflist
    }
}

impl FromState for Note {
    const CLASS_NAME: &'static str = "Note";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 8, "Note")?;
        let mut text = StyledText::default();
        text.unserialize(&items[2])?;
        let type_items = read::tuple(&items[4], 2, "NoteType")?;
        let type_value = read::int(&type_items[0], "NoteType value")?;
        let type_value = i32::try_from(type_value)
            .map_err(|_| StateError(format!("NoteType value out of range: {type_value}")))?;
        let type_string = read::string(&type_items[1], "NoteType string")?;
        self.handle = read::opt_string(&items[0], "Note handle")?;
        self.gramps_id = read::opt_string(&items[1], "Note gramps_id")?;
        self.text = text;
        self.format = read::int(&items[3], "Note format")?;
        self.r#type = NoteType::unserialize((type_value, &type_string));
        self.change = read::int(&items[5], "Note change")?;
        self.tag_list = read::handles(&items[6], "Note tag_list")?;
        self.private = read::bool(&items[7], "Note private")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        if let Some(v) = state.get("handle") {
            self.handle = read::opt_string(v, "Note handle")?;
        }
        if let Some(v) = state.get("change") {
            self.change = read::int(v, "Note change")?;
        }
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "Note private")?;
        }
        if let Some(v) = state.get("tag_list") {
            self.tag_list = read::handles(v, "Note tag_list")?;
        }
        if let Some(v) = state.get("gramps_id") {
            self.gramps_id = read::opt_string(v, "Note gramps_id")?;
        }
        if let Some(v) = state.get("text") {
            let mut text = StyledText::default();
            text.set_object_state(v)?;
            self.text = text;
        }
        if let Some(v) = state.get("format") {
            self.format = read::int(v, "Note format")?;
        }
        if let Some(v) = state.get("type") {
            self.r#type = NoteType::from_object_state(v)
                .ok_or_else(|| StateError(format!("Note type: NoteType expected, got {v}")))?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let tr = glocale();
        json!({
            "type": "object",
            "title": tr.gettext("Note", ""),
            "properties": {
                "_class": {"enum": ["Note"]},
                "handle": {
                    "type": "string",
                    "maxLength": 50,
                    "title": tr.gettext("Handle", ""),
                },
                "gramps_id": {"type": "string", "title": tr.gettext("Gramps ID", "")},
                "text": StyledText::get_schema(),
                "format": {"type": "integer", "title": tr.gettext("Format", "")},
                "type": NoteType::get_schema(),
                "change": {"type": "integer", "title": tr.gettext("Last changed", "")},
                "tag_list": {
                    "type": "array",
                    "items": {"type": "string", "maxLength": 50},
                    "title": tr.gettext("Tags", ""),
                },
                "private": {"type": "boolean", "title": tr.gettext("Private", "")},
            },
        })
    }
}

impl TableObject for Note {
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

impl PrivacyBase for Note {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl TagBase for Note {
    fn tag_list(&self) -> &Vec<Handle> {
        &self.tag_list
    }
    fn tag_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.tag_list
    }
}

impl BasicPrimaryObject for Note {
    fn gramps_id(&self) -> Option<&String> {
        self.gramps_id.as_ref()
    }
    fn gramps_id_mut(&mut self) -> &mut Option<String> {
        &mut self.gramps_id
    }

    fn is_primary_object(&self) -> bool {
        false
    }

    /// Whether a `gramps://<classname>/handle/<handle>` link is in the text.
    fn has_handle_reference(&self, classname: &str, handle: &str) -> bool {
        self.get_links().iter().any(|(dom, obj, prop, hndl)| {
            dom == "gramps" && prop == "handle" && obj == classname && hndl == handle
        })
    }

    /// Drops the link tags to the given objects; the text stays.
    fn remove_handle_references(&mut self, classname: &str, handle_list: &[Handle]) {
        let tags = std::mem::take(&mut self.text.tags);
        let kept = tags
            .into_iter()
            .filter(|tag| {
                let Some((obj, prop, value)) = link_value(tag).and_then(gramps_link) else {
                    return true;
                };
                !(obj == classname && prop == "handle" && handle_list.iter().any(|h| h == value))
            })
            .collect();
        self.text.set_tags(kept);
    }

    /// Kept from Gramps: the old handle is replaced everywhere in the link (`str.replace`), not only in its handle part.
    fn replace_handle_reference(&mut self, classname: &str, old_handle: &str, new_handle: &str) {
        for tag in &mut self.text.tags {
            let matches =
                link_value(tag)
                    .and_then(gramps_link)
                    .is_some_and(|(obj, prop, value)| {
                        obj == classname && prop == "handle" && value == old_handle
                    });
            if matches {
                if let Some(StyleValue::Str(value)) = &mut tag.value {
                    *value = value.replace(old_handle, new_handle);
                }
            }
        }
    }
}
