//! Port of gramps/gen/lib/person.py

use saga_i18n::glocale;
use serde_json::{Map, Value, json};

use crate::address::Address;
use crate::addressbase::AddressBase;
use crate::attrbase::AttributeRootBase;
use crate::attribute::Attribute;
use crate::attrtype::AttributeType;
use crate::baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::CitationBase;
use crate::eventbase::EventBase;
use crate::eventref::EventRef;
use crate::ldsord::LdsOrd;
use crate::ldsordbase::LdsOrdBase;
use crate::mediabase::MediaBase;
use crate::mediaref::MediaRef;
use crate::name::Name;
use crate::notebase::NoteBase;
use crate::personref::PersonRef;
use crate::primaryobj::BasicPrimaryObject;
use crate::privacybase::PrivacyBase;
use crate::refbase::RefBase;
use crate::reflist;
use crate::sagatype::SagaType;
use crate::secondaryobj::SecondaryObject;
use crate::tableobj::TableObject;
use crate::tagbase::TagBase;
use crate::url::Url;
use crate::urlbase::UrlBase;

/// The `ValueError` of `Person.set_gender` for a code that is not one of the four genders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidGender(pub i64);

impl std::fmt::Display for InvalidGender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Attempt to assign invalid gender: {}", self.0)
    }
}

impl std::error::Error for InvalidGender {}

/// The gender of a person: the four codes of `Person.FEMALE`, `MALE`, `UNKNOWN` and `OTHER`.
///
/// A deviation: Gramps keeps the code as an integer, checked by `set_gender` only. Here a person cannot hold another code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Gender {
    Female,
    Male,
    #[default]
    Unknown,
    Other,
}

impl Gender {
    /// The code Gramps keeps: 0 female, 1 male, 2 unknown, 3 other.
    pub const fn code(self) -> i64 {
        match self {
            Gender::Female => 0,
            Gender::Male => 1,
            Gender::Unknown => 2,
            Gender::Other => 3,
        }
    }

    /// The gender a stored code stands for. A code that is none of the four, which Gramps would keep as it is, is read as unknown.
    pub fn of_stored(code: i64) -> Self {
        Self::try_from(code).unwrap_or_default()
    }
}

impl TryFrom<i64> for Gender {
    type Error = InvalidGender;

    /// The `ValueError` of `Person.set_gender` for a code that is not one of the four.
    fn try_from(code: i64) -> Result<Self, InvalidGender> {
        match code {
            0 => Ok(Gender::Female),
            1 => Ok(Gender::Male),
            2 => Ok(Gender::Unknown),
            3 => Ok(Gender::Other),
            _ => Err(InvalidGender(code)),
        }
    }
}

impl From<Gender> for i64 {
    fn from(gender: Gender) -> Self {
        gender.code()
    }
}

/// `Person`: an individual, with names, gender, events, families and the lists of its mixins.
///
/// The fields follow the order in which `__init__` sets them. Gramps keeps the gender in the private `__gender` behind the `gender` property; here it is the public field `gender`, which [`Person::set_gender`] checks as the property setter does.
#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    pub handle: Option<Handle>,
    pub change: i64,
    pub private: bool,
    pub tag_list: Vec<Handle>,
    pub saga_id: Option<String>,
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
    pub media_list: Vec<MediaRef>,
    pub event_ref_list: Vec<EventRef>,
    pub attribute_list: Vec<Attribute>,
    pub address_list: Vec<Address>,
    pub urls: Vec<Url>,
    pub lds_ord_list: Vec<LdsOrd>,
    pub primary_name: Name,
    pub family_list: Vec<Handle>,
    pub parent_family_list: Vec<Handle>,
    pub alternate_names: Vec<Name>,
    pub person_ref_list: Vec<PersonRef>,
    pub gender: Gender,
    pub death_ref_index: i64,
    pub birth_ref_index: i64,
}

impl Default for Person {
    fn default() -> Self {
        Self::new()
    }
}

/// Python `list[index]` for an integer index: a negative index counts from the end. `None` where Python raises `IndexError`.
fn py_index(len: usize, index: i64) -> Option<usize> {
    let len = i64::try_from(len).ok()?;
    let index = if index < 0 { index + len } else { index };
    if (0..len).contains(&index) {
        usize::try_from(index).ok()
    } else {
        None
    }
}

fn to_i64(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn states<T: BaseObject>(list: &[T]) -> Value {
    Value::Array(list.iter().map(BaseObject::get_object_state).collect())
}

fn serialized<T: BaseObject>(list: &[T]) -> Value {
    Value::Array(list.iter().map(BaseObject::serialize).collect())
}

fn from_states<T: FromState>(value: &Value, what: &str) -> Result<Vec<T>, StateError> {
    read::array(value, what)?
        .iter()
        .map(|item| {
            let mut obj = T::default();
            obj.set_object_state(item)?;
            Ok(obj)
        })
        .collect()
}

fn from_serialized<T: FromState>(value: &Value, what: &str) -> Result<Vec<T>, StateError> {
    read::array(value, what)?
        .iter()
        .map(|item| {
            let mut obj = T::default();
            obj.unserialize(item)?;
            Ok(obj)
        })
        .collect()
}

fn array_schema(items: Value, title: &str) -> Value {
    json!({"type": "array", "items": items, "title": glocale().gettext(title, "")})
}

fn handles_schema(title: &str) -> Value {
    array_schema(json!({"type": "string", "maxLength": 50}), title)
}

impl Person {
    /// `Person.OTHER`.
    pub const OTHER: Gender = Gender::Other;
    /// `Person.UNKNOWN`.
    pub const UNKNOWN: Gender = Gender::Unknown;
    /// `Person.MALE`.
    pub const MALE: Gender = Gender::Male;
    /// `Person.FEMALE`.
    pub const FEMALE: Gender = Gender::Female;

    /// `Person()`.
    pub fn new() -> Self {
        Self {
            handle: None,
            change: 0,
            private: false,
            tag_list: Vec::new(),
            saga_id: None,
            citation_list: Vec::new(),
            note_list: Vec::new(),
            media_list: Vec::new(),
            event_ref_list: Vec::new(),
            attribute_list: Vec::new(),
            address_list: Vec::new(),
            urls: Vec::new(),
            lds_ord_list: Vec::new(),
            primary_name: Name::default(),
            family_list: Vec::new(),
            parent_family_list: Vec::new(),
            alternate_names: Vec::new(),
            person_ref_list: Vec::new(),
            gender: Self::UNKNOWN,
            death_ref_index: -1,
            birth_ref_index: -1,
        }
    }

    /// `__eq__`: the same handle. `PartialEq` compares every field; this is the Gramps equality.
    pub fn same_handle(&self, other: &Person) -> bool {
        self.handle == other.handle
    }

    /// `merge`: take into this person what a merge keeps of `acquisition`.
    ///
    /// Gramps first inserts the acquisition's primary name at the head of the acquisition's own alternate names, changing the acquisition; Saga merges the same list without changing it. See `port/notes.md`, M2.
    pub fn merge(&mut self, acquisition: &Person) {
        if let Some(acquisition_id) = acquisition.saga_id.as_ref().filter(|id| !id.is_empty()) {
            let mut attr = Attribute::new();
            attr.r#type = AttributeType::from_string(&glocale().gettext("Merged Gramps ID", ""));
            attr.value = acquisition_id.clone();
            self.add_attribute(attr);
        }

        self.merge_privacy(acquisition);
        let mut names = Vec::with_capacity(acquisition.alternate_names.len() + 1);
        names.push(acquisition.primary_name.clone());
        names.extend(acquisition.alternate_names.iter().cloned());
        self.merge_alternate_name_list(&names);
        self.merge_event_ref_list(acquisition);
        self.merge_lds_ord_list(acquisition);
        self.merge_media_list(acquisition);
        self.merge_address_list(acquisition);
        self.merge_attribute_list(acquisition);
        self.merge_url_list(acquisition);
        self.merge_person_ref_list(acquisition);
        self.merge_note_list(acquisition);
        self.merge_citation_list(acquisition);
        self.merge_tag_list(acquisition);

        for handle in &acquisition.parent_family_list {
            self.add_parent_family_handle(handle.clone());
        }
        for handle in &acquisition.family_list {
            self.add_family_handle(handle.clone());
        }
    }

    pub fn set_primary_name(&mut self, name: Name) {
        self.primary_name = name;
    }

    pub fn get_primary_name(&self) -> &Name {
        &self.primary_name
    }

    pub fn get_alternate_names(&self) -> &Vec<Name> {
        &self.alternate_names
    }

    pub fn set_alternate_names(&mut self, alt_name_list: Vec<Name>) {
        self.alternate_names = alt_name_list;
    }

    /// `_merge_alternate_names`.
    pub fn merge_alternate_names(&mut self, acquisition: &Person) {
        self.merge_alternate_name_list(&acquisition.alternate_names);
    }

    /// The loop of `_merge_alternate_names` over the given names: each one is merged into the first equal name among the primary name (unless it is empty) and the alternate names this person had before, dropped when one is identical, appended otherwise.
    fn merge_alternate_name_list(&mut self, addenda: &[Name]) {
        let original = self.alternate_names.len();
        let with_primary = !self.primary_name.is_empty();
        for addendum in addenda {
            let mut found = false;
            if with_primary {
                match self.primary_name.is_equivalent(addendum) {
                    Equivalence::Identical => found = true,
                    Equivalence::Equal => {
                        self.primary_name.merge(addendum);
                        found = true;
                    }
                    Equivalence::Different => {}
                }
            }
            if !found {
                for name in self.alternate_names.iter_mut().take(original) {
                    match name.is_equivalent(addendum) {
                        Equivalence::Identical => {
                            found = true;
                            break;
                        }
                        Equivalence::Equal => {
                            name.merge(addendum);
                            found = true;
                            break;
                        }
                        Equivalence::Different => {}
                    }
                }
            }
            if !found {
                self.alternate_names.push(addendum.clone());
            }
        }
    }

    pub fn add_alternate_name(&mut self, name: Name) {
        self.alternate_names.push(name);
    }

    /// `get_nick_name`: the first nickname of the primary and alternate names, else the value of the first attribute of type Nickname, else "".
    pub fn get_nick_name(&self) -> String {
        for name in std::iter::once(&self.primary_name).chain(&self.alternate_names) {
            if !name.get_nick_name().is_empty() {
                return name.get_nick_name().to_owned();
            }
        }
        for attr in &self.attribute_list {
            if attr.r#type.value() == AttributeType::NICKNAME {
                return attr.value.clone();
            }
        }
        String::new()
    }

    /// `set_gender`. The `ValueError` Gramps raises for a code other than the four genders is `Gender::try_from`.
    pub fn set_gender(&mut self, gender: Gender) {
        self.gender = gender;
    }

    pub fn get_gender(&self) -> Gender {
        self.gender
    }

    /// `set_birth_ref`: `None` clears the index; a reference equal (`is_equal`) to one of the list points at it, another is appended. The `ValueError` for an object that is not an `EventRef` is the type of the argument here.
    pub fn set_birth_ref(&mut self, event_ref: Option<EventRef>) {
        self.birth_ref_index = self.ref_index(event_ref);
    }

    /// `set_death_ref`: as [`Person::set_birth_ref`].
    pub fn set_death_ref(&mut self, event_ref: Option<EventRef>) {
        self.death_ref_index = self.ref_index(event_ref);
    }

    /// The index `set_birth_ref` and `set_death_ref` give.
    fn ref_index(&mut self, event_ref: Option<EventRef>) -> i64 {
        let Some(event_ref) = event_ref else {
            return -1;
        };
        if let Some(i) = self
            .event_ref_list
            .iter()
            .position(|r| event_ref.is_equal(r))
        {
            return to_i64(i);
        }
        self.event_ref_list.push(event_ref);
        to_i64(self.event_ref_list.len() - 1)
    }

    /// `get_birth_ref`: the reference at the birth index, if the index is in the list.
    pub fn get_birth_ref(&self) -> Option<&EventRef> {
        usize::try_from(self.birth_ref_index)
            .ok()
            .and_then(|i| self.event_ref_list.get(i))
    }

    /// `get_death_ref`.
    pub fn get_death_ref(&self) -> Option<&EventRef> {
        usize::try_from(self.death_ref_index)
            .ok()
            .and_then(|i| self.event_ref_list.get(i))
    }

    /// `_merge_event_ref_list`: as the other list merges, and an appended reference that is the acquisition's birth or death takes that role here when this person has none.
    pub fn merge_event_ref_list(&mut self, acquisition: &Person) {
        let original = self.event_ref_list.len();
        for (idx, addendum) in acquisition.event_ref_list.iter().enumerate() {
            let mut found = false;
            for eventref in self.event_ref_list.iter_mut().take(original) {
                match eventref.is_equivalent(addendum) {
                    Equivalence::Identical => {
                        found = true;
                        break;
                    }
                    Equivalence::Equal => {
                        eventref.merge(addendum);
                        found = true;
                        break;
                    }
                    Equivalence::Different => {}
                }
            }
            if !found {
                self.event_ref_list.push(addendum.clone());
                let idx = to_i64(idx);
                let last = to_i64(self.event_ref_list.len() - 1);
                if self.birth_ref_index == -1 && idx == acquisition.birth_ref_index {
                    self.birth_ref_index = last;
                }
                if self.death_ref_index == -1 && idx == acquisition.death_ref_index {
                    self.death_ref_index = last;
                }
            }
        }
    }

    /// `add_family_handle`: appended unless already there.
    pub fn add_family_handle(&mut self, family_handle: Handle) {
        if !self.family_list.contains(&family_handle) {
            self.family_list.push(family_handle);
        }
    }

    /// `set_preferred_family_handle`: move the handle to the head of the list; whether it was there.
    pub fn set_preferred_family_handle(&mut self, family_handle: &str) -> bool {
        move_to_front(&mut self.family_list, family_handle)
    }

    pub fn get_family_handle_list(&self) -> &Vec<Handle> {
        &self.family_list
    }

    pub fn set_family_handle_list(&mut self, family_list: Vec<Handle>) {
        self.family_list = family_list;
    }

    pub fn clear_family_handle_list(&mut self) {
        self.family_list = Vec::new();
    }

    /// `remove_family_handle`: the first occurrence; whether it was there.
    pub fn remove_family_handle(&mut self, family_handle: &str) -> bool {
        remove_first(&mut self.family_list, family_handle)
    }

    pub fn get_parent_family_handle_list(&self) -> &Vec<Handle> {
        &self.parent_family_list
    }

    pub fn set_parent_family_handle_list(&mut self, family_list: Vec<Handle>) {
        self.parent_family_list = family_list;
    }

    /// `add_parent_family_handle`: appended unless already there. The `ValueError` for a value that is not a string is the type of the argument here.
    pub fn add_parent_family_handle(&mut self, family_handle: Handle) {
        if !self.parent_family_list.contains(&family_handle) {
            self.parent_family_list.push(family_handle);
        }
    }

    pub fn clear_parent_family_handle_list(&mut self) {
        self.parent_family_list = Vec::new();
    }

    /// `remove_parent_family_handle`: the first occurrence; whether it was there.
    pub fn remove_parent_family_handle(&mut self, family_handle: &str) -> bool {
        remove_first(&mut self.parent_family_list, family_handle)
    }

    /// `set_main_parent_family_handle`: move the handle to the head of the list; whether it was there.
    pub fn set_main_parent_family_handle(&mut self, family_handle: &str) -> bool {
        move_to_front(&mut self.parent_family_list, family_handle)
    }

    /// `get_main_parents_family_handle`: the first parent family.
    pub fn get_main_parents_family_handle(&self) -> Option<&Handle> {
        self.parent_family_list.first()
    }

    /// `add_person_ref`. The `ValueError` for an object that is not a `PersonRef` is the type of the argument here.
    pub fn add_person_ref(&mut self, person_ref: PersonRef) {
        self.person_ref_list.push(person_ref);
    }

    pub fn get_person_ref_list(&self) -> &Vec<PersonRef> {
        &self.person_ref_list
    }

    pub fn set_person_ref_list(&mut self, person_ref_list: Vec<PersonRef>) {
        self.person_ref_list = person_ref_list;
    }

    /// `_merge_person_ref_list`.
    pub fn merge_person_ref_list(&mut self, acquisition: &Person) {
        reflist::merge_list(&mut self.person_ref_list, &acquisition.person_ref_list);
    }

    /// The `Event` branch of `_remove_handle_references`.
    fn remove_event_handle_references(&mut self, handle_list: &[Handle]) {
        let birth_ref = self.get_birth_ref().cloned();
        let death_ref = self.get_death_ref().cloned();
        let points_at_removed = |list: &[EventRef], index: i64| {
            // Gramps raises IndexError for an index outside the list; Saga leaves the index alone. See `port/notes.md`, M2.
            py_index(list.len(), index)
                .and_then(|i| list[i].r#ref.as_ref())
                .is_some_and(|h| handle_list.contains(h))
        };
        if self.birth_ref_index != -1
            && points_at_removed(&self.event_ref_list, self.birth_ref_index)
        {
            self.set_birth_ref(None);
        }
        if self.death_ref_index != -1
            && points_at_removed(&self.event_ref_list, self.death_ref_index)
        {
            self.set_death_ref(None);
        }
        self.event_ref_list
            .retain(|r| !r.r#ref.as_ref().is_some_and(|h| handle_list.contains(h)));
        if self.birth_ref_index != -1 {
            self.set_birth_ref(birth_ref);
        }
        if self.death_ref_index != -1 {
            self.set_death_ref(death_ref);
        }
    }

    /// The `Event` branch of `_replace_handle_reference`: the references are replaced as `EventBase` does, and the birth and death indexes follow the references dropped; one that pointed at a dropped reference becomes -1.
    fn replace_event_handle_reference(&mut self, old_handle: &str, new_handle: &str) {
        let mut birth = self.birth_ref_index;
        let mut death = self.death_ref_index;
        reflist::replace_references_with(&mut self.event_ref_list, old_handle, new_handle, |idx| {
            let idx = to_i64(idx);
            if idx < birth {
                birth -= 1;
            } else if idx == birth {
                birth = -1;
            }
            if idx < death {
                death -= 1;
            } else if idx == death {
                death = -1;
            }
        });
        self.birth_ref_index = birth;
        self.death_ref_index = death;
    }
}

fn remove_first(list: &mut Vec<Handle>, handle: &str) -> bool {
    match list.iter().position(|h| h == handle) {
        Some(i) => {
            list.remove(i);
            true
        }
        None => false,
    }
}

fn move_to_front(list: &mut Vec<Handle>, handle: &str) -> bool {
    match list.iter().position(|h| h == handle) {
        Some(i) => {
            let h = list.remove(i);
            list.insert(0, h);
            true
        }
        None => false,
    }
}

impl BaseObject for Person {
    fn class_name(&self) -> &'static str {
        "Person"
    }

    fn serialize(&self) -> Value {
        json!([
            self.handle,
            self.saga_id,
            self.gender.code(),
            self.primary_name.serialize(),
            serialized(&self.alternate_names),
            self.death_ref_index,
            self.birth_ref_index,
            self.serialize_event_ref_list(),
            self.family_list,
            self.parent_family_list,
            self.serialize_media_list(),
            self.serialize_addresses(),
            self.serialize_attribute_list(),
            self.serialize_urls(),
            self.serialize_lds_ord_list(),
            self.citation_list,
            self.note_list,
            self.change,
            self.tag_list,
            self.private,
            serialized(&self.person_ref_list),
        ])
    }

    /// The instance dictionary in `__init__` order, then `_class`, then `gender`, which Gramps adds after the base method.
    fn get_object_state(&self) -> Value {
        json!({
            "handle": self.handle,
            "change": self.change,
            "private": self.private,
            "tag_list": self.tag_list,
            "saga_id": self.saga_id,
            "citation_list": self.citation_list,
            "note_list": self.note_list,
            "media_list": self.media_list_state(),
            "event_ref_list": self.event_ref_list_state(),
            "attribute_list": self.attribute_list_state(),
            "address_list": states(&self.address_list),
            "urls": states(&self.urls),
            "lds_ord_list": states(&self.lds_ord_list),
            "primary_name": self.primary_name.get_object_state(),
            "family_list": self.family_list,
            "parent_family_list": self.parent_family_list,
            "alternate_names": states(&self.alternate_names),
            "person_ref_list": states(&self.person_ref_list),
            "death_ref_index": self.death_ref_index,
            "birth_ref_index": self.birth_ref_index,
            "_class": "Person",
            "gender": self.gender.code(),
        })
    }

    /// The Gramps ID; a missing one (Gramps `None`) is "".
    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.saga_id.clone().unwrap_or_default()]
    }

    fn get_text_data_child_list(&self) -> Vec<&dyn BaseObject> {
        let mut list: Vec<&dyn BaseObject> = vec![&self.primary_name];
        list.extend(self.media_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.alternate_names.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.address_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.attribute_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.urls.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.event_ref_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.lds_ord_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.person_ref_list.iter().map(|o| o as &dyn BaseObject));
        list
    }

    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret: Vec<HandleRef> = self
            .family_list
            .iter()
            .chain(&self.parent_family_list)
            .map(|h| ("Family".to_owned(), h.clone()))
            .collect();
        ret.extend(self.get_referenced_note_handles());
        ret.extend(self.get_referenced_citation_handles());
        ret.extend(self.get_referenced_tag_handles());
        ret
    }

    fn get_handle_referents(&self) -> Vec<&dyn BaseObject> {
        let mut list: Vec<&dyn BaseObject> = vec![&self.primary_name];
        list.extend(self.media_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.alternate_names.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.address_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.attribute_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.lds_ord_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.person_ref_list.iter().map(|o| o as &dyn BaseObject));
        list.extend(self.event_ref_list.iter().map(|o| o as &dyn BaseObject));
        list
    }
}

impl FromState for Person {
    const CLASS_NAME: &'static str = "Person";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 21, "Person")?;
        let mut primary_name = Name::default();
        primary_name.unserialize(&items[3])?;
        let alternate_names = from_serialized(&items[4], "Person.alternate_names")?;
        let person_ref_list = from_serialized(&items[20], "Person.person_ref_list")?;
        self.handle = read::opt_string(&items[0], "Person.handle")?;
        self.saga_id = read::opt_string(&items[1], "Person.saga_id")?;
        self.gender = Gender::of_stored(read::int(&items[2], "Person.gender")?);
        self.primary_name = primary_name;
        self.alternate_names = alternate_names;
        self.death_ref_index = read::int(&items[5], "Person.death_ref_index")?;
        self.birth_ref_index = read::int(&items[6], "Person.birth_ref_index")?;
        self.unserialize_event_ref_list(&items[7])?;
        self.family_list = read::handles(&items[8], "Person.family_list")?;
        self.parent_family_list = read::handles(&items[9], "Person.parent_family_list")?;
        self.unserialize_media_list(&items[10])?;
        self.unserialize_addresses(&items[11])?;
        self.unserialize_attribute_list(&items[12])?;
        self.unserialize_urls(&items[13])?;
        self.unserialize_lds_ord_list(&items[14])?;
        self.citation_list = read::handles(&items[15], "Person.citation_list")?;
        self.note_list = read::handles(&items[16], "Person.note_list")?;
        self.change = read::int(&items[17], "Person.change")?;
        self.tag_list = read::handles(&items[18], "Person.tag_list")?;
        self.private = read::bool(&items[19], "Person.private")?;
        self.person_ref_list = person_ref_list;
        Ok(())
    }

    /// `gender` is required, as Gramps pops it; the other attributes are read when present.
    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state: &Map<String, Value> = state
            .as_object()
            .ok_or_else(|| StateError(format!("Person: dictionary expected, got {state}")))?;
        let gender = state
            .get("gender")
            .ok_or_else(|| StateError("KeyError: 'gender'".to_owned()))?;
        self.gender = Gender::of_stored(read::int(gender, "Person.gender")?);
        for (key, value) in state {
            match key.as_str() {
                "handle" => self.handle = read::opt_string(value, "Person.handle")?,
                "change" => self.change = read::int(value, "Person.change")?,
                "private" => self.private = read::bool(value, "Person.private")?,
                "tag_list" => self.tag_list = read::handles(value, "Person.tag_list")?,
                "saga_id" => self.saga_id = read::opt_string(value, "Person.saga_id")?,
                "citation_list" => {
                    self.citation_list = read::handles(value, "Person.citation_list")?;
                }
                "note_list" => self.note_list = read::handles(value, "Person.note_list")?,
                "media_list" => self.media_list_from_state(value)?,
                "event_ref_list" => self.event_ref_list_from_state(value)?,
                "attribute_list" => self.attribute_list_from_state(value)?,
                "address_list" => {
                    self.address_list = from_states(value, "Person.address_list")?;
                }
                "urls" => self.urls = from_states(value, "Person.urls")?,
                "lds_ord_list" => {
                    self.lds_ord_list = from_states(value, "Person.lds_ord_list")?;
                }
                "primary_name" => {
                    let mut name = Name::default();
                    name.set_object_state(value)?;
                    self.primary_name = name;
                }
                "family_list" => self.family_list = read::handles(value, "Person.family_list")?,
                "parent_family_list" => {
                    self.parent_family_list = read::handles(value, "Person.parent_family_list")?;
                }
                "alternate_names" => {
                    self.alternate_names = from_states(value, "Person.alternate_names")?;
                }
                "person_ref_list" => {
                    self.person_ref_list = from_states(value, "Person.person_ref_list")?;
                }
                "death_ref_index" => {
                    self.death_ref_index = read::int(value, "Person.death_ref_index")?;
                }
                "birth_ref_index" => {
                    self.birth_ref_index = read::int(value, "Person.birth_ref_index")?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let tr = |msgid: &str| glocale().gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Person"),
            "properties": {
                "_class": {"enum": ["Person"]},
                "handle": {"type": "string", "maxLength": 50, "title": tr("Handle")},
                "saga_id": {"type": "string", "title": tr("Gramps ID")},
                "gender": {
                    "type": "integer",
                    "minimum": 0,
                    "maximum": 3,
                    "title": tr("Gender"),
                },
                "primary_name": Name::get_schema(),
                "alternate_names": array_schema(Name::get_schema(), "Alternate names"),
                "death_ref_index": {"type": "integer", "title": tr("Death reference index")},
                "birth_ref_index": {"type": "integer", "title": tr("Birth reference index")},
                "event_ref_list": array_schema(EventRef::get_schema(), "Event references"),
                "family_list": handles_schema("Families"),
                "parent_family_list": handles_schema("Parent families"),
                "media_list": array_schema(MediaRef::get_schema(), "Media"),
                "address_list": array_schema(Address::get_schema(), "Addresses"),
                "attribute_list": array_schema(Attribute::get_schema(), "Attributes"),
                "urls": array_schema(Url::get_schema(), "Urls"),
                "lds_ord_list": array_schema(LdsOrd::get_schema(), "LDS ordinances"),
                "citation_list": handles_schema("Citations"),
                "note_list": handles_schema("Notes"),
                "change": {"type": "integer", "title": tr("Last changed")},
                "tag_list": handles_schema("Tags"),
                "private": {"type": "boolean", "title": tr("Private")},
                "person_ref_list": array_schema(PersonRef::get_schema(), "Person references"),
            },
        })
    }
}

impl TableObject for Person {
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

impl PrivacyBase for Person {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl TagBase for Person {
    fn tag_list(&self) -> &Vec<Handle> {
        &self.tag_list
    }
    fn tag_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.tag_list
    }
}

impl CitationBase for Person {
    fn citation_list(&self) -> &Vec<Handle> {
        &self.citation_list
    }
    fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.citation_list
    }

    fn get_citation_child_list(&self) -> Vec<&dyn CitationBase> {
        let mut list: Vec<&dyn CitationBase> = vec![&self.primary_name];
        list.extend(self.media_list.iter().map(|o| o as &dyn CitationBase));
        list.extend(self.alternate_names.iter().map(|o| o as &dyn CitationBase));
        list.extend(self.address_list.iter().map(|o| o as &dyn CitationBase));
        list.extend(self.attribute_list.iter().map(|o| o as &dyn CitationBase));
        list.extend(self.lds_ord_list.iter().map(|o| o as &dyn CitationBase));
        list.extend(self.person_ref_list.iter().map(|o| o as &dyn CitationBase));
        list.extend(self.event_ref_list.iter().map(|o| o as &dyn CitationBase));
        list
    }

    fn get_citation_child_list_mut(&mut self) -> Vec<&mut dyn CitationBase> {
        let mut list: Vec<&mut dyn CitationBase> = vec![&mut self.primary_name];
        list.extend(
            self.media_list
                .iter_mut()
                .map(|o| o as &mut dyn CitationBase),
        );
        list.extend(
            self.alternate_names
                .iter_mut()
                .map(|o| o as &mut dyn CitationBase),
        );
        list.extend(
            self.address_list
                .iter_mut()
                .map(|o| o as &mut dyn CitationBase),
        );
        list.extend(
            self.attribute_list
                .iter_mut()
                .map(|o| o as &mut dyn CitationBase),
        );
        list.extend(
            self.lds_ord_list
                .iter_mut()
                .map(|o| o as &mut dyn CitationBase),
        );
        list.extend(
            self.person_ref_list
                .iter_mut()
                .map(|o| o as &mut dyn CitationBase),
        );
        list.extend(
            self.event_ref_list
                .iter_mut()
                .map(|o| o as &mut dyn CitationBase),
        );
        list
    }
}

impl NoteBase for Person {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }

    fn get_note_child_list(&self) -> Vec<&dyn NoteBase> {
        let mut list: Vec<&dyn NoteBase> = vec![&self.primary_name];
        list.extend(self.media_list.iter().map(|o| o as &dyn NoteBase));
        list.extend(self.alternate_names.iter().map(|o| o as &dyn NoteBase));
        list.extend(self.address_list.iter().map(|o| o as &dyn NoteBase));
        list.extend(self.attribute_list.iter().map(|o| o as &dyn NoteBase));
        list.extend(self.lds_ord_list.iter().map(|o| o as &dyn NoteBase));
        list.extend(self.person_ref_list.iter().map(|o| o as &dyn NoteBase));
        list.extend(self.event_ref_list.iter().map(|o| o as &dyn NoteBase));
        list
    }

    fn get_note_child_list_mut(&mut self) -> Vec<&mut dyn NoteBase> {
        let mut list: Vec<&mut dyn NoteBase> = vec![&mut self.primary_name];
        list.extend(self.media_list.iter_mut().map(|o| o as &mut dyn NoteBase));
        list.extend(
            self.alternate_names
                .iter_mut()
                .map(|o| o as &mut dyn NoteBase),
        );
        list.extend(self.address_list.iter_mut().map(|o| o as &mut dyn NoteBase));
        list.extend(
            self.attribute_list
                .iter_mut()
                .map(|o| o as &mut dyn NoteBase),
        );
        list.extend(self.lds_ord_list.iter_mut().map(|o| o as &mut dyn NoteBase));
        list.extend(
            self.person_ref_list
                .iter_mut()
                .map(|o| o as &mut dyn NoteBase),
        );
        list.extend(
            self.event_ref_list
                .iter_mut()
                .map(|o| o as &mut dyn NoteBase),
        );
        list
    }
}

impl EventBase for Person {
    fn event_ref_list(&self) -> &Vec<EventRef> {
        &self.event_ref_list
    }
    fn event_ref_list_mut(&mut self) -> &mut Vec<EventRef> {
        &mut self.event_ref_list
    }
}

impl AttributeRootBase for Person {
    type Attr = Attribute;

    fn attribute_list(&self) -> &Vec<Attribute> {
        &self.attribute_list
    }
    fn attribute_list_mut(&mut self) -> &mut Vec<Attribute> {
        &mut self.attribute_list
    }
}

impl MediaBase for Person {
    fn media_list(&self) -> &Vec<MediaRef> {
        &self.media_list
    }
    fn media_list_mut(&mut self) -> &mut Vec<MediaRef> {
        &mut self.media_list
    }
}

impl AddressBase for Person {
    fn address_list(&self) -> &Vec<Address> {
        &self.address_list
    }
    fn address_list_mut(&mut self) -> &mut Vec<Address> {
        &mut self.address_list
    }
}

impl UrlBase for Person {
    fn urls(&self) -> &Vec<Url> {
        &self.urls
    }
    fn urls_mut(&mut self) -> &mut Vec<Url> {
        &mut self.urls
    }
}

impl LdsOrdBase for Person {
    fn lds_ord_list(&self) -> &Vec<LdsOrd> {
        &self.lds_ord_list
    }
    fn lds_ord_list_mut(&mut self) -> &mut Vec<LdsOrd> {
        &mut self.lds_ord_list
    }
}

impl BasicPrimaryObject for Person {
    fn saga_id(&self) -> Option<&String> {
        self.saga_id.as_ref()
    }
    fn saga_id_mut(&mut self) -> &mut Option<String> {
        &mut self.saga_id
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

    /// `_has_handle_reference`: events, associated persons, families (own, parent, and the families of the ordinances) and the places of the ordinances.
    fn has_handle_reference_other(&self, classname: &str, handle: &str) -> bool {
        match classname {
            "Event" => self.has_event_reference(handle),
            "Person" => self
                .person_ref_list
                .iter()
                .any(|r| r.reference().map(String::as_str) == Some(handle)),
            "Family" => {
                self.family_list
                    .iter()
                    .chain(&self.parent_family_list)
                    .any(|h| h == handle)
                    || self
                        .lds_ord_list
                        .iter()
                        .any(|o| o.famc.as_deref() == Some(handle))
            }
            "Place" => self.lds_ord_list.iter().any(|o| o.place == handle),
            _ => false,
        }
    }

    /// `_remove_handle_references`. An ordinance whose place is removed gets the empty place, where Gramps sets `None`: `LdsOrd.place` is a string. See `port/notes.md`, M2.
    fn remove_handle_references_other(&mut self, classname: &str, handle_list: &[Handle]) {
        match classname {
            "Event" => self.remove_event_handle_references(handle_list),
            "Person" => self
                .person_ref_list
                .retain(|r| !r.reference().is_some_and(|h| handle_list.contains(h))),
            "Family" => {
                self.family_list.retain(|h| !handle_list.contains(h));
                self.parent_family_list.retain(|h| !handle_list.contains(h));
                for ordinance in &mut self.lds_ord_list {
                    if ordinance
                        .famc
                        .as_ref()
                        .is_some_and(|h| handle_list.contains(h))
                    {
                        ordinance.famc = None;
                    }
                }
            }
            "Place" => {
                for ordinance in &mut self.lds_ord_list {
                    if handle_list.contains(&ordinance.place) {
                        ordinance.place = String::new();
                    }
                }
            }
            _ => {}
        }
    }

    /// `_replace_handle_reference`. Gramps loops forever replacing a family handle by itself, or an ordinance's family or place when the old handle is ""; Saga replaces each occurrence once. See `port/notes.md`, M2.
    fn replace_handle_reference_other(
        &mut self,
        classname: &str,
        old_handle: &str,
        new_handle: &str,
    ) {
        match classname {
            "Event" => self.replace_event_handle_reference(old_handle, new_handle),
            "Person" => {
                reflist::replace_references(&mut self.person_ref_list, old_handle, new_handle)
            }
            "Family" => {
                for h in self
                    .family_list
                    .iter_mut()
                    .chain(&mut self.parent_family_list)
                {
                    if h == old_handle {
                        new_handle.clone_into(h);
                    }
                }
                for ordinance in &mut self.lds_ord_list {
                    if ordinance.famc.as_deref() == Some(old_handle) {
                        ordinance.famc = Some(new_handle.to_owned());
                    }
                }
            }
            "Place" => {
                for ordinance in &mut self.lds_ord_list {
                    if ordinance.place == old_handle {
                        new_handle.clone_into(&mut ordinance.place);
                    }
                }
            }
            _ => {}
        }
    }
}
