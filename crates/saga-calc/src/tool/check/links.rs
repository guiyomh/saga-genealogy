//! Port of gramps/plugins/tool/check.py
//!
//! The links between people and families. The family is right: a record of a person that says otherwise is corrected.

use std::collections::{BTreeSet, HashSet};

use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::family::Family;
use saga_model::person::{Gender, Person};
use saga_model::tableobj::TableObject;

use super::super::ToolError;
use super::{CheckIntegrity, Problem, named};

/// The father and the mother of a family.
const PARENTS: [fn(&mut Family) -> &mut Option<Handle>; 2] = [
    |family| &mut family.father_handle,
    |family| &mut family.mother_handle,
];

impl CheckIntegrity<'_> {
    /// `family_errors`.
    pub(super) fn link_errors(&self) -> usize {
        self.corrected.broken_parent_links.len()
            + self.corrected.broken_links.len()
            + self.corrected.empty_families.len()
            + self.corrected.duplicate_links
    }

    /// `check_for_broken_family_links`.
    pub(super) fn correct_family_links(&mut self) -> Result<(), ToolError> {
        let families = self.db.get_handles(ObjKey::Family);
        for handle in &families {
            let mut family: Family = self.load(handle)?;
            let parents = self.correct_parents(handle, &mut family)?;
            self.correct_children(handle, &mut family, &parents)?;
        }
        let mut last_family = families.last().cloned().unwrap_or_default();
        for handle in self.db.get_handles(ObjKey::Person) {
            let mut person: Person = self.load(&handle)?;
            self.correct_families_as_child(&handle, &mut person, &last_family)?;
            self.correct_families_as_parent(&handle, &mut person, &mut last_family)?;
        }
        Ok(())
    }

    /// Remove the parents that do not exist, and complete the records of the others, which it returns.
    fn correct_parents(
        &mut self,
        handle: &Handle,
        family: &mut Family,
    ) -> Result<Vec<Person>, ToolError> {
        let mut parents = Vec::new();
        for parent in PARENTS {
            let Some(person) = named(parent(family).as_ref()).cloned() else {
                continue;
            };
            if let Some(person) = self.get::<Person>(&person)? {
                parents.push(person);
                continue;
            }
            self.note(Problem::ParentMissing, ObjKey::Family, handle)?;
            *parent(family) = None;
            self.commit(family);
            self.corrected
                .broken_parent_links
                .push((person, handle.clone()));
        }
        for person in &mut parents {
            if !person.family_list.contains(handle) {
                let parent = person.handle().cloned().unwrap_or_default();
                let text = self.family_text(handle)?;
                self.note(Problem::ParentUnaware(text), ObjKey::Person, &parent)?;
                person.add_family_handle(handle.clone());
                self.commit(person);
                self.corrected
                    .broken_parent_links
                    .push((parent, handle.clone()));
            }
        }
        Ok(parents)
    }

    fn correct_children(
        &mut self,
        handle: &Handle,
        family: &mut Family,
        parents: &[Person],
    ) -> Result<(), ToolError> {
        for child_ref in family.child_ref_list.clone() {
            let child = child_ref.r#ref.clone().unwrap_or_default();
            match self.get::<Person>(&child)? {
                None => self.note(Problem::ChildMissing, ObjKey::Family, handle)?,
                Some(_) if parents.iter().any(|p| p.handle() == Some(&child)) => {
                    let text = self.family_text(handle)?;
                    self.note(Problem::ChildIsParent(text), ObjKey::Person, &child)?;
                }
                Some(mut person) => {
                    if !person.parent_family_list.contains(handle) {
                        let text = self.family_text(handle)?;
                        self.note(Problem::ChildUnaware(text), ObjKey::Person, &child)?;
                        person.add_parent_family_handle(handle.clone());
                        self.commit(&mut person);
                    }
                    continue;
                }
            }
            family.remove_child_ref(&child_ref);
            self.commit(family);
            self.corrected.broken_links.push((child, handle.clone()));
        }

        let listed = family.child_ref_list.len();
        let mut seen = HashSet::new();
        family
            .child_ref_list
            .retain(|child| seen.insert(child.r#ref.clone()));
        if family.child_ref_list.len() != listed {
            self.note(Problem::ChildTwice, ObjKey::Family, handle)?;
            self.commit(family);
        }
        Ok(())
    }

    /// The families whose child a person says to be.
    fn correct_families_as_child(
        &mut self,
        handle: &Handle,
        person: &mut Person,
        last_family: &Handle,
    ) -> Result<(), ToolError> {
        let unique: BTreeSet<Handle> = person.parent_family_list.iter().cloned().collect();
        if unique.len() != person.parent_family_list.len() {
            self.note(Problem::ParentsTwice, ObjKey::Person, handle)?;
            person.parent_family_list = unique.into_iter().collect();
            self.commit(person);
        }
        // A copy of the list is walked: an item removed from the list itself would hide the next one.
        for parents in person.parent_family_list.clone() {
            let problem = match self.get::<Family>(&parents)? {
                None => {
                    // Gramps does not count it, and may say that there was no error.
                    self.corrected
                        .broken_links
                        .push((handle.clone(), parents.clone()));
                    Problem::FamilyMissing
                }
                Some(family) => {
                    let mut children = family.child_ref_list.iter();
                    if children.any(|child| child.r#ref.as_ref() == Some(handle)) {
                        continue;
                    }
                    // The report of Gramps names the last family walked, not this one.
                    self.corrected
                        .broken_links
                        .push((handle.clone(), last_family.clone()));
                    Problem::FamilyUnaware(self.family_text(&parents)?)
                }
            };
            self.note(problem, ObjKey::Person, handle)?;
            person.remove_parent_family_handle(&parents);
            self.commit(person);
        }
        Ok(())
    }

    /// The families whose father or mother a person says to be.
    fn correct_families_as_parent(
        &mut self,
        handle: &Handle,
        person: &mut Person,
        last_family: &mut Handle,
    ) -> Result<(), ToolError> {
        // As in Gramps, the list shrinks under the loop, which skips the item after each one removed. Each is counted in `broken_links`, so `passes` comes back for what was skipped.
        let mut index = 0;
        while let Some(couple) = person.family_list.get(index).cloned() {
            index += 1;
            last_family.clone_from(&couple);
            let problem = match self.get::<Family>(&couple)? {
                None => Problem::FamilyMissing,
                Some(f)
                    if [&f.father_handle, &f.mother_handle].contains(&&Some(handle.clone())) =>
                {
                    continue;
                }
                Some(_) => Problem::FamilyUnaware(self.family_text(&couple)?),
            };
            self.note(problem, ObjKey::Person, handle)?;
            person.remove_family_handle(&couple);
            self.commit(person);
            self.corrected.broken_links.push((handle.clone(), couple));
        }
        Ok(())
    }

    /// `cleanup_duplicate_spouses`.
    pub(super) fn correct_spouses_listed_twice(&mut self) -> Result<(), ToolError> {
        for handle in self.db.get_handles(ObjKey::Person) {
            let mut person: Person = self.load(&handle)?;
            let mut seen = HashSet::new();
            let mut twice = BTreeSet::new();
            person.family_list.retain(|couple| {
                let first = seen.insert(couple.clone());
                if !first {
                    twice.insert(couple.clone());
                }
                first
            });
            if twice.is_empty() {
                continue;
            }
            for couple in &twice {
                let family = self.family_text(couple)?;
                self.note(Problem::CoupleTwice(family), ObjKey::Person, &handle)?;
            }
            // Gramps counts every couple of the person.
            self.corrected.duplicate_links += person.family_list.len();
            self.commit(&mut person);
        }
        Ok(())
    }

    /// `check_parent_relationships`: a woman as father or a man as mother change places, unless both have the same gender.
    pub(super) fn swap_parents(&mut self) -> Result<(), ToolError> {
        for handle in self.db.get_handles(ObjKey::Family) {
            let mut family: Family = self.load(&handle)?;
            let gender = |parent: &Option<Handle>| -> Result<Option<Gender>, ToolError> {
                let person = named(parent.as_ref()).map(|parent| self.load::<Person>(parent));
                Ok(person.transpose()?.map(|person| person.gender))
            };
            let father = gender(&family.father_handle)?;
            let mother = gender(&family.mother_handle)?;
            if father != mother && (father == Some(Gender::Female) || mother == Some(Gender::Male))
            {
                self.note(Problem::ParentsSwapped, ObjKey::Family, &handle)?;
                std::mem::swap(&mut family.father_handle, &mut family.mother_handle);
                self.commit(&mut family);
                self.corrected.swapped_parents += 1;
            }
        }
        Ok(())
    }

    /// `cleanup_empty_families`.
    pub(super) fn remove_empty_families(&mut self) -> Result<(), ToolError> {
        for handle in self.db.get_handles(ObjKey::Family) {
            let family: Family = self.load(&handle)?;
            if named(family.father_handle.as_ref()).is_some()
                || named(family.mother_handle.as_ref()).is_some()
                || !family.child_ref_list.is_empty()
                || (!self.as_gramps && self.is_family_of_an_ordinance(&handle)?)
            {
                continue;
            }
            self.note(Problem::EmptyFamily, ObjKey::Family, &handle)?;
            for person in self.db.get_handles(ObjKey::Person) {
                let mut person: Person = self.load(&person)?;
                let as_child = person.remove_parent_family_handle(&handle);
                if person.remove_family_handle(&handle) || as_child {
                    self.commit(&mut person);
                }
            }
            self.db.remove(ObjKey::Family, &handle, &mut self.trans);
            self.corrected
                .empty_families
                .push(family.saga_id.unwrap_or_default());
        }
        Ok(())
    }

    /// Whether an LDS ordinance of someone names this family: `make_missing_records` would make it again.
    fn is_family_of_an_ordinance(&self, family: &Handle) -> Result<bool, ToolError> {
        for (_, person) in self.db.find_backlink_handles(family, Some(&["Person"])) {
            let person = self.get::<Person>(&person)?;
            let mut ordinances = person.iter().flat_map(|person| &person.lds_ord_list);
            if ordinances.any(|ordinance| ordinance.famc.as_ref() == Some(family)) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
