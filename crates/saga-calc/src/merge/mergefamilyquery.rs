//! Port of gramps/gen/merge/mergefamilyquery.py
//!
//! `MergeFamilyQuery`: merge two families, and their fathers and their mothers when they differ (without merging the families those people have). The father and mother that stay may come from either family (`phoenix_fh`, `phoenix_mh`): the parent of the other family is then swapped in.

use saga_db::DbTxn;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::primaryobj::BasicPrimaryObject;

use super::{MergeError, MergePersonQuery, check, handle_of, replace_reference, tr};

/// The `parent` argument of `merge_person`: `"father"` or `"mother"`. Gramps raises `ValueError` for any other string, which this type rules out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parent {
    Father,
    Mother,
}

/// `MergeFamilyQuery`.
pub struct MergeFamilyQuery<'a> {
    pub database: &'a mut DbGeneric,
    pub phoenix: Family,
    pub titanic: Family,
    pub phoenix_fh: Option<Handle>,
    pub phoenix_mh: Option<Handle>,
    pub titanic_fh: Option<Handle>,
    pub titanic_mh: Option<Handle>,
    pub father_swapped: bool,
    pub mother_swapped: bool,
}

impl<'a> MergeFamilyQuery<'a> {
    /// `MergeFamilyQuery(database, phoenix, titanic, phoenix_fh, phoenix_mh)`: `None` takes the phoenix's own father or mother. A father or mother taken from neither family is the `AssertionError` of Gramps.
    pub fn new(
        database: &'a mut DbGeneric,
        phoenix: Family,
        titanic: Family,
        phoenix_fh: Option<Handle>,
        phoenix_mh: Option<Handle>,
    ) -> Result<Self, MergeError> {
        let phoenix_fh = phoenix_fh.or_else(|| phoenix.father_handle.clone());
        let phoenix_mh = phoenix_mh.or_else(|| phoenix.mother_handle.clone());
        let (titanic_fh, father_swapped) = if phoenix.father_handle == phoenix_fh {
            (titanic.father_handle.clone(), false)
        } else {
            check(phoenix_fh == titanic.father_handle, || {
                "self.phoenix_fh == self.titanic.get_father_handle()".to_owned()
            })?;
            (phoenix.father_handle.clone(), true)
        };
        let (titanic_mh, mother_swapped) = if phoenix.mother_handle == phoenix_mh {
            (titanic.mother_handle.clone(), false)
        } else {
            check(phoenix_mh == titanic.mother_handle, || {
                "self.phoenix_mh == self.titanic.get_mother_handle()".to_owned()
            })?;
            (phoenix.mother_handle.clone(), true)
        };
        Ok(Self {
            database,
            phoenix,
            titanic,
            phoenix_fh,
            phoenix_mh,
            titanic_fh,
            titanic_mh,
            father_swapped,
            mother_swapped,
        })
    }

    /// `merge_person`: merge two parents, either of which may be missing; no family is merged.
    pub fn merge_person(
        &mut self,
        phoenix_person: Option<Person>,
        titanic_person: Option<Person>,
        parent: Parent,
        trans: &mut DbTxn,
    ) -> Result<(), MergeError> {
        let new_handle = handle_of(&self.phoenix);
        let old_handle = handle_of(&self.titanic);
        let swapped = match parent {
            Parent::Father => self.father_swapped,
            Parent::Mother => self.mother_swapped,
        };
        let Some(mut phoenix_person) = phoenix_person else {
            if titanic_person.is_some() {
                return Err(MergeError::Merge(
                    "When merging people where one person doesn't exist, that \"person\" must be the person that will be deleted from the database.".to_owned(),
                ));
            }
            return Ok(());
        };
        let Some(titanic_person) = titanic_person else {
            let phoenix_person_handle = handle_of(&phoenix_person);
            let (family, family_handle) = if swapped {
                (&mut self.phoenix, new_handle)
            } else {
                (&mut self.titanic, old_handle)
            };
            if family
                .get_child_ref_list()
                .iter()
                .any(|childref| childref.r#ref.as_deref() == Some(phoenix_person_handle.as_str()))
            {
                return Err(MergeError::Merge(tr(
                    "A parent and child cannot be merged. To merge these people, you must first break the relationship between them.",
                )));
            }
            phoenix_person.add_family_handle(family_handle);
            match parent {
                Parent::Father => family.set_father_handle(Some(phoenix_person_handle)),
                Parent::Mother => family.set_mother_handle(Some(phoenix_person_handle)),
            }
            self.database.commit_family(family, trans, None);
            self.database
                .commit_person(&mut phoenix_person, trans, None);
            return Ok(());
        };
        let mut query = MergePersonQuery::new(self.database, phoenix_person, titanic_person)?;
        query.execute(false, Some(trans))?;
        Ok(())
    }

    /// `get_person_from_handle` of a parent handle, `None` for no parent.
    fn person(&self, handle: Option<&Handle>) -> Result<Option<Person>, MergeError> {
        match handle.filter(|handle| !handle.is_empty()) {
            Some(handle) => Ok(Some(self.database.get_person_from_handle(handle)?)),
            None => Ok(None),
        }
    }

    /// `execute`: merge the two families in a transaction "Merge Family".
    pub fn execute(&mut self) -> Result<(), MergeError> {
        let mut trans = self.database.transaction_begin(&tr("Merge Family"), false);
        match self.execute_in(&mut trans) {
            Ok(()) => {
                self.database.transaction_commit(&mut trans)?;
                Ok(())
            }
            Err(err) => {
                self.database.transaction_abort(&mut trans);
                Err(err)
            }
        }
    }

    /// The body of `execute`, in the caller's transaction, which the caller commits, or aborts on an error. Gramps has no such method: the interface uses it to change the family that goes, in the tree, in the same undo step. That family is read again from the tree once the parents are merged.
    pub fn execute_in(&mut self, trans: &mut DbTxn) -> Result<(), MergeError> {
        let new_handle = handle_of(&self.phoenix);
        let old_handle = handle_of(&self.titanic);

        // Commit the family in case the phoenix's Gramps ID or relationship has changed.
        self.database.commit_family(&mut self.phoenix, trans, None);
        if self.phoenix_fh != self.titanic_fh {
            let phoenix_father = self.person(self.phoenix_fh.as_ref())?;
            let titanic_father = self.person(self.titanic_fh.as_ref())?;
            self.merge_person(phoenix_father, titanic_father, Parent::Father, trans)?;
        }
        if self.phoenix_mh != self.titanic_mh {
            let phoenix_mother = self.person(self.phoenix_mh.as_ref())?;
            let titanic_mother = self.person(self.titanic_mh.as_ref())?;
            self.merge_person(phoenix_mother, titanic_mother, Parent::Mother, trans)?;
        }
        // Reload the families in case the merge of the parents changed them.
        self.phoenix = self.database.get_family_from_handle(&new_handle)?;
        self.titanic = self.database.get_family_from_handle(&old_handle)?;

        let phoenix_father = self.person(self.phoenix_fh.as_ref())?;
        let phoenix_mother = self.person(self.phoenix_mh.as_ref())?;
        self.phoenix.merge(&self.titanic);
        self.database.commit_family(&mut self.phoenix, trans, None);
        for childref in self.titanic.get_child_ref_list() {
            let mut child = self
                .database
                .get_person_from_handle(childref.r#ref.as_deref().unwrap_or_default())?;
            if child.parent_family_list.contains(&new_handle) {
                child.remove_handle_references("Family", std::slice::from_ref(&old_handle));
            } else {
                child.replace_handle_reference("Family", &old_handle, &new_handle);
            }
            self.database.commit_person(&mut child, trans, None);
        }
        if let Some(mut phoenix_father) = phoenix_father {
            phoenix_father.remove_family_handle(&old_handle);
            self.database
                .commit_person(&mut phoenix_father, trans, None);
        }
        if let Some(mut phoenix_mother) = phoenix_mother {
            phoenix_mother.remove_family_handle(&old_handle);
            self.database
                .commit_person(&mut phoenix_mother, trans, None);
        }
        // Replace the family in LDS ordinances and notes.
        for (ref_obj, ref_handle) in self
            .database
            .find_backlink_handles(&old_handle, Some(&["Person", "Note"]))
        {
            if self.titanic_fh.as_ref() == Some(&ref_handle)
                || self.titanic_mh.as_ref() == Some(&ref_handle)
            {
                continue;
            }
            replace_reference(
                self.database,
                &ref_obj,
                &ref_handle,
                trans,
                "Family",
                &old_handle,
                &new_handle,
                ref_handle != old_handle,
            )?;
        }
        self.database.remove_family(&old_handle, trans);
        Ok(())
    }
}
