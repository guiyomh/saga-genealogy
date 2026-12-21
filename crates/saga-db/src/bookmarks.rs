//! Port of gramps/gen/db/bookmarks.py
//!
//! Signals (`bookmark-list-changed`) are not ported: they come with the user interface.

use saga_model::baseobj::Handle;

/// `DbBookmarks`: a list of bookmarked handles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DbBookmarks {
    pub bookmarks: Vec<Handle>,
}

impl DbBookmarks {
    pub fn new(default: Option<Vec<Handle>>) -> Self {
        Self {
            bookmarks: default.unwrap_or_default(),
        }
    }

    /// `load`: quietly replace the list.
    pub fn load(&mut self, new_list: Vec<Handle>) {
        self.bookmarks = new_list;
    }

    /// `set`.
    pub fn set(&mut self, new_list: Vec<Handle>) {
        self.bookmarks = new_list;
    }

    /// `get`.
    pub fn get(&self) -> &[Handle] {
        &self.bookmarks
    }

    /// `append`.
    pub fn append(&mut self, item: Handle) {
        self.bookmarks.push(item);
    }

    /// `append_list`.
    pub fn append_list(&mut self, blist: Vec<Handle>) {
        self.bookmarks.extend(blist);
    }

    /// `remove`: the first occurrence, a `ValueError` in Gramps if absent.
    pub fn remove(&mut self, item: &str) -> bool {
        match self.bookmarks.iter().position(|h| h == item) {
            Some(i) => {
                self.bookmarks.remove(i);
                true
            }
            None => false,
        }
    }

    /// `insert`.
    pub fn insert(&mut self, pos: usize, item: Handle) {
        let pos = pos.min(self.bookmarks.len());
        self.bookmarks.insert(pos, item);
    }

    /// `close`.
    pub fn close(&mut self) {
        self.bookmarks.clear();
    }
}
