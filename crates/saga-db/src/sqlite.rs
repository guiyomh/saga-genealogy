//! Port of gramps/plugins/db/dbapi/dbapi.py and gramps/plugins/db/dbapi/sqlite.py
//!
//! The SQLite storage of a `.saga` file, through `rusqlite`. The schema derives from Gramps' schema 21 (`DBAPI._create_schema`): one table per primary object and `tag`, with `handle`, `json_data` and one column per scalar property of the class schema (`_create_secondary_columns`, filled by `_update_secondary_values`), `given_name` and `surname` for `person`, `enclosed_by` for `place`; the `reference`, `name_group`, `metadata` and `gender_stats` tables; Gramps' indexes. Saga's own changes (`port/notes.md`, M5): the metadata are JSON only (no pickled `value` column), the columns are created with the table rather than added one by one, and the queries whose order Gramps leaves to SQLite's plan say it (`ORDER BY`), with the order that plan gives.
//!
//! The file carries Saga's format version in its metadata (`saga_format_version`), checked at opening as `DbGeneric.load` checks Gramps' schema version.

use saga_model::person::Gender;
use std::collections::{HashMap, VecDeque};
use std::path::Path;

use indexmap::IndexMap;
use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::genderstats::NameCounts;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_model::tableobj::get_secondary_fields;
use saga_model::tag::Tag;
use serde_json::Value;

use crate::dbconst::{ALL_KEYS, ObjKey};
use crate::exceptions::DbException;
use crate::generic::DbError;
use crate::storage::{
    PersonListRow, ReferenceRow, Storage, StorageError, person_names, secondary_column,
};

/// `_()`: the Gramps translation of a message.
fn tr(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}

/// Saga's format version, written in new trees and the newest this version reads.
pub const FORMAT_VERSION: i64 = 2;

/// Saga's covering index of the person list (`Storage::get_person_list_rows`): the list reads it instead of the `person` table, whose rows carry each person's JSON. Not in Gramps' schema (`port/notes.md`, M7). Created with the schema, and added when a tree written before it is opened for writing.
const PERSON_LIST_INDEX: &str = "CREATE INDEX IF NOT EXISTS person_list ON person(surname, given_name, saga_id, gender, handle);";

/// The oldest format version this version reads. Version 1 named the ID of an object `gramps_id`; it is not converted (`port/notes.md`, M9).
pub const MIN_FORMAT_VERSION: i64 = 2;

/// The metadata holding the format version.
pub const FORMAT_KEY: &str = "saga_format_version";

/// Rows read at a time by an iteration, as `fetchmany` reads them in `_iter_raw_data`.
const PAGE: i64 = crate::dbconst::ARRAYSIZE;

/// A secondary column: name, SQL type, and the key of the state it is read from.
#[derive(Debug, Clone)]
struct Column {
    name: String,
    sql_type: String,
    key: String,
}

/// `_sql_type`.
fn sql_type(schema_type: &str, max_length: Option<&Value>) -> String {
    match schema_type {
        "string" => match max_length.and_then(Value::as_i64) {
            Some(n) if n != 0 => format!("VARCHAR({n})"),
            _ => "TEXT".to_owned(),
        },
        "boolean" | "integer" => "INTEGER".to_owned(),
        "number" => "REAL".to_owned(),
        _ => "BLOB".to_owned(),
    }
}

/// The secondary columns of a table, `get_secondary_fields` without `handle`.
fn columns(key: ObjKey) -> Vec<Column> {
    let fields = match key {
        ObjKey::Person => get_secondary_fields::<Person>(),
        ObjKey::Family => get_secondary_fields::<Family>(),
        ObjKey::Source => get_secondary_fields::<Source>(),
        ObjKey::Event => get_secondary_fields::<Event>(),
        ObjKey::Media => get_secondary_fields::<Media>(),
        ObjKey::Place => get_secondary_fields::<Place>(),
        ObjKey::Repository => get_secondary_fields::<Repository>(),
        ObjKey::Note => get_secondary_fields::<Note>(),
        ObjKey::Citation => get_secondary_fields::<Citation>(),
        ObjKey::Tag => get_secondary_fields::<Tag>(),
    };
    fields
        .into_iter()
        .filter(|(name, _, _)| name != "handle")
        .map(|(name, schema_type, max_length)| Column {
            sql_type: sql_type(&schema_type, max_length.as_ref()),
            key: name.clone(),
            name,
        })
        .collect()
}

/// A JSON scalar as SQLite stores it (`_sql_cast_list`: booleans as integers).
fn sql_value(value: Option<&Value>) -> SqlValue {
    match value {
        Some(Value::Bool(b)) => SqlValue::Integer(i64::from(*b)),
        Some(Value::Number(n)) => match n.as_i64() {
            Some(i) => SqlValue::Integer(i),
            None => SqlValue::Real(n.as_f64().unwrap_or(0.0)),
        },
        Some(Value::String(s)) => SqlValue::Text(s.clone()),
        Some(other @ (Value::Array(_) | Value::Object(_))) => SqlValue::Text(other.to_string()),
        Some(Value::Null) | None => SqlValue::Null,
    }
}

/// The table of a key, `KEY_TO_NAME_MAP`.
fn table_name(key: ObjKey) -> String {
    key.class_name().to_lowercase()
}

/// The SQLite storage of one `.saga` file.
#[derive(Debug)]
pub struct SqliteStorage {
    conn: Option<Connection>,
    /// The secondary columns of each table, in key order.
    columns: Vec<Vec<Column>>,
}

impl SqliteStorage {
    /// A new tree at `path`, which must not exist: the schema, then the format version (`_create_schema`, and `load` for a new database).
    pub fn create(path: &Path) -> Result<Self, DbError> {
        if path.exists() {
            return Err(DbError::Storage(StorageError::Io(format!(
                "{}: file exists",
                path.display()
            ))));
        }
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
        )
        .map_err(storage_error)?;
        let storage = Self::from_connection(conn);
        storage.create_schema()?;
        Ok(storage)
    }

    /// A new tree in memory (`:memory:`), for tests.
    pub fn in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory().map_err(storage_error)?;
        let storage = Self::from_connection(conn);
        storage.create_schema()?;
        Ok(storage)
    }

    /// An existing tree at `path`, read-only if asked: refused when it is not a Saga tree, or of a format this version does not read (`DbVersionError`); an older format would be upgraded here.
    pub fn open(path: &Path, readonly: bool) -> Result<Self, DbError> {
        if !path.is_file() {
            return Err(StorageError::Io(format!("{}: no such file", path.display())).into());
        }
        let flags = if readonly {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        } else {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        };
        let conn = Connection::open_with_flags(path, flags).map_err(storage_error)?;
        let storage = Self::from_connection(conn);
        let version = storage.format_version(path)?;
        if version > FORMAT_VERSION || version < MIN_FORMAT_VERSION {
            return Err(DbError::Exception(DbException::Version(
                version,
                MIN_FORMAT_VERSION,
                FORMAT_VERSION,
            )));
        }
        if !readonly {
            storage
                .conn()?
                .execute_batch(PERSON_LIST_INDEX)
                .map_err(storage_error)?;
        }
        Ok(storage)
    }

    /// A copy in memory of the tree at `path`, as it is after its last committed transaction, whoever has it open: SQLite's backup, in one step. The file is locked for reading during the copy and no more, so its owner can save while the copy is read. An error here, rather than objects missing later: a read that fails afterwards only records its error.
    pub fn snapshot(path: &Path) -> Result<Self, DbError> {
        let source = Self::open(path, true)?;
        let mut copy = Connection::open_in_memory().map_err(storage_error)?;
        // One step copies everything, after waiting for a save under way as any reading does.
        let step = rusqlite::backup::Backup::new(source.conn()?, &mut copy)
            .and_then(|backup| backup.step(-1))
            .map_err(storage_error)?;
        if step != rusqlite::backup::StepResult::Done {
            return Err(StorageError::Busy(format!(
                "{}: the file is being written, try again",
                path.display()
            ))
            .into());
        }
        Ok(Self::from_connection(copy))
    }

    /// The bytes of the file of the tree at `path`, as it is after its last committed transaction, whoever has it open ([`Self::snapshot`]): written to another file, they are the same tree.
    pub fn bytes(path: &Path) -> Result<Vec<u8>, DbError> {
        let mut copy = Self::snapshot(path)?;
        let conn = copy.conn.as_mut();
        let conn = conn.ok_or(StorageError::Closed)?;
        let data = conn.serialize(rusqlite::MAIN_DB).map_err(storage_error)?;
        Ok(data.to_vec())
    }

    /// What to change in the tree at `ours` to have the one at `theirs`, two copies of one tree ([`crate::changes`]). Neither is written.
    pub fn differences(
        ours: &Path,
        theirs: &Path,
    ) -> Result<Vec<crate::changes::ObjectChange>, DbError> {
        let read = |ours: &Path| -> rusqlite::Result<Vec<_>> {
            let conn = Connection::open_with_flags(ours, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            conn.busy_timeout(std::time::Duration::from_secs(5))?;
            conn.execute("ATTACH ?1 AS theirs", [theirs.to_string_lossy()])?;
            let mut found = Vec::new();
            for key in ALL_KEYS {
                let table = table_name(key);
                let mut query = conn.prepare(&format!(
                    "SELECT o.handle, o.json_data, t.json_data FROM main.{table} o LEFT JOIN theirs.{table} t ON t.handle = o.handle WHERE t.handle IS NULL OR t.json_data <> o.json_data UNION ALL SELECT t.handle, NULL, t.json_data FROM theirs.{table} t LEFT JOIN main.{table} o ON o.handle = t.handle WHERE o.handle IS NULL"
                ))?;
                let rows = query.query_map([], |row| {
                    let state = |text: Option<String>| text.map(|t| serde_json::from_str(&t));
                    Ok((row.get(0)?, state(row.get(1)?), state(row.get(2)?)))
                })?;
                for row in rows {
                    let (handle, old, new) = row?;
                    found.push((key, handle, old, new));
                }
            }
            Ok(found)
        };
        let found = read(ours).map_err(storage_error)?;
        let bad =
            |error: serde_json::Error| DbError::Storage(StorageError::Corrupt(error.to_string()));
        let changes = found.into_iter().map(|(key, handle, old, new)| {
            Ok(crate::changes::ObjectChange {
                key,
                handle,
                old: old.transpose().map_err(bad)?,
                new: new.transpose().map_err(bad)?,
            })
        });
        changes.collect()
    }

    fn from_connection(conn: Connection) -> Self {
        Self {
            conn: Some(conn),
            columns: ALL_KEYS.iter().map(|k| columns(*k)).collect(),
        }
    }

    /// The format version of an opened file; an error when the file is not a Saga tree.
    fn format_version(&self, path: &Path) -> Result<i64, DbError> {
        let not_saga = || DbError::NotSagaTree(path.display().to_string());
        let conn = self.conn.as_ref().ok_or_else(not_saga)?;
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'metadata'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| not_a_tree_or(err, &not_saga))?;
        if exists.is_none() {
            return Err(not_saga());
        }
        let value: Option<String> = conn
            .query_row(
                "SELECT json_data FROM metadata WHERE setting = ?1",
                [FORMAT_KEY],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| not_a_tree_or(err, &not_saga))?;
        value
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|v| v.as_i64())
            .ok_or_else(not_saga)
    }

    fn create_schema(&self) -> Result<(), StorageError> {
        let conn = self.conn()?;
        let mut sql = String::from("BEGIN;\n");
        for (i, key) in ALL_KEYS.iter().enumerate() {
            let mut cols = vec!["handle VARCHAR(50) PRIMARY KEY NOT NULL".to_owned()];
            match key {
                ObjKey::Person => {
                    cols.push("given_name TEXT".to_owned());
                    cols.push("surname TEXT".to_owned());
                }
                ObjKey::Place => cols.push("enclosed_by VARCHAR(50)".to_owned()),
                _ => {}
            }
            cols.push("json_data TEXT".to_owned());
            for column in &self.columns[i] {
                cols.push(format!("\"{}\" {}", column.name, column.sql_type));
            }
            sql.push_str(&format!(
                "CREATE TABLE {} ({});\n",
                table_name(*key),
                cols.join(", ")
            ));
        }
        sql.push_str(
            "CREATE TABLE reference (obj_handle VARCHAR(50), obj_class TEXT, ref_handle VARCHAR(50), ref_class TEXT);
CREATE TABLE name_group (name VARCHAR(50) PRIMARY KEY NOT NULL, grouping TEXT);
CREATE TABLE metadata (setting VARCHAR(50) PRIMARY KEY NOT NULL, json_data TEXT);
CREATE TABLE gender_stats (given_name TEXT, female INTEGER, male INTEGER, unknown INTEGER);
CREATE INDEX person_saga_id ON person(saga_id);
CREATE INDEX person_surname ON person(surname);
CREATE INDEX person_given_name ON person(given_name);
CREATE INDEX source_title ON source(title);
CREATE INDEX source_saga_id ON source(saga_id);
CREATE INDEX citation_page ON citation(page);
CREATE INDEX citation_saga_id ON citation(saga_id);
CREATE INDEX media_desc ON media(\"desc\");
CREATE INDEX media_saga_id ON media(saga_id);
CREATE INDEX place_title ON place(title);
CREATE INDEX place_enclosed_by ON place(enclosed_by);
CREATE INDEX place_saga_id ON place(saga_id);
CREATE INDEX tag_name ON tag(name);
CREATE INDEX reference_ref_handle ON reference(ref_handle);
CREATE INDEX family_saga_id ON family(saga_id);
CREATE INDEX event_saga_id ON event(saga_id);
CREATE INDEX repository_saga_id ON repository(saga_id);
CREATE INDEX note_saga_id ON note(saga_id);
CREATE INDEX reference_obj_handle ON reference(obj_handle);
",
        );
        sql.push_str(PERSON_LIST_INDEX);
        sql.push('\n');
        sql.push_str(&format!(
            "INSERT INTO metadata (setting, json_data) VALUES ('{FORMAT_KEY}', '{FORMAT_VERSION}');\nCOMMIT;"
        ));
        Ok(conn.execute_batch(&sql)?)
    }

    fn conn(&self) -> Result<&Connection, StorageError> {
        self.conn.as_ref().ok_or(StorageError::Closed)
    }

    /// Run several statements as one: in their own transaction when none is open (`_txn_begin`, `_txn_commit`).
    fn atomically(
        &self,
        f: impl FnOnce(&Connection) -> rusqlite::Result<()>,
    ) -> Result<(), StorageError> {
        let conn = self.conn()?;
        let result: rusqlite::Result<_> = (|| {
            let own = conn.is_autocommit();
            if own {
                conn.execute_batch("BEGIN")?;
            }
            match f(conn) {
                Ok(()) if own => conn.execute_batch("COMMIT"),
                Ok(()) => Ok(()),
                Err(err) => {
                    if own {
                        let _ = conn.execute_batch("ROLLBACK");
                    }
                    Err(err)
                }
            }
        })();
        Ok(result?)
    }

    fn parse(text: &str) -> rusqlite::Result<Value> {
        serde_json::from_str(text).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
        })
    }

    fn query_value(&self, sql: &str, param: &str) -> Result<Option<Value>, StorageError> {
        let conn = self.conn()?;
        let result: rusqlite::Result<_> = (|| {
            let text: Option<String> = conn
                .prepare_cached(sql)?
                .query_row([param], |row| row.get(0))
                .optional()?;
            text.map(|t| Self::parse(&t)).transpose()
        })();
        Ok(result?)
    }

    fn query_strings(&self, sql: &str, param: Option<&str>) -> Result<Vec<String>, StorageError> {
        let conn = self.conn()?;
        let result: rusqlite::Result<_> = (|| {
            let mut stmt = conn.prepare_cached(sql)?;
            let rows = stmt.query_map(rusqlite::params_from_iter(param), |row| {
                row.get::<_, Option<String>>(0)
            })?;
            let mut list = Vec::new();
            for row in rows {
                if let Some(text) = row? {
                    list.push(text);
                }
            }
            Ok(list)
        })();
        Ok(result?)
    }

    fn query_pairs(&self, sql: &str, param: &str) -> Result<Vec<(String, String)>, StorageError> {
        let conn = self.conn()?;
        let result: rusqlite::Result<_> = (|| {
            let mut stmt = conn.prepare_cached(sql)?;
            let rows = stmt.query_map([param], |row| Ok((row.get(0)?, row.get(1)?)))?;
            rows.collect()
        })();
        Ok(result?)
    }

    fn exists(&self, sql: &str, param: &str) -> Result<bool, StorageError> {
        let conn = self.conn()?;
        let result: rusqlite::Result<_> = (|| {
            conn.prepare_cached(sql)?
                .query_row([param], |_| Ok(()))
                .optional()
                .map(|r| r.is_some())
        })();
        Ok(result?)
    }

    fn execute(&self, sql: &str, params: &[&dyn rusqlite::ToSql]) -> Result<(), StorageError> {
        self.conn()?.prepare_cached(sql)?.execute(params)?;
        Ok(())
    }
}

impl From<rusqlite::Error> for StorageError {
    fn from(err: rusqlite::Error) -> Self {
        use rusqlite::ErrorCode;
        let msg = err.to_string();
        match &err {
            rusqlite::Error::SqliteFailure(failure, _) => match failure.code {
                ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked => StorageError::Busy(msg),
                ErrorCode::ReadOnly | ErrorCode::PermissionDenied => StorageError::ReadOnly(msg),
                ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase => StorageError::Corrupt(msg),
                ErrorCode::SystemIoFailure
                | ErrorCode::DiskFull
                | ErrorCode::CannotOpen
                | ErrorCode::TooBig => StorageError::Io(msg),
                _ => StorageError::Other(msg),
            },
            rusqlite::Error::FromSqlConversionFailure(..)
            | rusqlite::Error::InvalidColumnType(..)
            | rusqlite::Error::Utf8Error(..) => StorageError::Corrupt(msg),
            _ => StorageError::Other(msg),
        }
    }
}

/// The error of a first read of a file: one that is not an SQLite database is not a Saga tree; any other failure (a busy or unreadable file) keeps its cause.
fn not_a_tree_or(err: rusqlite::Error, not_saga: &dyn Fn() -> DbError) -> DbError {
    match StorageError::from(err) {
        StorageError::Corrupt(_) => not_saga(),
        other => other.into(),
    }
}

fn storage_error(err: rusqlite::Error) -> DbError {
    DbError::Storage(err.into())
}

/// `_iter_raw_data`: pages of rows in rowid order.
struct RawIter<'a> {
    storage: &'a SqliteStorage,
    sql: String,
    last: i64,
    buffer: VecDeque<(Handle, Value)>,
    done: bool,
}

impl RawIter<'_> {
    fn fetch(&mut self) -> Result<(), StorageError> {
        let conn = self.storage.conn()?;
        let mut stmt = conn.prepare_cached(&self.sql)?;
        let mut rows = stmt.query(params![self.last, PAGE])?;
        let mut count = 0;
        while let Some(row) = rows.next()? {
            count += 1;
            self.last = row.get(0)?;
            let handle: String = row.get(1)?;
            let text: String = row.get(2)?;
            self.buffer
                .push_back((handle, SqliteStorage::parse(&text)?));
        }
        if count < PAGE {
            self.done = true;
        }
        Ok(())
    }
}

impl Iterator for RawIter<'_> {
    type Item = Result<(Handle, Value), StorageError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.buffer.is_empty() && !self.done {
            if let Err(err) = self.fetch() {
                self.done = true;
                return Some(Err(err));
            }
        }
        self.buffer.pop_front().map(Ok)
    }
}

impl Storage for SqliteStorage {
    /// `get_summary` of `SQLite`: the version of SQLite. Gramps also gives the place of Python's `sqlite3` module, which Saga has no counterpart of.
    fn summary(&self) -> Vec<(String, String)> {
        vec![(tr("Database version"), rusqlite::version().to_owned())]
    }

    fn get_raw_data(&self, key: ObjKey, handle: &str) -> Result<Option<Value>, StorageError> {
        self.query_value(
            &format!(
                "SELECT json_data FROM {} WHERE handle = ?1",
                table_name(key)
            ),
            handle,
        )
    }

    fn get_raw_from_secondary(
        &self,
        key: ObjKey,
        value: &str,
    ) -> Result<Option<Value>, StorageError> {
        self.query_value(
            &format!(
                "SELECT json_data FROM {} WHERE {} = ?1 ORDER BY rowid LIMIT 1",
                table_name(key),
                secondary_column(key)
            ),
            value,
        )
    }

    fn has_handle(&self, key: ObjKey, handle: &str) -> Result<bool, StorageError> {
        self.exists(
            &format!("SELECT 1 FROM {} WHERE handle = ?1", table_name(key)),
            handle,
        )
    }

    fn has_secondary(&self, key: ObjKey, value: &str) -> Result<bool, StorageError> {
        self.exists(
            &format!(
                "SELECT 1 FROM {} WHERE {} = ?1",
                table_name(key),
                secondary_column(key)
            ),
            value,
        )
    }

    fn get_handles(&self, key: ObjKey) -> Result<Vec<Handle>, StorageError> {
        self.query_strings(
            &format!("SELECT handle FROM {} ORDER BY handle", table_name(key)),
            None,
        )
    }

    fn get_saga_ids(&self, key: ObjKey) -> Result<Vec<String>, StorageError> {
        if key == ObjKey::Tag {
            return Ok(Vec::new());
        }
        self.query_strings(
            &format!(
                "SELECT saga_id FROM {} ORDER BY saga_id, rowid",
                table_name(key)
            ),
            None,
        )
    }

    fn get_number_of(&self, key: ObjKey) -> Result<usize, StorageError> {
        let conn = self.conn()?;
        let result: rusqlite::Result<_> = (|| {
            conn.prepare_cached(&format!("SELECT count(1) FROM {}", table_name(key)))?
                .query_row([], |row| row.get::<_, i64>(0))
        })();
        Ok(usize::try_from(result?).unwrap_or(0))
    }

    fn iter_raw_data(
        &self,
        key: ObjKey,
    ) -> Box<dyn Iterator<Item = Result<(Handle, Value), StorageError>> + '_> {
        Box::new(RawIter {
            storage: self,
            sql: format!(
                "SELECT rowid, handle, json_data FROM {} WHERE rowid > ?1 ORDER BY rowid LIMIT ?2",
                table_name(key)
            ),
            last: i64::MIN,
            buffer: VecDeque::new(),
            done: false,
        })
    }

    fn put(&mut self, key: ObjKey, handle: &str, data: &Value) -> Result<(), StorageError> {
        let columns = &self.columns[key.index()];
        let mut names = vec!["handle".to_owned(), "json_data".to_owned()];
        let mut values = vec![
            SqlValue::Text(handle.to_owned()),
            SqlValue::Text(data.to_string()),
        ];
        for column in columns {
            names.push(format!("\"{}\"", column.name));
            values.push(sql_value(data.get(&column.key)));
        }
        match key {
            ObjKey::Person => {
                let (given, surname) = person_names(data);
                names.push("given_name".to_owned());
                values.push(SqlValue::Text(given));
                names.push("surname".to_owned());
                values.push(SqlValue::Text(surname));
            }
            ObjKey::Place => {
                let enclosed_by = data["placeref_list"]
                    .get(0)
                    .and_then(|r| r["ref"].as_str())
                    .unwrap_or("")
                    .to_owned();
                names.push("enclosed_by".to_owned());
                values.push(SqlValue::Text(enclosed_by));
            }
            _ => {}
        }
        let placeholders: Vec<String> = (1..=names.len()).map(|i| format!("?{i}")).collect();
        let updates: Vec<String> = names[1..]
            .iter()
            .map(|n| format!("{n} = excluded.{n}"))
            .collect();
        let sql = format!(
            "INSERT INTO {} ({}) VALUES ({}) ON CONFLICT(handle) DO UPDATE SET {}",
            table_name(key),
            names.join(", "),
            placeholders.join(", "),
            updates.join(", ")
        );
        let conn = self.conn()?;
        let result: rusqlite::Result<_> = (|| {
            conn.prepare_cached(&sql)?
                .execute(rusqlite::params_from_iter(values))
                .map(|_| ())
        })();
        Ok(result?)
    }

    fn remove(&mut self, key: ObjKey, handle: &str) -> Result<Option<Value>, StorageError> {
        self.query_value(
            &format!(
                "DELETE FROM {} WHERE handle = ?1 RETURNING json_data",
                table_name(key)
            ),
            handle,
        )
    }

    fn get_references(&self, obj_handle: &str) -> Result<Vec<(String, Handle)>, StorageError> {
        self.query_pairs(
            "SELECT ref_class, ref_handle FROM reference WHERE obj_handle = ?1 ORDER BY rowid",
            obj_handle,
        )
    }

    fn delete_references(&mut self, obj_handle: &str) -> Result<(), StorageError> {
        self.execute(
            "DELETE FROM reference WHERE obj_handle = ?1",
            &[&obj_handle],
        )
    }

    fn delete_reference(&mut self, obj_handle: &str, ref_handle: &str) -> Result<(), StorageError> {
        self.execute(
            "DELETE FROM reference WHERE obj_handle = ?1 AND ref_handle = ?2",
            &[&obj_handle, &ref_handle],
        )
    }

    fn insert_reference(&mut self, row: &ReferenceRow) -> Result<(), StorageError> {
        self.execute(
            "INSERT INTO reference (obj_handle, obj_class, ref_handle, ref_class) VALUES (?1, ?2, ?3, ?4)",
            &[&row.0, &row.1, &row.2, &row.3],
        )
    }

    fn clear_references(&mut self) -> Result<(), StorageError> {
        self.execute("DELETE FROM reference", &[])
    }

    fn find_backlinks(&self, ref_handle: &str) -> Result<Vec<(String, Handle)>, StorageError> {
        self.query_pairs(
            "SELECT obj_class, obj_handle FROM reference WHERE ref_handle = ?1 ORDER BY rowid",
            ref_handle,
        )
    }

    fn get_metadata(&self, key: &str) -> Result<Option<Value>, StorageError> {
        self.query_value("SELECT json_data FROM metadata WHERE setting = ?1", key)
    }

    fn set_metadata(&mut self, key: &str, value: &Value) -> Result<(), StorageError> {
        let text = value.to_string();
        self.execute(
            "INSERT INTO metadata (setting, json_data) VALUES (?1, ?2) ON CONFLICT(setting) DO UPDATE SET json_data = excluded.json_data",
            &[&key, &text],
        )
    }

    fn get_metadata_keys(&self) -> Result<Vec<String>, StorageError> {
        self.query_strings("SELECT setting FROM metadata ORDER BY setting", None)
    }

    fn get_name_group_keys(&self) -> Result<Vec<String>, StorageError> {
        self.query_strings(
            "SELECT name FROM name_group WHERE grouping IS NOT NULL ORDER BY name",
            None,
        )
    }

    fn get_name_group(&self, name: &str) -> Result<Option<String>, StorageError> {
        let groups = self.query_strings(
            "SELECT grouping FROM name_group WHERE name = ?1",
            Some(name),
        )?;
        Ok(groups.into_iter().next())
    }

    fn set_name_group(&mut self, name: &str, group: Option<&str>) -> Result<(), StorageError> {
        match group {
            Some(group) => self.execute(
                "INSERT INTO name_group (name, grouping) VALUES (?1, ?2) ON CONFLICT(name) DO UPDATE SET grouping = excluded.grouping",
                &[&name, &group],
            ),
            None => self.execute("DELETE FROM name_group WHERE name = ?1", &[&name]),
        }
    }

    fn get_person_list_rows(&self) -> Result<Vec<PersonListRow>, StorageError> {
        let conn = self.conn()?;
        let result: rusqlite::Result<_> = (|| {
            // The covering index does not hold the particles: a second query reads the few there are.
            let mut stmt = conn.prepare_cached(
                "SELECT handle, json_extract(json_data, '$.primary_name.surname_list[0].prefix') AS prefix FROM person WHERE json_valid(json_data) AND prefix <> ''",
            )?;
            let mut prefixes = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<HashMap<Handle, String>>>()?;
            let mut stmt = conn.prepare_cached(
                "SELECT handle, saga_id, surname, given_name, gender FROM person",
            )?;
            let rows = stmt.query_map([], |row| {
                let handle: Handle = row.get(0)?;
                Ok(PersonListRow {
                    prefix: prefixes.remove(&handle).unwrap_or_default(),
                    handle,
                    saga_id: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    surname: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    given_name: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    gender: Gender::of_stored(row.get::<_, Option<i64>>(4)?.unwrap_or(2)),
                })
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        })();
        Ok(result?)
    }

    fn get_surname_list(&self) -> Result<Vec<String>, StorageError> {
        self.query_strings("SELECT DISTINCT surname FROM person ORDER BY surname", None)
    }

    fn get_gender_stats(&self) -> Result<IndexMap<String, NameCounts>, StorageError> {
        let conn = self.conn()?;
        let result: rusqlite::Result<_> = (|| {
            let mut stmt = conn.prepare_cached(
                "SELECT given_name, female, male, unknown FROM gender_stats ORDER BY rowid",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    (row.get(1)?, row.get(2)?, row.get(3)?),
                ))
            })?;
            rows.collect::<rusqlite::Result<IndexMap<String, NameCounts>>>()
        })();
        Ok(result?)
    }

    fn save_gender_stats(
        &mut self,
        stats: &IndexMap<String, NameCounts>,
    ) -> Result<(), StorageError> {
        // As Gramps, the first count of a name goes to the `female` column and the second to `male`, and `get_gender_stats` reads them back in that order.
        self.atomically(|conn| {
            conn.execute("DELETE FROM gender_stats", [])?;
            let mut stmt = conn.prepare_cached(
                "INSERT INTO gender_stats (given_name, female, male, unknown) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (name, (first, second, unknown)) in stats {
                stmt.execute(params![name, first, second, unknown])?;
            }
            Ok(())
        })
    }

    fn begin(&mut self) -> Result<(), StorageError> {
        let conn = self.conn()?;
        if conn.is_autocommit() {
            conn.execute_batch("BEGIN")?;
        }
        Ok(())
    }

    fn commit(&mut self) -> Result<(), StorageError> {
        let conn = self.conn()?;
        if !conn.is_autocommit() {
            conn.execute_batch("COMMIT")?;
        }
        Ok(())
    }

    fn rollback(&mut self) -> Result<(), StorageError> {
        let conn = self.conn()?;
        if !conn.is_autocommit() {
            conn.execute_batch("ROLLBACK")?;
        }
        Ok(())
    }

    /// `VACUUM INTO`, which reads one state of the open tree, where a copy of its file could take half a change.
    fn save_copy(&self, path: &Path) -> Result<(), DbError> {
        if path.exists() {
            return Err(DbError::Storage(StorageError::Io(format!(
                "{}: file exists",
                path.display()
            ))));
        }
        let result = path
            .to_str()
            .ok_or_else(|| {
                DbError::Storage(StorageError::Io(format!(
                    "{}: unreadable name",
                    path.display()
                )))
            })
            .and_then(|name| {
                self.conn()?
                    .execute("VACUUM INTO ?1", [name])
                    .map_err(storage_error)
            });
        if result.is_err() {
            // Half a copy must not pass for a backup.
            let _ = std::fs::remove_file(path);
        }
        result.map(|_| ())
    }

    fn close(&mut self) -> Result<(), StorageError> {
        if let Some(conn) = self.conn.take() {
            if !conn.is_autocommit() {
                let _ = conn.execute_batch("ROLLBACK");
            }
            conn.close().map_err(|(_, err)| err)?;
        }
        Ok(())
    }
}
