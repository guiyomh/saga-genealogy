//! Port of gramps/gen/lib/repo.py

use saga_i18n::glocale;
use serde_json::{Map, Value, json};

use crate::address::Address;
use crate::addressbase::AddressBase;
use crate::baseobj::{BaseObject, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::{CitationBase, IndirectCitationBase};
use crate::locationbase::state_map;
use crate::notebase::NoteBase;
use crate::place::{handle_list_schema, list_from_state, list_state};
use crate::primaryobj::BasicPrimaryObject;
use crate::privacybase::PrivacyBase;
use crate::repotype::RepositoryType;
use crate::sagatype::SagaType;
use crate::tableobj::TableObject;
use crate::tagbase::TagBase;
use crate::url::{Url, read_type, read_type_state};
use crate::urlbase::UrlBase;

/// `Repository`: a place where collections of sources are kept, with its addresses and web addresses.
///
/// The fields are in the order Gramps `__init__` sets them (`PrimaryObject`, `NoteBase`, `AddressBase`, `UrlBase`, then `Repository`), which is the key order of its state. A repository has citations only through its addresses (`IndirectCitationBase`), so it is not a `CitationBase` for `has_handle_reference` and the other handle methods of `PrimaryObject`, as in Gramps.
#[derive(Debug, Clone, PartialEq)]
pub struct Repository {
    pub handle: Option<Handle>,
    pub change: i64,
    pub private: bool,
    pub tag_list: Vec<Handle>,
    pub saga_id: Option<String>,
    pub note_list: Vec<Handle>,
    pub address_list: Vec<Address>,
    pub urls: Vec<Url>,
    pub r#type: RepositoryType,
    pub name: String,
}

impl Default for Repository {
    fn default() -> Self {
        Self::new()
    }
}

impl Repository {
    /// `Repository()`.
    pub fn new() -> Self {
        Self {
            handle: None,
            change: 0,
            private: false,
            tag_list: Vec::new(),
            saga_id: None,
            note_list: Vec::new(),
            address_list: Vec::new(),
            urls: Vec::new(),
            r#type: RepositoryType::new(),
            name: String::new(),
        }
    }

    /// `merge`: privacy, addresses, urls, notes and tags; the type and the name of `acquisition` are lost.
    pub fn merge(&mut self, acquisition: &Repository) {
        self.merge_privacy(acquisition);
        self.merge_address_list(acquisition);
        self.merge_url_list(acquisition);
        self.merge_note_list(acquisition);
        self.merge_tag_list(acquisition);
    }

    /// `set_type`: Gramps calls `self.type.set(the_type)`; the caller builds the value with one of the `SagaType` constructors.
    pub fn set_type(&mut self, the_type: RepositoryType) {
        self.r#type = the_type;
    }

    pub fn get_type(&self) -> &RepositoryType {
        &self.r#type
    }

    pub fn set_name(&mut self, name: String) {
        self.name = name;
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }
}

impl BaseObject for Repository {
    fn class_name(&self) -> &'static str {
        "Repository"
    }

    fn serialize(&self) -> Value {
        let (type_value, type_string) = SagaType::serialize(&self.r#type);
        json!([
            self.handle,
            self.saga_id,
            [type_value, type_string],
            self.name,
            self.note_list,
            self.serialize_addresses(),
            self.serialize_urls(),
            self.change,
            self.tag_list,
            self.private,
        ])
    }

    /// The instance dictionary in `__init__` order, followed by `_class`.
    fn get_object_state(&self) -> Value {
        let mut state = Map::new();
        state.insert("handle".to_owned(), json!(self.handle));
        state.insert("change".to_owned(), json!(self.change));
        state.insert("private".to_owned(), json!(self.private));
        state.insert("tag_list".to_owned(), json!(self.tag_list));
        state.insert("saga_id".to_owned(), json!(self.saga_id));
        state.insert("note_list".to_owned(), json!(self.note_list));
        state.insert("address_list".to_owned(), list_state(&self.address_list));
        state.insert("urls".to_owned(), list_state(&self.urls));
        state.insert("type".to_owned(), SagaType::get_object_state(&self.r#type));
        state.insert("name".to_owned(), json!(self.name));
        state.insert("_class".to_owned(), json!("Repository"));
        Value::Object(state)
    }

    /// The name, the type as text (translated, Gramps `str`) and the Gramps ID; a missing ID (Gramps `None`) is "".
    fn get_text_data_list(&self) -> Vec<String> {
        vec![
            self.name.clone(),
            self.r#type.string(),
            self.saga_id.clone().unwrap_or_default(),
        ]
    }

    /// The addresses, then the urls.
    fn get_text_data_child_list(&self) -> Vec<&dyn BaseObject> {
        let mut ret: Vec<&dyn BaseObject> = Vec::new();
        ret.extend(self.address_list.iter().map(|o| o as &dyn BaseObject));
        ret.extend(self.urls.iter().map(|o| o as &dyn BaseObject));
        ret
    }

    /// Notes, then tags.
    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_tag_handles());
        ret
    }

    /// The addresses (`get_citation_child_list`).
    fn get_handle_referents(&self) -> Vec<&dyn BaseObject> {
        self.address_list
            .iter()
            .map(|o| o as &dyn BaseObject)
            .collect()
    }
}

impl FromState for Repository {
    const CLASS_NAME: &'static str = "Repository";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 10, "Repository")?;
        self.handle = read::opt_string(&items[0], "Repository handle")?;
        self.saga_id = read::opt_string(&items[1], "Repository saga_id")?;
        self.r#type = read_type(&items[2], "Repository type")?;
        self.name = read::string(&items[3], "Repository name")?;
        self.note_list = read::handles(&items[4], "Repository note_list")?;
        self.unserialize_addresses(&items[5])?;
        self.unserialize_urls(&items[6])?;
        self.change = read::int(&items[7], "Repository change")?;
        self.tag_list = read::handles(&items[8], "Repository tag_list")?;
        self.private = read::bool(&items[9], "Repository private")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state_map(state, "Repository")?;
        if let Some(v) = state.get("handle") {
            self.handle = read::opt_string(v, "Repository handle")?;
        }
        if let Some(v) = state.get("change") {
            self.change = read::int(v, "Repository change")?;
        }
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "Repository private")?;
        }
        if let Some(v) = state.get("tag_list") {
            self.tag_list = read::handles(v, "Repository tag_list")?;
        }
        if let Some(v) = state.get("saga_id") {
            self.saga_id = read::opt_string(v, "Repository saga_id")?;
        }
        if let Some(v) = state.get("note_list") {
            self.note_list = read::handles(v, "Repository note_list")?;
        }
        if let Some(v) = state.get("address_list") {
            self.address_list = list_from_state(v, "Repository address_list")?;
        }
        if let Some(v) = state.get("urls") {
            self.urls = list_from_state(v, "Repository urls")?;
        }
        if let Some(v) = state.get("type") {
            self.r#type = read_type_state(v, "Repository type")?;
        }
        if let Some(v) = state.get("name") {
            self.name = read::string(v, "Repository name")?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Repository"),
            "properties": {
                "_class": {"enum": ["Repository"]},
                "handle": {
                    "type": "string",
                    "maxLength": 50,
                    "title": tr("Handle"),
                },
                "saga_id": {"type": "string", "title": tr("Gramps ID")},
                "type": RepositoryType::get_schema(),
                "name": {"type": "string", "title": tr("Name")},
                "note_list": handle_list_schema(&tr("Notes")),
                "address_list": {
                    "type": "array",
                    "items": Address::get_schema(),
                    "title": tr("Addresses"),
                },
                "urls": {
                    "type": "array",
                    "items": Url::get_schema(),
                    "title": tr("URLs"),
                },
                "change": {"type": "integer", "title": tr("Last changed")},
                "tag_list": handle_list_schema(&tr("Tags")),
                "private": {"type": "boolean", "title": tr("Private")},
            },
        })
    }
}

impl TableObject for Repository {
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

impl PrivacyBase for Repository {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl TagBase for Repository {
    fn tag_list(&self) -> &Vec<Handle> {
        &self.tag_list
    }
    fn tag_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.tag_list
    }
}

impl NoteBase for Repository {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
    /// The addresses.
    fn get_note_child_list(&self) -> Vec<&dyn NoteBase> {
        self.address_list
            .iter()
            .map(|a| a as &dyn NoteBase)
            .collect()
    }
    fn get_note_child_list_mut(&mut self) -> Vec<&mut dyn NoteBase> {
        self.address_list
            .iter_mut()
            .map(|a| a as &mut dyn NoteBase)
            .collect()
    }
}

impl AddressBase for Repository {
    fn address_list(&self) -> &Vec<Address> {
        &self.address_list
    }
    fn address_list_mut(&mut self) -> &mut Vec<Address> {
        &mut self.address_list
    }
}

impl UrlBase for Repository {
    fn urls(&self) -> &Vec<Url> {
        &self.urls
    }
    fn urls_mut(&mut self) -> &mut Vec<Url> {
        &mut self.urls
    }
}

impl IndirectCitationBase for Repository {
    /// The addresses.
    fn get_citation_child_list(&self) -> Vec<&dyn CitationBase> {
        self.address_list
            .iter()
            .map(|a| a as &dyn CitationBase)
            .collect()
    }
    fn get_citation_child_list_mut(&mut self) -> Vec<&mut dyn CitationBase> {
        self.address_list
            .iter_mut()
            .map(|a| a as &mut dyn CitationBase)
            .collect()
    }
}

impl BasicPrimaryObject for Repository {
    fn saga_id(&self) -> Option<&String> {
        self.saga_id.as_ref()
    }
    fn saga_id_mut(&mut self) -> &mut Option<String> {
        &mut self.saga_id
    }

    fn as_note_base_mut(&mut self) -> Option<&mut dyn NoteBase> {
        Some(self)
    }

    /// The citations of the addresses, which Gramps leaves.
    fn remove_handle_references_other(&mut self, classname: &str, handle_list: &[Handle]) {
        if classname == "Citation" {
            self.remove_citation_references(handle_list);
        }
    }
}
