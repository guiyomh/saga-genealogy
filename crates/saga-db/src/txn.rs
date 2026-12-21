//! Port of gramps/gen/db/txn.py
//!
//! `DbTxn` groups the commits of one logical operation. Gramps pickles each record into the undo database; here the records stay in the transaction, as JSON states. The undo database itself, and the context manager that calls `transaction_begin` and `transaction_commit`, come with M5: callers call [`crate::DbGeneric::transaction_begin`] and [`crate::DbGeneric::transaction_commit`].

use indexmap::IndexMap;
use saga_model::baseobj::Handle;
use serde_json::Value;

/// The `(handle, new_data)` pairs of one `(obj_type, trans_type)`.
pub type TxnPairs = Vec<(Handle, Option<Value>)>;

/// One commit: `(obj_type, trans_type, handle, old_data, new_data)`.
#[derive(Debug, Clone, PartialEq)]
pub struct TxnRecord {
    pub obj_type: i32,
    pub trans_type: i32,
    pub handle: Handle,
    pub old_data: Option<Value>,
    pub new_data: Option<Value>,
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
            old_data,
            new_data,
        });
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

    /// `clear`, as `transaction_commit` does at the end.
    pub fn clear(&mut self) {
        self.by_type.clear();
    }
}
