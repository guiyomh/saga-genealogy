//! Port of gramps/gen/db/bookmarks.py
//!
//! `DbBookmarks` is a `Callback` in Gramps; here it holds one, with Gramps' signal `bookmark-list-changed`, emitted by every change but `load`. A copy keeps the list and none of the connected functions.

use std::fmt;

use saga_model::baseobj::Handle;

use crate::callback::{Arg, Callback};

/// `DbBookmarks`: a list of bookmarked handles.
pub struct DbBookmarks {
    pub bookmarks: Vec<Handle>,
    /// The `Callback` part of `DbBookmarks`.
    signals: Callback,
}

/// `DbBookmarks.__signals__`.
fn bookmark_signals() -> Callback {
    Callback::new("DbBookmarks", &[("bookmark-list-changed", None)])
}

impl Default for DbBookmarks {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Clone for DbBookmarks {
    fn clone(&self) -> Self {
        Self::new(Some(self.bookmarks.clone()))
    }
}

impl PartialEq for DbBookmarks {
    fn eq(&self, other: &Self) -> bool {
        self.bookmarks == other.bookmarks
    }
}

impl Eq for DbBookmarks {}

impl fmt::Debug for DbBookmarks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DbBookmarks")
            .field("bookmarks", &self.bookmarks)
            .finish()
    }
}

impl DbBookmarks {
    pub fn new(default: Option<Vec<Handle>>) -> Self {
        Self {
            bookmarks: default.unwrap_or_default(),
            signals: bookmark_signals(),
        }
    }

    /// `connect`: call `callback` at each `bookmark-list-changed`; `None` for another signal.
    pub fn connect(&self, signal: &str, mut callback: impl FnMut() + 'static) -> Option<usize> {
        self.signals.connect(signal, move |_: &[Arg]| callback())
    }

    /// `disconnect`.
    pub fn disconnect(&self, key: usize) {
        self.signals.disconnect(key);
    }

    /// The `Callback` part, to block its signals.
    pub fn signals(&self) -> &Callback {
        &self.signals
    }

    fn changed(&self) {
        self.signals.emit("bookmark-list-changed", &[]);
    }

    /// `load`: quietly replace the list.
    pub fn load(&mut self, new_list: Vec<Handle>) {
        self.bookmarks = new_list;
    }

    /// `set`.
    pub fn set(&mut self, new_list: Vec<Handle>) {
        self.bookmarks = new_list;
        self.changed();
    }

    /// `get`.
    pub fn get(&self) -> &[Handle] {
        &self.bookmarks
    }

    /// `append`.
    pub fn append(&mut self, item: Handle) {
        self.bookmarks.push(item);
        self.changed();
    }

    /// `append_list`.
    pub fn append_list(&mut self, blist: Vec<Handle>) {
        self.bookmarks.extend(blist);
        self.changed();
    }

    /// `remove`: the first occurrence; `false`, and no signal, when absent, where Gramps raises `ValueError`.
    pub fn remove(&mut self, item: &str) -> bool {
        match self.bookmarks.iter().position(|h| h == item) {
            Some(i) => {
                self.bookmarks.remove(i);
                self.changed();
                true
            }
            None => false,
        }
    }

    /// `pop`: `None`, and no signal, for an index out of the list, where Gramps raises `IndexError`. A negative index counts from the end, as in Python.
    pub fn pop(&mut self, index: isize) -> Option<Handle> {
        let len = self.bookmarks.len() as isize;
        let i = if index < 0 { len + index } else { index };
        if i < 0 || i >= len {
            return None;
        }
        let item = self.bookmarks.remove(i as usize);
        self.changed();
        Some(item)
    }

    /// `insert`: at `pos`, or at the end beyond it, as Python's `list.insert`.
    pub fn insert(&mut self, pos: usize, item: Handle) {
        let pos = pos.min(self.bookmarks.len());
        self.bookmarks.insert(pos, item);
        self.changed();
    }

    /// `close`.
    pub fn close(&mut self) {
        self.bookmarks.clear();
    }
}
