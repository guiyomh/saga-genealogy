//! Port of gramps/plugins/tool/check.py
//!
//! The records that others name. A missing one is made, "Unknown", so that what names it keeps its link.

use std::collections::{BTreeSet, HashMap, HashSet};

use saga_db::dbconst::{ALL_KEYS, ObjKey};
use saga_db::id::create_id;
use saga_db::unknown::{UnknownArgs, UnknownObject, make_unknown};
use saga_db::{DbError, DbGeneric, DbObject, DbTxn};
use saga_model::baseobj::{BaseObject, Handle};
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::tableobj::TableObject;
use saga_model::tag::Tag;

use super::super::ToolError;
use super::{CheckIntegrity, Problem, named};

/// The tables whose records may name a citation, a media, a note or a tag, in the order of Gramps: the first record that names a missing one is the one noted.
const NAME_CITATION: &[ObjKey] = &[
    ObjKey::Person,
    ObjKey::Family,
    ObjKey::Place,
    ObjKey::Citation,
    ObjKey::Repository,
    ObjKey::Media,
    ObjKey::Event,
];
const NAME_MEDIA: &[ObjKey] = &[
    ObjKey::Person,
    ObjKey::Family,
    ObjKey::Place,
    ObjKey::Event,
    ObjKey::Citation,
    ObjKey::Source,
];
const NAME_NOTE: &[ObjKey] = &[
    ObjKey::Person,
    ObjKey::Family,
    ObjKey::Place,
    ObjKey::Citation,
    ObjKey::Source,
    ObjKey::Media,
    ObjKey::Event,
    ObjKey::Repository,
];
const NAME_TAG: &[ObjKey] = &[
    ObjKey::Person,
    ObjKey::Family,
    ObjKey::Media,
    ObjKey::Note,
    ObjKey::Event,
    ObjKey::Citation,
    ObjKey::Source,
    ObjKey::Place,
    ObjKey::Repository,
];

/// Gives a handle to a link that names nothing; the "Unknown" record then gets it. Returns whether the link changed.
fn fill(link: &mut Option<Handle>) -> bool {
    let empty = named(link.as_ref()).is_none();
    if empty {
        *link = Some(create_id());
    }
    empty
}

impl CheckIntegrity<'_> {
    /// `check_events` and every `check_<x>_references`.
    pub(super) fn make_missing_records(&mut self) -> Result<(), ToolError> {
        self.make_events()?;
        self.fill_links::<Person>(ObjKey::Person, |person| {
            let associated = person.person_ref_list.iter_mut();
            associated.map(|link| &mut link.r#ref).collect()
        })?;
        self.follow_links::<Person>(ObjKey::Family, |person| {
            let ordinances = person.lds_ord_list.iter();
            ordinances.filter_map(|o| o.famc.as_ref()).collect()
        })?;
        self.fill_links::<Place>(ObjKey::Place, |place| {
            let around = place.placeref_list.iter_mut();
            around.map(|link| &mut link.r#ref).collect()
        })?;
        self.follow_links::<Person>(ObjKey::Place, |p| {
            p.lds_ord_list.iter().map(|o| &o.place).collect()
        })?;
        self.follow_links::<Family>(ObjKey::Place, |f| {
            f.lds_ord_list.iter().map(|o| &o.place).collect()
        })?;
        self.follow_links::<Event>(ObjKey::Place, |event| vec![&event.place])?;
        self.fill_links::<Citation>(ObjKey::Source, |citation| vec![&mut citation.source_handle])?;
        for citation in self.note_missing(ObjKey::Citation, NAME_CITATION)? {
            let mut source = Source::default();
            let handle = create_id();
            source.set_handle(Some(handle.clone()));
            let args = UnknownArgs {
                source: Some(source),
                ..UnknownArgs::default()
            };
            self.make(ObjKey::Citation, &citation, args)?;
            self.corrected.miss(ObjKey::Source, handle);
        }
        for media in self.note_missing(ObjKey::Media, NAME_MEDIA)? {
            self.make(ObjKey::Media, &media, UnknownArgs::default())?;
        }
        self.fill_links::<Source>(ObjKey::Repository, |source| {
            let repositories = source.reporef_list.iter_mut();
            repositories.map(|link| &mut link.r#ref).collect()
        })?;

        // Gramps also adds the explanation when a birth or a death only had its type corrected.
        let corrected = &self.corrected;
        let explained = corrected.birth_types + corrected.death_types > 0
            || corrected
                .missing
                .values()
                .any(|missing| !missing.is_empty());
        if explained {
            self.db.add(&mut self.explanation, &mut self.trans, true)?;
        }
        let notes = self.note_missing(ObjKey::Note, NAME_NOTE)?;
        for note in &notes {
            self.make(ObjKey::Note, note, UnknownArgs::default())?;
        }
        if !explained && !notes.is_empty() {
            self.db.add(&mut self.explanation, &mut self.trans, true)?;
        }
        for tag in self.note_missing(ObjKey::Tag, NAME_TAG)? {
            self.make(ObjKey::Tag, &tag, UnknownArgs::default())?;
        }
        Ok(())
    }

    /// `check_events`: the events of the people, the birth and the death first, then those of the families.
    fn make_events(&mut self) -> Result<(), ToolError> {
        for handle in self.db.get_handles(ObjKey::Person) {
            let mut person: Person = self.load(&handle)?;
            let birth = (person.birth_ref_index, EventType::BIRTH);
            let death = (person.death_ref_index, EventType::DEATH);
            let mut filled = false;
            for (index, event_type) in [birth, death] {
                let index = usize::try_from(index).ok();
                let event = index.and_then(|index| person.event_ref_list.get_mut(index));
                if let Some(event) = event {
                    filled |= fill(&mut event.r#ref);
                    let event = event.r#ref.clone().unwrap_or_default();
                    self.correct_birth_or_death(&handle, &event, event_type)?;
                }
            }
            for event in &mut person.event_ref_list {
                filled |= fill(&mut event.r#ref);
                self.require(ObjKey::Event, event.r#ref.as_ref(), ObjKey::Person, &handle)?;
            }
            if filled {
                self.commit(&mut person);
            }
        }
        self.fill_links::<Family>(ObjKey::Event, |family| {
            let events = family.event_ref_list.iter_mut();
            events.map(|link| &mut link.r#ref).collect()
        })
    }

    /// Make the birth or the death of this person if it is missing, or give it its type.
    fn correct_birth_or_death(
        &mut self,
        person: &Handle,
        handle: &Handle,
        event_type: i32,
    ) -> Result<(), ToolError> {
        let Some(mut event) = self.get::<Event>(handle)? else {
            let args = UnknownArgs {
                event_type: Some(EventType::from_value(event_type)),
                ..UnknownArgs::default()
            };
            return self.make_for(ObjKey::Event, handle, args, ObjKey::Person, person);
        };
        if event.r#type.value() != event_type {
            let was = event.r#type.string();
            let (problem, count) = if event_type == EventType::BIRTH {
                (Problem::BirthType(was), &mut self.corrected.birth_types)
            } else {
                (Problem::DeathType(was), &mut self.corrected.death_types)
            };
            *count += 1;
            self.note(problem, ObjKey::Person, person)?;
            event.r#type = EventType::from_value(event_type);
            self.commit(&mut event);
        }
        Ok(())
    }

    /// Make what these links of each record of a table name and the tree does not have. A link that names nothing gets a record too.
    fn fill_links<T: DbObject>(
        &mut self,
        what: ObjKey,
        links: fn(&mut T) -> Vec<&mut Option<Handle>>,
    ) -> Result<(), ToolError> {
        for handle in self.db.get_handles(T::KEY) {
            let mut record: T = self.load(&handle)?;
            let mut filled = false;
            for link in links(&mut record) {
                filled |= fill(link);
                self.require(what, link.as_ref(), T::KEY, &handle)?;
            }
            if filled {
                self.commit(&mut record);
            }
        }
        Ok(())
    }

    /// The same for links that may name nothing.
    fn follow_links<T: DbObject>(
        &mut self,
        what: ObjKey,
        links: fn(&T) -> Vec<&Handle>,
    ) -> Result<(), ToolError> {
        for handle in self.db.get_handles(T::KEY) {
            let record: T = self.load(&handle)?;
            for link in links(&record) {
                self.require(what, Some(link), T::KEY, &handle)?;
            }
        }
        Ok(())
    }

    /// Make the record that the owner names, unless the tree has it or it names nothing.
    fn require(
        &mut self,
        what: ObjKey,
        link: Option<&Handle>,
        owner: ObjKey,
        handle: &Handle,
    ) -> Result<(), ToolError> {
        match named(link) {
            Some(link) if !self.db.has_handle(what, link) => {
                self.make_for(what, link, UnknownArgs::default(), owner, handle)
            }
            _ => Ok(()),
        }
    }

    fn make_for(
        &mut self,
        what: ObjKey,
        link: &Handle,
        args: UnknownArgs,
        owner: ObjKey,
        handle: &Handle,
    ) -> Result<(), ToolError> {
        self.make(what, link, args)?;
        self.note(Problem::RecordMissing(what), owner, handle)?;
        self.corrected.miss(what, handle.clone());
        Ok(())
    }

    /// `make_unknown`, with a new ID.
    fn make(&mut self, what: ObjKey, handle: &Handle, args: UnknownArgs) -> Result<(), ToolError> {
        let explanation = self.explanation.handle().cloned().unwrap_or_default();
        let mut added = Ok(());
        make_unknown(
            self.db,
            &mut self.trans,
            unknown(what, handle),
            &explanation,
            &mut |db, trans, object, _time| {
                if added.is_ok() {
                    added = add(db, trans, object);
                }
            },
            args,
        )?;
        Ok(added?)
    }

    /// The records of a table that those of the owners' tables name, however deep, and that the tree does not have. One is made for all that name it: only the first owner is noted.
    fn note_missing(
        &mut self,
        what: ObjKey,
        owners: &[ObjKey],
    ) -> Result<BTreeSet<Handle>, ToolError> {
        let known: HashSet<Handle> = self.db.get_handles(what).into_iter().collect();
        let mut missing = BTreeSet::new();
        for &owner in owners {
            for handle in self.db.get_handles(owner) {
                for (class, link) in self.links_of(owner, &handle)? {
                    if class != what.class_name() || known.contains(&link) {
                        continue;
                    }
                    let link = if !link.is_empty() {
                        link
                    } else if self.as_gramps {
                        // Gramps makes a record, stores the owner again and leaves its link as it is.
                        with_type!(owner, T => {
                            let mut owner: T = self.load(&handle)?;
                            self.commit(&mut owner);
                        });
                        create_id()
                    } else {
                        continue;
                    };
                    if missing.insert(link) {
                        self.note(Problem::RecordMissing(what), owner, &handle)?;
                    }
                }
            }
        }
        self.corrected.missing.insert(what, missing.clone());
        Ok(missing)
    }

    /// The records that this one names, or that its parts name.
    fn links_of(&self, key: ObjKey, handle: &str) -> Result<Vec<(String, Handle)>, ToolError> {
        with_type!(key, T => Ok(self.load::<T>(handle)?.get_referenced_handles_recursively()))
    }

    /// `check_backlinks`: compare what the records name with the table of the references, both ways. That table is made again after the transaction.
    pub(super) fn count_bad_backlinks(&mut self) -> Result<(), ToolError> {
        /// For each record, those that name it.
        type Owners = HashMap<(String, Handle), Vec<(String, Handle)>>;
        let mut real = Owners::new();
        let mut stored = Owners::new();
        for key in ALL_KEYS {
            for handle in self.db.get_handles(key) {
                let record = (key.class_name().to_owned(), handle);
                for link in self.links_of(key, &record.1)? {
                    real.entry(link).or_default().push(record.clone());
                }
                let owners = self.db.find_backlink_handles(&record.1, None);
                stored.insert(record, owners);
            }
        }
        for (record, owners) in &real {
            if let Some(stored) = stored.get(record) {
                self.corrected.bad_backlinks +=
                    owners.iter().filter(|o| !stored.contains(o)).count();
            }
        }
        for (record, owners) in &stored {
            let real = real.get(record).map_or(&[][..], Vec::as_slice);
            let wrong =
                |owner: &&(String, Handle)| !real.contains(owner) || !stored.contains_key(*owner);
            self.corrected.bad_backlinks += owners.iter().filter(wrong).count();
        }
        Ok(())
    }
}

/// A new record of a table, for `make_unknown`.
fn unknown(key: ObjKey, handle: &Handle) -> UnknownObject {
    macro_rules! new {
        ($($class:ident)*) => {
            match key {
                $(ObjKey::$class => {
                    let mut record = $class::default();
                    record.set_handle(Some(handle.clone()));
                    UnknownObject::$class(record)
                })*
            }
        };
    }
    new!(Person Family Source Event Media Place Repository Note Tag Citation)
}

fn add(db: &mut DbGeneric, trans: &mut DbTxn, object: &mut UnknownObject) -> Result<(), DbError> {
    macro_rules! add {
        ($($class:ident)*) => {
            match object {
                $(UnknownObject::$class(record) => db.add(record, trans, true).map(drop),)*
                UnknownObject::Tag(tag) => {
                    db.add_tag(tag, trans);
                    Ok(())
                }
            }
        };
    }
    add!(Person Family Source Event Media Place Repository Note Citation)
}
