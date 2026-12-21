//! Port of gramps/gen/lib/tagbase.py

use crate::baseobj::{Handle, HandleRef};
use crate::handlelist;

/// `TagBase`: the tags of an object.
pub trait TagBase {
    /// The `tag_list` attribute.
    fn tag_list(&self) -> &Vec<Handle>;
    fn tag_list_mut(&mut self) -> &mut Vec<Handle>;

    /// `add_tag`.
    fn add_tag(&mut self, tag: Handle) {
        handlelist::add(self.tag_list_mut(), tag);
    }

    /// `remove_tag`: whether the tag was there.
    fn remove_tag(&mut self, tag: &str) -> bool {
        let list = self.tag_list_mut();
        match list.iter().position(|t| t == tag) {
            Some(i) => {
                list.remove(i);
                true
            }
            None => false,
        }
    }

    fn get_tag_list(&self) -> &Vec<Handle> {
        self.tag_list()
    }

    fn set_tag_list(&mut self, tag_list: Vec<Handle>) {
        *self.tag_list_mut() = tag_list;
    }

    /// `get_referenced_tag_handles`.
    fn get_referenced_tag_handles(&self) -> Vec<HandleRef> {
        self.tag_list()
            .iter()
            .map(|h| ("Tag".to_owned(), h.clone()))
            .collect()
    }

    /// `_merge_tag_list`.
    fn merge_tag_list(&mut self, acquisition: &dyn TagBase) {
        for addendum in acquisition.get_tag_list().clone() {
            self.add_tag(addendum);
        }
    }

    /// `replace_tag_references`.
    fn replace_tag_references(&mut self, old_handle: &str, new_handle: &str) {
        handlelist::replace(self.tag_list_mut(), old_handle, new_handle);
    }
}
