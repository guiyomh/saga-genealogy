//! Port of gramps/gen/lib/eventbase.py

use serde_json::Value;

use crate::baseobj::{BaseObject, FromState, Handle, StateError, read};
use crate::eventref::EventRef;
use crate::eventroletype::EventRoleType;
use crate::grampstype::GrampsType;
use crate::reflist;
use crate::secondaryobj::SecondaryObject;

/// `EventBase`: the event references of an object (a person or a family).
pub trait EventBase {
    /// The `event_ref_list` attribute.
    fn event_ref_list(&self) -> &Vec<EventRef>;
    fn event_ref_list_mut(&mut self) -> &mut Vec<EventRef>;

    /// `EventBase.serialize`.
    fn serialize_event_ref_list(&self) -> Value {
        Value::Array(
            self.event_ref_list()
                .iter()
                .map(BaseObject::serialize)
                .collect(),
        )
    }

    /// `EventBase.unserialize`.
    fn unserialize_event_ref_list(&mut self, data: &Value) -> Result<(), StateError> {
        let mut list = Vec::new();
        for item in read::array(data, "event_ref_list")? {
            let mut event_ref = EventRef::default();
            event_ref.unserialize(item)?;
            list.push(event_ref);
        }
        *self.event_ref_list_mut() = list;
        Ok(())
    }

    /// The states of the references, as `object_to_dict` writes the `event_ref_list` of an object state.
    fn event_ref_list_state(&self) -> Value {
        Value::Array(
            self.event_ref_list()
                .iter()
                .map(BaseObject::get_object_state)
                .collect(),
        )
    }

    /// The references of an object state.
    fn event_ref_list_from_state(&mut self, state: &Value) -> Result<(), StateError> {
        let mut list = Vec::new();
        for item in read::array(state, "event_ref_list")? {
            let mut event_ref = EventRef::default();
            event_ref.set_object_state(item)?;
            list.push(event_ref);
        }
        *self.event_ref_list_mut() = list;
        Ok(())
    }

    /// `add_event_ref`: appended unless the list holds an equal reference (`is_equal`). The `ValueError` of Gramps for an object that is not an `EventRef` is the type of the argument here.
    fn add_event_ref(&mut self, event_ref: EventRef) {
        if !self.event_ref_list().iter().any(|r| event_ref.is_equal(r)) {
            self.event_ref_list_mut().push(event_ref);
        }
    }

    fn get_event_ref_list(&self) -> &Vec<EventRef> {
        self.event_ref_list()
    }

    /// `get_primary_event_ref_list`: the references with the given role. Gramps defaults the role to `EventRoleType.PRIMARY`.
    fn get_primary_event_ref_list<'a>(
        &'a self,
        role: &'a EventRoleType,
    ) -> Box<dyn Iterator<Item = &'a EventRef> + 'a> {
        Box::new(
            self.event_ref_list()
                .iter()
                .filter(move |event_ref| event_ref.get_role().eq_type(role)),
        )
    }

    fn set_event_ref_list(&mut self, event_ref_list: Vec<EventRef>) {
        *self.event_ref_list_mut() = event_ref_list;
    }

    /// `_has_event_reference`.
    fn has_event_reference(&self, event_handle: &str) -> bool {
        self.event_ref_list()
            .iter()
            .any(|event_ref| event_ref.r#ref.as_deref() == Some(event_handle))
    }

    /// `_remove_event_references`: drop the references to any of the handles.
    fn remove_event_references(&mut self, handle_list: &[Handle]) {
        self.event_ref_list_mut().retain(|event_ref| {
            !event_ref
                .r#ref
                .as_ref()
                .is_some_and(|h| handle_list.contains(h))
        });
    }

    /// `_replace_event_references`.
    fn replace_event_references(&mut self, old_handle: &str, new_handle: &str) {
        reflist::replace_references(self.event_ref_list_mut(), old_handle, new_handle);
    }
}
