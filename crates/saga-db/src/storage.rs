//! Port of the storage part of gramps/plugins/db/dbapi/dbapi.py
//!
//! What `DBAPI` adds to `DbGeneric` (`gramps/gen/db/generic.py`): rows of JSON states, the secondary columns and indexes that give them their orders, the `reference`, `name_group`, `metadata` and `gender_stats` tables, and transactions. [`Storage`] is that interface; [`MemoryStorage`] keeps it in memory, emulating the orders SQLite gives for Gramps' queries, and `crate::sqlite::SqliteStorage` keeps it in a `.saga` file.
//!
//! The orders every backend gives, and the oracle checks: handle lists sorted (the primary key index), Gramps ID lists sorted with equal IDs in insertion order (the `saga_id` index), iterations in insertion order (table scan, rowid order, which an update keeps), the first row by insertion for an ID or a tag name several rows share, backlinks in insertion order of the reference rows.
//!
//! Errors: Gramps raises at the failing call. A backend here records its first error and reads return nothing meanwhile; [`Storage::take_error`] returns it, and `DbGeneric::transaction_commit` and `DbGeneric::close` report it, rolling a transaction back (`port/notes.md`, M5).

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::Path;

use indexmap::IndexMap;
use saga_model::baseobj::Handle;
use saga_model::genderstats::NameCounts;
use serde_json::Value;

use crate::dbconst::{ALL_KEYS, ObjKey};
use crate::generic::DbError;

/// One row of the `reference` table: `(obj_handle, obj_class, ref_handle, ref_class)`.
pub type ReferenceRow = (Handle, String, Handle, String);

/// One row of the person list of the interface: what it shows of a person, read from the `person` table's columns without the person's JSON. Saga's addition (`port/notes.md`, M7): Gramps' person view reads through its own cursors.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonListRow {
    pub handle: Handle,
    pub saga_id: String,
    /// The first surname of the primary name, as the `surname` column.
    pub surname: String,
    /// The given name of the primary name, as the `given_name` column.
    pub given_name: String,
    /// `Person.gender`: 0 female, 1 male, 2 unknown, 3 other.
    pub gender: i64,
}

impl PersonListRow {
    /// The row of the person whose JSON state is `data`.
    pub fn from_data(handle: &str, data: &Value) -> Self {
        let (given_name, surname) = person_names(data);
        PersonListRow {
            handle: handle.to_owned(),
            saga_id: data["saga_id"].as_str().unwrap_or("").to_owned(),
            surname,
            given_name,
            gender: data["gender"].as_i64().unwrap_or(2),
        }
    }
}

/// The storage under `DbGeneric`.
pub trait Storage: fmt::Debug {
    // ---- objects ------------------------------------------------------

    /// `_get_raw_data`: the stored state.
    fn get_raw_data(&self, key: ObjKey, handle: &str) -> Option<Value>;

    /// `_get_raw_from_id_data`, and `get_tag_from_name` for the `tag` table: the first row, by insertion, whose `saga_id` (for `tag`, `name`) is `value`.
    fn get_raw_from_secondary(&self, key: ObjKey, value: &str) -> Option<Value>;

    /// `_has_handle`.
    fn has_handle(&self, key: ObjKey, handle: &str) -> bool;

    /// `_has_saga_id` (for `tag`, a row with that name).
    fn has_secondary(&self, key: ObjKey, value: &str) -> bool;

    /// `SELECT handle FROM <table>`: sorted.
    fn get_handles(&self, key: ObjKey) -> Vec<Handle>;

    /// `_get_saga_ids`: sorted, equal IDs in insertion order. Empty for `tag`, which has no Gramps ID.
    fn get_saga_ids(&self, key: ObjKey) -> Vec<String>;

    /// `_get_number_of`.
    fn get_number_of(&self, key: ObjKey) -> usize;

    /// `_iter_raw_data`: `(handle, state)` in insertion order.
    fn iter_raw_data(&self, key: ObjKey) -> Box<dyn Iterator<Item = (Handle, Value)> + '_>;

    /// The `INSERT` or `UPDATE` of `_commit_base` and `_commit_raw`, with `_update_secondary_values`: an update keeps the row's place.
    fn put(&mut self, key: ObjKey, handle: &str, data: &Value);

    /// The `DELETE` of `_do_remove`: the removed state, if the row was there.
    fn remove(&mut self, key: ObjKey, handle: &str) -> Option<Value>;

    // ---- references ---------------------------------------------------

    /// `SELECT ref_class, ref_handle FROM reference WHERE obj_handle = ?`.
    fn get_references(&self, obj_handle: &str) -> Vec<(String, Handle)>;

    /// `DELETE FROM reference WHERE obj_handle = ?`.
    fn delete_references(&mut self, obj_handle: &str);

    /// `DELETE FROM reference WHERE obj_handle = ? AND ref_handle = ?` (`undo_reference`).
    fn delete_reference(&mut self, obj_handle: &str, ref_handle: &str);

    /// `INSERT INTO reference`.
    fn insert_reference(&mut self, row: &ReferenceRow);

    /// `DELETE FROM reference` (`reindex_reference_map`).
    fn clear_references(&mut self);

    /// `SELECT obj_class, obj_handle FROM reference WHERE ref_handle = ?`, in insertion order.
    fn find_backlinks(&self, ref_handle: &str) -> Vec<(String, Handle)>;

    // ---- metadata -----------------------------------------------------

    /// The `metadata` row of `key`.
    fn get_metadata(&self, key: &str) -> Option<Value>;

    /// `_set_metadata`.
    fn set_metadata(&mut self, key: &str, value: &Value);

    /// `_get_metadata_keys`: sorted, as SQLite reads the primary key index.
    fn get_metadata_keys(&self) -> Vec<String>;

    // ---- name groups --------------------------------------------------

    /// `get_name_group_keys`: sorted.
    fn get_name_group_keys(&self) -> Vec<String>;

    /// The `grouping` of `name`.
    fn get_name_group(&self, name: &str) -> Option<String>;

    /// `set_name_group_mapping`: `None` removes the mapping.
    fn set_name_group(&mut self, name: &str, group: Option<&str>);

    // ---- people -------------------------------------------------------

    /// `get_surname_list`: `SELECT DISTINCT surname FROM person ORDER BY surname`.
    fn get_surname_list(&self) -> Vec<String>;

    /// The person list rows, in no set order: the SQLite storage reads them from its covering index `person_list`.
    fn get_person_list_rows(&self) -> Vec<PersonListRow>;

    /// `get_gender_stats`, in row order.
    fn get_gender_stats(&self) -> IndexMap<String, NameCounts>;

    /// `save_gender_stats`.
    fn save_gender_stats(&mut self, stats: &IndexMap<String, NameCounts>);

    // ---- transactions -------------------------------------------------

    /// `BEGIN`.
    fn begin(&mut self);

    /// `COMMIT`.
    fn commit(&mut self);

    /// `ROLLBACK`.
    fn rollback(&mut self);

    /// The first error since the last call, if any.
    fn take_error(&mut self) -> Option<String>;

    /// `_close`.
    fn close(&mut self) {}

    /// Write the whole tree, as it is now, in a new file at `path`. A Saga addition; only a storage that is a file does it.
    fn save_copy(&self, path: &Path) -> Result<(), DbError> {
        Err(DbError::Storage(format!(
            "{}: this tree is not a file",
            path.display()
        )))
    }

    /// What the backend adds to `get_summary`: the `get_summary` of gramps/plugins/db/dbapi/sqlite.py. Nothing for the memory storage.
    fn summary(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

/// The person's primary given name and first surname, from its state (`_get_person_data`).
pub fn person_names(data: &Value) -> (String, String) {
    let name = &data["primary_name"];
    let given = name["first_name"].as_str().unwrap_or("").to_owned();
    let surname = name["surname_list"]
        .get(0)
        .and_then(|s| s["surname"].as_str())
        .unwrap_or("")
        .to_owned();
    (given, surname)
}

/// The secondary column of a table that `get_raw_from_secondary` searches: `name` for `tag`, else `saga_id`.
pub fn secondary_column(key: ObjKey) -> &'static str {
    if key == ObjKey::Tag {
        "name"
    } else {
        "saga_id"
    }
}

/// One table in memory: rows in insertion order, and the index of its secondary column.
#[derive(Debug, Clone, Default)]
struct Table {
    rows: IndexMap<Handle, Value>,
    /// Secondary column value to the handles that hold it, in insertion order.
    index: IndexMap<String, Vec<Handle>>,
}

impl Table {
    fn secondary(key: ObjKey, data: &Value) -> Option<String> {
        data.get(secondary_column(key))
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    fn unindex(&mut self, key: ObjKey, handle: &str) {
        if let Some(old) = self.rows.get(handle).and_then(|d| Self::secondary(key, d))
            && let Some(handles) = self.index.get_mut(&old)
        {
            handles.retain(|h| h != handle);
            if handles.is_empty() {
                self.index.shift_remove(&old);
            }
        }
    }

    /// Writes the row and returns the one it replaces.
    fn put(&mut self, key: ObjKey, handle: &str, data: Value) -> Option<Value> {
        self.unindex(key, handle);
        if let Some(value) = Self::secondary(key, &data) {
            let handles = self.index.entry(value).or_default();
            // Rows keep their place on update, as SQLite rows keep their rowid.
            let position = self.rows.get_index_of(handle);
            handles.push(handle.to_owned());
            if position.is_some() {
                let rows = &self.rows;
                handles.sort_by_key(|h| rows.get_index_of(h).unwrap_or(usize::MAX));
            }
        }
        self.rows.insert(handle.to_owned(), data)
    }

    /// Removes the row and returns it with its position.
    fn remove(&mut self, key: ObjKey, handle: &str) -> Option<(usize, Value)> {
        self.unindex(key, handle);
        self.rows
            .shift_remove_full(handle)
            .map(|(position, _, data)| (position, data))
    }

    /// Puts a removed row back at its position. Every index list is in row order, which this keeps.
    fn restore(&mut self, key: ObjKey, position: usize, handle: Handle, data: Value) {
        let secondary = Self::secondary(key, &data);
        self.rows.shift_insert(position, handle.clone(), data);
        if let Some(value) = secondary {
            let handles = self.index.entry(value).or_default();
            handles.push(handle);
            let rows = &self.rows;
            handles.sort_by_key(|h| rows.get_index_of(h).unwrap_or(usize::MAX));
        }
    }

    fn first_with(&self, value: &str) -> Option<&Value> {
        self.index
            .get(value)
            .and_then(|hs| hs.first())
            .and_then(|h| self.rows.get(h))
    }
}

/// The `reference` table in memory: rows by rowid.
#[derive(Debug, Clone, Default)]
struct References {
    rows: BTreeMap<u64, ReferenceRow>,
    /// `obj_handle` to the rowids of its rows.
    by_obj: HashMap<Handle, Vec<u64>>,
    next_rowid: u64,
}

impl References {
    fn insert(&mut self, row: &ReferenceRow) {
        self.next_rowid += 1;
        let rowid = self.next_rowid;
        self.by_obj.entry(row.0.clone()).or_default().push(rowid);
        self.rows.insert(rowid, row.clone());
    }
}

/// One change of a transaction, with what undoes it.
#[derive(Debug, Clone)]
enum Undo {
    /// A row written: the row it replaced, or `None` if it was new.
    Put {
        key: ObjKey,
        handle: Handle,
        old: Option<Value>,
    },
    /// A row removed, with its position.
    Remove {
        key: ObjKey,
        handle: Handle,
        position: usize,
        data: Value,
    },
    /// A reference row inserted.
    InsertReference { obj_handle: Handle, rowid: u64 },
    /// Reference rows of one object removed, with the object's rowid list before.
    DeleteReferences {
        obj_handle: Handle,
        rowids: Vec<u64>,
        rows: Vec<(u64, ReferenceRow)>,
    },
    /// The reference table cleared.
    ClearReferences(References),
    /// A metadata key set: the value it replaced, or `None` if it was new.
    Metadata { key: String, old: Option<Value> },
    /// A name group mapping set: the group it replaced, or `None` if it was new.
    SetNameGroup { name: String, old: Option<String> },
    /// A name group mapping removed, with its position.
    RemoveNameGroup {
        name: String,
        position: usize,
        group: String,
    },
    /// The gender statistics replaced.
    GenderStats(IndexMap<String, NameCounts>),
}

/// Everything [`MemoryStorage`] keeps, so that a transaction can restore it.
#[derive(Debug, Clone, Default)]
struct MemoryData {
    tables: Vec<Table>,
    references: References,
    metadata: IndexMap<String, Value>,
    name_groups: IndexMap<String, String>,
    gender_stats: IndexMap<String, NameCounts>,
}

/// The storage in memory, for tests and for the command line's imports without a tree. A transaction logs each change with what undoes it, and `rollback` replays the log backwards, so a transaction costs what it changes, not the size of the database.
#[derive(Debug, Clone)]
pub struct MemoryStorage {
    data: MemoryData,
    /// The undo log of the open transaction; `None` outside one.
    log: Option<Vec<Undo>>,
    /// How many records were kept to make the transactions restorable: the cost the tests bound.
    copied: usize,
}

impl Default for MemoryStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryStorage {
    /// An empty storage, as `:memory:`.
    pub fn new() -> Self {
        Self {
            data: MemoryData {
                tables: vec![Table::default(); ALL_KEYS.len()],
                ..MemoryData::default()
            },
            log: None,
            copied: 0,
        }
    }

    fn table(&self, key: ObjKey) -> &Table {
        &self.data.tables[key.index()]
    }

    fn table_mut(&mut self, key: ObjKey) -> &mut Table {
        &mut self.data.tables[key.index()]
    }

    /// Logs a change if a transaction is open.
    fn log(&mut self, undo: impl FnOnce() -> Undo) {
        if let Some(log) = &mut self.log {
            let undo = undo();
            self.copied += match &undo {
                Undo::DeleteReferences { rows, .. } => rows.len(),
                Undo::ClearReferences(refs) => refs.rows.len(),
                Undo::GenderStats(stats) => stats.len(),
                _ => 1,
            };
            log.push(undo);
        }
    }

    /// Undoes one change; the changes are undone in the reverse order of the log.
    fn undo(&mut self, undo: Undo) {
        match undo {
            Undo::Put { key, handle, old } => match old {
                Some(data) => {
                    self.table_mut(key).put(key, &handle, data);
                }
                None => {
                    self.table_mut(key).remove(key, &handle);
                }
            },
            Undo::Remove {
                key,
                handle,
                position,
                data,
            } => self.table_mut(key).restore(key, position, handle, data),
            Undo::InsertReference { obj_handle, rowid } => {
                let refs = &mut self.data.references;
                refs.rows.remove(&rowid);
                if let Some(rowids) = refs.by_obj.get_mut(&obj_handle) {
                    rowids.retain(|r| *r != rowid);
                    if rowids.is_empty() {
                        refs.by_obj.remove(&obj_handle);
                    }
                }
                refs.next_rowid -= 1;
            }
            Undo::DeleteReferences {
                obj_handle,
                rowids,
                rows,
            } => {
                let refs = &mut self.data.references;
                refs.rows.extend(rows);
                refs.by_obj.insert(obj_handle, rowids);
            }
            Undo::ClearReferences(refs) => self.data.references = refs,
            Undo::Metadata { key, old } => match old {
                Some(value) => {
                    self.data.metadata.insert(key, value);
                }
                None => {
                    self.data.metadata.shift_remove(&key);
                }
            },
            Undo::SetNameGroup { name, old } => match old {
                Some(group) => {
                    self.data.name_groups.insert(name, group);
                }
                None => {
                    self.data.name_groups.shift_remove(&name);
                }
            },
            Undo::RemoveNameGroup {
                name,
                position,
                group,
            } => {
                self.data.name_groups.shift_insert(position, name, group);
            }
            Undo::GenderStats(stats) => self.data.gender_stats = stats,
        }
    }
}

impl Storage for MemoryStorage {
    fn get_raw_data(&self, key: ObjKey, handle: &str) -> Option<Value> {
        self.table(key).rows.get(handle).cloned()
    }

    fn get_raw_from_secondary(&self, key: ObjKey, value: &str) -> Option<Value> {
        self.table(key).first_with(value).cloned()
    }

    fn has_handle(&self, key: ObjKey, handle: &str) -> bool {
        self.table(key).rows.contains_key(handle)
    }

    fn has_secondary(&self, key: ObjKey, value: &str) -> bool {
        self.table(key).index.contains_key(value)
    }

    fn get_handles(&self, key: ObjKey) -> Vec<Handle> {
        let mut handles: Vec<Handle> = self.table(key).rows.keys().cloned().collect();
        handles.sort();
        handles
    }

    fn get_saga_ids(&self, key: ObjKey) -> Vec<String> {
        if key == ObjKey::Tag {
            return Vec::new();
        }
        let mut ids: Vec<String> = self
            .table(key)
            .rows
            .values()
            .filter_map(|d| d.get("saga_id").and_then(Value::as_str).map(str::to_owned))
            .collect();
        ids.sort();
        ids
    }

    fn get_number_of(&self, key: ObjKey) -> usize {
        self.table(key).rows.len()
    }

    fn iter_raw_data(&self, key: ObjKey) -> Box<dyn Iterator<Item = (Handle, Value)> + '_> {
        Box::new(
            self.table(key)
                .rows
                .iter()
                .map(|(h, v)| (h.clone(), v.clone())),
        )
    }

    fn put(&mut self, key: ObjKey, handle: &str, data: &Value) {
        let old = self.table_mut(key).put(key, handle, data.clone());
        self.log(|| Undo::Put {
            key,
            handle: handle.to_owned(),
            old,
        });
    }

    fn remove(&mut self, key: ObjKey, handle: &str) -> Option<Value> {
        let (position, data) = self.table_mut(key).remove(key, handle)?;
        if self.log.is_none() {
            return Some(data);
        }
        self.log(|| Undo::Remove {
            key,
            handle: handle.to_owned(),
            position,
            data: data.clone(),
        });
        Some(data)
    }

    fn get_references(&self, obj_handle: &str) -> Vec<(String, Handle)> {
        let refs = &self.data.references;
        refs.by_obj
            .get(obj_handle)
            .into_iter()
            .flatten()
            .filter_map(|rowid| refs.rows.get(rowid))
            .map(|(_, _, ref_handle, ref_class)| (ref_class.clone(), ref_handle.clone()))
            .collect()
    }

    fn delete_references(&mut self, obj_handle: &str) {
        let refs = &mut self.data.references;
        let Some(rowids) = refs.by_obj.remove(obj_handle) else {
            return;
        };
        let rows: Vec<(u64, ReferenceRow)> = rowids
            .iter()
            .filter_map(|rowid| refs.rows.remove(rowid).map(|row| (*rowid, row)))
            .collect();
        self.log(|| Undo::DeleteReferences {
            obj_handle: obj_handle.to_owned(),
            rowids,
            rows,
        });
    }

    fn delete_reference(&mut self, obj_handle: &str, ref_handle: &str) {
        let refs = &mut self.data.references;
        let Some(rowids) = refs.by_obj.get_mut(obj_handle) else {
            return;
        };
        let before = rowids.clone();
        let mut removed = Vec::new();
        rowids.retain(|rowid| {
            let matches = refs.rows.get(rowid).is_some_and(|row| row.2 == ref_handle);
            if matches && let Some(row) = refs.rows.remove(rowid) {
                removed.push((*rowid, row));
            }
            !matches
        });
        if rowids.is_empty() {
            refs.by_obj.remove(obj_handle);
        }
        if !removed.is_empty() {
            self.log(|| Undo::DeleteReferences {
                obj_handle: obj_handle.to_owned(),
                rowids: before,
                rows: removed,
            });
        }
    }

    fn insert_reference(&mut self, row: &ReferenceRow) {
        self.data.references.insert(row);
        let rowid = self.data.references.next_rowid;
        self.log(|| Undo::InsertReference {
            obj_handle: row.0.clone(),
            rowid,
        });
    }

    fn clear_references(&mut self) {
        let next_rowid = self.data.references.next_rowid;
        let old = std::mem::replace(
            &mut self.data.references,
            References {
                next_rowid,
                ..References::default()
            },
        );
        self.log(|| Undo::ClearReferences(old));
    }

    fn find_backlinks(&self, ref_handle: &str) -> Vec<(String, Handle)> {
        self.data
            .references
            .rows
            .values()
            .filter(|row| row.2 == ref_handle)
            .map(|(obj_handle, obj_class, _, _)| (obj_class.clone(), obj_handle.clone()))
            .collect()
    }

    fn get_metadata(&self, key: &str) -> Option<Value> {
        self.data.metadata.get(key).cloned()
    }

    fn set_metadata(&mut self, key: &str, value: &Value) {
        let old = self.data.metadata.insert(key.to_owned(), value.clone());
        self.log(|| Undo::Metadata {
            key: key.to_owned(),
            old,
        });
    }

    fn get_metadata_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.data.metadata.keys().cloned().collect();
        keys.sort();
        keys
    }

    fn get_name_group_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.data.name_groups.keys().cloned().collect();
        keys.sort();
        keys
    }

    fn get_name_group(&self, name: &str) -> Option<String> {
        self.data.name_groups.get(name).cloned()
    }

    fn set_name_group(&mut self, name: &str, group: Option<&str>) {
        match group {
            Some(group) => {
                let old = self
                    .data
                    .name_groups
                    .insert(name.to_owned(), group.to_owned());
                self.log(|| Undo::SetNameGroup {
                    name: name.to_owned(),
                    old,
                });
            }
            None => {
                if let Some((position, name, group)) = self.data.name_groups.shift_remove_full(name)
                {
                    self.log(|| Undo::RemoveNameGroup {
                        name,
                        position,
                        group,
                    });
                }
            }
        }
    }

    fn get_surname_list(&self) -> Vec<String> {
        let mut surnames: Vec<String> = self
            .table(ObjKey::Person)
            .rows
            .values()
            .map(|data| person_names(data).1)
            .collect();
        surnames.sort();
        surnames.dedup();
        surnames
    }

    fn get_person_list_rows(&self) -> Vec<PersonListRow> {
        self.table(ObjKey::Person)
            .rows
            .iter()
            .map(|(handle, data)| PersonListRow::from_data(handle, data))
            .collect()
    }

    fn get_gender_stats(&self) -> IndexMap<String, NameCounts> {
        self.data.gender_stats.clone()
    }

    fn save_gender_stats(&mut self, stats: &IndexMap<String, NameCounts>) {
        let old = std::mem::replace(&mut self.data.gender_stats, stats.clone());
        self.log(|| Undo::GenderStats(old));
    }

    fn begin(&mut self) {
        if self.log.is_none() {
            self.log = Some(Vec::new());
        }
    }

    fn commit(&mut self) {
        self.log = None;
    }

    fn rollback(&mut self) {
        if let Some(log) = self.log.take() {
            for undo in log.into_iter().rev() {
                self.undo(undo);
            }
        }
    }

    fn take_error(&mut self) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn person(handle: &str, id: &str) -> Value {
        json!({"handle": handle, "saga_id": id, "primary_name": {"first_name": "A", "surname_list": [{"surname": "B"}]}})
    }

    /// A transaction copies only what it changes, not the whole database: thousands of small transactions on a large tree (the merge tools) stay linear.
    #[test]
    fn transaction_copies_only_what_it_changes() {
        let mut storage = MemoryStorage::new();
        for i in 0..10_000 {
            let handle = format!("h{i:05}");
            storage.put(
                ObjKey::Person,
                &handle,
                &person(&handle, &format!("I{i:05}")),
            );
            storage.insert_reference(&(
                handle.clone(),
                "Person".into(),
                "h00000".into(),
                "Person".into(),
            ));
        }
        let before = storage.copied;
        for i in 0..1_000 {
            storage.begin();
            let handle = format!("h{i:05}");
            storage.put(
                ObjKey::Person,
                &handle,
                &person(&handle, &format!("X{i:05}")),
            );
            storage.delete_references(&handle);
            if i % 2 == 0 {
                storage.commit();
            } else {
                storage.rollback();
            }
        }
        let copied = storage.copied - before;
        assert!(
            copied <= 1_000 * 4,
            "{copied} records copied for 1,000 one-record transactions"
        );
    }

    /// Everything the storage holds, in the orders its reads return.
    fn state(storage: &MemoryStorage) -> String {
        let data = &storage.data;
        let tables: Vec<_> = data
            .tables
            .iter()
            .map(|t| {
                (
                    t.rows.iter().collect::<Vec<_>>(),
                    t.index.iter().collect::<Vec<_>>(),
                )
            })
            .collect();
        let by_obj: BTreeMap<_, _> = data.references.by_obj.iter().collect();
        format!(
            "{tables:?}\n{:?}\n{by_obj:?}\n{}\n{:?}\n{:?}\n{:?}",
            data.references.rows,
            data.references.next_rowid,
            data.metadata.iter().collect::<Vec<_>>(),
            data.name_groups.iter().collect::<Vec<_>>(),
            data.gender_stats.iter().collect::<Vec<_>>(),
        )
    }

    /// `rollback` gives back exactly what `begin` found, orders included, whatever the transaction did; `commit` keeps the changes.
    #[test]
    fn rollback_restores_every_change() {
        let mut storage = MemoryStorage::new();
        for i in 0..6 {
            let handle = format!("h{i}");
            // h0 and h3 share an ID, so the secondary index holds a list.
            storage.put(
                ObjKey::Person,
                &handle,
                &person(&handle, &format!("I{}", i % 3)),
            );
            storage.insert_reference(&(
                handle.clone(),
                "Person".into(),
                "h0".into(),
                "Person".into(),
            ));
            storage.insert_reference(&(
                handle.clone(),
                "Person".into(),
                "h1".into(),
                "Person".into(),
            ));
        }
        storage.put(ObjKey::Tag, "t1", &json!({"handle": "t1", "name": "ToDo"}));
        for key in ["a", "b", "c"] {
            storage.set_metadata(key, &json!(key));
            storage.set_name_group(key, Some("G"));
        }
        storage.save_gender_stats(&IndexMap::new());
        let before = state(&storage);

        storage.begin();
        storage.put(ObjKey::Person, "h1", &person("h1", "I0"));
        storage.put(ObjKey::Person, "h9", &person("h9", "I1"));
        storage.remove(ObjKey::Person, "h0");
        storage.remove(ObjKey::Person, "h4");
        storage.put(ObjKey::Person, "h4", &person("h4", "I7"));
        storage.put(ObjKey::Person, "h3", &person("h3", "I2"));
        storage.remove(ObjKey::Tag, "t1");
        storage.delete_references("h2");
        storage.delete_reference("h3", "h1");
        storage.insert_reference(&("h9".into(), "Person".into(), "h5".into(), "Person".into()));
        storage.clear_references();
        storage.insert_reference(&("h5".into(), "Person".into(), "h9".into(), "Person".into()));
        storage.set_metadata("b", &json!(2));
        storage.set_metadata("d", &json!(4));
        storage.set_name_group("b", None);
        storage.set_name_group("a", Some("H"));
        storage.set_name_group("e", Some("E"));
        storage.save_gender_stats(&IndexMap::from([("X".to_owned(), NameCounts::default())]));
        let changed = state(&storage);
        assert_ne!(changed, before);
        storage.rollback();
        assert_eq!(state(&storage), before);

        storage.begin();
        storage.put(ObjKey::Person, "h9", &person("h9", "I1"));
        storage.remove(ObjKey::Person, "h2");
        storage.commit();
        storage.begin();
        storage.rollback();
        assert!(storage.has_handle(ObjKey::Person, "h9"));
        assert!(!storage.has_handle(ObjKey::Person, "h2"));
    }
}
