//! Port of gramps/gen/proxy/cache.py: a proxy that keeps the objects it read, by handle.
//!
//! Deviations (`port/notes.md`, M6): Gramps' `CacheProxyDb` is not a `ProxyDbBase` and sends every attribute to the database it wraps; Saga's is one, whose other methods are `ProxyDbBase`'s, which give the same results (so `basedb` goes through it, where Gramps stops at it). Gramps caches the objects of every type under their handle in one LRU and returns whatever object a handle holds; Saga keeps one entry per handle too, but reads the database again when the entry holds an object of another type. Errors are not cached, as in Gramps. `clear_cache` of a handle not cached does nothing, where Gramps raises `KeyError`.

use std::sync::Mutex;

use saga_db::DbError;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_model::tag::Tag;

use crate::dbread::ReadDb;
use crate::lru::Lru;
use crate::proxy::proxybase::ProxyDbBase;

/// An object the cache holds.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // As the objects of a database are; the cache owns them.
enum Cached {
    Person(Person),
    Family(Family),
    Event(Event),
    Place(Place),
    Source(Source),
    Citation(Citation),
    Media(Media),
    Repository(Repository),
    Note(Note),
    Tag(Tag),
}

/// `CacheProxyDb`.
pub struct CacheProxyDb<'a> {
    db: &'a dyn ReadDb,
    /// `cache_handle`: an LRU of 131071 objects.
    cache_handle: Mutex<Lru<String, Cached>>,
}

impl std::fmt::Debug for CacheProxyDb<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CacheProxyDb").finish_non_exhaustive()
    }
}

impl<'a> CacheProxyDb<'a> {
    /// `CacheProxyDb(database)`.
    pub fn new(database: &'a dyn ReadDb) -> Self {
        Self {
            db: database,
            cache_handle: Mutex::new(Lru::new(131071)),
        }
    }

    /// `clear_cache`: the entry of a handle, or every entry for `None` or an empty handle.
    pub fn clear_cache(&self, handle: Option<&str>) {
        let mut cache = self.cache_handle.lock().unwrap_or_else(|e| e.into_inner());
        match handle.filter(|h| !h.is_empty()) {
            Some(handle) => {
                cache.remove(&handle.to_owned());
            }
            None => cache.clear(),
        }
    }

    /// The number of objects cached.
    pub fn cached(&self) -> usize {
        self.cache_handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// The cached object of a handle, else the database's, cached.
    fn cached_get<T>(
        &self,
        handle: &str,
        unwrap: fn(&Cached) -> Option<&T>,
        wrap: fn(T) -> Cached,
        get: impl FnOnce() -> Result<T, DbError>,
    ) -> Result<T, DbError>
    where
        T: Clone,
    {
        let key = handle.to_owned();
        {
            let cache = self.cache_handle.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(obj) = cache.get(&key).and_then(unwrap) {
                return Ok(obj.clone());
            }
        }
        let obj = get()?;
        self.cache_handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set(key, wrap(obj.clone()));
        Ok(obj)
    }
}

macro_rules! cached_getter {
    ($get:ident, $ty:ty, $variant:ident) => {
        fn $get(&self, handle: &str) -> Result<$ty, DbError> {
            self.cached_get(
                handle,
                |cached| match cached {
                    Cached::$variant(obj) => Some(obj),
                    _ => None,
                },
                Cached::$variant,
                || self.db.$get(handle),
            )
        }
    };
}

impl ProxyDbBase for CacheProxyDb<'_> {
    fn db(&self) -> &dyn ReadDb {
        self.db
    }

    cached_getter!(get_person_from_handle, Person, Person);
    cached_getter!(get_event_from_handle, Event, Event);
    cached_getter!(get_family_from_handle, Family, Family);
    cached_getter!(get_repository_from_handle, Repository, Repository);
    cached_getter!(get_place_from_handle, Place, Place);
    cached_getter!(get_citation_from_handle, Citation, Citation);
    cached_getter!(get_source_from_handle, Source, Source);
    cached_getter!(get_note_from_handle, Note, Note);
    cached_getter!(get_media_from_handle, Media, Media);
    cached_getter!(get_tag_from_handle, Tag, Tag);
}
