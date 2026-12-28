//! Port of gramps/gen/merge/mergeeventquery.py
//!
//! `MergeEventQuery`: merge two events, then point every reference to the one that goes at the one that stays. A person whose birth or death reference was the event that goes gets, as birth or death, the first primary birth or death of their event list. Gramps takes the `dbstate`; Saga takes its database.

use saga_db::DbTxn;
use saga_db::generic::DbGeneric;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::primaryobj::BasicPrimaryObject;

use super::{
    MergeError, check, execute_simple_in, handle_of, replace_reference, tr, unexpected, update,
};

/// `MergeEventQuery`: the database, the event that stays (`phoenix`) and the one that goes (`titanic`).
pub struct MergeEventQuery<'a> {
    pub database: &'a mut DbGeneric,
    pub phoenix: Event,
    pub titanic: Event,
}

impl<'a> MergeEventQuery<'a> {
    /// `MergeEventQuery(dbstate, phoenix, titanic)`.
    pub fn new(database: &'a mut DbGeneric, phoenix: Event, titanic: Event) -> Self {
        Self {
            database,
            phoenix,
            titanic,
        }
    }

    /// `execute`: the merge, in a transaction "Merge Event Objects".
    pub fn execute(&mut self) -> Result<(), MergeError> {
        let mut trans = self
            .database
            .transaction_begin(&tr("Merge Event Objects"), false);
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

    /// The body of `execute`, in the caller's transaction, which the caller commits, or aborts on an error. Gramps has no such method: the interface unites two events in the undo step of the merge of two people or two families.
    pub fn execute_in(&mut self, trans: &mut DbTxn) -> Result<(), MergeError> {
        let new_handle = handle_of(&self.phoenix);
        let old_handle = handle_of(&self.titanic);
        self.phoenix.merge(&self.titanic);
        execute_simple_in(
            self.database,
            trans,
            &mut self.phoenix,
            &old_handle,
            |database, class_name, handle, trans| match class_name {
                "Person" => {
                    let mut person = database.get_person_from_handle(handle)?;
                    check(person.has_handle_reference("Event", &old_handle), || {
                        format!("person.has_handle_reference(\"Event\", {old_handle:?})")
                    })?;
                    let bri = person.birth_ref_index;
                    let dri = person.death_ref_index;
                    person.replace_handle_reference("Event", &old_handle, &new_handle);
                    if person.birth_ref_index != bri && person.birth_ref_index == -1 {
                        set_index(database, &mut person, true)?;
                    }
                    if person.death_ref_index != dri && person.death_ref_index == -1 {
                        set_index(database, &mut person, false)?;
                    }
                    database.commit_person(&mut person, trans, None);
                    Ok(())
                }
                "Family" => update::<Family>(database, handle, trans, |family| {
                    check(family.has_handle_reference("Event", &old_handle), || {
                        format!("family.has_handle_reference(\"Event\", {old_handle:?})")
                    })?;
                    family.replace_handle_reference("Event", &old_handle, &new_handle);
                    Ok(())
                }),
                "Note" => replace_reference(
                    database,
                    class_name,
                    handle,
                    trans,
                    "Event",
                    &old_handle,
                    &new_handle,
                    true,
                ),
                _ => Err(unexpected(class_name, "an event reference")),
            },
        )
    }
}

/// The index of the first primary birth (or death) of the person's event list, as `birth_ref_index` (or `death_ref_index`); unchanged when there is none.
fn set_index(database: &DbGeneric, person: &mut Person, birth: bool) -> Result<(), MergeError> {
    for (index, eventref) in person.event_ref_list.iter().enumerate() {
        let event =
            database.get_event_from_handle(eventref.r#ref.as_deref().unwrap_or_default())?;
        let found = if birth {
            event.r#type.is_birth()
        } else {
            event.r#type.is_death()
        };
        if found && eventref.role.is_primary() {
            let index = i64::try_from(index).unwrap_or(i64::MAX);
            if birth {
                person.birth_ref_index = index;
            } else {
                person.death_ref_index = index;
            }
            break;
        }
    }
    Ok(())
}
