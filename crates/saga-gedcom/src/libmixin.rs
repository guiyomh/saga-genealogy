//! Port of gramps/plugins/lib/libmixin.py
//!
//! `DbMixin`: find or check an object by handle, adding an empty one when the database has none. Gramps grafts the class onto the database's bases; here it is a trait implemented for [`DbGeneric`]. `find_object_from_handle` and `check_object_from_handle` call `get_raw_object_data`, `has_object_handle` and `add_object`, which Gramps 6 databases no longer have (they raise `AttributeError`); they are the media versions here.

use saga_db::dbconst::ObjKey;
use saga_db::generic::DbObject;
use saga_db::{DbError, DbGeneric, DbTxn};
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_model::tableobj::TableObject;
use saga_model::tag::Tag;

/// `DbMixin`.
pub trait DbMixin {
    /// `__find_primary_from_handle`: the object and whether it is new (absent, or present without a Gramps ID).
    fn find_primary_from_handle<T: DbObject>(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(T, bool), DbError>;

    /// `__find_table_from_handle`.
    fn find_table_from_handle<T: DbObject>(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(T, bool), DbError>;

    /// `__check_primary_from_handle`.
    fn check_primary_from_handle<T: DbObject>(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
        set_gid: bool,
    ) -> Result<(), DbError>;

    /// `find_person_from_handle`.
    fn find_person_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(Person, bool), DbError> {
        self.find_primary_from_handle(handle, trans)
    }
    /// `find_source_from_handle`.
    fn find_source_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(Source, bool), DbError> {
        self.find_primary_from_handle(handle, trans)
    }
    /// `find_event_from_handle`.
    fn find_event_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(Event, bool), DbError> {
        self.find_primary_from_handle(handle, trans)
    }
    /// `find_object_from_handle`.
    fn find_object_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(Media, bool), DbError> {
        self.find_primary_from_handle(handle, trans)
    }
    /// `find_place_from_handle`.
    fn find_place_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(Place, bool), DbError> {
        self.find_primary_from_handle(handle, trans)
    }
    /// `find_family_from_handle`.
    fn find_family_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(Family, bool), DbError> {
        self.find_primary_from_handle(handle, trans)
    }
    /// `find_repository_from_handle`.
    fn find_repository_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(Repository, bool), DbError> {
        self.find_primary_from_handle(handle, trans)
    }
    /// `find_note_from_handle`.
    fn find_note_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(Note, bool), DbError> {
        self.find_primary_from_handle(handle, trans)
    }
    /// `find_tag_from_handle`.
    fn find_tag_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(Tag, bool), DbError> {
        self.find_table_from_handle(handle, trans)
    }
    /// `check_person_from_handle`.
    fn check_person_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
        set_gid: bool,
    ) -> Result<(), DbError> {
        self.check_primary_from_handle::<Person>(handle, trans, set_gid)
    }
    /// `check_source_from_handle`.
    fn check_source_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
        set_gid: bool,
    ) -> Result<(), DbError> {
        self.check_primary_from_handle::<Source>(handle, trans, set_gid)
    }
    /// `check_event_from_handle`.
    fn check_event_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
        set_gid: bool,
    ) -> Result<(), DbError> {
        self.check_primary_from_handle::<Event>(handle, trans, set_gid)
    }
    /// `check_object_from_handle`.
    fn check_object_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
        set_gid: bool,
    ) -> Result<(), DbError> {
        self.check_primary_from_handle::<Media>(handle, trans, set_gid)
    }
    /// `check_place_from_handle`.
    fn check_place_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
        set_gid: bool,
    ) -> Result<(), DbError> {
        self.check_primary_from_handle::<Place>(handle, trans, set_gid)
    }
    /// `check_family_from_handle`.
    fn check_family_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
        set_gid: bool,
    ) -> Result<(), DbError> {
        self.check_primary_from_handle::<Family>(handle, trans, set_gid)
    }
    /// `check_repository_from_handle`.
    fn check_repository_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
        set_gid: bool,
    ) -> Result<(), DbError> {
        self.check_primary_from_handle::<Repository>(handle, trans, set_gid)
    }
    /// `check_note_from_handle`.
    fn check_note_from_handle(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
        set_gid: bool,
    ) -> Result<(), DbError> {
        self.check_primary_from_handle::<Note>(handle, trans, set_gid)
    }
    /// `check_tag_from_handle`.
    fn check_tag_from_handle(&mut self, handle: &str, trans: &mut DbTxn) -> Result<(), DbError>;
}

impl DbMixin for DbGeneric {
    fn find_primary_from_handle<T: DbObject>(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(T, bool), DbError> {
        let mut obj = T::default();
        let mut new = true;
        if let Some(raw) = self.get_raw_data(T::KEY, handle).cloned() {
            obj.set_object_state(&raw)?;
            if obj.db_gramps_id().is_some() {
                new = false;
            }
        } else {
            *obj.handle_mut() = Some(handle.to_owned());
            self.add(&mut obj, trans, true)?;
        }
        Ok((obj, new))
    }

    fn find_table_from_handle<T: DbObject>(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(T, bool), DbError> {
        let mut obj = T::default();
        if let Some(raw) = self.get_raw_data(T::KEY, handle).cloned() {
            obj.set_object_state(&raw)?;
            Ok((obj, false))
        } else {
            *obj.handle_mut() = Some(handle.to_owned());
            self.add(&mut obj, trans, true)?;
            Ok((obj, true))
        }
    }

    fn check_primary_from_handle<T: DbObject>(
        &mut self,
        handle: &str,
        trans: &mut DbTxn,
        set_gid: bool,
    ) -> Result<(), DbError> {
        if !self.has_handle(T::KEY, handle) {
            let mut obj = T::default();
            *obj.handle_mut() = Some(handle.to_owned());
            self.add(&mut obj, trans, set_gid)?;
        }
        Ok(())
    }

    fn check_tag_from_handle(&mut self, handle: &str, trans: &mut DbTxn) -> Result<(), DbError> {
        if !self.has_handle(ObjKey::Tag, handle) {
            let mut tag = Tag::default();
            *tag.handle_mut() = Some(handle.to_owned());
            self.add(&mut tag, trans, true)?;
        }
        Ok(())
    }
}
