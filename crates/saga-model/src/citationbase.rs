//! Port of gramps/gen/lib/citationbase.py

use crate::baseobj::{Handle, HandleRef};
use crate::handlelist;

/// `CitationBase`: the citations of an object, and of its child objects.
pub trait CitationBase {
    /// The `citation_list` attribute.
    fn citation_list(&self) -> &Vec<Handle>;
    fn citation_list_mut(&mut self) -> &mut Vec<Handle>;

    /// `get_citation_child_list`: the child objects that may reference citations.
    fn get_citation_child_list(&self) -> Vec<&dyn CitationBase> {
        Vec::new()
    }

    /// The same children, for the methods that change them.
    fn get_citation_child_list_mut(&mut self) -> Vec<&mut dyn CitationBase> {
        Vec::new()
    }

    /// `add_citation`: whether it was added.
    fn add_citation(&mut self, handle: Handle) -> bool {
        handlelist::add(self.citation_list_mut(), handle)
    }

    /// `remove_citation_references`: from this object and its children.
    fn remove_citation_references(&mut self, citation_handle_list: &[Handle]) {
        handlelist::remove_each(self.citation_list_mut(), citation_handle_list);
        for item in self.get_citation_child_list_mut() {
            item.remove_citation_references(citation_handle_list);
        }
    }

    fn get_citation_list(&self) -> &Vec<Handle> {
        self.citation_list()
    }

    fn has_citations(&self) -> bool {
        !self.get_citation_list().is_empty()
    }

    /// `get_all_citation_lists`: the citations of this object, of its children and of their children.
    ///
    /// Gramps starts from `self.citation_list` itself and extends it with `+=`, so each call also appends the children's citations to the object's own list. Saga keeps that behaviour, hence `&mut self`; see `port/notes.md`, M2.
    fn get_all_citation_lists(&mut self) -> Vec<Handle> {
        let mut extra: Vec<Handle> = Vec::new();
        for item in self.get_citation_child_list() {
            extra.extend(item.get_citation_list().iter().cloned());
            for subitem in item.get_citation_child_list() {
                extra.extend(subitem.get_citation_list().iter().cloned());
            }
        }
        self.citation_list_mut().extend(extra);
        self.citation_list().clone()
    }

    /// `has_citation_reference`: in this object or its children.
    fn has_citation_reference(&self, citation_handle: &str) -> bool {
        self.citation_list().iter().any(|h| h == citation_handle)
            || self
                .get_citation_child_list()
                .iter()
                .any(|item| item.has_citation_reference(citation_handle))
    }

    fn set_citation_list(&mut self, citation_list: Vec<Handle>) {
        *self.citation_list_mut() = citation_list;
    }

    /// `_merge_citation_list`.
    fn merge_citation_list(&mut self, acquisition: &dyn CitationBase) {
        for addendum in acquisition.citation_list().clone() {
            self.add_citation(addendum);
        }
    }

    /// `get_referenced_citation_handles`.
    fn get_referenced_citation_handles(&self) -> Vec<HandleRef> {
        self.citation_list()
            .iter()
            .map(|h| ("Citation".to_owned(), h.clone()))
            .collect()
    }

    /// `replace_citation_references`: in this object and its children.
    fn replace_citation_references(&mut self, old_handle: &str, new_handle: &str) {
        handlelist::replace(self.citation_list_mut(), old_handle, new_handle);
        for item in self.get_citation_child_list_mut() {
            item.replace_citation_references(old_handle, new_handle);
        }
    }
}

/// `IndirectCitationBase`: an object with no citations of its own, only through its children (a repository through its addresses).
pub trait IndirectCitationBase {
    fn get_citation_child_list(&self) -> Vec<&dyn CitationBase> {
        Vec::new()
    }

    fn get_citation_child_list_mut(&mut self) -> Vec<&mut dyn CitationBase> {
        Vec::new()
    }

    /// `has_citation_reference`: in its children.
    fn has_citation_reference(&self, citation_handle: &str) -> bool {
        self.get_citation_child_list()
            .iter()
            .any(|item| item.has_citation_reference(citation_handle))
    }

    /// `replace_citation_references`: in its children.
    fn replace_citation_references(&mut self, old_handle: &str, new_handle: &str) {
        for item in self.get_citation_child_list_mut() {
            item.replace_citation_references(old_handle, new_handle);
        }
    }

    /// `remove_citation_references`: from its children.
    fn remove_citation_references(&mut self, citation_handle_list: &[Handle]) {
        for item in self.get_citation_child_list_mut() {
            item.remove_citation_references(citation_handle_list);
        }
    }

    /// `get_citation_list`: always empty.
    fn get_citation_list(&self) -> Vec<Handle> {
        Vec::new()
    }
}
