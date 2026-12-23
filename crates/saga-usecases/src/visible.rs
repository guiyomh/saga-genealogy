//! What a filtered export shows of a tree: [`VisibleDb`], a read-only view over the proxies of the export, which the exporters read as any other database.
//!
//! Gramps gives its exporters the proxies themselves. They leave references to the records they hide, and the records that only these led to; the view leaves out both, a deviation (`port/notes.md`, M9). Like a proxy, it copies nothing: it knows the handles to show, and cleans each object when it is read.

use std::collections::{BTreeSet, HashMap, HashSet};

use saga_calc::dbread::{DbIter, ReadDb, ReadObject};
use saga_calc::proxy::proxybase::hidden;
use saga_calc::proxy::{ProxyDbBase, basedb};
use saga_db::DbError;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_model::tag::Tag;

/// The handles of the objects shown, by class.
#[derive(Debug, Default)]
struct Shown(HashMap<ObjKey, BTreeSet<Handle>>);

impl Shown {
    /// What the proxies of `db` show. A citation whose source is hidden is left out: `PrivateProxyDb` keeps it but removes every reference to it.
    fn of(db: &dyn ReadDb) -> Result<Self, DbError> {
        let mut shown = Shown::default();
        for (key, handles) in [
            (ObjKey::Person, db.iter_person_handles()),
            (ObjKey::Family, db.iter_family_handles()),
            (ObjKey::Event, db.iter_event_handles()),
            (ObjKey::Place, db.iter_place_handles()),
            (ObjKey::Source, db.iter_source_handles()),
            (ObjKey::Media, db.iter_media_handles()),
            (ObjKey::Repository, db.iter_repository_handles()),
            (ObjKey::Note, db.iter_note_handles()),
            (ObjKey::Tag, db.iter_tag_handles()),
        ] {
            shown.0.insert(key, handles.collect());
        }
        let mut citations = BTreeSet::new();
        for handle in db.iter_citation_handles() {
            let source = db.get_citation_from_handle(&handle)?.source_handle;
            if source.is_none_or(|source| shown.has(ObjKey::Source, &source)) {
                citations.insert(handle);
            }
        }
        shown.0.insert(ObjKey::Citation, citations);
        Ok(shown)
    }

    fn has(&self, key: ObjKey, handle: &str) -> bool {
        self.0
            .get(&key)
            .is_some_and(|handles| handles.contains(handle))
    }

    /// The handles of a class, in handle order.
    fn iter(&self, key: ObjKey) -> DbIter<'_, Handle> {
        Box::new(self.0.get(&key).into_iter().flatten().cloned())
    }

    /// The bookmarks of a class that are shown.
    fn marks(&self, key: ObjKey, mut marks: Vec<Handle>) -> Vec<Handle> {
        marks.retain(|handle| self.has(key, handle));
        marks
    }

    /// Remove the references of an object to those that are not shown: the proxies leave some (an association with a living person, a link in a note…), which Gramps writes.
    fn clean<T: BasicPrimaryObject>(&self, object: &mut T) {
        for (class, handle) in object.get_referenced_handles_recursively() {
            if !ObjKey::from_class_name(&class).is_some_and(|key| self.has(key, &handle)) {
                object.remove_handle_references(&class, &[handle]);
            }
        }
    }

    /// [`Shown::clean`] for a source: `PrimaryObject.remove_handle_references` does not reach the notes of a repository reference.
    fn clean_source(&self, source: &mut Source) {
        for reference in &mut source.reporef_list {
            reference
                .note_list
                .retain(|note| self.has(ObjKey::Note, note));
        }
        self.clean(source);
    }

    /// [`Shown::clean`] for a place: `PrimaryObject.remove_handle_references` does not reach the enclosing places.
    fn clean_place(&self, place: &mut Place) {
        place.placeref_list.retain(|reference| {
            let place = reference.r#ref.as_deref();
            place.is_some_and(|place| self.has(ObjKey::Place, place))
        });
        self.clean(place);
    }
}

/// An object of a tree.
type Object = (ObjKey, Handle);

/// Each object of a tree, with those it refers to.
type References = HashMap<Object, Vec<Object>>;

fn references(db: &dyn ReadDb) -> Result<References, DbError> {
    fn add<T: ReadObject>(db: &dyn ReadDb, to: &mut References) -> Result<(), DbError> {
        for object in T::iter(db) {
            let object = object?;
            let handle = object.handle().cloned().unwrap_or_default();
            let references = object
                .get_referenced_handles_recursively()
                .into_iter()
                .filter_map(|(class, handle)| Some((ObjKey::from_class_name(&class)?, handle)))
                .collect();
            to.insert((T::KEY, handle), references);
        }
        Ok(())
    }
    let mut references = References::new();
    add::<Person>(db, &mut references)?;
    add::<Family>(db, &mut references)?;
    add::<Event>(db, &mut references)?;
    add::<Place>(db, &mut references)?;
    add::<Source>(db, &mut references)?;
    add::<Citation>(db, &mut references)?;
    add::<Media>(db, &mut references)?;
    add::<Repository>(db, &mut references)?;
    add::<Note>(db, &mut references)?;
    add::<Tag>(db, &mut references)?;
    Ok(references)
}

/// The objects `roots` lead to, themselves included.
fn reached<'a>(
    references: &'a References,
    roots: impl Iterator<Item = &'a Object>,
) -> HashSet<&'a Object> {
    let mut reached = HashSet::new();
    let mut next: Vec<_> = roots.collect();
    while let Some(object) = next.pop() {
        if reached.insert(object) {
            next.extend(references.get(object).into_iter().flatten());
        }
    }
    reached
}

/// The objects of `view` that only hidden records of `base` led to: the event of a living person, its place, its source… They are reached in `base` from a person or from an object nothing refers to, and no longer in `view`. What nothing led to in `base` is not among them. A deviation (`port/notes.md`, M9).
fn left_alone(base: &dyn ReadDb, view: &dyn ReadDb) -> Result<Vec<Object>, DbError> {
    let before = references(base)?;
    let referred: HashSet<_> = before.values().flatten().collect();
    let is_root = |object: &&Object| object.0 == ObjKey::Person || !referred.contains(*object);
    let led_to = reached(&before, before.keys().filter(is_root));
    let after = references(view)?;
    let kept = reached(
        &after,
        after
            .keys()
            .filter(|object| is_root(object) || !led_to.contains(*object)),
    );
    Ok(after
        .keys()
        .filter(|object| !kept.contains(*object))
        .cloned()
        .collect())
}

/// `text` with single spaces, as `name_grouping_data` looks up a pa/matronymic.
fn spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The surname groups of `view` whose surname a person of it bears, in their primary and alternate names. Gramps writes every group, so the surnames of hidden people too: a deviation (`port/notes.md`, M9).
fn name_groups(view: &dyn ReadDb) -> Result<Vec<String>, DbError> {
    let mut groups = basedb(view).get_name_group_keys();
    if groups.is_empty() {
        return Ok(groups);
    }
    let mut surnames = HashSet::new();
    for person in view.iter_people() {
        let person = person?;
        for name in std::iter::once(&person.primary_name).chain(&person.alternate_names) {
            surnames.extend(name.surname_list.iter().map(|s| spaced(&s.surname)));
        }
    }
    groups.retain(|key| surnames.contains(&spaced(key)));
    Ok(groups)
}

/// What the proxies `db` show of the tree they wrap, without the references and bookmarks to what they hide, nor what only that led to, nor the groups of surnames no one shown bears. The researcher, the media path and the name formats are the tree's, as Gramps' proxies pass them on.
///
/// Every object it gives is clean, those of the iterators too, unlike those of the proxies.
pub struct VisibleDb<'a> {
    db: &'a dyn ReadDb,
    shown: Shown,
    /// The surnames of `get_name_group_keys`.
    groups: Vec<String>,
}

impl std::fmt::Debug for VisibleDb<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VisibleDb").finish_non_exhaustive()
    }
}

impl<'a> VisibleDb<'a> {
    pub fn new(db: &'a dyn ReadDb) -> Result<Self, DbError> {
        let mut view = VisibleDb {
            db,
            shown: Shown::of(db)?,
            groups: Vec::new(),
        };
        for (key, handle) in left_alone(basedb(db), &view)? {
            if let Some(handles) = view.shown.0.get_mut(&key) {
                handles.remove(&handle);
            }
        }
        view.groups = name_groups(&view)?;
        Ok(view)
    }
}

macro_rules! visible_methods {
    ($ty:ident, $clean:ident, $include:ident, $get:ident, $get_id:ident, $has:ident, $has_id:ident, $iter_handles:ident, $iter:ident) => {
        fn $include(&self, handle: &str) -> bool {
            self.shown.has(ObjKey::$ty, handle)
        }

        fn $get(&self, handle: &str) -> Result<$ty, DbError> {
            if !self.$include(handle) {
                return Err(hidden(handle));
            }
            let mut object = self.db.$get(handle)?;
            self.shown.$clean(&mut object);
            Ok(object)
        }

        fn $get_id(&self, gramps_id: &str) -> Result<Option<$ty>, DbError> {
            Ok(self
                .db
                .$get_id(gramps_id)?
                .filter(|object| self.$include(object.handle.as_deref().unwrap_or_default()))
                .map(|mut object| {
                    self.shown.$clean(&mut object);
                    object
                }))
        }

        fn $has(&self, handle: &str) -> bool {
            self.$include(handle)
        }

        fn $has_id(&self, gramps_id: &str) -> bool {
            matches!(ProxyDbBase::$get_id(self, gramps_id), Ok(Some(_)))
        }

        fn $iter_handles(&self) -> DbIter<'_, Handle> {
            self.shown.iter(ObjKey::$ty)
        }

        fn $iter(&self) -> DbIter<'_, Result<$ty, DbError>> {
            Box::new(
                self.shown
                    .iter(ObjKey::$ty)
                    .map(|handle| ProxyDbBase::$get(self, &handle)),
            )
        }
    };
}

macro_rules! visible_bookmarks {
    ($($get:ident: $key:ident;)*) => {$(
        fn $get(&self) -> Vec<Handle> {
            self.shown.marks(ObjKey::$key, self.db.$get())
        }
    )*};
}

impl ProxyDbBase for VisibleDb<'_> {
    fn db(&self) -> &dyn ReadDb {
        self.db
    }

    visible_methods!(
        Person,
        clean,
        include_person,
        get_person_from_handle,
        get_person_from_gramps_id,
        has_person_handle,
        has_person_gramps_id,
        iter_person_handles,
        iter_people
    );
    visible_methods!(
        Family,
        clean,
        include_family,
        get_family_from_handle,
        get_family_from_gramps_id,
        has_family_handle,
        has_family_gramps_id,
        iter_family_handles,
        iter_families
    );
    visible_methods!(
        Event,
        clean,
        include_event,
        get_event_from_handle,
        get_event_from_gramps_id,
        has_event_handle,
        has_event_gramps_id,
        iter_event_handles,
        iter_events
    );
    visible_methods!(
        Place,
        clean_place,
        include_place,
        get_place_from_handle,
        get_place_from_gramps_id,
        has_place_handle,
        has_place_gramps_id,
        iter_place_handles,
        iter_places
    );
    visible_methods!(
        Source,
        clean_source,
        include_source,
        get_source_from_handle,
        get_source_from_gramps_id,
        has_source_handle,
        has_source_gramps_id,
        iter_source_handles,
        iter_sources
    );
    visible_methods!(
        Citation,
        clean,
        include_citation,
        get_citation_from_handle,
        get_citation_from_gramps_id,
        has_citation_handle,
        has_citation_gramps_id,
        iter_citation_handles,
        iter_citations
    );
    visible_methods!(
        Media,
        clean,
        include_media,
        get_media_from_handle,
        get_media_from_gramps_id,
        has_media_handle,
        has_media_gramps_id,
        iter_media_handles,
        iter_media
    );
    visible_methods!(
        Repository,
        clean,
        include_repository,
        get_repository_from_handle,
        get_repository_from_gramps_id,
        has_repository_handle,
        has_repository_gramps_id,
        iter_repository_handles,
        iter_repositories
    );
    visible_methods!(
        Note,
        clean,
        include_note,
        get_note_from_handle,
        get_note_from_gramps_id,
        has_note_handle,
        has_note_gramps_id,
        iter_note_handles,
        iter_notes
    );

    // A tag refers to nothing.
    fn include_tag(&self, handle: &str) -> bool {
        self.shown.has(ObjKey::Tag, handle)
    }

    fn iter_tag_handles(&self) -> DbIter<'_, Handle> {
        self.shown.iter(ObjKey::Tag)
    }

    /// The Gramps ID in the tree itself: no proxy changes it.
    fn get_gramps_id(&self, key: ObjKey, handle: &str) -> Option<String> {
        self.shown
            .has(key, handle)
            .then(|| basedb(self.db).get_gramps_id(key, handle))
            .flatten()
    }

    /// The objects shown that refer to `handle`: as with `PrivateProxyDb`, the reference itself may be in a part that is hidden.
    fn find_backlink_handles(
        &self,
        handle: &str,
        include_classes: Option<&[&str]>,
    ) -> Vec<(String, Handle)> {
        let mut found = self.db.find_backlink_handles(handle, include_classes);
        found.retain(|(class, handle)| {
            ObjKey::from_class_name(class).is_some_and(|key| self.shown.has(key, handle))
        });
        found
    }

    fn get_default_handle(&self) -> Option<Handle> {
        self.db
            .get_default_handle()
            .filter(|handle| self.include_person(handle))
    }

    fn get_default_person(&self) -> Result<Option<Person>, DbError> {
        ProxyDbBase::get_default_handle(self)
            .map(|handle| ProxyDbBase::get_person_from_handle(self, &handle))
            .transpose()
    }

    fn find_initial_person(&self) -> Result<Option<Person>, DbError> {
        ProxyDbBase::get_default_handle(self)
            .or_else(|| self.shown.iter(ObjKey::Person).next())
            .map(|handle| ProxyDbBase::get_person_from_handle(self, &handle))
            .transpose()
    }

    visible_bookmarks! {
        get_bookmarks: Person;
        get_family_bookmarks: Family;
        get_event_bookmarks: Event;
        get_place_bookmarks: Place;
        get_source_bookmarks: Source;
        get_citation_bookmarks: Citation;
        get_media_bookmarks: Media;
        get_repo_bookmarks: Repository;
        get_note_bookmarks: Note;
    }

    fn get_name_group_keys(&self) -> Vec<String> {
        self.groups.clone()
    }

    fn get_name_group_mapping(&self, surname: &str) -> String {
        if ProxyDbBase::has_name_group_key(self, surname) {
            self.db.get_name_group_mapping(surname)
        } else {
            surname.to_owned()
        }
    }

    fn has_name_group_key(&self, name: &str) -> bool {
        self.groups.iter().any(|key| key == name)
    }
}
