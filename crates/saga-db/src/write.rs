//! Port of the `DbWriteBase` methods of gramps/gen/db/base.py that change several objects at once: adding and removing a child, removing a parent, deleting a person or a family with every reference to it, and `set_birth_death_index`. The editors of `saga-app` use them (M7).
//!
//! Gramps opens a transaction of its own when it is given none; here the caller always gives one, as every editor of Saga commits one transaction (`port/notes.md`, M7). The descriptions Gramps gives the transaction are kept (`set_description`).

use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::eventbase::EventBase;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::primaryobj::BasicPrimaryObject;

use crate::dbconst::ObjKey;
use crate::exceptions::DbException;
use crate::generic::{DbError, DbGeneric, DbObject};
use crate::txn::DbTxn;

fn tr(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}

fn empty(family: &Family) -> bool {
    family.get_father_handle().is_none_or(String::is_empty)
        && family.get_mother_handle().is_none_or(String::is_empty)
        && family.get_child_ref_list().is_empty()
}

impl DbGeneric {
    /// `obj.remove_handle_references(classname, handles)` and `commit_<class>` on an object of class `T`.
    fn remove_references_in<T: DbObject + BasicPrimaryObject>(
        &mut self,
        handle: &str,
        classname: &str,
        handles: &[Handle],
        trans: &mut DbTxn,
    ) -> Result<(), DbError> {
        let mut obj: T = self.get_from_handle(handle)?;
        obj.remove_handle_references(classname, handles);
        self.commit(&mut obj, trans, None);
        Ok(())
    }

    /// The loop of `delete_person_from_database` and `__remove_family_relationships`: every object that references `handle` forgets it. Also the cleanup of `ListView.remove_object_from_handle` (gramps/gui/views/listview.py), which the views use to delete an event, a place or a source.
    pub fn remove_backlinks(
        &mut self,
        classname: &str,
        handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(), DbError> {
        let handles = vec![handle.to_owned()];
        for (obj_type, ohandle) in self.find_backlink_handles(handle, None) {
            match ObjKey::from_class_name(&obj_type) {
                Some(ObjKey::Person) => {
                    self.remove_references_in::<Person>(&ohandle, classname, &handles, trans)?
                }
                Some(ObjKey::Family) => {
                    self.remove_references_in::<Family>(&ohandle, classname, &handles, trans)?
                }
                Some(ObjKey::Event) => self.remove_references_in::<saga_model::event::Event>(
                    &ohandle, classname, &handles, trans,
                )?,
                Some(ObjKey::Place) => self.remove_references_in::<saga_model::place::Place>(
                    &ohandle, classname, &handles, trans,
                )?,
                Some(ObjKey::Source) => self.remove_references_in::<saga_model::src::Source>(
                    &ohandle, classname, &handles, trans,
                )?,
                Some(ObjKey::Citation) => self
                    .remove_references_in::<saga_model::citation::Citation>(
                        &ohandle, classname, &handles, trans,
                    )?,
                Some(ObjKey::Media) => self.remove_references_in::<saga_model::media::Media>(
                    &ohandle, classname, &handles, trans,
                )?,
                Some(ObjKey::Repository) => self
                    .remove_references_in::<saga_model::repo::Repository>(
                        &ohandle, classname, &handles, trans,
                    )?,
                Some(ObjKey::Note) => self.remove_references_in::<saga_model::note::Note>(
                    &ohandle, classname, &handles, trans,
                )?,
                Some(ObjKey::Tag) | None => {}
            }
        }
        Ok(())
    }

    /// `add_child_to_family`.
    pub fn add_child_to_family(
        &mut self,
        family: &mut Family,
        child: &mut Person,
        mrel: ChildRefType,
        frel: ChildRefType,
        trans: &mut DbTxn,
    ) {
        let mut cref = ChildRef::new();
        cref.r#ref = child.handle.clone();
        cref.set_father_relation(frel);
        cref.set_mother_relation(mrel);
        family.add_child_ref(cref);
        child.add_parent_family_handle(family.handle.clone().unwrap_or_default());
        self.commit(family, trans, None);
        self.commit(child, trans, None);
    }

    /// `remove_child_from_family`: the person is no longer a child of the family, which is removed if nothing is left in it.
    pub fn remove_child_from_family(
        &mut self,
        person_handle: &str,
        family_handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(), DbError> {
        let mut person: Person = self.get_from_handle(person_handle)?;
        let mut family: Family = self.get_from_handle(family_handle)?;
        person.remove_parent_family_handle(family_handle);
        family.remove_child_handle(person_handle);
        if empty(&family) {
            self.remove_family_relationships(family_handle, trans)?;
        } else {
            self.commit(&mut family, trans, None);
        }
        self.commit(&mut person, trans, None);
        trans.set_description(&tr("Remove child from family"));
        Ok(())
    }

    /// `delete_person_from_database`: remove the person and every reference to them; a family left empty is removed.
    pub fn delete_person_from_database(
        &mut self,
        person: &Person,
        trans: &mut DbTxn,
    ) -> Result<(), DbError> {
        let handle = person.handle.clone().unwrap_or_default();
        if self.get_default_handle().as_deref() == Some(handle.as_str()) {
            self.set_default_person_handle(None);
        }
        for family_handle in person.get_family_handle_list() {
            if family_handle.is_empty() {
                continue;
            }
            let mut family: Family = self.get_from_handle(family_handle)?;
            if family.get_father_handle() == Some(&handle) {
                family.set_father_handle(None);
            } else if family.get_mother_handle() == Some(&handle) {
                family.set_mother_handle(None);
            }
            if empty(&family) {
                self.remove_family_relationships(family_handle, trans)?;
            } else {
                self.commit(&mut family, trans, None);
            }
        }
        for family_handle in person.get_parent_family_handle_list() {
            if family_handle.is_empty() {
                continue;
            }
            let mut family: Family = self.get_from_handle(family_handle)?;
            family.remove_child_handle(&handle);
            if empty(&family) {
                self.remove_family_relationships(family_handle, trans)?;
            } else {
                self.commit(&mut family, trans, None);
            }
        }
        self.remove_backlinks("Person", &handle, trans)?;
        self.remove_person(&handle, trans);
        Ok(())
    }

    /// `remove_family_relationships`: remove the family and every reference to it.
    pub fn remove_family_relationships(
        &mut self,
        family_handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(), DbError> {
        self.remove_backlinks("Family", family_handle, trans)?;
        self.remove_family(family_handle, trans);
        trans.set_description(&tr("Remove Family"));
        Ok(())
    }

    /// `remove_parent_from_family`: the person is no longer the father or mother of the family, which is removed if nothing is left in it. A person who is neither is an error, as Gramps' `DbTransactionCancel`.
    pub fn remove_parent_from_family(
        &mut self,
        person_handle: &str,
        family_handle: &str,
        trans: &mut DbTxn,
    ) -> Result<(), DbError> {
        let mut person: Person = self.get_from_handle(person_handle)?;
        let mut family: Family = self.get_from_handle(family_handle)?;
        person.remove_family_handle(family_handle);
        let msg = if family.get_father_handle().map(String::as_str) == Some(person_handle) {
            family.set_father_handle(None);
            tr("Remove father from family")
        } else if family.get_mother_handle().map(String::as_str) == Some(person_handle) {
            family.set_mother_handle(None);
            tr("Remove mother from family")
        } else {
            return Err(DbError::Exception(DbException::TransactionCancel(
                "The relation between the person and the family you try to remove is not consistent, please fix that first, for example from the family editor or by running the database repair tool, before removing the family.".to_owned(),
            )));
        };
        if empty(&family) {
            self.remove_family_relationships(family_handle, trans)?;
        } else {
            self.commit(&mut family, trans, None);
        }
        self.commit(&mut person, trans, None);
        trans.set_description(&msg);
        Ok(())
    }

    /// `set_birth_death_index`: the first primary birth and death of the person's events. The reference to an event that is no longer in the tree goes first: the event may have been deleted, here or on another computer, while the person was being edited, and what was typed must still be saved, without a broken link.
    pub fn set_birth_death_index(&self, person: &mut Person) -> Result<(), DbError> {
        let mut kept = Vec::new();
        for event_ref in &person.event_ref_list {
            let handle = event_ref.r#ref.as_deref().unwrap_or_default();
            // A failed reading is an error, not a missing event.
            if self.storage.has_handle(ObjKey::Event, handle)? {
                kept.push(event_ref.clone());
            }
        }
        person.event_ref_list = kept;
        let mut birth_ref_index = -1;
        let mut death_ref_index = -1;
        for (index, event_ref) in person.get_event_ref_list().iter().enumerate() {
            let handle = event_ref.r#ref.as_deref().unwrap_or_default();
            let event: saga_model::event::Event = self.get_from_handle(handle)?;
            let primary = event_ref.get_role().is_primary();
            if event.get_type().is_birth() && primary && birth_ref_index == -1 {
                birth_ref_index = index as i64;
            } else if event.get_type().is_death() && primary && death_ref_index == -1 {
                death_ref_index = index as i64;
            }
        }
        person.birth_ref_index = birth_ref_index;
        person.death_ref_index = death_ref_index;
        Ok(())
    }
}
