//! The groups of "Find duplicate records".

use std::collections::{HashMap, HashSet};

use saga_calc::tool::duplicaterecords::{GroupKind, RecordGroup};
use saga_model::baseobj::Handle;

/// The name of the transaction of "Find duplicate records".
pub const RECORDS_TRANSACTION: &str = "Merge duplicate records";

/// A row of the screen: a group, or one of its citations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordsRow {
    Group(usize),
    Citation(usize, usize),
}

/// The groups of citations that may be one record, and the citations ticked: those of a group are merged together. Only the groups that are surely one record are ticked at first.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordsModel {
    pub groups: Vec<RecordGroup>,
    ticked: HashSet<(usize, Handle)>,
}

impl RecordsModel {
    pub fn new(groups: Vec<RecordGroup>) -> Self {
        RecordsModel {
            groups: Vec::new(),
            ticked: HashSet::new(),
        }
        .refreshed(groups)
    }

    /// The groups found again after a change of the tree, with the ticks the user gave or took away.
    pub fn refreshed(&self, groups: Vec<RecordGroup>) -> Self {
        let mut before: HashMap<(GroupKind, &Handle), bool> = HashMap::new();
        for (g, group) in self.groups.iter().enumerate() {
            for citation in &group.citations {
                before.insert(
                    (group.kind, &citation.handle),
                    self.ticked(g, &citation.handle),
                );
            }
        }
        let mut ticked = HashSet::new();
        for (g, group) in groups.iter().enumerate() {
            for citation in &group.citations {
                if before
                    .get(&(group.kind, &citation.handle))
                    .copied()
                    .unwrap_or(matches!(group.kind, GroupKind::Same | GroupKind::SameLink))
                {
                    ticked.insert((g, citation.handle.clone()));
                }
            }
        }
        RecordsModel { groups, ticked }
    }

    pub fn ticked(&self, group: usize, citation: &str) -> bool {
        self.ticked.contains(&(group, citation.to_owned()))
    }

    /// Whether the whole group is ticked.
    pub fn group_ticked(&self, group: usize) -> bool {
        self.groups[group]
            .citations
            .iter()
            .all(|c| self.ticked(group, &c.handle))
    }

    pub fn toggle(&mut self, row: RecordsRow) {
        match row {
            RecordsRow::Group(g) => {
                let on = !self.group_ticked(g);
                for citation in &self.groups[g].citations {
                    let key = (g, citation.handle.clone());
                    if on {
                        self.ticked.insert(key);
                    } else {
                        self.ticked.remove(&key);
                    }
                }
            }
            RecordsRow::Citation(g, c) => {
                let key = (g, self.groups[g].citations[c].handle.clone());
                if !self.ticked.remove(&key) {
                    self.ticked.insert(key);
                }
            }
        }
    }

    /// The groups of a kind.
    pub fn count(&self, kind: GroupKind) -> usize {
        self.groups.iter().filter(|g| g.kind == kind).count()
    }

    /// The rows of the groups of a kind.
    pub fn rows(&self, kind: GroupKind) -> Vec<RecordsRow> {
        let mut rows = Vec::new();
        for (g, group) in self.groups.iter().enumerate() {
            if group.kind == kind {
                rows.push(RecordsRow::Group(g));
                rows.extend((0..group.citations.len()).map(|c| RecordsRow::Citation(g, c)));
            }
        }
        rows
    }

    /// What Merge does: the citations ticked of each group, the first one kept.
    pub fn lists(&self) -> Vec<Vec<Handle>> {
        self.groups
            .iter()
            .enumerate()
            .map(|(g, group)| {
                group
                    .citations
                    .iter()
                    .map(|c| c.handle.clone())
                    .filter(|h| self.ticked(g, h))
                    .collect::<Vec<_>>()
            })
            .filter(|list| list.len() > 1)
            .collect()
    }
}
