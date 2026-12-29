//! Port of the read side of gramps/gen/db/base.py (`DbReadBase`).
//!
//! Gramps' calculations (filters, relationships, sorting, displayers) take a database and only read it, and its proxies (`gramps/gen/proxy/`) stand in for one. [`ReadDb`] is that common read interface: the methods of `DbReadBase` that Saga's calculations call, with Gramps' names, returning owned objects. [`DbGeneric`] implements it through its public methods, as `gramps/gen/db/generic.py` and `gramps/plugins/db/dbapi/dbapi.py` implement `DbReadBase`.
//!
//! Deviations (`port/notes.md`, M6): the trait lives in `saga-calc`, beside the proxies that implement it, and `DbGeneric` stays the one class with the write methods of `DbWriteBase` (user's decision at the end of stage 5, `port/notes.md`, M5); the methods with a `sort_handles` argument (`get_person_handles`…) take none and return the unsorted list, the sorted lists being `get_handles_sorted`; cursors, raw data and custom type lists are added when a ported unit needs them.

use saga_db::DbError;
use saga_db::dbconst::ObjKey;
use saga_db::generic::{DbGeneric, DbObject};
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

use crate::sagalocale::SagaLocale;

/// An iterator the database lends, as `iter_people` and `iter_person_handles` return.
pub type DbIter<'a, T> = Box<dyn Iterator<Item = T> + 'a>;

macro_rules! read_methods {
    ($ty:ty, $get:ident, $get_id:ident, $has:ident, $has_id:ident, $handles:ident, $iter_handles:ident, $iter:ident, $count:ident) => {
        #[doc = concat!("`", stringify!($get), "`: a `HandleError` for an empty or unknown handle.")]
        fn $get(&self, handle: &str) -> Result<$ty, DbError>;

        #[doc = concat!("`", stringify!($get_id), "`: `None` when no object has that ID.")]
        fn $get_id(&self, saga_id: &str) -> Result<Option<$ty>, DbError>;

        #[doc = concat!("`", stringify!($has), "`.")]
        fn $has(&self, handle: &str) -> bool;

        #[doc = concat!("`", stringify!($has_id), "`.")]
        fn $has_id(&self, saga_id: &str) -> bool;

        #[doc = concat!("`", stringify!($handles), "` with `sort_handles=False`.")]
        fn $handles(&self) -> Vec<Handle>;

        #[doc = concat!("`", stringify!($iter_handles), "`: in handle order.")]
        fn $iter_handles(&self) -> DbIter<'_, Handle>;

        #[doc = concat!("`", stringify!($iter), "`: in table order.")]
        fn $iter(&self) -> DbIter<'_, Result<$ty, DbError>>;

        #[doc = concat!("`", stringify!($count), "`.")]
        fn $count(&self) -> usize;
    };
}

/// `DbReadBase`: the read interface of a family tree.
pub trait ReadDb {
    read_methods!(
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
    read_methods!(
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
    read_methods!(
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
    read_methods!(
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
    read_methods!(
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
    read_methods!(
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
    read_methods!(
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
    read_methods!(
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
    read_methods!(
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

    /// `get_tag_from_handle`.
    fn get_tag_from_handle(&self, handle: &str) -> Result<Tag, DbError>;

    /// `get_tag_from_name`.
    fn get_tag_from_name(&self, name: &str) -> Result<Option<Tag>, DbError>;

    /// `has_tag_handle`.
    fn has_tag_handle(&self, handle: &str) -> bool;

    /// `get_tag_handles` with `sort_handles=False`.
    fn get_tag_handles(&self) -> Vec<Handle>;

    /// `get_<class>_handles(sort_handles=True, locale=locale)`: the handles of the class `key`, sorted as Gramps' database sorts them (`DbGeneric::get_handles_sorted`); a proxy sorts only people and families, as gramps/gen/proxy/proxybase.py does. Events, repositories and notes have no sorted list.
    fn get_handles_sorted(&self, key: ObjKey, locale: &SagaLocale) -> Vec<Handle>;

    /// `iter_tag_handles`: in handle order.
    fn iter_tag_handles(&self) -> DbIter<'_, Handle>;

    /// `iter_tags`: in table order.
    fn iter_tags(&self) -> DbIter<'_, Result<Tag, DbError>>;

    /// `get_number_of_tags`.
    fn get_number_of_tags(&self) -> usize;

    /// The Gramps ID of an object, empty when it has none (a tag has none), `None` for an unknown handle: the `saga_id` of `get_raw_<class>_data`, for the code that needs no more of the object.
    fn get_saga_id(&self, key: ObjKey, handle: &str) -> Option<String>;

    /// `find_backlink_handles`: the `(class name, handle)` of the objects that reference `handle`, optionally only of some classes.
    fn find_backlink_handles(
        &self,
        handle: &str,
        include_classes: Option<&[&str]>,
    ) -> Vec<(String, Handle)>;

    /// `get_default_handle`: the handle of the home person.
    fn get_default_handle(&self) -> Option<Handle>;

    /// `get_bookmarks().get()`: the bookmarked people.
    fn get_bookmarks(&self) -> Vec<Handle>;

    /// The database a proxy wraps (`ProxyDbBase.db`), `None` for a database that is not a proxy.
    fn proxied_db(&self) -> Option<&dyn ReadDb> {
        None
    }

    /// `get_dbname`: the name of the tree, `None` when it has none; a proxy gives the name of the database it wraps.
    fn get_dbname(&self) -> Option<String> {
        self.proxied_db().and_then(ReadDb::get_dbname)
    }

    /// A setting the tree keeps beside its objects (`DbGeneric::get_metadata`), null when it has none; a proxy gives the one of the database it wraps. A Saga addition.
    fn tree_setting(&self, key: &str) -> Value {
        self.proxied_db()
            .map_or(Value::Null, |db| db.tree_setting(key))
    }

    /// `get_family_bookmarks().get()`: the bookmarked families.
    fn get_family_bookmarks(&self) -> Vec<Handle>;

    /// `get_event_bookmarks().get()`: the bookmarked events.
    fn get_event_bookmarks(&self) -> Vec<Handle>;

    /// `get_place_bookmarks().get()`: the bookmarked places.
    fn get_place_bookmarks(&self) -> Vec<Handle>;

    /// `get_source_bookmarks().get()`: the bookmarked sources.
    fn get_source_bookmarks(&self) -> Vec<Handle>;

    /// `get_citation_bookmarks().get()`: the bookmarked citations.
    fn get_citation_bookmarks(&self) -> Vec<Handle>;

    /// `get_media_bookmarks().get()`: the bookmarked media.
    fn get_media_bookmarks(&self) -> Vec<Handle>;

    /// `get_repo_bookmarks().get()`: the bookmarked repositories.
    fn get_repo_bookmarks(&self) -> Vec<Handle>;

    /// `get_note_bookmarks().get()`: the bookmarked notes.
    fn get_note_bookmarks(&self) -> Vec<Handle>;

    /// `name_formats`: the tree's own name formats, each `[number, name, format, active]`.
    fn name_formats(&self) -> Vec<Value>;

    /// `get_default_person`: the home person.
    fn get_default_person(&self) -> Result<Option<Person>, DbError>;

    /// `find_initial_person`: the home person, else the person with the smallest handle.
    fn find_initial_person(&self) -> Result<Option<Person>, DbError>;

    /// `get_researcher`.
    fn get_researcher(&self) -> Researcher;

    /// `get_mediapath`.
    fn get_mediapath(&self) -> Option<String>;

    /// The media path the tree keeps, which an export writes: not the folder Saga gives to a tree without one.
    fn own_mediapath(&self) -> Option<String>;

    /// `get_name_group_keys`: sorted by name.
    fn get_name_group_keys(&self) -> Vec<String>;

    /// `get_name_group_mapping`: the group of a surname, or the surname itself.
    fn get_name_group_mapping(&self, surname: &str) -> String;

    /// `has_name_group_key`.
    fn has_name_group_key(&self, name: &str) -> bool;
}

macro_rules! db_generic_read_methods {
    ($ty:ty, $get:ident, $get_id:ident, $has:ident, $has_id:ident, $handles:ident, $iter_handles:ident, $iter:ident, $count:ident) => {
        fn $get(&self, handle: &str) -> Result<$ty, DbError> {
            DbGeneric::$get(self, handle)
        }

        fn $get_id(&self, saga_id: &str) -> Result<Option<$ty>, DbError> {
            DbGeneric::$get_id(self, saga_id)
        }

        fn $has(&self, handle: &str) -> bool {
            DbGeneric::$has(self, handle)
        }

        fn $has_id(&self, saga_id: &str) -> bool {
            DbGeneric::$has_id(self, saga_id)
        }

        fn $handles(&self) -> Vec<Handle> {
            DbGeneric::$handles(self)
        }

        fn $iter_handles(&self) -> DbIter<'_, Handle> {
            // `_iter_handles` of `DBAPI`: `SELECT handle FROM <table>`, which SQLite answers from the primary key index, so in handle order.
            Box::new(DbGeneric::$handles(self).into_iter())
        }

        fn $iter(&self) -> DbIter<'_, Result<$ty, DbError>> {
            Box::new(DbGeneric::$iter(self))
        }

        fn $count(&self) -> usize {
            DbGeneric::$count(self)
        }
    };
}

impl ReadDb for DbGeneric {
    db_generic_read_methods!(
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
    db_generic_read_methods!(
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
    db_generic_read_methods!(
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
    db_generic_read_methods!(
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
    db_generic_read_methods!(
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
    db_generic_read_methods!(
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
    db_generic_read_methods!(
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
    db_generic_read_methods!(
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
    db_generic_read_methods!(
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
        DbGeneric::get_tag_from_handle(self, handle)
    }

    fn get_tag_from_name(&self, name: &str) -> Result<Option<Tag>, DbError> {
        DbGeneric::get_tag_from_name(self, name)
    }

    fn has_tag_handle(&self, handle: &str) -> bool {
        DbGeneric::has_tag_handle(self, handle)
    }

    fn get_tag_handles(&self) -> Vec<Handle> {
        DbGeneric::get_tag_handles(self)
    }

    fn get_handles_sorted(&self, key: ObjKey, locale: &SagaLocale) -> Vec<Handle> {
        DbGeneric::get_handles_sorted(self, key, &|string| locale.sort_key(string))
    }

    fn iter_tag_handles(&self) -> DbIter<'_, Handle> {
        Box::new(DbGeneric::get_tag_handles(self).into_iter())
    }

    fn iter_tags(&self) -> DbIter<'_, Result<Tag, DbError>> {
        Box::new(DbGeneric::iter_tags(self))
    }

    fn get_number_of_tags(&self) -> usize {
        DbGeneric::get_number_of_tags(self)
    }

    fn get_saga_id(&self, key: ObjKey, handle: &str) -> Option<String> {
        let data = DbGeneric::get_raw_data(self, key, handle)?;
        Some(data["saga_id"].as_str().unwrap_or_default().to_owned())
    }

    fn find_backlink_handles(
        &self,
        handle: &str,
        include_classes: Option<&[&str]>,
    ) -> Vec<(String, Handle)> {
        DbGeneric::find_backlink_handles(self, handle, include_classes)
    }

    fn get_default_handle(&self) -> Option<Handle> {
        DbGeneric::get_default_handle(self)
    }

    fn tree_setting(&self, key: &str) -> Value {
        self.get_metadata(key, Value::Null)
    }

    fn get_bookmarks(&self) -> Vec<Handle> {
        self.bookmarks.get().to_vec()
    }

    fn get_family_bookmarks(&self) -> Vec<Handle> {
        self.family_bookmarks.get().to_vec()
    }

    fn get_event_bookmarks(&self) -> Vec<Handle> {
        self.event_bookmarks.get().to_vec()
    }

    fn get_place_bookmarks(&self) -> Vec<Handle> {
        self.place_bookmarks.get().to_vec()
    }

    fn get_source_bookmarks(&self) -> Vec<Handle> {
        self.source_bookmarks.get().to_vec()
    }

    fn get_citation_bookmarks(&self) -> Vec<Handle> {
        self.citation_bookmarks.get().to_vec()
    }

    fn get_media_bookmarks(&self) -> Vec<Handle> {
        self.media_bookmarks.get().to_vec()
    }

    fn get_repo_bookmarks(&self) -> Vec<Handle> {
        self.repo_bookmarks.get().to_vec()
    }

    fn get_note_bookmarks(&self) -> Vec<Handle> {
        self.note_bookmarks.get().to_vec()
    }

    fn name_formats(&self) -> Vec<Value> {
        self.name_formats.clone()
    }

    fn get_default_person(&self) -> Result<Option<Person>, DbError> {
        DbGeneric::get_default_person(self)
    }

    fn find_initial_person(&self) -> Result<Option<Person>, DbError> {
        // `DBAPI.find_initial_person`: the home person, else the first row of `SELECT handle FROM person`, the smallest handle (primary key index). A home person handle that is not in the tree raises, as `get_person_from_handle` does in Gramps.
        let handle = DbGeneric::get_default_handle(self)
            .filter(|h| !h.is_empty())
            .or_else(|| DbGeneric::get_person_handles(self).into_iter().next());
        match handle {
            Some(handle) => DbGeneric::get_person_from_handle(self, &handle).map(Some),
            None => Ok(None),
        }
    }

    fn get_researcher(&self) -> Researcher {
        DbGeneric::get_researcher(self).clone()
    }

    fn get_dbname(&self) -> Option<String> {
        DbGeneric::get_dbname(self)
    }

    fn get_mediapath(&self) -> Option<String> {
        DbGeneric::get_mediapath(self)
    }

    fn own_mediapath(&self) -> Option<String> {
        DbGeneric::own_mediapath(self)
    }

    fn get_name_group_keys(&self) -> Vec<String> {
        DbGeneric::get_name_group_keys(self)
    }

    fn get_name_group_mapping(&self, surname: &str) -> String {
        DbGeneric::get_name_group_mapping(self, surname)
    }

    fn has_name_group_key(&self, name: &str) -> bool {
        DbGeneric::has_name_group_key(self, name)
    }
}

/// The methods of [`ReadDb`] of one class, chosen by the type of the object, for the code that treats every class alike.
pub trait ReadObject: DbObject {
    /// `get_<class>_from_handle`.
    fn from_handle(db: &dyn ReadDb, handle: &str) -> Result<Self, DbError>;

    /// `get_<class>_handles` with `sort_handles=False`.
    fn handles(db: &dyn ReadDb) -> Vec<Handle>;

    /// `iter_<class>`.
    fn iter(db: &dyn ReadDb) -> DbIter<'_, Result<Self, DbError>>;
}

macro_rules! read_object {
    ($($ty:ty: $get:ident, $handles:ident, $iter:ident;)*) => {$(
        impl ReadObject for $ty {
            fn from_handle(db: &dyn ReadDb, handle: &str) -> Result<Self, DbError> {
                db.$get(handle)
            }

            fn handles(db: &dyn ReadDb) -> Vec<Handle> {
                db.$handles()
            }

            fn iter(db: &dyn ReadDb) -> DbIter<'_, Result<Self, DbError>> {
                db.$iter()
            }
        }
    )*};
}

read_object! {
    Person: get_person_from_handle, get_person_handles, iter_people;
    Family: get_family_from_handle, get_family_handles, iter_families;
    Event: get_event_from_handle, get_event_handles, iter_events;
    Place: get_place_from_handle, get_place_handles, iter_places;
    Source: get_source_from_handle, get_source_handles, iter_sources;
    Citation: get_citation_from_handle, get_citation_handles, iter_citations;
    Media: get_media_from_handle, get_media_handles, iter_media;
    Repository: get_repository_from_handle, get_repository_handles, iter_repositories;
    Note: get_note_from_handle, get_note_handles, iter_notes;
    Tag: get_tag_from_handle, get_tag_handles, iter_tags;
}
