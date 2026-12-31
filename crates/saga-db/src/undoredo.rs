//! Port of gramps/gen/db/undoredo.py, with `DbGenericUndo` of gramps/gen/db/generic.py
//!
//! The undo database keeps the committed transactions in memory, as `DbGenericUndo` does: the undo queue and the redo queue. [`crate::DbGeneric::undo`] and [`crate::DbGeneric::redo`] replay a transaction's records backwards with their old data, or forwards with their new data, then emit the signals of [`undo_sigs`]. The callbacks of the undo menu (`undo_callback`, `redo_callback`, `undo_history_callback`) and the history timestamp belong to the interface and are not ported.

use std::collections::{HashMap, VecDeque};

use saga_model::baseobj::Handle;

use crate::changes::Change;
use crate::dbconst::{ObjKey, TXNADD, TXNDEL, TXNUPD};
use crate::generic::DbGeneric;
use crate::txn::DbTxn;

/// `DbUndo` and `DbGenericUndo`: the undo and redo queues.
#[derive(Debug, Clone, Default)]
pub struct DbUndo {
    pub(crate) undoq: VecDeque<DbTxn>,
    pub(crate) redoq: VecDeque<DbTxn>,
    /// Whether something new was done since what is in the redo queue was undone.
    pub(crate) diverged: bool,
}

impl DbUndo {
    /// `DbUndo(db)`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `clear`: forget both queues.
    pub fn clear(&mut self) {
        self.undoq.clear();
        self.redoq.clear();
    }

    /// `commit`: set the transaction's description and put it on the undo queue.
    pub fn commit(&mut self, mut txn: DbTxn, msg: &str) {
        txn.set_description(msg);
        self.undoq.push_back(txn);
        self.diverged = !self.redoq.is_empty();
    }

    /// `undo_count`.
    pub fn undo_count(&self) -> usize {
        self.undoq.len()
    }

    /// `redo_count`.
    pub fn redo_count(&self) -> usize {
        self.redoq.len()
    }

    /// The transaction the next undo reverts.
    pub fn last_undo(&self) -> Option<&DbTxn> {
        self.undoq.back()
    }

    /// The transaction the next redo replays.
    pub fn last_redo(&self) -> Option<&DbTxn> {
        self.redoq.back()
    }
}

impl DbGeneric {
    /// Forget what was undone when it can no longer be done again on the tree as it is: something newer has changed the same objects, and doing it again would erase that. What was undone before it goes too, as it came after. No Gramps counterpart: Gramps writes over the newer change.
    pub(crate) fn forget_stale_redo(&mut self) {
        let stale = self.undodb.diverged
            && self.undodb.last_redo().is_some_and(|txn| {
                // A merge records the object it keeps even when it leaves it as it was, and doing it again would write that state back: such an object counts here, though `Change` leaves it out.
                let mut found = HashMap::new();
                for record in &txn.records {
                    found
                        .entry((record.obj_type, record.handle.as_str()))
                        .or_insert(&record.old_data);
                }
                let changed = found.iter().any(|((obj_type, handle), old)| {
                    ObjKey::from_number(*obj_type)
                        .is_some_and(|key| self.get_raw_data(key, handle) != **old)
                });
                changed || self.check_change(&Change::of(txn, false)).is_err()
            });
        if stale {
            self.undodb.redoq.clear();
        }
    }
}

/// The handles of a replayed transaction, by object key number (0 to 10) and transaction type: Gramps' `sigs[obj_type][trans_type]`.
pub type Sigs = [[Vec<Handle>; 3]; 11];

/// `undo_sigs`: the signals to emit after replaying a transaction, deletes and adds first. Undoing swaps them: an undone add is a delete. An update of an object the transaction also deletes (or, undoing, adds) is left out.
pub fn undo_sigs(sigs: &Sigs, undo: bool) -> Vec<(String, Vec<Handle>)> {
    let mut signals = Vec::new();
    for trans_type in [TXNDEL, TXNADD, TXNUPD] {
        for (obj_type, by_type) in sigs.iter().enumerate() {
            let handles = &by_type[trans_type as usize];
            if handles.is_empty() {
                continue;
            }
            let Some(key) = ObjKey::from_number(obj_type as i32) else {
                continue;
            };
            let (kind, handles) = if (!undo && trans_type == TXNDEL)
                || (undo && trans_type == TXNADD)
            {
                ("-delete", handles.clone())
            } else {
                let gone = &by_type[if undo { TXNADD } else { TXNDEL } as usize];
                let kept: Vec<Handle> = handles
                    .iter()
                    .filter(|h| !gone.contains(h))
                    .cloned()
                    .collect();
                let kind = if (!undo && trans_type == TXNADD) || (undo && trans_type == TXNDEL) {
                    "-add"
                } else {
                    "-update"
                };
                (kind, kept)
            };
            if !handles.is_empty() {
                signals.push((format!("{}{kind}", key.table_name()), handles));
            }
        }
    }
    signals
}
