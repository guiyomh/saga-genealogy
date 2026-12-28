//! The preview of "Correct the names".

use saga_calc::tool::normalizenames;
use saga_calc::tool::normalizenames::{NameChange, Part};

/// The name of the transaction of "Correct the names".
pub const NAMES_TRANSACTION: &str = "Correct the names";

/// The preview of "Correct the names": the writings to change, and those unticked.
#[derive(Debug, Clone, PartialEq)]
pub struct NamesModel {
    pub options: normalizenames::Options,
    pub changes: Vec<NameChange>,
    pub excluded: normalizenames::Excluded,
}

impl NamesModel {
    pub fn new(options: normalizenames::Options, changes: Vec<NameChange>) -> Self {
        NamesModel {
            options,
            changes,
            excluded: normalizenames::Excluded::new(),
        }
    }

    pub fn ticked(&self, index: usize) -> bool {
        let change = &self.changes[index];
        !self
            .excluded
            .contains(&(change.part, change.before.clone()))
    }

    pub fn toggle(&mut self, index: usize) {
        let change = &self.changes[index];
        let key = (change.part, change.before.clone());
        if !self.excluded.remove(&key) {
            self.excluded.insert(key);
        }
    }

    /// Tick or untick every writing of a part.
    pub fn tick_all(&mut self, part: Part, on: bool) {
        self.excluded.retain(|(p, _)| *p != part);
        if !on {
            let keys = self.changes.iter().filter(|c| c.part == part);
            self.excluded
                .extend(keys.map(|c| (c.part, c.before.clone())));
        }
    }

    /// The rows of a part, indexes into [`NamesModel::changes`].
    pub fn rows(&self, part: Part) -> Vec<usize> {
        (0..self.changes.len())
            .filter(|&i| self.changes[i].part == part)
            .collect()
    }

    /// The number of writings that Apply changes.
    pub fn count(&self) -> usize {
        self.changes.len() - self.excluded.len()
    }
}
