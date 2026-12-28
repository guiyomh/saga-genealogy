//! Copies of a tree in memory (feature `test-copy`), for the tests: they import Gramps' example once and start each from a copy.

use crate::generic::DbGeneric;
use crate::storage::MemoryStorage;

impl DbGeneric {
    /// The storage of a tree in memory, with its metadata written as [`DbGeneric::close`] writes them: `with_storage` on a clone gives another tree with the same content. `None` for a tree that is not in memory.
    pub fn into_memory_storage(mut self) -> Option<MemoryStorage> {
        self.set_all_metadata();
        self.storage.as_memory().cloned()
    }
}
