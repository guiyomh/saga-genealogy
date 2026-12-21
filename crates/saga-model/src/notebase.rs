//! Port of gramps/gen/lib/notebase.py

use crate::baseobj::{Handle, HandleRef};
use crate::handlelist;

/// `NoteBase`: the notes of an object, and of its child objects.
pub trait NoteBase {
    /// The `note_list` attribute.
    fn note_list(&self) -> &Vec<Handle>;
    fn note_list_mut(&mut self) -> &mut Vec<Handle>;

    /// `get_note_child_list`: the child objects that may reference notes.
    fn get_note_child_list(&self) -> Vec<&dyn NoteBase> {
        Vec::new()
    }

    /// The same children, for the methods that change them.
    fn get_note_child_list_mut(&mut self) -> Vec<&mut dyn NoteBase> {
        Vec::new()
    }

    /// `add_note`: whether it was added.
    fn add_note(&mut self, handle: Handle) -> bool {
        handlelist::add(self.note_list_mut(), handle)
    }

    /// `remove_note`: the first occurrence in this object, and in its children.
    fn remove_note(&mut self, handle: &str) {
        handlelist::remove_each(self.note_list_mut(), &[handle.to_owned()]);
        for item in self.get_note_child_list_mut() {
            item.remove_note(handle);
        }
    }

    fn get_note_list(&self) -> &Vec<Handle> {
        self.note_list()
    }

    /// `has_note_reference`: in this object or its children.
    fn has_note_reference(&self, note_handle: &str) -> bool {
        self.note_list().iter().any(|h| h == note_handle)
            || self
                .get_note_child_list()
                .iter()
                .any(|item| item.has_note_reference(note_handle))
    }

    /// `remove_note_references`: from this object and its children.
    fn remove_note_references(&mut self, handle_list: &[Handle]) {
        handlelist::remove_each(self.note_list_mut(), handle_list);
        for item in self.get_note_child_list_mut() {
            item.remove_note_references(handle_list);
        }
    }

    fn set_note_list(&mut self, note_list: Vec<Handle>) {
        *self.note_list_mut() = note_list;
    }

    /// `_merge_note_list`.
    fn merge_note_list(&mut self, acquisition: &dyn NoteBase) {
        for addendum in acquisition.note_list().clone() {
            self.add_note(addendum);
        }
    }

    /// `get_referenced_note_handles`.
    fn get_referenced_note_handles(&self) -> Vec<HandleRef> {
        self.note_list()
            .iter()
            .map(|h| ("Note".to_owned(), h.clone()))
            .collect()
    }

    /// `replace_note_references`: in this object and its children.
    fn replace_note_references(&mut self, old_handle: &str, new_handle: &str) {
        handlelist::replace(self.note_list_mut(), old_handle, new_handle);
        for item in self.get_note_child_list_mut() {
            item.replace_note_references(old_handle, new_handle);
        }
    }
}
