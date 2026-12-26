//! Saving what was typed on a record that someone else has changed meanwhile (a Saga addition, `port/notes.md`, M9): what only one of the two changed is kept, and what both changed differently is given back for the user to choose.
//!
//! [`DbGeneric::save_since`] says what the next transaction started from; [`DbGeneric::transaction_commit`] then writes, instead of the state typed, the one that also holds what the others did.

use std::collections::{BTreeMap, HashSet};

use saga_model::baseobj::Handle;
use serde_json::{Map, Value};

use crate::changes::Change;
use crate::dbconst::ObjKey;
use crate::generic::{DbError, DbGeneric};
use crate::txn::DbTxn;

/// Two people changed the same thing, not in the same way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub key: ObjKey,
    pub handle: Handle,
    /// The fields down to the one changed, "primary_name.first_name", and for something of a list what it links to: "event_ref_list.<handle>".
    pub path: String,
    /// What was typed here, and what is in the tree; `Null` for something of a list that is not there any more.
    pub mine: Value,
    pub theirs: Value,
    /// When the other one changed the record, in seconds since 1970.
    pub time: i64,
}

impl Conflict {
    /// What tells this conflict from the others.
    pub fn id(&self) -> (Handle, String) {
        (self.handle.clone(), self.path.clone())
    }
}

/// What an editor started from, for the records changed since by someone else, and what the user chose for each conflict.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Since {
    pub base: BTreeMap<Handle, Value>,
    /// For a conflict, the state found in the tree when the user chose, and whether it is the one to keep.
    pub choices: BTreeMap<(Handle, String), (Value, bool)>,
}

impl Since {
    pub fn choose(&mut self, conflict: &Conflict, theirs: bool) {
        let choice = (conflict.theirs.clone(), theirs);
        self.choices.insert(conflict.id(), choice);
    }
}

impl DbGeneric {
    /// The next transaction saves what was typed from `since`.
    pub fn save_since(&mut self, since: Option<Since>) {
        self.since = since;
        self.combined = false;
    }

    /// Whether the last transaction was combined with what someone else had changed.
    pub fn take_combined(&mut self) -> bool {
        std::mem::take(&mut self.combined)
    }

    /// Put in `trans` the changes made by the others since `since`.
    pub(crate) fn combine(&mut self, trans: &mut DbTxn, since: &Since) -> Result<(), DbError> {
        let mut conflicts = Vec::new();
        for object in Change::of(trans, false).objects {
            let Some(base) = since.base.get(&object.handle) else {
                continue;
            };
            let (theirs, mine) = match (&object.old, &object.new) {
                (Some(theirs), Some(mine)) => (theirs, mine),
                // Deleted by the others: it stays so, unless something was typed on it.
                (None, Some(mine)) if same(mine, base) => {
                    self.remove(object.key, &object.handle, trans);
                    self.combined = true;
                    continue;
                }
                (Some(theirs), None) if same(theirs, base) => continue,
                (None, None) => continue,
                _ => return Err(DbError::Changed),
            };
            let mut merge = Merge {
                since,
                key: object.key,
                handle: &object.handle,
                time: theirs["change"].as_i64().unwrap_or(0),
                conflicts: &mut conflicts,
            };
            let state = merge.object(base, mine, theirs);
            if !same(&state, mine) {
                self.write_state(
                    object.key,
                    &object.handle,
                    Some(mine.clone()),
                    &state,
                    trans,
                )?;
                self.combined = true;
            }
        }
        if conflicts.is_empty() {
            Ok(())
        } else {
            self.combined = false;
            Err(DbError::Conflict(conflicts))
        }
    }
}

/// Whether two states say the same: the time of the change does not count, nor how a date was typed.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            let date = a.get("_class").and_then(Value::as_str) == Some("Date");
            let counts = |key: &str| key != "change" && !(date && matches!(key, "text" | "format"));
            let keys = a.keys().chain(b.keys()).filter(|key| counts(key));
            keys.into_iter().all(|key| match (a.get(key), b.get(key)) {
                (Some(a), Some(b)) => same(a, b),
                _ => false,
            })
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        _ => a == b,
    }
}

/// What tells one element of a list from the others: what it links to, else all it says.
fn name_of(element: &Value) -> String {
    match (element, element["ref"].as_str()) {
        (Value::String(handle), _) => handle.clone(),
        (_, Some(handle)) => handle.to_owned(),
        _ => element.to_string(),
    }
}

struct Merge<'a> {
    since: &'a Since,
    key: ObjKey,
    handle: &'a str,
    time: i64,
    conflicts: &'a mut Vec<Conflict>,
}

/// The fields of a person that give the rank of an event in its list.
const RANKS: [&str; 2] = ["birth_ref_index", "death_ref_index"];

impl Merge<'_> {
    fn object(&mut self, base: &Value, mine: &Value, theirs: &Value) -> Value {
        let [base, ours, theirs] = [base, mine, theirs].map(ranks_to_events);
        let mut state = self.fields("", &base, &ours, &theirs);
        state["change"] = mine["change"].clone();
        events_to_ranks(&mut state);
        state
    }

    fn fields(&mut self, path: &str, base: &Value, mine: &Value, theirs: &Value) -> Value {
        let mut state = Map::new();
        let empty = Map::new();
        let map = |value: &Value| value.as_object().unwrap_or(&empty).clone();
        let (mine, theirs) = (map(mine), map(theirs));
        for key in mine.keys().chain(theirs.keys()) {
            if state.contains_key(key) {
                continue;
            }
            let get = |map: &Map<String, Value>| map.get(key).cloned().unwrap_or_default();
            let (m, t, b) = (get(&mine), get(&theirs), &base[key]);
            let path = match path {
                "" => key.clone(),
                path => format!("{path}.{key}"),
            };
            let value = match key.as_str() {
                "change" => m,
                "primary_name" => self.fields(&path, b, &m, &t),
                // The parts of a surname go together.
                "surname_list" => self.one(&path, b, &m, &t),
                _ => match (b, &m, &t) {
                    (Value::Array(b), Value::Array(m), Value::Array(t)) => {
                        self.list(&path, b, m, t)
                    }
                    _ => self.one(&path, b, &m, &t),
                },
            };
            state.insert(key.clone(), value);
        }
        Value::Object(state)
    }

    /// Something that is taken whole.
    fn one(&mut self, path: &str, base: &Value, mine: &Value, theirs: &Value) -> Value {
        if same(mine, theirs) || same(mine, base) {
            return theirs.clone();
        }
        if same(theirs, base) {
            return mine.clone();
        }
        let conflict = Conflict {
            key: self.key,
            handle: self.handle.to_owned(),
            path: path.to_owned(),
            mine: mine.clone(),
            theirs: theirs.clone(),
            time: self.time,
        };
        match self.since.choices.get(&conflict.id()) {
            Some((found, true)) if found == theirs => theirs.clone(),
            Some((found, false)) if found == theirs => mine.clone(),
            _ => {
                self.conflicts.push(conflict);
                mine.clone()
            }
        }
    }

    /// The elements of a list one by one: what one added or took off, and the other did not touch, goes with what the other did.
    fn list(&mut self, path: &str, base: &[Value], mine: &[Value], theirs: &[Value]) -> Value {
        let whole = |list: &[Value]| Value::Array(list.to_vec());
        let names = |list: &[Value]| -> Vec<String> { list.iter().map(name_of).collect() };
        let [b, m, t] = [base, mine, theirs].map(names);
        let twice = |names: &Vec<String>| names.iter().collect::<HashSet<_>>().len() != names.len();
        // One of the two did not touch the list, or its elements cannot be told apart.
        if same(&whole(mine), &whole(base))
            || same(&whole(theirs), &whole(base))
            || [&b, &m, &t].into_iter().any(twice)
        {
            return self.one(path, &whole(base), &whole(mine), &whole(theirs));
        }
        let find = |names: &[String], list: &[Value], name: &String| {
            let rank = names.iter().position(|n| n == name);
            rank.map_or(Value::Null, |rank| list[rank].clone())
        };
        // The order is the one of whoever changed it.
        let common = |list: &[String]| -> Vec<String> {
            let there = |n: &&String| [&b, &m, &t].iter().all(|names| names.contains(n));
            list.iter().filter(there).cloned().collect()
        };
        let (first, last) = if common(&m) == common(&b) {
            (&t, &m)
        } else {
            (&m, &t)
        };
        let added = last.iter().filter(|name| !first.contains(name));
        let mut state = Vec::new();
        for name in first.iter().chain(added) {
            let path = format!("{path}.{name}");
            let [b, m, t] =
                [(&b, base), (&m, mine), (&t, theirs)].map(|(names, list)| find(names, list, name));
            let value = self.one(&path, &b, &m, &t);
            if !value.is_null() {
                state.push(value);
            }
        }
        Value::Array(state)
    }
}

/// The state of a person with the birth and death events named, not ranked: the ranks move with the list.
fn ranks_to_events(state: &Value) -> Value {
    let mut state = state.clone();
    for field in RANKS {
        if let Some(rank) = state[field].as_i64() {
            let event = usize::try_from(rank)
                .ok()
                .map(|rank| state["event_ref_list"][rank]["ref"].clone());
            state[field] = event.unwrap_or_default();
        }
    }
    state
}

fn events_to_ranks(state: &mut Value) {
    for field in RANKS {
        if state.get(field).is_none() {
            continue;
        }
        let event = state[field].clone();
        let events = state["event_ref_list"].as_array().into_iter().flatten();
        let rank = events
            .enumerate()
            .find(|(_, reference)| !event.is_null() && reference["ref"] == event)
            .and_then(|(rank, _)| i64::try_from(rank).ok());
        state[field] = rank.unwrap_or(-1).into();
    }
}
