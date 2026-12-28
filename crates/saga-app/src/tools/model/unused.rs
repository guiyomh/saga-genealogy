//! "Remove Unused Objects": the objects found and their marks.

use saga_calc::tool::removeunused::{TABLES, UnusedRow};
use saga_db::dbconst::ObjKey;

/// The options of `RemoveUnusedOptions`, in the order of `TABLES`: every table is searched by default.
pub const UNUSED_DEFAULTS: [bool; 7] = [true; 7];

/// The labels of the check buttons of removeunused.glade, in the order of `TABLES`.
pub const UNUSED_LABELS: [&str; 7] = [
    "Search for events",
    "Search for sources",
    "Search for citations",
    "Search for places",
    "Search for media",
    "Search for repositories",
    "Search for notes",
];

/// The table of a row.
pub fn unused_key(row: &UnusedRow) -> ObjKey {
    TABLES
        .iter()
        .find(|(name, _)| *name == row.the_type)
        .map(|(_, key)| *key)
        .expect("a row of the tool")
}

/// The list of `RemoveUnused`: the unused objects, each with its mark, none marked at first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UnusedModel {
    pub rows: Vec<(UnusedRow, bool)>,
}

impl UnusedModel {
    /// The rows of `collect_unused`, unmarked (`add_results` appends `False` in the mark column).
    pub fn new(rows: Vec<UnusedRow>) -> Self {
        UnusedModel {
            rows: rows.into_iter().map(|row| (row, false)).collect(),
        }
    }

    /// `selection_toggled`.
    pub fn toggle(&mut self, row: usize) {
        self.rows[row].1 = !self.rows[row].1;
    }

    /// `mark_clicked`, `unmark_clicked`.
    pub fn mark_all(&mut self, mark: bool) {
        for row in &mut self.rows {
            row.1 = mark;
        }
    }

    /// `invert_clicked`.
    pub fn invert(&mut self) {
        for row in &mut self.rows {
            row.1 = !row.1;
        }
    }

    /// The marked rows, in the list's order.
    pub fn marked(&self) -> Vec<UnusedRow> {
        self.rows
            .iter()
            .filter(|(_, m)| *m)
            .map(|(row, _)| row.clone())
            .collect()
    }

    /// After `do_remove`: the marked rows leave the list (`self.real_model.remove(row.iter)`).
    pub fn drop_marked(&mut self) {
        self.rows.retain(|(_, m)| !*m);
    }
}
