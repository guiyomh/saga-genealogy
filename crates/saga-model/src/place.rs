//! Port of gramps/gen/lib/place.py

use saga_i18n::glocale;
use serde_json::{Map, Value, json};

use crate::baseobj::{BaseObject, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::CitationBase;
use crate::grampstype::GrampsType;
use crate::location::Location;
use crate::locationbase::state_map;
use crate::mediabase::MediaBase;
use crate::mediaref::MediaRef;
use crate::notebase::NoteBase;
use crate::placename::PlaceName;
use crate::placeref::PlaceRef;
use crate::placetype::PlaceType;
use crate::primaryobj::BasicPrimaryObject;
use crate::privacybase::PrivacyBase;
use crate::secondaryobj::SecondaryObject;
use crate::tableobj::TableObject;
use crate::tagbase::TagBase;
use crate::url::{Url, read_type, read_type_state};
use crate::urlbase::UrlBase;

/// `Place`: a place, with its names, its type, its coordinates, the places that enclose it, and its alternate locations, media and web addresses.
///
/// The fields are in the order Gramps `__init__` sets them (`PrimaryObject`, `CitationBase`, `NoteBase`, `MediaBase`, `UrlBase`, then `Place`), which is the key order of its state. The copy constructor `Place(source)` is `Clone`.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub handle: Option<Handle>,
    pub change: i64,
    pub private: bool,
    pub tag_list: Vec<Handle>,
    pub gramps_id: Option<String>,
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
    pub media_list: Vec<MediaRef>,
    pub urls: Vec<Url>,
    pub long: String,
    pub lat: String,
    pub title: String,
    pub name: PlaceName,
    pub alt_names: Vec<PlaceName>,
    pub placeref_list: Vec<PlaceRef>,
    pub place_type: PlaceType,
    pub code: String,
    pub alt_loc: Vec<Location>,
}

impl Default for Place {
    fn default() -> Self {
        Self::new()
    }
}

/// The objects of a serialized list.
pub(crate) fn unserialize_list<T: FromState>(
    value: &Value,
    what: &str,
) -> Result<Vec<T>, StateError> {
    read::array(value, what)?
        .iter()
        .map(|item| {
            let mut obj = T::default();
            obj.unserialize(item)?;
            Ok(obj)
        })
        .collect()
}

/// The objects of a list of states.
pub(crate) fn list_from_state<T: FromState>(
    value: &Value,
    what: &str,
) -> Result<Vec<T>, StateError> {
    read::array(value, what)?
        .iter()
        .map(|item| {
            let mut obj = T::default();
            obj.set_object_state(item)?;
            Ok(obj)
        })
        .collect()
}

/// The states of a list of objects, as `object_to_dict` writes them.
pub(crate) fn list_state<T: BaseObject>(list: &[T]) -> Value {
    Value::Array(list.iter().map(BaseObject::get_object_state).collect())
}

/// The serialized objects of a list.
pub(crate) fn serialize_list<T: BaseObject>(list: &[T]) -> Value {
    Value::Array(list.iter().map(BaseObject::serialize).collect())
}

/// The schema of a list of handles, as Gramps writes `citation_list`, `note_list` and `tag_list`.
pub(crate) fn handle_list_schema(title: &str) -> Value {
    json!({
        "type": "array",
        "items": {"type": "string", "maxLength": 50},
        "title": title,
    })
}

impl Place {
    /// `Place()`.
    pub fn new() -> Self {
        Self {
            handle: None,
            change: 0,
            private: false,
            tag_list: Vec::new(),
            gramps_id: None,
            citation_list: Vec::new(),
            note_list: Vec::new(),
            media_list: Vec::new(),
            urls: Vec::new(),
            long: String::new(),
            lat: String::new(),
            title: String::new(),
            name: PlaceName::new(),
            alt_names: Vec::new(),
            placeref_list: Vec::new(),
            place_type: PlaceType::new(),
            code: String::new(),
            alt_loc: Vec::new(),
        }
    }

    /// `merge`: privacy, alternate locations, names, media, urls, notes, citations, tags and enclosing places, in the Gramps order.
    pub fn merge(&mut self, acquisition: &Place) {
        self.merge_privacy(acquisition);
        self.merge_locations(acquisition);
        self.merge_alt_names(acquisition);
        self.merge_media_list(acquisition);
        self.merge_url_list(acquisition);
        self.merge_note_list(acquisition);
        self.merge_citation_list(acquisition);
        self.merge_tag_list(acquisition);
        self.merge_placeref_list(acquisition);
    }

    pub fn set_title(&mut self, title: String) {
        self.title = title;
    }

    pub fn get_title(&self) -> &str {
        &self.title
    }

    /// `set_name`. Gramps raises `ValueError` for anything but a `PlaceName`, which the type rules out.
    pub fn set_name(&mut self, name: PlaceName) {
        self.name = name;
    }

    pub fn get_name(&self) -> &PlaceName {
        &self.name
    }

    /// `get_all_names`: the name, then the alternative names.
    pub fn get_all_names(&self) -> Vec<&PlaceName> {
        std::iter::once(&self.name).chain(&self.alt_names).collect()
    }

    pub fn set_longitude(&mut self, longitude: String) {
        self.long = longitude;
    }

    pub fn get_longitude(&self) -> &str {
        &self.long
    }

    pub fn set_latitude(&mut self, latitude: String) {
        self.lat = latitude;
    }

    pub fn get_latitude(&self) -> &str {
        &self.lat
    }

    /// `set_type`: Gramps calls `self.place_type.set(place_type)`; the caller builds the value with one of the `GrampsType` constructors.
    pub fn set_type(&mut self, place_type: PlaceType) {
        self.place_type = place_type;
    }

    pub fn get_type(&self) -> &PlaceType {
        &self.place_type
    }

    pub fn set_code(&mut self, code: String) {
        self.code = code;
    }

    pub fn get_code(&self) -> &str {
        &self.code
    }

    pub fn add_placeref(&mut self, placeref: PlaceRef) {
        self.placeref_list.push(placeref);
    }

    pub fn get_placeref_list(&self) -> &Vec<PlaceRef> {
        &self.placeref_list
    }

    pub fn set_placeref_list(&mut self, placeref_list: Vec<PlaceRef>) {
        self.placeref_list = placeref_list;
    }

    /// `_merge_placeref_list`: each reference of the acquisition is appended unless one the list had before the merge is identical (`is_equal`).
    fn merge_placeref_list(&mut self, acquisition: &Place) {
        let original = self.placeref_list.len();
        for addendum in &acquisition.placeref_list {
            if !self.placeref_list[..original]
                .iter()
                .any(|placeref| placeref.is_equal(addendum))
            {
                self.placeref_list.push(addendum.clone());
            }
        }
    }

    pub fn get_alternative_names(&self) -> &Vec<PlaceName> {
        &self.alt_names
    }

    pub fn set_alternative_names(&mut self, name_list: Vec<PlaceName>) {
        self.alt_names = name_list;
    }

    /// `add_alternative_name`: appended unless an equal name (`PlaceName.__eq__`, the same serialized data) is there.
    pub fn add_alternative_name(&mut self, name: PlaceName) {
        if !self.alt_names.contains(&name) {
            self.alt_names.push(name);
        }
    }

    pub fn get_alternate_locations(&self) -> &Vec<Location> {
        &self.alt_loc
    }

    pub fn set_alternate_locations(&mut self, location_list: Vec<Location>) {
        self.alt_loc = location_list;
    }

    /// `add_alternate_locations`: Gramps skips a location that is already in the list by identity (`Location` has no `__eq__`); a location passed by value is never in the list, so Saga always appends it. See `port/notes.md`, M2.
    pub fn add_alternate_locations(&mut self, location: Location) {
        self.alt_loc.push(location);
    }

    /// `_merge_locations`: each alternate location of the acquisition is appended unless one the list had before the merge is identical (`is_equal`). Despite its Gramps docstring, the acquisition's main location is not added: a `Place` has none.
    fn merge_locations(&mut self, acquisition: &Place) {
        let original = self.alt_loc.len();
        for addendum in acquisition.get_alternate_locations() {
            if !self.alt_loc[..original]
                .iter()
                .any(|altloc| altloc.is_equal(addendum))
            {
                self.alt_loc.push(addendum.clone());
            }
        }
    }

    /// `_merge_alt_names`: the acquisition's name and alternative names that have a value, are not this place's name and are not yet among its alternative names, appended in order.
    fn merge_alt_names(&mut self, acquisition: &Place) {
        let candidates = std::iter::once(&acquisition.name).chain(&acquisition.alt_names);
        for addendum in candidates {
            if !addendum.value.is_empty()
                && *addendum != self.name
                && !self.alt_names.contains(addendum)
            {
                self.alt_names.push(addendum.clone());
            }
        }
    }
}

impl BaseObject for Place {
    fn class_name(&self) -> &'static str {
        "Place"
    }

    fn serialize(&self) -> Value {
        let (type_value, type_string) = GrampsType::serialize(&self.place_type);
        json!([
            self.handle,
            self.gramps_id,
            self.title,
            self.long,
            self.lat,
            serialize_list(&self.placeref_list),
            self.name.serialize(),
            serialize_list(&self.alt_names),
            [type_value, type_string],
            self.code,
            serialize_list(&self.alt_loc),
            self.serialize_urls(),
            self.serialize_media_list(),
            self.citation_list,
            self.note_list,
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
        state.insert("gramps_id".to_owned(), json!(self.gramps_id));
        state.insert("citation_list".to_owned(), json!(self.citation_list));
        state.insert("note_list".to_owned(), json!(self.note_list));
        state.insert("media_list".to_owned(), self.media_list_state());
        state.insert("urls".to_owned(), list_state(&self.urls));
        state.insert("long".to_owned(), json!(self.long));
        state.insert("lat".to_owned(), json!(self.lat));
        state.insert("title".to_owned(), json!(self.title));
        state.insert("name".to_owned(), self.name.get_object_state());
        state.insert("alt_names".to_owned(), list_state(&self.alt_names));
        state.insert("placeref_list".to_owned(), list_state(&self.placeref_list));
        state.insert(
            "place_type".to_owned(),
            GrampsType::get_object_state(&self.place_type),
        );
        state.insert("code".to_owned(), json!(self.code));
        state.insert("alt_loc".to_owned(), list_state(&self.alt_loc));
        state.insert("_class".to_owned(), json!("Place"));
        Value::Object(state)
    }

    /// Longitude, latitude, title and Gramps ID; a missing ID (Gramps `None`) is "".
    fn get_text_data_list(&self) -> Vec<String> {
        vec![
            self.long.clone(),
            self.lat.clone(),
            self.title.clone(),
            self.gramps_id.clone().unwrap_or_default(),
        ]
    }

    /// Media references, alternate locations, urls, the name, then the alternative names.
    fn get_text_data_child_list(&self) -> Vec<&dyn BaseObject> {
        let mut ret: Vec<&dyn BaseObject> = Vec::new();
        ret.extend(self.media_list.iter().map(|o| o as &dyn BaseObject));
        ret.extend(self.alt_loc.iter().map(|o| o as &dyn BaseObject));
        ret.extend(self.urls.iter().map(|o| o as &dyn BaseObject));
        ret.push(&self.name);
        ret.extend(self.alt_names.iter().map(|o| o as &dyn BaseObject));
        ret
    }

    /// Notes, citations, then tags.
    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_citation_handles());
        ret.extend(self.get_referenced_tag_handles());
        ret
    }

    /// The media references (`get_citation_child_list`), then the enclosing places.
    fn get_handle_referents(&self) -> Vec<&dyn BaseObject> {
        let mut ret: Vec<&dyn BaseObject> = Vec::new();
        ret.extend(self.media_list.iter().map(|o| o as &dyn BaseObject));
        ret.extend(self.placeref_list.iter().map(|o| o as &dyn BaseObject));
        ret
    }
}

impl FromState for Place {
    const CLASS_NAME: &'static str = "Place";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 18, "Place")?;
        let mut name = PlaceName::new();
        name.unserialize(&items[6])?;
        self.handle = read::opt_string(&items[0], "Place handle")?;
        self.gramps_id = read::opt_string(&items[1], "Place gramps_id")?;
        self.title = read::string(&items[2], "Place title")?;
        self.long = read::string(&items[3], "Place long")?;
        self.lat = read::string(&items[4], "Place lat")?;
        self.placeref_list = unserialize_list(&items[5], "Place placeref_list")?;
        self.name = name;
        self.alt_names = unserialize_list(&items[7], "Place alt_names")?;
        self.place_type = read_type(&items[8], "Place place_type")?;
        self.code = read::string(&items[9], "Place code")?;
        self.alt_loc = unserialize_list(&items[10], "Place alt_loc")?;
        self.unserialize_urls(&items[11])?;
        self.unserialize_media_list(&items[12])?;
        self.citation_list = read::handles(&items[13], "Place citation_list")?;
        self.note_list = read::handles(&items[14], "Place note_list")?;
        self.change = read::int(&items[15], "Place change")?;
        self.tag_list = read::handles(&items[16], "Place tag_list")?;
        self.private = read::bool(&items[17], "Place private")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state_map(state, "Place")?;
        if let Some(v) = state.get("handle") {
            self.handle = read::opt_string(v, "Place handle")?;
        }
        if let Some(v) = state.get("change") {
            self.change = read::int(v, "Place change")?;
        }
        if let Some(v) = state.get("private") {
            self.private = read::bool(v, "Place private")?;
        }
        if let Some(v) = state.get("tag_list") {
            self.tag_list = read::handles(v, "Place tag_list")?;
        }
        if let Some(v) = state.get("gramps_id") {
            self.gramps_id = read::opt_string(v, "Place gramps_id")?;
        }
        if let Some(v) = state.get("citation_list") {
            self.citation_list = read::handles(v, "Place citation_list")?;
        }
        if let Some(v) = state.get("note_list") {
            self.note_list = read::handles(v, "Place note_list")?;
        }
        if let Some(v) = state.get("media_list") {
            self.media_list_from_state(v)?;
        }
        if let Some(v) = state.get("urls") {
            self.urls = list_from_state(v, "Place urls")?;
        }
        if let Some(v) = state.get("long") {
            self.long = read::string(v, "Place long")?;
        }
        if let Some(v) = state.get("lat") {
            self.lat = read::string(v, "Place lat")?;
        }
        if let Some(v) = state.get("title") {
            self.title = read::string(v, "Place title")?;
        }
        if let Some(v) = state.get("name") {
            let mut name = PlaceName::new();
            name.set_object_state(v)?;
            self.name = name;
        }
        if let Some(v) = state.get("alt_names") {
            self.alt_names = list_from_state(v, "Place alt_names")?;
        }
        if let Some(v) = state.get("placeref_list") {
            self.placeref_list = list_from_state(v, "Place placeref_list")?;
        }
        if let Some(v) = state.get("place_type") {
            self.place_type = read_type_state(v, "Place place_type")?;
        }
        if let Some(v) = state.get("code") {
            self.code = read::string(v, "Place code")?;
        }
        if let Some(v) = state.get("alt_loc") {
            self.alt_loc = list_from_state(v, "Place alt_loc")?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Place"),
            "properties": {
                "_class": {"enum": ["Place"]},
                "handle": {
                    "type": "string",
                    "maxLength": 50,
                    "title": tr("Handle"),
                },
                "gramps_id": {"type": "string", "title": tr("Gramps ID")},
                "title": {"type": "string", "title": tr("Title")},
                "long": {"type": "string", "title": tr("Longitude")},
                "lat": {"type": "string", "title": tr("Latitude")},
                "placeref_list": {
                    "type": "array",
                    "items": PlaceRef::get_schema(),
                    "title": tr("Places"),
                },
                "name": PlaceName::get_schema(),
                "alt_names": {
                    "type": "array",
                    "items": PlaceName::get_schema(),
                    "title": tr("Alternate Names"),
                },
                "place_type": PlaceType::get_schema(),
                "code": {"type": "string", "title": tr("Code")},
                "alt_loc": {
                    "type": "array",
                    "items": Location::get_schema(),
                    "title": tr("Alternate Locations"),
                },
                "urls": {
                    "type": "array",
                    "items": Url::get_schema(),
                    "title": tr("URLs"),
                },
                "media_list": {
                    "type": "array",
                    "items": MediaRef::get_schema(),
                    "title": tr("Media"),
                },
                "citation_list": handle_list_schema(&tr("Citations")),
                "note_list": handle_list_schema(&tr("Notes")),
                "change": {"type": "integer", "title": tr("Last changed")},
                "tag_list": handle_list_schema(&tr("Tags")),
                "private": {"type": "boolean", "title": tr("Private")},
            },
        })
    }
}

impl TableObject for Place {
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

impl PrivacyBase for Place {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl TagBase for Place {
    fn tag_list(&self) -> &Vec<Handle> {
        &self.tag_list
    }
    fn tag_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.tag_list
    }
}

impl CitationBase for Place {
    fn citation_list(&self) -> &Vec<Handle> {
        &self.citation_list
    }
    fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.citation_list
    }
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

impl NoteBase for Place {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
    /// The media references.
    fn get_note_child_list(&self) -> Vec<&dyn NoteBase> {
        self.media_list.iter().map(|m| m as &dyn NoteBase).collect()
    }
    fn get_note_child_list_mut(&mut self) -> Vec<&mut dyn NoteBase> {
        self.media_list
            .iter_mut()
            .map(|m| m as &mut dyn NoteBase)
            .collect()
    }
}

impl MediaBase for Place {
    fn media_list(&self) -> &Vec<MediaRef> {
        &self.media_list
    }
    fn media_list_mut(&mut self) -> &mut Vec<MediaRef> {
        &mut self.media_list
    }
}

impl UrlBase for Place {
    fn urls(&self) -> &Vec<Url> {
        &self.urls
    }
    fn urls_mut(&mut self) -> &mut Vec<Url> {
        &mut self.urls
    }
}

impl BasicPrimaryObject for Place {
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
    fn as_media_base(&self) -> Option<&dyn MediaBase> {
        Some(self)
    }
    fn as_media_base_mut(&mut self) -> Option<&mut dyn MediaBase> {
        Some(self)
    }
    fn as_note_base_mut(&mut self) -> Option<&mut dyn NoteBase> {
        Some(self)
    }

    /// `_has_handle_reference`: an enclosing place.
    fn has_handle_reference_other(&self, classname: &str, handle: &str) -> bool {
        classname == "Place"
            && self
                .placeref_list
                .iter()
                .any(|placeref| placeref.r#ref.as_deref() == Some(handle))
    }

    /// `_replace_handle_reference`: the enclosing places. Gramps does not override `_remove_handle_references`, so removing a place reference does nothing.
    fn replace_handle_reference_other(
        &mut self,
        classname: &str,
        old_handle: &str,
        new_handle: &str,
    ) {
        if classname == "Place" {
            for placeref in &mut self.placeref_list {
                if placeref.r#ref.as_deref() == Some(old_handle) {
                    placeref.r#ref = Some(new_handle.to_owned());
                }
            }
        }
    }
}
