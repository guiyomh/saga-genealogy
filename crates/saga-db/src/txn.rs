//! Port of gramps/gen/db/txn.py
//!
//! `DbTxn` groups the commits of one logical operation. Gramps pickles each record into the undo database and keeps the first and last record numbers; here the records stay in the transaction, as JSON states, and the undo database ([`crate::undoredo::DbUndo`]) keeps the committed transactions. There is no context manager: callers call [`crate::DbGeneric::transaction_begin`], then [`crate::DbGeneric::transaction_commit`] or [`crate::DbGeneric::transaction_abort`].
//!
//! A record of the reference table (`REFERENCE_KEY`) has Gramps' key `(obj_handle, ref_handle)`: its `handle` is the object's handle and its `ref_handle` the referenced one; its data are the row `[obj_handle, obj_class, ref_handle, ref_class]` as a JSON array. Those records are not in the dictionary part (`by_type`), which `transaction_commit` reads only for objects.

use indexmap::IndexMap;
use saga_model::baseobj::Handle;
use serde_json::Value;

use crate::dbconst::REFERENCE_KEY;
use crate::storage::ReferenceRow;

/// The `(handle, new_data)` pairs of one `(obj_type, trans_type)`.
pub type TxnPairs = Vec<(Handle, Option<Value>)>;

/// One commit: `(obj_type, trans_type, handle, old_data, new_data)`.
#[derive(Debug, Clone, PartialEq)]
pub struct TxnRecord {
    pub obj_type: i32,
    pub trans_type: i32,
    pub handle: Handle,
    /// The referenced handle of a `REFERENCE_KEY` record, the second half of its key; `None` for an object.
    pub ref_handle: Option<Handle>,
    pub old_data: Option<Value>,
    pub new_data: Option<Value>,
}

impl TxnRecord {
    /// Whether the record is one of the reference table.
    pub fn is_reference(&self) -> bool {
        self.obj_type == REFERENCE_KEY
    }
}

/// A row of the reference table as record data.
fn reference_data(row: Option<&ReferenceRow>) -> Option<Value> {
    row.map(|(obj_handle, obj_class, ref_handle, ref_class)| {
        Value::from(vec![
            obj_handle.as_str(),
            obj_class.as_str(),
            ref_handle.as_str(),
            ref_class.as_str(),
        ])
    })
}

/// A row of the reference table from record data.
pub fn reference_row(data: &Value) -> Option<ReferenceRow> {
    let items = data.as_array()?;
    let text = |i: usize| items.get(i).and_then(Value::as_str).map(str::to_owned);
    Some((text(0)?, text(1)?, text(2)?, text(3)?))
}

/// `DbTxn`.
#[derive(Debug, Clone, PartialEq)]
pub struct DbTxn {
    pub msg: String,
    pub batch: bool,
    /// The records, in commit order (Gramps' undo database between `first` and `last`).
    pub records: Vec<TxnRecord>,
    /// The dictionary part of `DbTxn`: `(obj_type, trans_type)` to `(handle, new_data)` pairs.
    pub by_type: IndexMap<(i32, i32), TxnPairs>,
}

impl DbTxn {
    /// `DbTxn(msg, grampsdb, batch)`.
    pub fn new(msg: &str, batch: bool) -> Self {
        Self {
            msg: msg.to_owned(),
            batch,
            records: Vec::new(),
            by_type: IndexMap::new(),
        }
    }

    /// `get_description`.
    pub fn get_description(&self) -> &str {
        &self.msg
    }

    /// `set_description`.
    pub fn set_description(&mut self, msg: &str) {
        self.msg = msg.to_owned();
    }

    /// `add`.
    pub fn add(
        &mut self,
        obj_type: i32,
        trans_type: i32,
        handle: Handle,
        old_data: Option<Value>,
        new_data: Option<Value>,
    ) {
        self.by_type
            .entry((obj_type, trans_type))
            .or_default()
            .push((handle.clone(), new_data.clone()));
        self.records.push(TxnRecord {
            obj_type,
            trans_type,
            handle,
            ref_handle: None,
            old_data,
            new_data,
        });
    }

    /// `add` of a `REFERENCE_KEY` record, with the key `(obj_handle, ref_handle)` and the old and new rows.
    pub fn add_reference(
        &mut self,
        trans_type: i32,
        obj_handle: Handle,
        ref_handle: Handle,
        old_row: Option<&ReferenceRow>,
        new_row: Option<&ReferenceRow>,
    ) {
        self.records.push(TxnRecord {
            obj_type: REFERENCE_KEY,
            trans_type,
            handle: obj_handle,
            ref_handle: Some(ref_handle),
            old_data: reference_data(old_row),
            new_data: reference_data(new_row),
        });
    }

    /// `get_recnos`: the record numbers, in commit order or reversed.
    pub fn get_recnos(&self, reverse: bool) -> Vec<usize> {
        let recnos = 0..self.records.len();
        if reverse {
            recnos.rev().collect()
        } else {
            recnos.collect()
        }
    }

    /// `get_record`.
    pub fn get_record(&self, recno: usize) -> Option<&TxnRecord> {
        self.records.get(recno)
    }

    /// `__len__`: the number of commits.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// `clear`, as `transaction_commit` does at the end: the records stay, for undo.
    pub fn clear(&mut self) {
        self.by_type.clear();
    }

    /// `clear`, then `first = last = None`, as `transaction_abort` does: the records are forgotten.
    pub fn forget(&mut self) {
        self.by_type.clear();
        self.records.clear();
    }
}
