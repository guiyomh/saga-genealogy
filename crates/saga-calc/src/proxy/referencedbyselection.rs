//! Port of gramps/gen/proxy/referencedbyselection.py: a proxy that shows the objects a selection of people references, directly or through a chain of references.
//!
//! The references are followed once, when the proxy is made ([`ReferencedBySelectionProxyDb::new`]), from a queue taken from its end, as Gramps does. Where Gramps' wrapped database returns `None` for an object a proxy below hides, Saga's returns a `HandleError`: the proxy tells the two apart by asking the base database whether it has the handle, so a hidden object is skipped and a missing one raises, as in Gramps. `process_object` raises the `AttributeError` of an unknown class (a note link to `gramps://Tag/handle/…`), and a note link that is not of the form `gramps://class/property/value` the `ValueError` of Python's unpacking, as Gramps' `__init__` does. Kept from Gramps: `process_place` records the tags of the last place enclosing the place, not its own (Gramps rebinds `place` in its loop), and raises when that place is hidden; with `all_people` false, the people restricted to are those referenced before the queue is processed, none, so every person is followed and only the people another object references are shown.

use std::collections::HashSet;
use std::fmt;

use saga_db::DbError;
use saga_model::address::Address;
use saga_model::attribute::Attribute;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::family::Family;
use saga_model::ldsord::LdsOrd;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::personref::PersonRef;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_model::styledtexttagtype::StyleValue;

use crate::dbread::ReadDb;
use crate::proxy::proxybase::{ProxyDbBase, basedb};

/// What making the proxy raises.
#[derive(Debug)]
pub enum RefSelError {
    /// The `HandleError` of the wrapped database.
    Db(DbError),
    /// `AttributeError`: a reference to an unknown class, or a link tag whose value is not a string.
    Attribute(String),
    /// `ValueError`: a link that does not split into a class, a property and a value.
    Value(String),
}

impl fmt::Display for RefSelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RefSelError::Db(err) => write!(f, "{err}"),
            RefSelError::Attribute(msg) => write!(f, "AttributeError: {msg}"),
            RefSelError::Value(msg) => write!(f, "ValueError: {msg}"),
        }
    }
}

impl std::error::Error for RefSelError {}

impl From<DbError> for RefSelError {
    fn from(err: DbError) -> Self {
        RefSelError::Db(err)
    }
}

/// `self.referenced`: the handles of each class the selection references.
#[derive(Debug, Default, Clone)]
struct Referenced {
    person: HashSet<Handle>,
    family: HashSet<Handle>,
    event: HashSet<Handle>,
    place: HashSet<Handle>,
    source: HashSet<Handle>,
    citation: HashSet<Handle>,
    repository: HashSet<Handle>,
    media: HashSet<Handle>,
    note: HashSet<Handle>,
    tag: HashSet<Handle>,
}

impl Referenced {
    /// `self.referenced[class_name]`, `None` for a class it has no key for.
    fn get(&self, class_name: &str) -> Option<&HashSet<Handle>> {
        Some(match class_name {
            "Person" => &self.person,
            "Family" => &self.family,
            "Event" => &self.event,
            "Place" => &self.place,
            "Source" => &self.source,
            "Citation" => &self.citation,
            "Repository" => &self.repository,
            "Media" => &self.media,
            "Note" => &self.note,
            "Tag" => &self.tag,
            _ => return None,
        })
    }
}

/// `ReferencedBySelectionProxyDb`.
pub struct ReferencedBySelectionProxyDb<'a> {
    db: &'a dyn ReadDb,
    referenced: Referenced,
}

impl fmt::Debug for ReferencedBySelectionProxyDb<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReferencedBySelectionProxyDb")
            .field("referenced", &self.referenced)
            .finish_non_exhaustive()
    }
}

impl<'a> ReferencedBySelectionProxyDb<'a> {
    /// `ReferencedBySelectionProxyDb(dbase, all_people)`: with `all_people`, every person and what they reference; without, the people something references and what they reference.
    pub fn new(db: &'a dyn ReadDb, all_people: bool) -> Result<Self, RefSelError> {
        let mut walker = Walker {
            db,
            referenced: Referenced::default(),
            restricted_to: None,
            queue: Vec::new(),
        };
        if all_people {
            let restricted: Vec<Handle> = db.iter_person_handles().collect();
            for handle in &restricted {
                if !handle.is_empty() {
                    walker.queue_object("Person", handle.clone(), true);
                }
            }
            walker.restricted_to = Some(restricted.into_iter().collect());
        } else {
            for person in db.iter_people() {
                let person = person?;
                walker.queue_object("Person", person.handle.clone().unwrap_or_default(), false);
            }
            // The people referenced so far: none, the queue being processed below.
            let restricted = walker.referenced.person.clone();
            walker.referenced = Referenced::default();
            for handle in &restricted {
                if !handle.is_empty() {
                    walker.queue_object("Person", handle.clone(), true);
                }
            }
            walker.restricted_to = Some(restricted);
        }
        while let Some((class_name, handle, reference)) = walker.queue.pop() {
            walker.process_object(&class_name, &handle, reference)?;
        }
        Ok(ReferencedBySelectionProxyDb {
            db,
            referenced: walker.referenced,
        })
    }
}

/// The state of `__init__` while it follows the references.
struct Walker<'a> {
    db: &'a dyn ReadDb,
    referenced: Referenced,
    restricted_to: Option<HashSet<Handle>>,
    queue: Vec<(String, Handle, bool)>,
}

/// The object of a `get_X_from_handle` of the wrapped database: `None` for one a proxy below hides, which the base database has.
fn found<T>(
    result: Result<T, DbError>,
    hidden: impl FnOnce() -> bool,
) -> Result<Option<T>, DbError> {
    match result {
        Ok(obj) => Ok(Some(obj)),
        Err(_) if hidden() => Ok(None),
        Err(err) => Err(err),
    }
}

macro_rules! getter {
    ($name:ident, $ty:ty, $get:ident, $has:ident) => {
        fn $name(&self, handle: &str) -> Result<Option<$ty>, DbError> {
            found(self.db.$get(handle), || basedb(self.db).$has(handle))
        }
    };
}

/// The handle of a reference, `""` for none.
fn ref_handle(r: &Option<Handle>) -> &str {
    r.as_deref().unwrap_or_default()
}

impl Walker<'_> {
    getter!(
        get_person,
        Person,
        get_person_from_handle,
        has_person_handle
    );
    getter!(
        get_family,
        Family,
        get_family_from_handle,
        has_family_handle
    );
    getter!(get_event, Event, get_event_from_handle, has_event_handle);
    getter!(get_place, Place, get_place_from_handle, has_place_handle);
    getter!(
        get_source,
        Source,
        get_source_from_handle,
        has_source_handle
    );
    getter!(
        get_citation,
        Citation,
        get_citation_from_handle,
        has_citation_handle
    );
    getter!(
        get_repository,
        Repository,
        get_repository_from_handle,
        has_repository_handle
    );
    getter!(get_media, Media, get_media_from_handle, has_media_handle);
    getter!(get_note, Note, get_note_from_handle, has_note_handle);

    /// `queue_object`.
    fn queue_object(&mut self, obj_type: &str, handle: Handle, reference: bool) {
        self.queue.push((obj_type.to_owned(), handle, reference));
    }

    /// `process_object`.
    fn process_object(
        &mut self,
        class_name: &str,
        handle: &str,
        reference: bool,
    ) -> Result<(), RefSelError> {
        match class_name {
            "Person" => {
                if let Some(obj) = self.get_person(handle)? {
                    self.process_person(&obj, reference)?;
                }
            }
            "Family" => {
                if let Some(obj) = self.get_family(handle)? {
                    self.process_family(&obj)?;
                }
            }
            "Event" => {
                if let Some(obj) = self.get_event(handle)? {
                    self.process_event(&obj)?;
                }
            }
            "Place" => {
                if let Some(obj) = self.get_place(handle)? {
                    self.process_place(&obj)?;
                }
            }
            "Source" => {
                if let Some(obj) = self.get_source(handle)? {
                    self.process_source(&obj)?;
                }
            }
            "Citation" => {
                if let Some(obj) = self.get_citation(handle)? {
                    self.process_citation(&obj)?;
                }
            }
            "Repository" => {
                if let Some(obj) = self.get_repository(handle)? {
                    self.process_repository(&obj)?;
                }
            }
            "Media" => {
                if let Some(obj) = self.get_media(handle)? {
                    self.process_media(&obj)?;
                }
            }
            "Note" => {
                if let Some(obj) = self.get_note(handle)? {
                    self.process_note(&obj)?;
                }
            }
            _ => {
                return Err(RefSelError::Attribute(format!(
                    "unknown class: '{class_name}'"
                )));
            }
        }
        Ok(())
    }

    /// `process_person`.
    fn process_person(&mut self, person: &Person, reference: bool) -> Result<(), RefSelError> {
        let handle = reference_handle(&person.handle);
        if self.referenced.person.contains(handle) {
            return Ok(());
        }
        if let Some(restricted) = &self.restricted_to
            && !restricted.is_empty()
            && !restricted.contains(handle)
        {
            return Ok(());
        }
        if reference {
            self.referenced.person.insert(handle.to_owned());
        }
        for (class_name, backlink) in self
            .db
            .find_backlink_handles(handle, Some(&["Person", "Family"]))
        {
            self.queue_object(&class_name, backlink, true);
        }
        self.process_name(&person.primary_name)?;
        for family_handle in person.family_list.iter().chain(&person.parent_family_list) {
            if let Some(family) = self.get_family(family_handle)? {
                self.queue_object("Family", family.handle.unwrap_or_default(), true);
            }
        }
        for name in &person.alternate_names {
            self.process_name(name)?;
        }
        for event_ref in &person.event_ref_list {
            if self.get_event(ref_handle(&event_ref.r#ref))?.is_some() {
                self.process_event_ref(event_ref)?;
            }
        }
        self.process_addresses(&person.address_list)?;
        self.process_attributes(&person.attribute_list)?;
        self.process_citation_ref_list(&person.citation_list)?;
        self.process_media_ref_list(&person.media_list)?;
        self.process_lds_ords(&person.lds_ord_list)?;
        self.process_notes(&person.note_list)?;
        self.process_associations(&person.person_ref_list)?;
        self.process_tags(&person.tag_list);
        Ok(())
    }

    /// `process_family`.
    fn process_family(&mut self, family: &Family) -> Result<(), RefSelError> {
        let handle = reference_handle(&family.handle);
        if self.referenced.family.contains(handle) {
            return Ok(());
        }
        self.referenced.family.insert(handle.to_owned());
        if let Some(mother) = family.mother_handle.as_ref().filter(|h| !h.is_empty()) {
            self.queue_object("Person", mother.clone(), true);
        }
        if let Some(father) = family.father_handle.as_ref().filter(|h| !h.is_empty()) {
            self.queue_object("Person", father.clone(), true);
        }
        for child_ref in &family.child_ref_list {
            self.queue_object("Person", child_ref.r#ref.clone().unwrap_or_default(), true);
            self.process_notes(&child_ref.note_list)?;
            self.process_citation_ref_list(&child_ref.citation_list)?;
        }
        for event_ref in &family.event_ref_list {
            if self.get_event(ref_handle(&event_ref.r#ref))?.is_some() {
                self.process_event_ref(event_ref)?;
            }
        }
        self.process_citation_ref_list(&family.citation_list)?;
        self.process_notes(&family.note_list)?;
        self.process_media_ref_list(&family.media_list)?;
        self.process_attributes(&family.attribute_list)?;
        self.process_lds_ords(&family.lds_ord_list)?;
        self.process_tags(&family.tag_list);
        Ok(())
    }

    /// `process_event`.
    fn process_event(&mut self, event: &Event) -> Result<(), RefSelError> {
        let handle = reference_handle(&event.handle);
        if self.referenced.event.contains(handle) {
            return Ok(());
        }
        self.referenced.event.insert(handle.to_owned());
        self.process_citation_ref_list(&event.citation_list)?;
        self.process_notes(&event.note_list)?;
        self.process_media_ref_list(&event.media_list)?;
        self.process_attributes(&event.attribute_list)?;
        if !event.place.is_empty()
            && let Some(place) = self.get_place(&event.place)?
        {
            self.process_place(&place)?;
        }
        self.process_tags(&event.tag_list);
        Ok(())
    }

    /// `process_place`.
    fn process_place(&mut self, place: &Place) -> Result<(), RefSelError> {
        let handle = reference_handle(&place.handle);
        if self.referenced.place.contains(handle) {
            return Ok(());
        }
        self.referenced.place.insert(handle.to_owned());
        self.process_citation_ref_list(&place.citation_list)?;
        self.process_notes(&place.note_list)?;
        self.process_media_ref_list(&place.media_list)?;
        // Gramps rebinds `place` to each enclosing place it reads, then records the tags of the last one, or raises when the last one is hidden (`None`).
        let mut last = Some(place.clone());
        for placeref in &place.placeref_list {
            let enclosing = self.get_place(ref_handle(&placeref.r#ref))?;
            if let Some(enclosing) = &enclosing {
                self.process_place(enclosing)?;
            }
            last = enclosing;
        }
        match last {
            Some(last) => self.process_tags(&last.tag_list),
            None => {
                return Err(RefSelError::Attribute(
                    "'NoneType' object has no attribute 'get_tag_list'".to_owned(),
                ));
            }
        }
        Ok(())
    }

    /// `process_source`.
    fn process_source(&mut self, source: &Source) -> Result<(), RefSelError> {
        let handle = reference_handle(&source.handle);
        if self.referenced.source.contains(handle) {
            return Ok(());
        }
        self.referenced.source.insert(handle.to_owned());
        for repo_ref in &source.reporef_list {
            self.process_notes(&repo_ref.note_list)?;
            if let Some(repo) = self.get_repository(ref_handle(&repo_ref.r#ref))? {
                self.process_repository(&repo)?;
            }
        }
        self.process_media_ref_list(&source.media_list)?;
        self.process_notes(&source.note_list)?;
        self.process_tags(&source.tag_list);
        Ok(())
    }

    /// `process_citation`.
    fn process_citation(&mut self, citation: &Citation) -> Result<(), RefSelError> {
        let handle = reference_handle(&citation.handle);
        if self.referenced.citation.contains(handle) {
            return Ok(());
        }
        self.referenced.citation.insert(handle.to_owned());
        if let Some(source_handle) = citation.source_handle.as_ref().filter(|h| !h.is_empty())
            && let Some(source) = self.get_source(source_handle)?
        {
            self.process_source(&source)?;
        }
        self.process_media_ref_list(&citation.media_list)?;
        self.process_notes(&citation.note_list)?;
        self.process_tags(&citation.tag_list);
        Ok(())
    }

    /// `process_repository`.
    fn process_repository(&mut self, repository: &Repository) -> Result<(), RefSelError> {
        let handle = reference_handle(&repository.handle);
        if self.referenced.repository.contains(handle) {
            return Ok(());
        }
        self.referenced.repository.insert(handle.to_owned());
        self.process_notes(&repository.note_list)?;
        self.process_addresses(&repository.address_list)?;
        self.process_tags(&repository.tag_list);
        Ok(())
    }

    /// `process_media`.
    fn process_media(&mut self, media: &Media) -> Result<(), RefSelError> {
        let handle = reference_handle(&media.handle);
        if self.referenced.media.contains(handle) {
            return Ok(());
        }
        self.referenced.media.insert(handle.to_owned());
        self.process_citation_ref_list(&media.citation_list)?;
        self.process_attributes(&media.attribute_list)?;
        self.process_notes(&media.note_list)?;
        self.process_tags(&media.tag_list);
        Ok(())
    }

    /// `process_note`: the note, and the objects its `gramps://` links name by handle.
    fn process_note(&mut self, note: &Note) -> Result<(), RefSelError> {
        let handle = reference_handle(&note.handle);
        if self.referenced.note.contains(handle) {
            return Ok(());
        }
        self.referenced.note.insert(handle.to_owned());
        for tag in &note.text.tags {
            if tag.name == "Link" {
                let value = match &tag.value {
                    Some(StyleValue::Str(value)) => value,
                    Some(StyleValue::Bool(_)) => {
                        return Err(RefSelError::Attribute(
                            "'bool' object has no attribute 'startswith'".to_owned(),
                        ));
                    }
                    Some(StyleValue::Int(_)) => {
                        return Err(RefSelError::Attribute(
                            "'int' object has no attribute 'startswith'".to_owned(),
                        ));
                    }
                    None => {
                        return Err(RefSelError::Attribute(
                            "'NoneType' object has no attribute 'startswith'".to_owned(),
                        ));
                    }
                };
                if let Some(link) = value.strip_prefix("gramps://") {
                    let parts: Vec<&str> = link.splitn(3, '/').collect();
                    let [obj_class, prop, value] = parts[..] else {
                        return Err(RefSelError::Value(format!(
                            "not enough values to unpack (expected 3, got {})",
                            parts.len()
                        )));
                    };
                    if prop == "handle" {
                        self.queue_object(obj_class, value.to_owned(), true);
                    }
                }
            }
        }
        self.process_tags(&note.tag_list);
        Ok(())
    }

    /// `process_notes`.
    fn process_notes(&mut self, note_list: &[Handle]) -> Result<(), RefSelError> {
        for note_handle in note_list {
            if !note_handle.is_empty()
                && let Some(note) = self.get_note(note_handle)?
            {
                self.process_note(&note)?;
            }
        }
        Ok(())
    }

    /// `process_tags`: the tags the object references.
    fn process_tags(&mut self, tag_list: &[Handle]) {
        for tag_handle in tag_list {
            self.referenced.tag.insert(tag_handle.clone());
        }
    }

    /// `process_name`.
    fn process_name(&mut self, name: &Name) -> Result<(), RefSelError> {
        self.process_citation_ref_list(&name.citation_list)?;
        self.process_notes(&name.note_list)
    }

    /// `process_addresses` and `process_address`.
    fn process_addresses(&mut self, address_list: &[Address]) -> Result<(), RefSelError> {
        for address in address_list {
            self.process_citation_ref_list(&address.citation_list)?;
            self.process_notes(&address.note_list)?;
        }
        Ok(())
    }

    /// `process_attributes`.
    fn process_attributes(&mut self, attribute_list: &[Attribute]) -> Result<(), RefSelError> {
        for attribute in attribute_list {
            self.process_notes(&attribute.note_list)?;
            self.process_citation_ref_list(&attribute.citation_list)?;
        }
        Ok(())
    }

    /// `process_citation_ref_list`.
    fn process_citation_ref_list(&mut self, citation_list: &[Handle]) -> Result<(), RefSelError> {
        for handle in citation_list {
            if !handle.is_empty()
                && let Some(citation) = self.get_citation(handle)?
            {
                self.process_citation(&citation)?;
            }
        }
        Ok(())
    }

    /// `process_media_ref_list`.
    fn process_media_ref_list(&mut self, media_list: &[MediaRef]) -> Result<(), RefSelError> {
        for media_ref in media_list {
            self.process_notes(&media_ref.note_list)?;
            self.process_attributes(&media_ref.attribute_list)?;
            self.process_citation_ref_list(&media_ref.citation_list)?;
            if let Some(media) = self.get_media(ref_handle(&media_ref.r#ref))? {
                self.process_media(&media)?;
            }
        }
        Ok(())
    }

    /// `process_lds_ords` and `process_lds_ord`.
    fn process_lds_ords(&mut self, lds_ord_list: &[LdsOrd]) -> Result<(), RefSelError> {
        for lds_ord in lds_ord_list {
            if let Some(fam_handle) = lds_ord.famc.as_ref().filter(|h| !h.is_empty())
                && self.get_family(fam_handle)?.is_some()
            {
                self.queue_object("Family", fam_handle.clone(), true);
            }
            if !lds_ord.place.is_empty()
                && let Some(place) = self.get_place(&lds_ord.place)?
            {
                self.process_place(&place)?;
            }
            self.process_citation_ref_list(&lds_ord.citation_list)?;
            self.process_notes(&lds_ord.note_list)?;
        }
        Ok(())
    }

    /// `process_associations`.
    fn process_associations(&mut self, person_ref_list: &[PersonRef]) -> Result<(), RefSelError> {
        for person_ref in person_ref_list {
            self.process_citation_ref_list(&person_ref.citation_list)?;
            self.process_notes(&person_ref.note_list)?;
            if let Some(person) = self.get_person(ref_handle(&person_ref.r#ref))? {
                self.queue_object("Person", person.handle.unwrap_or_default(), true);
            }
        }
        Ok(())
    }

    /// `process_event_ref`.
    fn process_event_ref(&mut self, event_ref: &EventRef) -> Result<(), RefSelError> {
        self.process_notes(&event_ref.note_list)?;
        self.process_attributes(&event_ref.attribute_list)?;
        if let Some(event) = self.get_event(ref_handle(&event_ref.r#ref))? {
            self.process_event(&event)?;
        }
        Ok(())
    }
}

/// The handle of a primary object, `""` for none.
fn reference_handle(handle: &Option<Handle>) -> &str {
    handle.as_deref().unwrap_or_default()
}

impl ProxyDbBase for ReferencedBySelectionProxyDb<'_> {
    fn db(&self) -> &dyn ReadDb {
        self.db
    }

    fn include_person(&self, handle: &str) -> bool {
        self.referenced.person.contains(handle)
    }

    fn include_place(&self, handle: &str) -> bool {
        self.referenced.place.contains(handle)
    }

    fn include_family(&self, handle: &str) -> bool {
        self.referenced.family.contains(handle)
    }

    fn include_media(&self, handle: &str) -> bool {
        self.referenced.media.contains(handle)
    }

    fn include_event(&self, handle: &str) -> bool {
        self.referenced.event.contains(handle)
    }

    fn include_source(&self, handle: &str) -> bool {
        self.referenced.source.contains(handle)
    }

    fn include_citation(&self, handle: &str) -> bool {
        self.referenced.citation.contains(handle)
    }

    fn include_repository(&self, handle: &str) -> bool {
        self.referenced.repository.contains(handle)
    }

    fn include_note(&self, handle: &str) -> bool {
        self.referenced.note.contains(handle)
    }

    fn include_tag(&self, handle: &str) -> bool {
        self.referenced.tag.contains(handle)
    }

    /// `find_backlink_handles`: the wrapped database's, of the objects the selection references.
    fn find_backlink_handles(
        &self,
        handle: &str,
        include_classes: Option<&[&str]>,
    ) -> Vec<(String, Handle)> {
        self.db
            .find_backlink_handles(handle, include_classes)
            .into_iter()
            .filter(|(objclass, handle)| {
                self.referenced
                    .get(objclass)
                    .is_some_and(|set| set.contains(handle))
            })
            .collect()
    }
}
