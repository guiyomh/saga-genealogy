//! Port of gramps/plugins/tool/findloop.py
//!
//! "Find database loop": walk the descendants of every person and report each loop, where a person is their own ancestor. `FindLoop.__init__` and `descendants` fill the rows of Gramps' list; the window, and the family editor a row opens, are left to the interface.

use indexmap::IndexSet;
use std::collections::HashSet;

use saga_db::DbError;
use saga_model::baseobj::Handle;
use saga_model::person::Person;
use saga_model::primaryobj::BasicPrimaryObject;

use super::{ToolError, display};
use crate::dbread::ReadDb;

/// A row of Gramps' list: the parent's ID and name, the child's ID and name, the family's ID, and the number of the loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopRow {
    pub parent_id: String,
    pub parent_name: String,
    pub child_id: String,
    pub child_name: String,
    pub family_id: String,
    pub loop_number: String,
}

fn gid<T: BasicPrimaryObject>(obj: &T) -> String {
    obj.get_gramps_id().cloned().unwrap_or_default()
}

/// The search of `FindLoop`.
pub struct FindLoop<'a> {
    db: &'a dyn ReadDb,
    /// The rows of the list, in the order Gramps appends them.
    pub rows: Vec<LoopRow>,
    curr_fam: Option<String>,
    parent: Option<Person>,
    done: HashSet<Handle>,
    loop_count: usize,
}

impl<'a> FindLoop<'a> {
    /// `FindLoop.__init__` without its window: search from every person, in the order of `get_person_handles`.
    pub fn run(db: &'a dyn ReadDb) -> Result<Vec<LoopRow>, ToolError> {
        let mut tool = FindLoop {
            db,
            rows: Vec::new(),
            curr_fam: None,
            parent: None,
            done: HashSet::new(),
            loop_count: 0,
        };
        let mut pset: IndexSet<Handle> = IndexSet::new();
        for person_handle in db.get_person_handles() {
            db.get_person_from_handle(&person_handle)?;
            tool.parent = None;
            tool.descendants(&person_handle, &mut pset)?;
        }
        Ok(tool.rows)
    }

    /// `descendants`: whether `person_handle` is part of a loop.
    fn descendants(
        &mut self,
        person_handle: &str,
        pset: &mut IndexSet<Handle>,
    ) -> Result<bool, ToolError> {
        if self.done.contains(person_handle) {
            return Ok(false);
        }
        if pset.contains(person_handle) {
            let mut person = self.db.get_person_from_handle(person_handle)?;
            let parent = self
                .parent
                .clone()
                .expect("a person on the path has a parent");
            let row = LoopRow {
                parent_id: gid(&parent),
                parent_name: display(&parent)?,
                child_id: gid(&person),
                child_name: display(&person)?,
                family_id: self.curr_fam.clone().unwrap_or_default(),
                loop_number: String::new(),
            };
            let found = self.rows.iter().any(|r| {
                (
                    &r.parent_id,
                    &r.parent_name,
                    &r.child_id,
                    &r.child_name,
                    &r.family_id,
                ) == (
                    &row.parent_id,
                    &row.parent_name,
                    &row.child_id,
                    &row.child_name,
                    &row.family_id,
                )
            });
            if !found {
                self.loop_count += 1;
                self.rows.push(LoopRow {
                    loop_number: self.loop_count.to_string(),
                    ..row
                });
                let mut state = 0;
                for hndl in pset.iter() {
                    if hndl != person_handle && state == 0 {
                        continue;
                    }
                    if state == 0 {
                        state = 1;
                        continue;
                    }
                    let parent = person;
                    person = self.db.get_person_from_handle(hndl)?;
                    // Kept from Gramps: without a common family, the last parent family of the person.
                    let parents = person.get_parent_family_handle_list();
                    let fam_h = parents
                        .iter()
                        .find(|h| parent.get_family_handle_list().contains(h))
                        .or(parents.last())
                        .ok_or_else(|| {
                            DbError::Handle("NameError: name 'fam_h' is not defined".to_owned())
                        })?;
                    let family = self.db.get_family_from_handle(fam_h)?;
                    self.rows.push(LoopRow {
                        parent_id: gid(&parent),
                        parent_name: display(&parent)?,
                        child_id: gid(&person),
                        child_name: display(&person)?,
                        family_id: gid(&family),
                        loop_number: self.loop_count.to_string(),
                    });
                    self.parent = Some(parent);
                }
            }
            return Ok(true);
        }
        let person = self.db.get_person_from_handle(person_handle)?;
        pset.insert(person_handle.to_owned());
        let mut in_loop = false;
        for family_handle in person.get_family_handle_list() {
            let family = match self.db.get_family_from_handle(family_handle) {
                Ok(family) => family,
                // `if not family: continue`: a family a proxy hides.
                Err(DbError::Handle(_)) => continue,
                Err(err) => return Err(err.into()),
            };
            for child_ref in family.get_child_ref_list() {
                let child_handle = child_ref.r#ref.clone().unwrap_or_default();
                self.curr_fam = Some(gid(&family));
                self.parent = Some(person.clone());
                in_loop |= self.descendants(&child_handle, pset)?;
            }
        }
        let person_handle = pset.pop().expect("the person pushed above");
        if !in_loop {
            self.done.insert(person_handle);
            return Ok(false);
        }
        Ok(true)
    }
}
