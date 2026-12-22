//! Port of gramps/gen/proxy/filter.py: a proxy that shows only the people, events and notes that filters match, the families of those people, and removes the references to what it hides.
//!
//! Deviations (`port/notes.md`, M6): the matching handles are kept in sorted sets, so `get_person_handles`, `iter_people` and the other lists of people, families, events and notes are in handle order, where Gramps gives the order of a Python `set`; the `user` argument, which only reports progress, is not ported; a filter that fails makes [`FilterProxyDb::new`] return its error, where Gramps raises it from `__init__`; `get_<type>_from_gramps_id` reads the object of that ID in the wrapped database and gives it as `get_<type>_from_handle` does, where Gramps calls `get_raw_<type>_from_id_data`, a method its databases do not have, and raises `AttributeError`.

use std::collections::BTreeSet;

use saga_db::DbError;
use saga_model::address::Address;
use saga_model::attribute::Attribute;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::src::Source;

use crate::dbread::{DbIter, ReadDb};
use crate::filters::{Error, GenericFilter};
use crate::proxy::proxybase::{ProxyDbBase, hidden};

/// `FilterProxyDb`: a database that shows what the person, event and note filters match.
pub struct FilterProxyDb<'a> {
    db: &'a dyn ReadDb,
    plist: BTreeSet<Handle>,
    elist: BTreeSet<Handle>,
    nlist: BTreeSet<Handle>,
    flist: BTreeSet<Handle>,
}

impl std::fmt::Debug for FilterProxyDb<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FilterProxyDb")
            .field("plist", &self.plist.len())
            .field("elist", &self.elist.len())
            .field("nlist", &self.nlist.len())
            .field("flist", &self.flist.len())
            .finish()
    }
}

/// The handles a filter matches among `handles`, or all of them without a filter.
fn matching(
    db: &dyn ReadDb,
    filter: Option<&GenericFilter>,
    handles: Vec<Handle>,
) -> Result<BTreeSet<Handle>, Error> {
    match filter {
        Some(filter) => Ok(filter
            .apply(db, Some(&handles), false)?
            .into_iter()
            .collect()),
        None => Ok(handles.into_iter().collect()),
    }
}

impl<'a> FilterProxyDb<'a> {
    /// `FilterProxyDb(db, person_filter, event_filter, note_filter)`.
    pub fn new(
        db: &'a dyn ReadDb,
        person_filter: Option<&GenericFilter>,
        event_filter: Option<&GenericFilter>,
        note_filter: Option<&GenericFilter>,
    ) -> Result<Self, Error> {
        let plist = matching(db, person_filter, db.iter_person_handles().collect())?;
        let elist = matching(db, event_filter, db.iter_event_handles().collect())?;
        let nlist = matching(db, note_filter, db.iter_note_handles().collect())?;
        let mut flist = BTreeSet::new();
        for handle in &plist {
            let person = db.get_person_from_handle(handle)?;
            flist.extend(person.family_list.iter().cloned());
            flist.extend(person.parent_family_list.iter().cloned());
        }
        Ok(FilterProxyDb {
            db,
            plist,
            elist,
            nlist,
            flist,
        })
    }

    /// `sanitize_notebase`: keep the notes the note filter matches.
    fn sanitize_notebase(&self, note_list: &mut Vec<Handle>) {
        note_list.retain(|note| self.nlist.contains(note));
    }

    /// `sanitize_addressbase`.
    fn sanitize_addressbase(&self, addresses: &mut [Address]) {
        for address in addresses {
            self.sanitize_notebase(&mut address.note_list);
        }
    }

    /// The notes of attributes.
    fn sanitize_attributes(&self, attributes: &mut [Attribute]) {
        for attribute in attributes {
            self.sanitize_notebase(&mut attribute.note_list);
        }
    }

    /// The notes of media references and of their attributes.
    fn sanitize_media_refs(&self, media_refs: &mut [MediaRef]) {
        for media_ref in media_refs {
            self.sanitize_notebase(&mut media_ref.note_list);
            self.sanitize_attributes(&mut media_ref.attribute_list);
        }
    }

    /// `sanitize_person`: the notes of the person and of its parts.
    fn sanitize_person(&self, person: &mut Person) {
        self.sanitize_notebase(&mut person.note_list);
        self.sanitize_addressbase(&mut person.address_list);
        self.sanitize_notebase(&mut person.primary_name.note_list);
        for name in &mut person.alternate_names {
            self.sanitize_notebase(&mut name.note_list);
        }
        self.sanitize_attributes(&mut person.attribute_list);
        for event_ref in &mut person.event_ref_list {
            self.sanitize_notebase(&mut event_ref.note_list);
            self.sanitize_attributes(&mut event_ref.attribute_list);
        }
        self.sanitize_media_refs(&mut person.media_list);
        for lds_ord in &mut person.lds_ord_list {
            self.sanitize_notebase(&mut lds_ord.note_list);
        }
        for person_ref in &mut person.person_ref_list {
            self.sanitize_notebase(&mut person_ref.note_list);
        }
    }

    fn in_set(set: &BTreeSet<Handle>, handle: Option<&Handle>) -> bool {
        handle.is_some_and(|h| set.contains(h))
    }

    /// `get_person_from_handle`, with Gramps' `None`.
    fn person(&self, handle: &str) -> Result<Option<Person>, DbError> {
        if !self.plist.contains(handle) {
            return Ok(None);
        }
        let mut person = self.db.get_person_from_handle(handle)?;
        person
            .person_ref_list
            .retain(|r| Self::in_set(&self.plist, r.r#ref.as_ref()));
        person.family_list.retain(|h| self.flist.contains(h));
        person.parent_family_list.retain(|h| self.flist.contains(h));
        // Gramps keeps the birth and death references by identity: a kept reference is found again with `is_equal`, and the index of one that is dropped is left as it was.
        let bref = person.get_birth_ref().cloned();
        let dref = person.get_death_ref().cloned();
        let keep_birth = bref
            .as_ref()
            .is_some_and(|r| Self::in_set(&self.elist, r.r#ref.as_ref()));
        let keep_death = dref
            .as_ref()
            .is_some_and(|r| Self::in_set(&self.elist, r.r#ref.as_ref()));
        person
            .event_ref_list
            .retain(|r| Self::in_set(&self.elist, r.r#ref.as_ref()));
        if keep_birth {
            person.set_birth_ref(bref);
        }
        if keep_death {
            person.set_death_ref(dref);
        }
        self.sanitize_person(&mut person);
        Ok(Some(person))
    }

    /// `get_family_from_handle`, with Gramps' `None`.
    fn family(&self, handle: &str) -> Result<Option<Family>, DbError> {
        if !self.flist.contains(handle) {
            return Ok(None);
        }
        let mut family = self.db.get_family_from_handle(handle)?;
        family
            .event_ref_list
            .retain(|r| Self::in_set(&self.elist, r.r#ref.as_ref()));
        if !Self::in_set(&self.plist, family.father_handle.as_ref()) {
            family.father_handle = None;
        }
        if !Self::in_set(&self.plist, family.mother_handle.as_ref()) {
            family.mother_handle = None;
        }
        family
            .child_ref_list
            .retain(|r| Self::in_set(&self.plist, r.r#ref.as_ref()));
        for child_ref in &mut family.child_ref_list {
            self.sanitize_notebase(&mut child_ref.note_list);
        }
        self.sanitize_notebase(&mut family.note_list);
        self.sanitize_attributes(&mut family.attribute_list);
        for event_ref in &mut family.event_ref_list {
            self.sanitize_notebase(&mut event_ref.note_list);
            self.sanitize_attributes(&mut event_ref.attribute_list);
        }
        self.sanitize_media_refs(&mut family.media_list);
        for lds_ord in &mut family.lds_ord_list {
            self.sanitize_notebase(&mut lds_ord.note_list);
        }
        Ok(Some(family))
    }

    /// `get_event_from_handle`, with Gramps' `None`.
    fn event(&self, handle: &str) -> Result<Option<Event>, DbError> {
        if !self.elist.contains(handle) {
            return Ok(None);
        }
        let mut event = self.db.get_event_from_handle(handle)?;
        self.sanitize_notebase(&mut event.note_list);
        Ok(Some(event))
    }

    /// `get_note_from_handle`, with Gramps' `None`.
    fn note(&self, handle: &str) -> Result<Option<Note>, DbError> {
        if !self.nlist.contains(handle) {
            return Ok(None);
        }
        self.db.get_note_from_handle(handle).map(Some)
    }
}

/// Gramps' `None` as the `HandleError` of a hidden object.
fn or_hidden<T>(obj: Result<Option<T>, DbError>, handle: &str) -> Result<T, DbError> {
    obj?.ok_or_else(|| hidden(handle))
}

impl ProxyDbBase for FilterProxyDb<'_> {
    /// `get_person_handles` and `get_family_handles` of gramps/gen/proxy/filter.py ignore `sort_handles` ("FIXME: plist is not a sorted list of handles"), as the base proxy does for the other classes: every list is the proxy's own, unsorted.
    fn get_handles_sorted(
        &self,
        key: saga_db::dbconst::ObjKey,
        _locale: &crate::grampslocale::GrampsLocale,
    ) -> Vec<Handle> {
        use saga_db::dbconst::ObjKey;
        match key {
            ObjKey::Person => ProxyDbBase::get_person_handles(self),
            ObjKey::Family => ProxyDbBase::get_family_handles(self),
            ObjKey::Event => ProxyDbBase::get_event_handles(self),
            ObjKey::Place => ProxyDbBase::get_place_handles(self),
            ObjKey::Source => ProxyDbBase::get_source_handles(self),
            ObjKey::Citation => ProxyDbBase::get_citation_handles(self),
            ObjKey::Media => ProxyDbBase::get_media_handles(self),
            ObjKey::Repository => ProxyDbBase::get_repository_handles(self),
            ObjKey::Note => ProxyDbBase::get_note_handles(self),
            ObjKey::Tag => ProxyDbBase::get_tag_handles(self),
        }
    }

    fn db(&self) -> &dyn ReadDb {
        self.db
    }

    fn include_person(&self, handle: &str) -> bool {
        self.plist.contains(handle)
    }

    fn include_family(&self, handle: &str) -> bool {
        self.flist.contains(handle)
    }

    fn include_event(&self, handle: &str) -> bool {
        self.elist.contains(handle)
    }

    fn include_note(&self, handle: &str) -> bool {
        self.nlist.contains(handle)
    }

    fn get_person_from_handle(&self, handle: &str) -> Result<Person, DbError> {
        or_hidden(self.person(handle), handle)
    }

    fn get_family_from_handle(&self, handle: &str) -> Result<Family, DbError> {
        or_hidden(self.family(handle), handle)
    }

    fn get_event_from_handle(&self, handle: &str) -> Result<Event, DbError> {
        or_hidden(self.event(handle), handle)
    }

    fn get_note_from_handle(&self, handle: &str) -> Result<Note, DbError> {
        or_hidden(self.note(handle), handle)
    }

    fn get_source_from_handle(&self, handle: &str) -> Result<Source, DbError> {
        let mut source = self.db.get_source_from_handle(handle)?;
        self.sanitize_notebase(&mut source.note_list);
        self.sanitize_media_refs(&mut source.media_list);
        for repo_ref in &mut source.reporef_list {
            self.sanitize_notebase(&mut repo_ref.note_list);
        }
        Ok(source)
    }

    fn get_citation_from_handle(&self, handle: &str) -> Result<Citation, DbError> {
        let mut citation = self.db.get_citation_from_handle(handle)?;
        self.sanitize_notebase(&mut citation.note_list);
        Ok(citation)
    }

    fn get_media_from_handle(&self, handle: &str) -> Result<Media, DbError> {
        let mut media = self.db.get_media_from_handle(handle)?;
        self.sanitize_notebase(&mut media.note_list);
        self.sanitize_attributes(&mut media.attribute_list);
        Ok(media)
    }

    fn get_place_from_handle(&self, handle: &str) -> Result<Place, DbError> {
        let mut place = self.db.get_place_from_handle(handle)?;
        self.sanitize_notebase(&mut place.note_list);
        self.sanitize_media_refs(&mut place.media_list);
        Ok(place)
    }

    fn get_repository_from_handle(&self, handle: &str) -> Result<Repository, DbError> {
        let mut repository = self.db.get_repository_from_handle(handle)?;
        self.sanitize_notebase(&mut repository.note_list);
        self.sanitize_addressbase(&mut repository.address_list);
        Ok(repository)
    }

    fn get_person_from_gramps_id(&self, gramps_id: &str) -> Result<Option<Person>, DbError> {
        match self.db.get_person_from_gramps_id(gramps_id)? {
            Some(Person {
                handle: Some(handle),
                ..
            }) => self.person(&handle),
            _ => Ok(None),
        }
    }

    fn get_family_from_gramps_id(&self, gramps_id: &str) -> Result<Option<Family>, DbError> {
        match self.db.get_family_from_gramps_id(gramps_id)? {
            Some(Family {
                handle: Some(handle),
                ..
            }) => self.family(&handle),
            _ => Ok(None),
        }
    }

    fn get_event_from_gramps_id(&self, gramps_id: &str) -> Result<Option<Event>, DbError> {
        match self.db.get_event_from_gramps_id(gramps_id)? {
            Some(Event {
                handle: Some(handle),
                ..
            }) => self.event(&handle),
            _ => Ok(None),
        }
    }

    fn get_note_from_gramps_id(&self, gramps_id: &str) -> Result<Option<Note>, DbError> {
        match self.db.get_note_from_gramps_id(gramps_id)? {
            Some(Note {
                handle: Some(handle),
                ..
            }) => self.note(&handle),
            _ => Ok(None),
        }
    }

    fn get_place_from_gramps_id(&self, gramps_id: &str) -> Result<Option<Place>, DbError> {
        match self.db.get_place_from_gramps_id(gramps_id)? {
            Some(Place {
                handle: Some(handle),
                ..
            }) => ProxyDbBase::get_place_from_handle(self, &handle).map(Some),
            _ => Ok(None),
        }
    }

    fn get_source_from_gramps_id(&self, gramps_id: &str) -> Result<Option<Source>, DbError> {
        match self.db.get_source_from_gramps_id(gramps_id)? {
            Some(Source {
                handle: Some(handle),
                ..
            }) => ProxyDbBase::get_source_from_handle(self, &handle).map(Some),
            _ => Ok(None),
        }
    }

    fn get_citation_from_gramps_id(&self, gramps_id: &str) -> Result<Option<Citation>, DbError> {
        match self.db.get_citation_from_gramps_id(gramps_id)? {
            Some(Citation {
                handle: Some(handle),
                ..
            }) => ProxyDbBase::get_citation_from_handle(self, &handle).map(Some),
            _ => Ok(None),
        }
    }

    fn get_media_from_gramps_id(&self, gramps_id: &str) -> Result<Option<Media>, DbError> {
        match self.db.get_media_from_gramps_id(gramps_id)? {
            Some(Media {
                handle: Some(handle),
                ..
            }) => ProxyDbBase::get_media_from_handle(self, &handle).map(Some),
            _ => Ok(None),
        }
    }

    fn get_repository_from_gramps_id(
        &self,
        gramps_id: &str,
    ) -> Result<Option<Repository>, DbError> {
        match self.db.get_repository_from_gramps_id(gramps_id)? {
            Some(Repository {
                handle: Some(handle),
                ..
            }) => ProxyDbBase::get_repository_from_handle(self, &handle).map(Some),
            _ => Ok(None),
        }
    }

    fn get_person_handles(&self) -> Vec<Handle> {
        self.plist.iter().cloned().collect()
    }

    fn iter_person_handles(&self) -> DbIter<'_, Handle> {
        Box::new(self.plist.iter().cloned())
    }

    fn iter_people(&self) -> DbIter<'_, Result<Person, DbError>> {
        Box::new(
            self.plist
                .iter()
                .map(|handle| ProxyDbBase::get_person_from_handle(self, handle)),
        )
    }

    fn get_event_handles(&self) -> Vec<Handle> {
        self.elist.iter().cloned().collect()
    }

    fn iter_event_handles(&self) -> DbIter<'_, Handle> {
        Box::new(self.elist.iter().cloned())
    }

    fn iter_events(&self) -> DbIter<'_, Result<Event, DbError>> {
        Box::new(
            self.elist
                .iter()
                .map(|handle| ProxyDbBase::get_event_from_handle(self, handle)),
        )
    }

    fn get_family_handles(&self) -> Vec<Handle> {
        self.flist.iter().cloned().collect()
    }

    fn iter_family_handles(&self) -> DbIter<'_, Handle> {
        Box::new(self.flist.iter().cloned())
    }

    fn iter_families(&self) -> DbIter<'_, Result<Family, DbError>> {
        Box::new(
            self.flist
                .iter()
                .map(|handle| ProxyDbBase::get_family_from_handle(self, handle)),
        )
    }

    fn get_note_handles(&self) -> Vec<Handle> {
        self.nlist.iter().cloned().collect()
    }

    fn iter_note_handles(&self) -> DbIter<'_, Handle> {
        Box::new(self.nlist.iter().cloned())
    }

    fn iter_notes(&self) -> DbIter<'_, Result<Note, DbError>> {
        Box::new(
            self.nlist
                .iter()
                .map(|handle| ProxyDbBase::get_note_from_handle(self, handle)),
        )
    }

    fn get_default_person(&self) -> Result<Option<Person>, DbError> {
        Ok(self
            .db
            .get_default_person()?
            .filter(|person| Self::in_set(&self.plist, person.handle.as_ref())))
    }

    fn get_default_handle(&self) -> Option<Handle> {
        self.db
            .get_default_handle()
            .filter(|handle| self.plist.contains(handle))
    }

    fn has_person_handle(&self, handle: &str) -> bool {
        self.plist.contains(handle)
    }

    fn has_event_handle(&self, handle: &str) -> bool {
        self.elist.contains(handle)
    }

    fn has_family_handle(&self, handle: &str) -> bool {
        self.flist.contains(handle)
    }

    fn has_note_handle(&self, handle: &str) -> bool {
        self.nlist.contains(handle)
    }
}
