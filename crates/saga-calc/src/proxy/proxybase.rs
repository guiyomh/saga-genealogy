//! Port of gramps/gen/proxy/proxybase.py: the base of the proxies, a read-only database that stands in for another and hides or changes some of its objects.
//!
//! A proxy implements [`ProxyDbBase`]: it gives the database it wraps ([`ProxyDbBase::db`]) and overrides the predicates (`include_person`…) and the methods it changes; every type that implements it is a [`ReadDb`], through the methods of `ProxyDbBase`, as Gramps' proxies are a `DbReadBase`. Gramps sends every other attribute to the wrapped database (`__getattr__`); Saga's default methods do the same for the methods of [`ReadDb`].
//!
//! Deviations (`port/notes.md`, M6): where Gramps returns `None` for an object the proxy hides (`get_person_from_handle`), Saga returns the `HandleError` an unknown handle gives, `ReadDb` returning an object or an error; `has_person_handle` and the others are `false` for an unknown handle, where Gramps raises the `HandleError` of the wrapped database; a predicate is `true` where Gramps has none (`None`); `has_person_saga_id` and the others, and `find_backlink_handles`, which Gramps' `DbReadBase` defines to raise `NotImplementedError` (so `__getattr__` never sends them on), are sent to the wrapped database; the cursors, the maps (`person_map`…), the raw data and the lists of custom types are not ported, `ReadDb` having none.

use std::collections::HashSet;

use saga_db::DbError;
use saga_db::DbObject;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::researcher::Researcher;
use saga_model::src::Source;
use saga_model::tag::Tag;
use serde_json::Value;

use crate::dbread::{DbIter, ReadDb};
use crate::sagalocale::SagaLocale;

/// The `HandleError` of an object the proxy hides.
pub fn hidden(handle: &str) -> DbError {
    DbError::Handle(format!("Handle {handle} not found"))
}

/// The database a chain of proxies stands for: `ProxyDbBase.basedb`.
pub fn basedb(db: &dyn ReadDb) -> &dyn ReadDb {
    let mut base = db;
    while let Some(inner) = base.proxied_db() {
        base = inner;
    }
    base
}

macro_rules! proxy_methods {
    ($ty:ty, $include:ident, $unfiltered:ident, $get:ident, $get_id:ident, $has:ident, $has_id:ident, $handles:ident, $iter_handles:ident, $iter:ident, $count:ident) => {
        #[doc = concat!("`", stringify!($include), "`: whether the proxy shows the object; Gramps' default predicate is `None`, which shows everything.")]
        fn $include(&self, _handle: &str) -> bool {
            true
        }

        #[doc = concat!("`get_unfiltered_…`: `", stringify!($get), "` of the base database.")]
        fn $unfiltered(&self, handle: &str) -> Result<$ty, DbError> {
            basedb(self.db()).$get(handle)
        }

        #[doc = concat!("`", stringify!($get), "`: the object of the wrapped database if the predicate shows it.")]
        fn $get(&self, handle: &str) -> Result<$ty, DbError> {
            let obj = self.db().$get(handle)?;
            if self.$include(obj.handle.as_deref().unwrap_or_default()) {
                Ok(obj)
            } else {
                Err(hidden(handle))
            }
        }

        #[doc = concat!("`", stringify!($get_id), "`: as `", stringify!($get), "`, by Gramps ID.")]
        fn $get_id(&self, saga_id: &str) -> Result<Option<$ty>, DbError> {
            Ok(self
                .db()
                .$get_id(saga_id)?
                .filter(|obj| self.$include(obj.handle.as_deref().unwrap_or_default())))
        }

        #[doc = concat!("`", stringify!($has), "`: the wrapped database has the object and the predicate shows it.")]
        fn $has(&self, handle: &str) -> bool {
            match self.db().$get(handle) {
                Ok(obj) => self.$include(obj.handle.as_deref().unwrap_or_default()),
                Err(_) => false,
            }
        }

        #[doc = concat!("`", stringify!($has_id), "`: sent to the wrapped database; in Gramps, `DbReadBase` defines it and raises `NotImplementedError`, so `__getattr__` never reaches the wrapped database.")]
        fn $has_id(&self, saga_id: &str) -> bool {
            self.db().$has_id(saga_id)
        }

        #[doc = concat!("`", stringify!($iter_handles), "`: the handles of the wrapped database that the predicate shows.")]
        fn $iter_handles(&self) -> DbIter<'_, Handle> {
            Box::new(
                self.db()
                    .$iter_handles()
                    .filter(move |handle| self.$include(handle)),
            )
        }

        #[doc = concat!("`", stringify!($iter), "`: the objects of the wrapped database that the predicate shows.")]
        fn $iter(&self) -> DbIter<'_, Result<$ty, DbError>> {
            Box::new(self.db().$iter().filter(move |obj| match obj {
                Ok(obj) => self.$include(obj.handle.as_deref().unwrap_or_default()),
                Err(_) => true,
            }))
        }

        #[doc = concat!("`", stringify!($count), "`: the number of handles `", stringify!($handles), "` gives.")]
        fn $count(&self) -> usize {
            self.$handles().len()
        }
    };
}

macro_rules! listed_handles {
    ($handles:ident, $iter_handles:ident) => {
        #[doc = concat!("`", stringify!($handles), "`: the handles `", stringify!($iter_handles), "` gives.")]
        fn $handles(&self) -> Vec<Handle> {
            self.$iter_handles().collect()
        }
    };
}

macro_rules! person_family_handles {
    ($handles:ident, $iter_handles:ident) => {
        #[doc = concat!("`", stringify!($handles), "`: the handles of the base database, in its order, that `", stringify!($iter_handles), "` gives.")]
        fn $handles(&self) -> Vec<Handle> {
            let proxied: std::collections::HashSet<Handle> = self.$iter_handles().collect();
            basedb(self.db())
                .$handles()
                .into_iter()
                .filter(|handle| proxied.contains(handle))
                .collect()
        }
    };
}

/// `ProxyDbBase`: what a proxy gives and the default behaviour of its methods.
pub trait ProxyDbBase {
    /// `self.db`: the database the proxy wraps, which may be a proxy.
    fn db(&self) -> &dyn ReadDb;

    proxy_methods!(
        Person,
        include_person,
        get_unfiltered_person,
        get_person_from_handle,
        get_person_from_saga_id,
        has_person_handle,
        has_person_saga_id,
        get_person_handles,
        iter_person_handles,
        iter_people,
        get_number_of_people
    );
    person_family_handles!(get_person_handles, iter_person_handles);
    proxy_methods!(
        Family,
        include_family,
        get_unfiltered_family,
        get_family_from_handle,
        get_family_from_saga_id,
        has_family_handle,
        has_family_saga_id,
        get_family_handles,
        iter_family_handles,
        iter_families,
        get_number_of_families
    );
    person_family_handles!(get_family_handles, iter_family_handles);
    proxy_methods!(
        Event,
        include_event,
        get_unfiltered_event,
        get_event_from_handle,
        get_event_from_saga_id,
        has_event_handle,
        has_event_saga_id,
        get_event_handles,
        iter_event_handles,
        iter_events,
        get_number_of_events
    );
    listed_handles!(get_event_handles, iter_event_handles);
    proxy_methods!(
        Place,
        include_place,
        get_unfiltered_place,
        get_place_from_handle,
        get_place_from_saga_id,
        has_place_handle,
        has_place_saga_id,
        get_place_handles,
        iter_place_handles,
        iter_places,
        get_number_of_places
    );
    listed_handles!(get_place_handles, iter_place_handles);
    proxy_methods!(
        Source,
        include_source,
        get_unfiltered_source,
        get_source_from_handle,
        get_source_from_saga_id,
        has_source_handle,
        has_source_saga_id,
        get_source_handles,
        iter_source_handles,
        iter_sources,
        get_number_of_sources
    );
    listed_handles!(get_source_handles, iter_source_handles);
    proxy_methods!(
        Citation,
        include_citation,
        get_unfiltered_citation,
        get_citation_from_handle,
        get_citation_from_saga_id,
        has_citation_handle,
        has_citation_saga_id,
        get_citation_handles,
        iter_citation_handles,
        iter_citations,
        get_number_of_citations
    );
    listed_handles!(get_citation_handles, iter_citation_handles);
    proxy_methods!(
        Media,
        include_media,
        get_unfiltered_media,
        get_media_from_handle,
        get_media_from_saga_id,
        has_media_handle,
        has_media_saga_id,
        get_media_handles,
        iter_media_handles,
        iter_media,
        get_number_of_media
    );
    listed_handles!(get_media_handles, iter_media_handles);
    proxy_methods!(
        Repository,
        include_repository,
        get_unfiltered_repository,
        get_repository_from_handle,
        get_repository_from_saga_id,
        has_repository_handle,
        has_repository_saga_id,
        get_repository_handles,
        iter_repository_handles,
        iter_repositories,
        get_number_of_repositories
    );
    listed_handles!(get_repository_handles, iter_repository_handles);
    proxy_methods!(
        Note,
        include_note,
        get_unfiltered_note,
        get_note_from_handle,
        get_note_from_saga_id,
        has_note_handle,
        has_note_saga_id,
        get_note_handles,
        iter_note_handles,
        iter_notes,
        get_number_of_notes
    );
    listed_handles!(get_note_handles, iter_note_handles);

    /// `include_tag`.
    fn include_tag(&self, _handle: &str) -> bool {
        true
    }

    /// `get_tag_from_handle`.
    fn get_tag_from_handle(&self, handle: &str) -> Result<Tag, DbError> {
        let tag = self.db().get_tag_from_handle(handle)?;
        if self.include_tag(tag.handle.as_deref().unwrap_or_default()) {
            Ok(tag)
        } else {
            Err(hidden(handle))
        }
    }

    /// `get_tag_from_name`.
    fn get_tag_from_name(&self, name: &str) -> Result<Option<Tag>, DbError> {
        Ok(self
            .db()
            .get_tag_from_name(name)?
            .filter(|tag| self.include_tag(tag.handle.as_deref().unwrap_or_default())))
    }

    /// `has_tag_handle`.
    fn has_tag_handle(&self, handle: &str) -> bool {
        match self.db().get_tag_from_handle(handle) {
            Ok(tag) => self.include_tag(tag.handle.as_deref().unwrap_or_default()),
            Err(_) => false,
        }
    }

    /// `get_tag_handles`.
    fn get_tag_handles(&self) -> Vec<Handle> {
        self.iter_tag_handles().collect()
    }

    /// `get_<class>_handles(sort_handles=True, locale=locale)`: people and families in the order of the base database (`basedb`), kept when the proxy shows them; the other classes unsorted, as Gramps' proxies ignore `sort_handles` for them.
    fn get_handles_sorted(&self, key: ObjKey, locale: &SagaLocale) -> Vec<Handle> {
        let own = match key {
            ObjKey::Person => self.get_person_handles(),
            ObjKey::Family => self.get_family_handles(),
            ObjKey::Event => self.get_event_handles(),
            ObjKey::Place => self.get_place_handles(),
            ObjKey::Source => self.get_source_handles(),
            ObjKey::Citation => self.get_citation_handles(),
            ObjKey::Media => self.get_media_handles(),
            ObjKey::Repository => self.get_repository_handles(),
            ObjKey::Note => self.get_note_handles(),
            ObjKey::Tag => self.get_tag_handles(),
        };
        if !matches!(key, ObjKey::Person | ObjKey::Family) {
            return own;
        }
        let proxied: HashSet<Handle> = own.into_iter().collect();
        basedb(self.db())
            .get_handles_sorted(key, locale)
            .into_iter()
            .filter(|handle| proxied.contains(handle))
            .collect()
    }

    /// `iter_tag_handles`.
    fn iter_tag_handles(&self) -> DbIter<'_, Handle> {
        Box::new(
            self.db()
                .iter_tag_handles()
                .filter(move |handle| self.include_tag(handle)),
        )
    }

    /// `iter_tags`.
    fn iter_tags(&self) -> DbIter<'_, Result<Tag, DbError>> {
        Box::new(self.db().iter_tags().filter(move |tag| match tag {
            Ok(tag) => self.include_tag(tag.handle.as_deref().unwrap_or_default()),
            Err(_) => true,
        }))
    }

    /// `get_number_of_tags`.
    fn get_number_of_tags(&self) -> usize {
        self.get_tag_handles().len()
    }

    /// The Gramps ID of the object the proxy gives.
    fn get_saga_id(&self, key: ObjKey, handle: &str) -> Option<String> {
        fn id<T: DbObject>(object: Result<T, DbError>) -> Option<String> {
            object
                .ok()
                .map(|object| object.db_saga_id().unwrap_or_default().to_owned())
        }
        match key {
            ObjKey::Person => id(self.get_person_from_handle(handle)),
            ObjKey::Family => id(self.get_family_from_handle(handle)),
            ObjKey::Event => id(self.get_event_from_handle(handle)),
            ObjKey::Place => id(self.get_place_from_handle(handle)),
            ObjKey::Source => id(self.get_source_from_handle(handle)),
            ObjKey::Citation => id(self.get_citation_from_handle(handle)),
            ObjKey::Media => id(self.get_media_from_handle(handle)),
            ObjKey::Repository => id(self.get_repository_from_handle(handle)),
            ObjKey::Note => id(self.get_note_from_handle(handle)),
            ObjKey::Tag => id(self.get_tag_from_handle(handle)),
        }
    }

    /// `find_backlink_handles`: sent to the wrapped database; in Gramps, `DbReadBase` defines it and raises `NotImplementedError`, and every proxy overrides it.
    fn find_backlink_handles(
        &self,
        handle: &str,
        include_classes: Option<&[&str]>,
    ) -> Vec<(String, Handle)> {
        self.db().find_backlink_handles(handle, include_classes)
    }

    /// `get_default_handle`.
    fn get_default_handle(&self) -> Option<Handle> {
        self.db().get_default_handle()
    }

    /// `get_default_person`.
    fn get_default_person(&self) -> Result<Option<Person>, DbError> {
        self.db().get_default_person()
    }

    /// `find_initial_person`: the base database's, if the proxy shows that person.
    fn find_initial_person(&self) -> Result<Option<Person>, DbError> {
        Ok(basedb(self.db())
            .find_initial_person()?
            .filter(|person| self.has_person_handle(person.handle.as_deref().unwrap_or_default())))
    }

    /// `get_bookmarks`: the wrapped database's, which `__init__` copies.
    fn get_bookmarks(&self) -> Vec<Handle> {
        self.db().get_bookmarks()
    }

    /// `get_family_bookmarks`.
    fn get_family_bookmarks(&self) -> Vec<Handle> {
        self.db().get_family_bookmarks()
    }

    /// `get_event_bookmarks`.
    fn get_event_bookmarks(&self) -> Vec<Handle> {
        self.db().get_event_bookmarks()
    }

    /// `get_place_bookmarks`.
    fn get_place_bookmarks(&self) -> Vec<Handle> {
        self.db().get_place_bookmarks()
    }

    /// `get_source_bookmarks`.
    fn get_source_bookmarks(&self) -> Vec<Handle> {
        self.db().get_source_bookmarks()
    }

    /// `get_citation_bookmarks`.
    fn get_citation_bookmarks(&self) -> Vec<Handle> {
        self.db().get_citation_bookmarks()
    }

    /// `get_media_bookmarks`.
    fn get_media_bookmarks(&self) -> Vec<Handle> {
        self.db().get_media_bookmarks()
    }

    /// `get_repo_bookmarks`.
    fn get_repo_bookmarks(&self) -> Vec<Handle> {
        self.db().get_repo_bookmarks()
    }

    /// `get_note_bookmarks`.
    fn get_note_bookmarks(&self) -> Vec<Handle> {
        self.db().get_note_bookmarks()
    }

    /// `name_formats`: the wrapped database's, which `__init__` copies.
    fn name_formats(&self) -> Vec<Value> {
        self.db().name_formats()
    }

    /// `get_researcher`.
    fn get_researcher(&self) -> Researcher {
        self.db().get_researcher()
    }

    /// `get_mediapath`: sent to the wrapped database (`__getattr__`).
    fn get_mediapath(&self) -> Option<String> {
        self.db().get_mediapath()
    }

    /// The media path the tree keeps, that of the wrapped database.
    fn own_mediapath(&self) -> Option<String> {
        self.db().own_mediapath()
    }

    /// `get_name_group_keys`.
    fn get_name_group_keys(&self) -> Vec<String> {
        self.db().get_name_group_keys()
    }

    /// `get_name_group_mapping`.
    fn get_name_group_mapping(&self, surname: &str) -> String {
        self.db().get_name_group_mapping(surname)
    }

    /// `has_name_group_key`.
    fn has_name_group_key(&self, name: &str) -> bool {
        self.db().has_name_group_key(name)
    }
}

macro_rules! delegate {
    ($ty:ty, $get:ident, $get_id:ident, $has:ident, $has_id:ident, $handles:ident, $iter_handles:ident, $iter:ident, $count:ident) => {
        fn $get(&self, handle: &str) -> Result<$ty, DbError> {
            ProxyDbBase::$get(self, handle)
        }

        fn $get_id(&self, saga_id: &str) -> Result<Option<$ty>, DbError> {
            ProxyDbBase::$get_id(self, saga_id)
        }

        fn $has(&self, handle: &str) -> bool {
            ProxyDbBase::$has(self, handle)
        }

        fn $has_id(&self, saga_id: &str) -> bool {
            ProxyDbBase::$has_id(self, saga_id)
        }

        fn $handles(&self) -> Vec<Handle> {
            ProxyDbBase::$handles(self)
        }

        fn $iter_handles(&self) -> DbIter<'_, Handle> {
            ProxyDbBase::$iter_handles(self)
        }

        fn $iter(&self) -> DbIter<'_, Result<$ty, DbError>> {
            ProxyDbBase::$iter(self)
        }

        fn $count(&self) -> usize {
            ProxyDbBase::$count(self)
        }
    };
}

impl<T: ProxyDbBase> ReadDb for T {
    delegate!(
        Person,
        get_person_from_handle,
        get_person_from_saga_id,
        has_person_handle,
        has_person_saga_id,
        get_person_handles,
        iter_person_handles,
        iter_people,
        get_number_of_people
    );
    delegate!(
        Family,
        get_family_from_handle,
        get_family_from_saga_id,
        has_family_handle,
        has_family_saga_id,
        get_family_handles,
        iter_family_handles,
        iter_families,
        get_number_of_families
    );
    delegate!(
        Event,
        get_event_from_handle,
        get_event_from_saga_id,
        has_event_handle,
        has_event_saga_id,
        get_event_handles,
        iter_event_handles,
        iter_events,
        get_number_of_events
    );
    delegate!(
        Place,
        get_place_from_handle,
        get_place_from_saga_id,
        has_place_handle,
        has_place_saga_id,
        get_place_handles,
        iter_place_handles,
        iter_places,
        get_number_of_places
    );
    delegate!(
        Source,
        get_source_from_handle,
        get_source_from_saga_id,
        has_source_handle,
        has_source_saga_id,
        get_source_handles,
        iter_source_handles,
        iter_sources,
        get_number_of_sources
    );
    delegate!(
        Citation,
        get_citation_from_handle,
        get_citation_from_saga_id,
        has_citation_handle,
        has_citation_saga_id,
        get_citation_handles,
        iter_citation_handles,
        iter_citations,
        get_number_of_citations
    );
    delegate!(
        Media,
        get_media_from_handle,
        get_media_from_saga_id,
        has_media_handle,
        has_media_saga_id,
        get_media_handles,
        iter_media_handles,
        iter_media,
        get_number_of_media
    );
    delegate!(
        Repository,
        get_repository_from_handle,
        get_repository_from_saga_id,
        has_repository_handle,
        has_repository_saga_id,
        get_repository_handles,
        iter_repository_handles,
        iter_repositories,
        get_number_of_repositories
    );
    delegate!(
        Note,
        get_note_from_handle,
        get_note_from_saga_id,
        has_note_handle,
        has_note_saga_id,
        get_note_handles,
        iter_note_handles,
        iter_notes,
        get_number_of_notes
    );

    fn get_tag_from_handle(&self, handle: &str) -> Result<Tag, DbError> {
        ProxyDbBase::get_tag_from_handle(self, handle)
    }

    fn get_tag_from_name(&self, name: &str) -> Result<Option<Tag>, DbError> {
        ProxyDbBase::get_tag_from_name(self, name)
    }

    fn has_tag_handle(&self, handle: &str) -> bool {
        ProxyDbBase::has_tag_handle(self, handle)
    }

    fn get_tag_handles(&self) -> Vec<Handle> {
        ProxyDbBase::get_tag_handles(self)
    }

    fn get_handles_sorted(&self, key: ObjKey, locale: &SagaLocale) -> Vec<Handle> {
        ProxyDbBase::get_handles_sorted(self, key, locale)
    }

    fn iter_tag_handles(&self) -> DbIter<'_, Handle> {
        ProxyDbBase::iter_tag_handles(self)
    }

    fn iter_tags(&self) -> DbIter<'_, Result<Tag, DbError>> {
        ProxyDbBase::iter_tags(self)
    }

    fn get_number_of_tags(&self) -> usize {
        ProxyDbBase::get_number_of_tags(self)
    }

    fn get_saga_id(&self, key: ObjKey, handle: &str) -> Option<String> {
        ProxyDbBase::get_saga_id(self, key, handle)
    }

    fn find_backlink_handles(
        &self,
        handle: &str,
        include_classes: Option<&[&str]>,
    ) -> Vec<(String, Handle)> {
        ProxyDbBase::find_backlink_handles(self, handle, include_classes)
    }

    fn get_default_handle(&self) -> Option<Handle> {
        ProxyDbBase::get_default_handle(self)
    }

    fn get_bookmarks(&self) -> Vec<Handle> {
        ProxyDbBase::get_bookmarks(self)
    }

    fn get_family_bookmarks(&self) -> Vec<Handle> {
        ProxyDbBase::get_family_bookmarks(self)
    }

    fn get_event_bookmarks(&self) -> Vec<Handle> {
        ProxyDbBase::get_event_bookmarks(self)
    }

    fn get_place_bookmarks(&self) -> Vec<Handle> {
        ProxyDbBase::get_place_bookmarks(self)
    }

    fn get_source_bookmarks(&self) -> Vec<Handle> {
        ProxyDbBase::get_source_bookmarks(self)
    }

    fn get_citation_bookmarks(&self) -> Vec<Handle> {
        ProxyDbBase::get_citation_bookmarks(self)
    }

    fn get_media_bookmarks(&self) -> Vec<Handle> {
        ProxyDbBase::get_media_bookmarks(self)
    }

    fn get_repo_bookmarks(&self) -> Vec<Handle> {
        ProxyDbBase::get_repo_bookmarks(self)
    }

    fn get_note_bookmarks(&self) -> Vec<Handle> {
        ProxyDbBase::get_note_bookmarks(self)
    }

    fn name_formats(&self) -> Vec<Value> {
        ProxyDbBase::name_formats(self)
    }

    fn get_default_person(&self) -> Result<Option<Person>, DbError> {
        ProxyDbBase::get_default_person(self)
    }

    fn find_initial_person(&self) -> Result<Option<Person>, DbError> {
        ProxyDbBase::find_initial_person(self)
    }

    fn get_researcher(&self) -> Researcher {
        ProxyDbBase::get_researcher(self)
    }

    fn get_mediapath(&self) -> Option<String> {
        ProxyDbBase::get_mediapath(self)
    }

    fn own_mediapath(&self) -> Option<String> {
        ProxyDbBase::own_mediapath(self)
    }

    fn get_name_group_keys(&self) -> Vec<String> {
        ProxyDbBase::get_name_group_keys(self)
    }

    fn get_name_group_mapping(&self, surname: &str) -> String {
        ProxyDbBase::get_name_group_mapping(self, surname)
    }

    fn has_name_group_key(&self, name: &str) -> bool {
        ProxyDbBase::has_name_group_key(self, name)
    }

    fn proxied_db(&self) -> Option<&dyn ReadDb> {
        Some(self.db())
    }
}
