//! Port of gramps/gen/lib/src.py

use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::attrbase::AttributeRootBase;
use crate::baseobj::{BaseObject, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::{CitationBase, IndirectCitationBase};
use crate::locationbase::state_map;
use crate::mediabase::MediaBase;
use crate::mediaref::MediaRef;
use crate::notebase::NoteBase;
use crate::primaryobj::BasicPrimaryObject;
use crate::privacybase::PrivacyBase;
use crate::reflist;
use crate::reporef::RepoRef;
use crate::srcattribute::SrcAttribute;
use crate::tableobj::TableObject;
use crate::tagbase::TagBase;

/// `Source`: a record of a source of information. Its fields are in the order of the Gramps instance dictionary (`PrimaryObject`, `MediaBase`, `NoteBase`, `SrcAttributeBase`, then `Source`), which `get_object_state` follows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Source {
    pub handle: Option<Handle>,
    pub change: i64,
    pub private: bool,
    pub tag_list: Vec<Handle>,
    pub saga_id: Option<String>,
    pub media_list: Vec<MediaRef>,
    pub note_list: Vec<Handle>,
    pub attribute_list: Vec<SrcAttribute>,
    pub title: String,
    pub author: String,
    pub pubinfo: String,
    pub abbrev: String,
    pub reporef_list: Vec<RepoRef>,
}

impl Source {
    pub fn new() -> Self {
        Self::default()
    }

    /// `merge`: privacy, notes, media, tags, attributes and repository references; the rest of `acquisition` is lost.
    pub fn merge(&mut self, acquisition: &Source) {
        self.merge_privacy(acquisition);
        self.merge_note_list(acquisition);
        self.merge_media_list(acquisition);
        self.merge_tag_list(acquisition);
        self.merge_attribute_list(acquisition);
        self.merge_reporef_list(acquisition);
    }

    pub fn set_title(&mut self, title: String) {
        self.title = title;
    }

    pub fn get_title(&self) -> &String {
        &self.title
    }

    pub fn set_author(&mut self, author: String) {
        self.author = author;
    }

    pub fn get_author(&self) -> &String {
        &self.author
    }

    pub fn set_publication_info(&mut self, text: String) {
        self.pubinfo = text;
    }

    pub fn get_publication_info(&self) -> &String {
        &self.pubinfo
    }

    pub fn set_abbreviation(&mut self, abbrev: String) {
        self.abbrev = abbrev;
    }

    pub fn get_abbreviation(&self) -> &String {
        &self.abbrev
    }

    pub fn add_repo_reference(&mut self, repo_ref: RepoRef) {
        self.reporef_list.push(repo_ref);
    }

    pub fn get_reporef_list(&self) -> &Vec<RepoRef> {
        &self.reporef_list
    }

    pub fn set_reporef_list(&mut self, reporef_list: Vec<RepoRef>) {
        self.reporef_list = reporef_list;
    }

    /// `_merge_reporef_list`.
    pub fn merge_reporef_list(&mut self, acquisition: &Source) {
        reflist::merge_list(&mut self.reporef_list, &acquisition.reporef_list);
    }

    /// `has_repo_reference`.
    pub fn has_repo_reference(&self, repo_handle: &str) -> bool {
        self.reporef_list
            .iter()
            .any(|r| r.r#ref.as_deref() == Some(repo_handle))
    }

    /// `remove_repo_references`: drop the references to any of the handles.
    pub fn remove_repo_references(&mut self, repo_handle_list: &[Handle]) {
        self.reporef_list.retain(|r| {
            !r.r#ref
                .as_ref()
                .is_some_and(|h| repo_handle_list.contains(h))
        });
    }

    /// `replace_repo_references`: point the references to `old_handle` at `new_handle`, merging those that become equivalent to a reference already pointing there.
    pub fn replace_repo_references(&mut self, old_handle: &str, new_handle: &str) {
        reflist::replace_references(&mut self.reporef_list, old_handle, new_handle);
    }
}

impl BaseObject for Source {
    fn class_name(&self) -> &'static str {
        Self::CLASS_NAME
    }

    fn serialize(&self) -> Value {
        json!([
            self.handle,
            self.saga_id,
            self.title,
            self.author,
            self.pubinfo,
            self.note_list,
            self.serialize_media_list(),
            self.abbrev,
            self.change,
            self.serialize_attribute_list(),
            self.reporef_list
                .iter()
                .map(BaseObject::serialize)
                .collect::<Vec<_>>(),
            self.tag_list,
            self.private,
        ])
    }

    fn get_object_state(&self) -> Value {
        json!({
            "handle": self.handle,
            "change": self.change,
            "private": self.private,
            "tag_list": self.tag_list,
            "saga_id": self.saga_id,
            "media_list": self.media_list_state(),
            "note_list": self.note_list,
            "attribute_list": self.attribute_list_state(),
            "title": self.title,
            "author": self.author,
            "pubinfo": self.pubinfo,
            "abbrev": self.abbrev,
            "reporef_list": self.reporef_list.iter().map(BaseObject::get_object_state).collect::<Vec<_>>(),
            "_class": Self::CLASS_NAME,
        })
    }

    /// The title, author, publication information, abbreviation and Gramps ID; a missing ID (Gramps `None`) is "".
    fn get_text_data_list(&self) -> Vec<String> {
        vec![
            self.title.clone(),
            self.author.clone(),
            self.pubinfo.clone(),
            self.abbrev.clone(),
            self.saga_id.clone().unwrap_or_default(),
        ]
    }

    fn get_text_data_child_list(&self) -> Vec<&dyn BaseObject> {
        let mut list: Vec<&dyn BaseObject> = Vec::new();
        list.extend(self.media_list.iter().map(|m| m as &dyn BaseObject));
        list.extend(self.reporef_list.iter().map(|r| r as &dyn BaseObject));
        list.extend(self.attribute_list.iter().map(|a| a as &dyn BaseObject));
        list
    }

    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_tag_handles());
        ret
    }

    /// The citation children (the media references), then the repository references.
    fn get_handle_referents(&self) -> Vec<&dyn BaseObject> {
        let mut list: Vec<&dyn BaseObject> = Vec::new();
        list.extend(self.media_list.iter().map(|m| m as &dyn BaseObject));
        list.extend(self.reporef_list.iter().map(|r| r as &dyn BaseObject));
        list
    }
}

impl FromState for Source {
    const CLASS_NAME: &'static str = "Source";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 13, Self::CLASS_NAME)?;
        self.handle = read::opt_string(&items[0], "handle")?;
        self.saga_id = read::opt_string(&items[1], "saga_id")?;
        self.title = read::string(&items[2], "title")?;
        self.author = read::string(&items[3], "author")?;
        self.pubinfo = read::string(&items[4], "pubinfo")?;
        self.abbrev = read::string(&items[7], "abbrev")?;
        self.change = read::int(&items[8], "change")?;
        self.private = read::bool(&items[12], "private")?;
        self.note_list = read::handles(&items[5], "note_list")?;
        self.unserialize_media_list(&items[6])?;
        self.tag_list = read::handles(&items[11], "tag_list")?;
        self.unserialize_attribute_list(&items[9])?;
        let mut reporef_list = Vec::new();
        for item in read::array(&items[10], "reporef_list")? {
            let mut repo_ref = RepoRef::default();
            repo_ref.unserialize(item)?;
            reporef_list.push(repo_ref);
        }
        self.reporef_list = reporef_list;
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
        if let Some(v) = state.get("saga_id") {
            self.saga_id = read::opt_string(v, "saga_id")?;
        }
        if let Some(v) = state.get("media_list") {
            self.media_list_from_state(v)?;
        }
        if let Some(v) = state.get("note_list") {
            self.note_list = read::handles(v, "note_list")?;
        }
        if let Some(v) = state.get("attribute_list") {
            self.attribute_list_from_state(v)?;
        }
        if let Some(v) = state.get("title") {
            self.title = read::string(v, "title")?;
        }
        if let Some(v) = state.get("author") {
            self.author = read::string(v, "author")?;
        }
        if let Some(v) = state.get("pubinfo") {
            self.pubinfo = read::string(v, "pubinfo")?;
        }
        if let Some(v) = state.get("abbrev") {
            self.abbrev = read::string(v, "abbrev")?;
        }
        if let Some(v) = state.get("reporef_list") {
            let mut reporef_list = Vec::new();
            for item in read::array(v, "reporef_list")? {
                let mut repo_ref = RepoRef::default();
                repo_ref.set_object_state(item)?;
                reporef_list.push(repo_ref);
            }
            self.reporef_list = reporef_list;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Source"),
            "properties": {
                "_class": {"enum": [Self::CLASS_NAME]},
                "handle": {
                    "type": "string",
                    "maxLength": 50,
                    "title": tr("Handle"),
                },
                "saga_id": {"type": "string", "title": tr("Gramps ID")},
                "title": {"type": "string", "title": tr("Title")},
                "author": {"type": "string", "title": tr("Author")},
                "pubinfo": {"type": "string", "title": tr("Publication info")},
                "note_list": {
                    "type": "array",
                    "items": {"type": "string", "maxLength": 50},
                    "title": tr("Notes"),
                },
                "media_list": {
                    "type": "array",
                    "items": MediaRef::get_schema(),
                    "title": tr("Media"),
                },
                "abbrev": {"type": "string", "title": tr("Abbreviation")},
                "change": {"type": "integer", "title": tr("Last changed")},
                "attribute_list": {
                    "type": "array",
                    "items": SrcAttribute::get_schema(),
                    "title": tr("Source Attributes"),
                },
                "reporef_list": {
                    "type": "array",
                    "items": RepoRef::get_schema(),
                    "title": tr("Repositories"),
                },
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

impl TableObject for Source {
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

impl PrivacyBase for Source {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl TagBase for Source {
    fn tag_list(&self) -> &Vec<Handle> {
        &self.tag_list
    }
    fn tag_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.tag_list
    }
}

impl MediaBase for Source {
    fn media_list(&self) -> &Vec<MediaRef> {
        &self.media_list
    }
    fn media_list_mut(&mut self) -> &mut Vec<MediaRef> {
        &mut self.media_list
    }
}

impl NoteBase for Source {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
    /// The media references, then the repository references.
    fn get_note_child_list(&self) -> Vec<&dyn NoteBase> {
        let mut list: Vec<&dyn NoteBase> = Vec::new();
        list.extend(self.media_list.iter().map(|m| m as &dyn NoteBase));
        list.extend(self.reporef_list.iter().map(|r| r as &dyn NoteBase));
        list
    }
    fn get_note_child_list_mut(&mut self) -> Vec<&mut dyn NoteBase> {
        let mut list: Vec<&mut dyn NoteBase> = Vec::new();
        list.extend(self.media_list.iter_mut().map(|m| m as &mut dyn NoteBase));
        list.extend(self.reporef_list.iter_mut().map(|r| r as &mut dyn NoteBase));
        list
    }
}

impl AttributeRootBase for Source {
    type Attr = SrcAttribute;

    fn attribute_list(&self) -> &Vec<SrcAttribute> {
        &self.attribute_list
    }
    fn attribute_list_mut(&mut self) -> &mut Vec<SrcAttribute> {
        &mut self.attribute_list
    }
}

impl IndirectCitationBase for Source {
    /// The media references.
    fn get_citation_child_list(&self) -> Vec<&dyn CitationBase> {
        self.media_list
            .iter()
            .map(|m| m as &dyn CitationBase)
            .collect()
    }
    fn get_citation_child_list_mut(&mut self) -> Vec<&mut dyn CitationBase> {
        self.media_list
            .iter_mut()
            .map(|m| m as &mut dyn CitationBase)
            .collect()
    }
}

impl BasicPrimaryObject for Source {
    fn saga_id(&self) -> Option<&String> {
        self.saga_id.as_ref()
    }
    fn saga_id_mut(&mut self) -> &mut Option<String> {
        &mut self.saga_id
    }

    fn as_media_base(&self) -> Option<&dyn MediaBase> {
        Some(self)
    }
    fn as_media_base_mut(&mut self) -> Option<&mut dyn MediaBase> {
        Some(self)
    }
    fn as_note_base_mut(&mut self) -> Option<&mut dyn NoteBase> {
        Some(self)
    }

    /// `_has_handle_reference`: the repositories.
    fn has_handle_reference_other(&self, classname: &str, handle: &str) -> bool {
        classname == "Repository" && self.has_repo_reference(handle)
    }

    /// `_remove_handle_references`: the repositories, and the citations of the images, which Gramps leaves.
    fn remove_handle_references_other(&mut self, classname: &str, handle_list: &[Handle]) {
        match classname {
            "Repository" => self.remove_repo_references(handle_list),
            "Citation" => self.remove_citation_references(handle_list),
            _ => {}
        }
    }

    /// `_replace_handle_reference`: the repositories, without merging (unlike `replace_repo_references`).
    ///
    /// Gramps loops `while old_handle in handle_list`, blanking each replaced entry to ""; with an empty `old_handle` it never ends. Saga replaces each reference to `old_handle` once; see `port/notes.md`, M2.
    fn replace_handle_reference_other(
        &mut self,
        classname: &str,
        old_handle: &str,
        new_handle: &str,
    ) {
        if classname == "Repository" {
            for repo_ref in &mut self.reporef_list {
                if repo_ref.r#ref.as_deref() == Some(old_handle) {
                    repo_ref.r#ref = Some(new_handle.to_owned());
                }
            }
        }
    }
}
