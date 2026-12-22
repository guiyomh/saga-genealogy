//! Port of gramps/gen/merge/mergepersonquery.py
//!
//! `MergePersonQuery`: merge two people, and, when they are spouses of the same person in two families, those families. Gramps passes the database to the constructor and keeps it; so does Saga, as a mutable borrow.

use saga_db::DbTxn;
use saga_db::generic::DbGeneric;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::primaryobj::BasicPrimaryObject;

use super::{MergeError, handle_of, replace_reference, tr};

/// `MergePersonQuery`: the database, the person who stays (`phoenix`) and the person who goes (`titanic`).
pub struct MergePersonQuery<'a> {
    pub database: &'a mut DbGeneric,
    pub phoenix: Person,
    pub titanic: Person,
}

impl<'a> MergePersonQuery<'a> {
    /// `MergePersonQuery(database, phoenix, titanic)`: the `MergeError` of two spouses, or of a parent and their child.
    pub fn new(
        database: &'a mut DbGeneric,
        phoenix: Person,
        titanic: Person,
    ) -> Result<Self, MergeError> {
        if Self::check_for_spouse(&phoenix, &titanic) {
            return Err(MergeError::Merge(tr(
                "Spouses cannot be merged. To merge these people, you must first break the relationship between them.",
            )));
        }
        if Self::check_for_child(&phoenix, &titanic) {
            return Err(MergeError::Merge(tr(
                "A parent and child cannot be merged. To merge these people, you must first break the relationship between them.",
            )));
        }
        Ok(Self {
            database,
            phoenix,
            titanic,
        })
    }

    /// `check_for_spouse`: whether the two share a family as partners.
    pub fn check_for_spouse(person1: &Person, person2: &Person) -> bool {
        person1
            .get_family_handle_list()
            .iter()
            .any(|handle| person2.get_family_handle_list().contains(handle))
    }

    /// `check_for_child`: whether one is a partner in a family the other is a child of.
    pub fn check_for_child(person1: &Person, person2: &Person) -> bool {
        let fs1 = person1.get_family_handle_list();
        let fp1 = person1.get_parent_family_handle_list();
        let fs2 = person2.get_family_handle_list();
        let fp2 = person2.get_parent_family_handle_list();
        fs1.iter().any(|handle| fp2.contains(handle))
            || fs2.iter().any(|handle| fp1.contains(handle))
    }

    /// `merge_families`: merge `family` into the family `main_family_handle`.
    pub fn merge_families(
        &mut self,
        main_family_handle: &str,
        family: &Family,
        trans: &mut DbTxn,
    ) -> Result<(), MergeError> {
        let new_handle = handle_of(&self.phoenix);
        let old_handle = handle_of(&self.titanic);
        let family_handle = handle_of(family);
        let mut main_family = self.database.get_family_from_handle(main_family_handle)?;
        main_family.merge(family);
        for childref in family.get_child_ref_list() {
            let mut child = self
                .database
                .get_person_from_handle(childref.r#ref.as_deref().unwrap_or_default())?;
            if child
                .parent_family_list
                .iter()
                .any(|handle| handle == main_family_handle)
            {
                child.remove_handle_references("Family", std::slice::from_ref(&family_handle));
            } else {
                child.replace_handle_reference("Family", &family_handle, main_family_handle);
            }
            self.database.commit_person(&mut child, trans, None);
        }
        self.phoenix.remove_family_handle(&family_handle);
        self.database.commit_person(&mut self.phoenix, trans, None);
        let family_father_handle = family.get_father_handle();
        let spouse_handle = if family_father_handle == Some(&new_handle) {
            family.get_mother_handle()
        } else {
            family_father_handle
        };
        if let Some(spouse_handle) = spouse_handle.filter(|handle| !handle.is_empty()) {
            let mut spouse = self.database.get_person_from_handle(spouse_handle)?;
            spouse.remove_family_handle(&family_handle);
            self.database.commit_person(&mut spouse, trans, None);
        }
        // Replace the family in LDS ordinances.
        for (ref_obj, ref_handle) in self
            .database
            .find_backlink_handles(&family_handle, Some(&["Person", "Note"]))
        {
            if ref_handle == old_handle {
                continue;
            }
            replace_reference(
                self.database,
                &ref_obj,
                &ref_handle,
                trans,
                "Family",
                &family_handle,
                main_family_handle,
                true,
            )?;
        }
        self.database.remove_family(&family_handle, trans);
        self.database.commit_family(&mut main_family, trans, None);
        Ok(())
    }

    /// `execute(family_merger, trans)`: merge the two people, in `trans` or, without one, in a transaction "Merge Person" of its own. Whether the families were all merged: false when a family merge was skipped, the families being too complex.
    pub fn execute(
        &mut self,
        family_merger: bool,
        trans: Option<&mut DbTxn>,
    ) -> Result<bool, MergeError> {
        match trans {
            Some(trans) => self.execute_in(family_merger, trans),
            None => {
                let mut trans = self.database.transaction_begin(&tr("Merge Person"), false);
                match self.execute_in(family_merger, &mut trans) {
                    Ok(result) => {
                        self.database.transaction_commit(&mut trans)?;
                        Ok(result)
                    }
                    Err(err) => {
                        self.database.transaction_abort(&mut trans);
                        Err(err)
                    }
                }
            }
        }
    }

    /// `__execute`: the merge, `trans` being compulsory.
    fn execute_in(&mut self, family_merger: bool, trans: &mut DbTxn) -> Result<bool, MergeError> {
        let new_handle = handle_of(&self.phoenix);
        let old_handle = handle_of(&self.titanic);

        self.phoenix.merge(&self.titanic);
        self.database.commit_person(&mut self.phoenix, trans, None);

        for (ref_obj, handle) in self
            .database
            .find_backlink_handles(&old_handle, Some(&["Person", "Note"]))
        {
            replace_reference(
                self.database,
                &ref_obj,
                &handle,
                trans,
                "Person",
                &old_handle,
                &new_handle,
                handle != old_handle,
            )?;
        }

        for family_handle in self.phoenix.get_parent_family_handle_list().clone() {
            let mut family = self.database.get_family_from_handle(&family_handle)?;
            if family.has_handle_reference("Person", &old_handle) {
                family.replace_handle_reference("Person", &old_handle, &new_handle);
                self.database.commit_family(&mut family, trans, None);
            }
        }

        let mut family_merge_guard = false;
        let mut parent_list: Vec<(Option<String>, Option<String>)> = Vec::new();
        let mut parent_list_orig: Vec<(Option<String>, Option<String>)> = Vec::new();
        let mut family_merge_ok = true;
        let family_handle_list = self.phoenix.get_family_handle_list().clone();
        for family_handle in &family_handle_list {
            let mut family = self.database.get_family_from_handle(family_handle)?;
            let mut parents = (family.father_handle.clone(), family.mother_handle.clone());
            parent_list_orig.push(parents.clone());
            if family.has_handle_reference("Person", &old_handle) {
                family.replace_handle_reference("Person", &old_handle, &new_handle);
                if family_merger && parent_list_orig.iter().filter(|p| **p == parents).count() > 1 {
                    // A person with multiple relations with the same spouse is about to be merged. This is beyond the capabilities of the merge routine. The family merge is skipped.
                    family_merge_ok = false;
                }
                parents = (family.father_handle.clone(), family.mother_handle.clone());
                // Prune means merging families in this case.
                if family_merger && family_merge_ok && parent_list.contains(&parents) {
                    // Also merge when the father or the mother is missing.
                    if family_merge_guard {
                        // Multiple families get merged. This is unusual, the merge is skipped.
                        family_merge_ok = false;
                    } else {
                        let idx = parent_list
                            .iter()
                            .position(|p| *p == parents)
                            .unwrap_or_default();
                        let main_family_handle = family_handle_list[idx].clone();
                        self.merge_families(&main_family_handle, &family, trans)?;
                        family_merge_guard = true;
                        continue;
                    }
                }
                self.database.commit_family(&mut family, trans, None);
            }
            parent_list.push(parents);
        }

        let hp_hdl = self.database.get_default_handle();
        if hp_hdl.as_deref() == Some(old_handle.as_str()) && old_handle != new_handle {
            self.database.set_default_person_handle(Some(&new_handle));
        }

        self.database.remove_person(&old_handle, trans);
        Ok(family_merge_ok)
    }
}
