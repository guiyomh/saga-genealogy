//! Port of `CurrentState`, `PlaceParser`, `IdFinder` and `IdMapper` of gramps/plugins/lib/libgedcom.py, and the object references the parser hands around.
//!
//! Gramps' handlers share objects by reference: a sub-state holds the person, the event or the address its parent is filling, and every change shows in the parent. Here these objects are `Rc<RefCell<…>>` ([`Shared`]).

use std::cell::RefCell;
use std::rc::Rc;

use indexmap::IndexMap;
use saga_db::DbError;
use saga_db::pyformat::percent_int;
use saga_model::address::Address;
use saga_model::attribute::Attribute;
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::family::Family;
use saga_model::ldsord::LdsOrd;
use saga_model::location::Location;
use saga_model::locationbase::LocationBase;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::person::Person;
use saga_model::personref::PersonRef;
use saga_model::place::Place;
use saga_model::placetype::PlaceType;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::researcher::Researcher;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;

use super::lexer::GedLine;

/// An object shared between a state and its sub-states.
pub type Shared<T> = Rc<RefCell<T>>;

/// Share an object.
pub fn shared<T>(value: T) -> Shared<T> {
    Rc::new(RefCell::new(value))
}

/// An object a handler adds notes or citations to: what Gramps passes as `obj`, with its class for `OBJ_NOTETYPE`.
#[derive(Debug, Clone)]
pub enum Obj {
    Person(Shared<Person>),
    Family(Shared<Family>),
    Event(Shared<Event>),
    EventRef(Shared<EventRef>),
    Attribute(Shared<Attribute>),
    Address(Shared<Address>),
    Citation(Shared<Citation>),
    LdsOrd(Shared<LdsOrd>),
    Media(Shared<Media>),
    MediaRef(Shared<MediaRef>),
    Name(Shared<Name>),
    Place(Shared<Place>),
    Repository(Shared<Repository>),
    RepoRef(Shared<RepoRef>),
    Source(Shared<Source>),
    PersonRef(Shared<PersonRef>),
    ChildRef(Shared<ChildRef>),
    Note(Shared<Note>),
}

macro_rules! each_obj {
    ($self:expr, $o:ident => $body:expr) => {
        match $self {
            Obj::Person($o) => $body,
            Obj::Family($o) => $body,
            Obj::Event($o) => $body,
            Obj::EventRef($o) => $body,
            Obj::Attribute($o) => $body,
            Obj::Address($o) => $body,
            Obj::Citation($o) => $body,
            Obj::LdsOrd($o) => $body,
            Obj::Media($o) => $body,
            Obj::MediaRef($o) => $body,
            Obj::Name($o) => $body,
            Obj::Place($o) => $body,
            Obj::Repository($o) => $body,
            Obj::RepoRef($o) => $body,
            Obj::Source($o) => $body,
            Obj::PersonRef($o) => $body,
            Obj::ChildRef($o) => $body,
            Obj::Note($o) => $body,
        }
    };
}

impl Obj {
    /// `type(obj).__name__`.
    pub fn class_name(&self) -> &'static str {
        match self {
            Obj::Person(_) => "Person",
            Obj::Family(_) => "Family",
            Obj::Event(_) => "Event",
            Obj::EventRef(_) => "EventRef",
            Obj::Attribute(_) => "Attribute",
            Obj::Address(_) => "Address",
            Obj::Citation(_) => "Citation",
            Obj::LdsOrd(_) => "LdsOrd",
            Obj::Media(_) => "Media",
            Obj::MediaRef(_) => "MediaRef",
            Obj::Name(_) => "Name",
            Obj::Place(_) => "Place",
            Obj::Repository(_) => "Repository",
            Obj::RepoRef(_) => "RepoRef",
            Obj::Source(_) => "Source",
            Obj::PersonRef(_) => "PersonRef",
            Obj::ChildRef(_) => "ChildRef",
            Obj::Note(_) => "Note",
        }
    }

    /// `obj.add_note(handle)`. A note has no notes: Gramps raises `AttributeError` there; Saga does nothing.
    pub fn add_note(&self, handle: &str) {
        match self {
            Obj::Note(_) => {}
            Obj::Person(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::Family(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::Event(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::EventRef(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::Attribute(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::Address(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::Citation(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::LdsOrd(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::Media(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::MediaRef(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::Name(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::Place(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::Repository(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::RepoRef(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::Source(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::PersonRef(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
            Obj::ChildRef(o) => {
                o.borrow_mut().add_note(handle.to_owned());
            }
        }
    }

    /// `obj.add_citation(handle)`, for the classes that have citations.
    pub fn add_citation(&self, handle: &str) {
        let h = handle.to_owned();
        match self {
            Obj::Person(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::Family(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::Event(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::EventRef(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::Attribute(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::Address(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::LdsOrd(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::Media(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::MediaRef(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::Name(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::Place(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::PersonRef(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::ChildRef(o) => {
                o.borrow_mut().add_citation(h);
            }
            Obj::Citation(_)
            | Obj::Repository(_)
            | Obj::RepoRef(_)
            | Obj::Source(_)
            | Obj::Note(_) => {}
        }
    }

    /// `obj.change = val`, for the primary objects.
    pub fn set_change(&self, val: i64) {
        match self {
            Obj::Person(o) => o.borrow_mut().change = val,
            Obj::Family(o) => o.borrow_mut().change = val,
            Obj::Event(o) => o.borrow_mut().change = val,
            Obj::Citation(o) => o.borrow_mut().change = val,
            Obj::Media(o) => o.borrow_mut().change = val,
            Obj::Place(o) => o.borrow_mut().change = val,
            Obj::Repository(o) => o.borrow_mut().change = val,
            Obj::Source(o) => o.borrow_mut().change = val,
            Obj::Note(o) => o.borrow_mut().change = val,
            _ => {}
        }
    }

    /// `obj.attribute_list.append(attr)`, for the objects `__do_refn` receives.
    pub fn push_attribute(&self, attr: Attribute) {
        use saga_model::attrbase::AttributeRootBase;
        match self {
            Obj::Person(o) => o.borrow_mut().attribute_list_mut().push(attr),
            Obj::Family(o) => o.borrow_mut().attribute_list_mut().push(attr),
            Obj::Media(o) => o.borrow_mut().attribute_list_mut().push(attr),
            _ => {}
        }
    }

    /// `obj.add_tag(handle)`, for the primary objects.
    pub fn add_tag(&self, handle: &str) {
        use saga_model::tagbase::TagBase;
        let h = handle.to_owned();
        match self {
            Obj::Person(o) => o.borrow_mut().add_tag(h),
            Obj::Family(o) => o.borrow_mut().add_tag(h),
            Obj::Event(o) => o.borrow_mut().add_tag(h),
            Obj::Citation(o) => o.borrow_mut().add_tag(h),
            Obj::Media(o) => o.borrow_mut().add_tag(h),
            Obj::Place(o) => o.borrow_mut().add_tag(h),
            Obj::Repository(o) => o.borrow_mut().add_tag(h),
            Obj::Source(o) => o.borrow_mut().add_tag(h),
            Obj::Note(o) => o.borrow_mut().add_tag(h),
            _ => {}
        }
    }

    /// `obj.add_media_reference(oref)`, for the objects with media.
    pub fn add_media_reference(&self, oref: MediaRef) {
        use saga_model::mediabase::MediaBase;
        match self {
            Obj::Person(o) => o.borrow_mut().add_media_reference(oref),
            Obj::Family(o) => o.borrow_mut().add_media_reference(oref),
            Obj::Event(o) => o.borrow_mut().add_media_reference(oref),
            Obj::Citation(o) => o.borrow_mut().add_media_reference(oref),
            Obj::Place(o) => o.borrow_mut().add_media_reference(oref),
            Obj::Source(o) => o.borrow_mut().add_media_reference(oref),
            _ => {}
        }
    }

    /// `isinstance(obj, UrlBase)` and `obj.add_url(url)`: whether the object has URLs.
    pub fn add_url(&self, url: saga_model::url::Url) -> bool {
        use saga_model::urlbase::UrlBase;
        match self {
            Obj::Person(o) => o.borrow_mut().add_url(url),
            Obj::Place(o) => o.borrow_mut().add_url(url),
            Obj::Repository(o) => o.borrow_mut().add_url(url),
            _ => return false,
        }
        true
    }

    /// `len(obj.get_citation_list())`, for the objects with citations.
    pub fn citation_count(&self) -> usize {
        match self {
            Obj::Person(o) => o.borrow().get_citation_list().len(),
            Obj::Family(o) => o.borrow().get_citation_list().len(),
            Obj::Event(o) => o.borrow().get_citation_list().len(),
            Obj::Media(o) => o.borrow().get_citation_list().len(),
            Obj::Place(o) => o.borrow().get_citation_list().len(),
            _ => 0,
        }
    }

    /// The pointer of the shared object, to tell two references to the same object apart from equal objects.
    pub fn ptr(&self) -> *const () {
        each_obj!(self, o => Rc::as_ptr(o) as *const ())
    }
}

/// An object with the parts of a postal address, as `state.location`: a `Location`, an `Address` or the `Researcher`.
#[derive(Debug, Clone)]
pub enum LocObj {
    Location(Shared<Location>),
    Address(Shared<Address>),
    Researcher(Shared<Researcher>),
}

impl LocObj {
    /// Run `f` on the object.
    pub fn with<R>(&self, f: impl FnOnce(&mut dyn LocationBase) -> R) -> R {
        match self {
            LocObj::Location(o) => f(&mut *o.borrow_mut()),
            LocObj::Address(o) => f(&mut *o.borrow_mut()),
            LocObj::Researcher(o) => f(&mut *o.borrow_mut()),
        }
    }
}

/// `CurrentState`: what the handlers of one level share.
#[derive(Debug, Clone, Default)]
pub struct CurrentState {
    pub name_cnt: i64,
    pub person: Option<Shared<Person>>,
    pub family: Option<Shared<Family>>,
    pub level: i64,
    pub event: Option<Shared<Event>>,
    pub event_ref: Option<Shared<EventRef>>,
    pub citation: Option<Shared<Citation>>,
    pub note: Option<Shared<Note>>,
    pub lds_ord: Option<Shared<LdsOrd>>,
    pub msg: String,
    /// Saga: the `TYPE` of an `ASSO` (`witnesses.rs`).
    pub asso_type: Option<String>,
    /// `_PRIMARY` tag on an `INDI.FAMC` tag.
    pub primary: bool,
    pub filename: String,
    pub title: String,
    pub addr: Option<Shared<Address>>,
    pub res: Option<Shared<Researcher>>,
    pub source: Option<Shared<Source>>,
    pub ftype: Option<ChildRefType>,
    /// The method for parsing places (a `PlaceParser`).
    pub pf: Option<Shared<PlaceParser>>,
    pub location: Option<LocObj>,
    pub place_fields: Option<Shared<PlaceParser>>,
    /// `PersonRef`.
    pub r#ref: Option<Shared<PersonRef>>,
    pub handle: Option<String>,
    /// Multimedia format.
    pub form: String,
    /// Child relation to father.
    pub frel: Option<ChildRefType>,
    pub mrel: Option<ChildRefType>,
    pub repo: Option<Shared<Repository>>,
    pub attr: Option<Shared<Attribute>>,
    pub obj: Option<Obj>,
    pub name: Option<Shared<Name>>,
    /// Whether `name` is the person's primary name: Gramps shares the object, so `__name_marnm` sees the changes made so far.
    pub name_is_primary: bool,
    pub ignore: bool,
    /// Whether the file says that the reference being read is private (`privacy.rs`).
    pub private: bool,
    pub repo_ref: Option<Shared<RepoRef>>,
    pub place: Option<Shared<Place>>,
    pub media: Option<Shared<Media>>,
    /// Person primary photo.
    pub photo: String,
    /// Photo is primary.
    pub prim: Option<String>,
    /// `family._child_ref_count`, the counter Gramps adds to the family object.
    pub child_ref_count: i64,
}

impl CurrentState {
    /// `CurrentState(person=None, level=0, event=None, event_ref=None)`.
    pub fn new(level: i64) -> Self {
        CurrentState {
            level,
            ..Self::default()
        }
    }

    /// `CurrentState(person=person, level=level)`.
    pub fn with_person(person: Option<Shared<Person>>, level: i64) -> Self {
        CurrentState {
            person,
            level,
            ..Self::default()
        }
    }
}

/// A `Location` setter of `PlaceParser.__field_map`.
type LocSetter = fn(&mut Location, &str);

fn set_street(loc: &mut Location, v: &str) {
    loc.set_street(v.to_owned());
}
fn set_locality(loc: &mut Location, v: &str) {
    loc.set_locality(v.to_owned());
}
fn set_city(loc: &mut Location, v: &str) {
    loc.set_city(v.to_owned());
}
fn set_county(loc: &mut Location, v: &str) {
    loc.set_county(v.to_owned());
}
fn set_country(loc: &mut Location, v: &str) {
    loc.set_country(v.to_owned());
}
fn set_state(loc: &mut Location, v: &str) {
    loc.set_state(v.to_owned());
}
fn set_postal_code(loc: &mut Location, v: &str) {
    loc.set_postal_code(v.to_owned());
}
fn set_nothing(_loc: &mut Location, _v: &str) {}

/// `PlaceParser`: the place components of a `PLAC.FORM`.
#[derive(Debug, Clone, Default)]
pub struct PlaceParser {
    pub parse_function: Vec<LocSetter>,
}

impl PlaceParser {
    /// `PlaceParser(line)`.
    pub fn new(line: Option<&GedLine>) -> Self {
        let mut parser = PlaceParser::default();
        if let Some(line) = line {
            parser.parse_form(line);
        }
        parser
    }

    /// `__field_map.get(item, lambda x, y: None)`.
    fn field(item: &str) -> LocSetter {
        match item {
            "addr" | "subdivision" | "addr1" | "adr1" | "street" => set_street,
            "addr2" | "adr2" | "locality" | "neighborhood" => set_locality,
            "city" | "town" | "village" => set_city,
            "county" => set_county,
            "country" => set_country,
            "state" | "state/province" | "region" | "province" => set_state,
            "area code" | "post code" | "zip code" => set_postal_code,
            _ => set_nothing,
        }
    }

    /// `parse_form`.
    pub fn parse_form(&mut self, line: &GedLine) {
        for item in line.data.text().split(',') {
            let item = crate::pyconv::py_strip(&item.to_lowercase()).to_owned();
            self.parse_function.push(Self::field(&item));
        }
    }

    /// `load_place`: set the place's name, type and code from its text; the location to store, when the place has no handle yet.
    pub fn load_place(
        &self,
        place_import: &mut saga_db::libplaceimport::PlaceImport,
        place: &mut Place,
        text: &str,
    ) -> Option<[String; 7]> {
        let items: Vec<String> = text
            .split(',')
            .map(|item| crate::pyconv::py_strip(item).to_owned())
            .collect();
        if items.len() != self.parse_function.len() {
            return None;
        }
        let mut loc = Location::new();
        for (index, item) in items.iter().enumerate() {
            (self.parse_function[index])(&mut loc, item);
        }
        let location = [
            loc.get_street().to_owned(),
            loc.get_locality().to_owned(),
            loc.get_parish().to_owned(),
            loc.get_city().to_owned(),
            loc.get_county().to_owned(),
            loc.get_state().to_owned(),
            loc.get_country().to_owned(),
        ];
        let found = location.iter().position(|name| !name.is_empty());
        let (name, type_num) = match found {
            Some(level) => (location[level].clone(), 7 - level as i32),
            None => (place.title.clone(), PlaceType::UNKNOWN),
        };
        place.name.set_value(name);
        place.set_type(PlaceType::from_value(type_num));
        place.set_code(loc.get_postal_code().to_owned());
        match &place.handle {
            Some(handle) if !handle.is_empty() => {
                place_import.store_location(location, handle.clone());
                None
            }
            _ => Some(location),
        }
    }
}

/// `IdFinder`: the next free Gramps ID of a template.
#[derive(Debug, Clone)]
pub struct IdFinder {
    pub ids: std::collections::HashSet<String>,
    pub index: i64,
    pub prefix: String,
}

impl IdFinder {
    /// `IdFinder(keys, prefix)`.
    pub fn new(keys: Vec<String>, prefix: &str) -> Self {
        IdFinder {
            ids: keys.into_iter().collect(),
            index: 0,
            prefix: prefix.to_owned(),
        }
    }

    /// `find_next`.
    pub fn find_next(&mut self) -> Result<String, DbError> {
        let mut index = percent_int(&self.prefix, self.index).map_err(DbError::Format)?;
        while self.ids.contains(&index) {
            self.index += 1;
            index = percent_int(&self.prefix, self.index).map_err(DbError::Format)?;
        }
        self.ids.insert(index.clone());
        self.index += 1;
        Ok(index)
    }
}

/// `IdMapper`: the Gramps IDs given to the GEDCOM cross-references of one record type.
#[derive(Debug, Clone)]
pub struct IdMapper {
    pub key: saga_db::dbconst::ObjKey,
    pub swap: IndexMap<String, String>,
}

impl IdMapper {
    /// `IdMapper(has_gid, find_next, id2user_format)` for the table `key`.
    pub fn new(key: saga_db::dbconst::ObjKey) -> Self {
        IdMapper {
            key,
            swap: IndexMap::new(),
        }
    }

    /// `__getitem__`.
    pub fn get(&mut self, db: &mut saga_db::DbGeneric, gid: &str) -> Result<String, DbError> {
        if gid.is_empty() {
            let mut val = db.find_next_saga_id(self.key)?;
            while self.swap.values().any(|v| *v == val) {
                val = db.find_next_saga_id(self.key)?;
            }
            return Ok(val);
        }
        let gid = Self::clean(gid);
        if let Some(val) = self.swap.get(&gid) {
            return Ok(val.clone());
        }
        let formatted_gid = db.id2user_format(self.key, &gid)?;
        let new_val = if db.has_saga_id(self.key, &formatted_gid)
            || self.swap.values().any(|v| *v == formatted_gid)
        {
            let mut val = db.find_next_saga_id(self.key)?;
            while self.swap.values().any(|v| *v == val) {
                val = db.find_next_saga_id(self.key)?;
            }
            val
        } else {
            formatted_gid
        };
        self.swap.insert(gid, new_val.clone());
        Ok(new_val)
    }

    /// A new ID for a record of the file whose cross-reference another record of its kind already has, kept under a name that no cross-reference can have ("I1@ (2)"): what refers to `gid` keeps meaning the first one. No Gramps counterpart: Gramps reads both into one object.
    pub fn another(&mut self, db: &mut saga_db::DbGeneric, gid: &str) -> Result<String, DbError> {
        let gid = Self::clean(gid);
        let name = (2..)
            .map(|n| format!("{gid}@ ({n})"))
            .find(|name| !self.swap.contains_key(name))
            .expect("numbers have no end");
        let id = self.get(db, "")?;
        self.swap.insert(name, id.clone());
        Ok(id)
    }

    /// `clean`: the cross-reference without its `@`.
    pub fn clean(gid: &str) -> String {
        let temp = crate::pyconv::py_strip(gid);
        let chars: Vec<char> = temp.chars().collect();
        if chars.len() > 1 && chars[0] == '@' && chars[chars.len() - 1] == '@' {
            return chars[1..chars.len() - 1].iter().collect();
        }
        temp.to_owned()
    }

    /// `map`.
    pub fn map(&self) -> &IndexMap<String, String> {
        &self.swap
    }
}
