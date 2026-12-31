//! Port of gramps/gen/db/undoredo.py, with `DbGenericUndo` of gramps/gen/db/generic.py
//!
//! The undo database keeps the committed transactions in memory, as `DbGenericUndo` does: the undo queue and the redo queue. [`crate::DbGeneric::undo`] and [`crate::DbGeneric::redo`] replay a transaction's records backwards with their old data, or forwards with their new data, then emit the signals of [`undo_sigs`]. The callbacks of the undo menu (`undo_callback`, `redo_callback`, `undo_history_callback`) and the history timestamp belong to the interface and are not ported.

use std::collections::VecDeque;

use saga_model::baseobj::Handle;

use crate::dbconst::{ObjKey, TXNADD, TXNDEL, TXNUPD};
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
