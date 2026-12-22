//! Port of gramps/gen/merge/diff.py
//!
//! An object difference engine: which objects two databases have in common but differ in, and which each lacks. Objects are compared as their `object_to_dict` states, ignoring change times and comparing dates by value.
//!
//! Deviations (`port/notes.md`, M6): the objects are returned as their `object_to_dict` states, which is what the engine compares, where Gramps returns the objects; `diff_dbs` takes no `user` and shows no progress; `diff_db_to_file` takes the importer to read the file with, `import_as_dict` waiting for its callers (`gramps/gen/db/utils.py`, M5) and the importers depending on this crate.

use saga_db::dbconst::ObjKey;
use saga_db::generic::{DbError, DbGeneric, DbObject};
use saga_model::baseobj::BaseObject;
use saga_model::json_utils::object_to_dict;
use serde_json::Value;

/// `diff_dates`: whether two date states differ. Equal states do not; two dates with the same calendar, modifier and quality do not when their values are equal and not zero, or when their texts are equal.
pub fn diff_dates(json1: &Value, json2: &Value) -> bool {
    if json1 == json2 {
        return false;
    }
    match (json1, json2) {
        (Value::Object(d1), Value::Object(d2)) => {
            let get1 = |key: &str| d1.get(key).unwrap_or(&Value::Null);
            let get2 = |key: &str| d2.get(key).unwrap_or(&Value::Null);
            if get1("calendar") != get2("calendar")
                || get1("modifier") != get2("modifier")
                || get1("quality") != get2("quality")
            {
                true
            } else if get1("dateval") == get2("dateval") && *get2("dateval") != 0 {
                false
            } else {
                get1("text") != get2("text")
            }
        }
        _ => true,
    }
}

/// `diff_items`: whether two object states differ, ignoring the `change` keys and comparing `date` keys with [`diff_dates`]. Gramps raises `KeyError` for a key of `json1` that `json2` lacks; here the missing value is `null`. `path` names where the comparison is, as Gramps passes it for its debugging prints.
pub fn diff_items(path: &str, json1: &Value, json2: &Value) -> bool {
    if json1 == json2 {
        return false;
    }
    match (json1, json2) {
        (Value::Array(l1), Value::Array(l2)) => {
            l1.len() != l2.len()
                || l1
                    .iter()
                    .zip(l2)
                    .enumerate()
                    .any(|(pos, (v1, v2))| diff_items(&format!("{path}[{pos}]"), v1, v2))
        }
        (Value::Object(d1), Value::Object(d2)) => d1.iter().any(|(key, v1)| {
            let v2 = d2.get(key).unwrap_or(&Value::Null);
            match key.as_str() {
                // Change times are not data changes.
                "change" => false,
                "date" => diff_dates(v1, v2),
                _ => diff_items(&format!("{path}.{key}"), v1, v2),
            }
        }),
        _ => true,
    }
}

/// An object `diff_dbs` reports: its class name and its `object_to_dict` state.
pub type DiffObject = (&'static str, Value);

/// What `diff_dbs` returns: the objects of both databases that differ (`(class, state in db1, state in db2)`), the objects missing from the old database (in db2 only), and those missing from the new one (in db1 only).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Diffs {
    pub diffs: Vec<(&'static str, Value, Value)>,
    pub missing_from_old: Vec<DiffObject>,
    pub missing_from_new: Vec<DiffObject>,
}

/// The classes in the order `diff_dbs` goes through them.
const CLASSES: [ObjKey; 10] = [
    ObjKey::Person,
    ObjKey::Family,
    ObjKey::Source,
    ObjKey::Citation,
    ObjKey::Event,
    ObjKey::Media,
    ObjKey::Place,
    ObjKey::Repository,
    ObjKey::Note,
    ObjKey::Tag,
];

/// `object_to_dict(db.get_<class>_from_handle(handle))`.
fn state(db: &DbGeneric, key: ObjKey, handle: &str) -> Result<Value, DbError> {
    fn get<T: DbObject + BaseObject>(db: &DbGeneric, handle: &str) -> Result<Value, DbError> {
        Ok(object_to_dict(&db.get_from_handle::<T>(handle)?))
    }
    use saga_model::{
        citation::Citation, event::Event, family::Family, media::Media, note::Note, person::Person,
        place::Place, repo::Repository, src::Source, tag::Tag,
    };
    match key {
        ObjKey::Person => get::<Person>(db, handle),
        ObjKey::Family => get::<Family>(db, handle),
        ObjKey::Source => get::<Source>(db, handle),
        ObjKey::Citation => get::<Citation>(db, handle),
        ObjKey::Event => get::<Event>(db, handle),
        ObjKey::Media => get::<Media>(db, handle),
        ObjKey::Place => get::<Place>(db, handle),
        ObjKey::Repository => get::<Repository>(db, handle),
        ObjKey::Note => get::<Note>(db, handle),
        ObjKey::Tag => get::<Tag>(db, handle),
    }
}

/// `diff_dbs(db1, db2, user)`: walk the sorted handles of each class in both databases; an object in both is compared with [`diff_items`], an object in one only is missing from the other.
pub fn diff_dbs(db1: &DbGeneric, db2: &DbGeneric) -> Result<Diffs, DbError> {
    let mut result = Diffs::default();
    for key in CLASSES {
        let item = key.class_name();
        let mut handles1 = db1.get_handles(key);
        let mut handles2 = db2.get_handles(key);
        handles1.sort();
        handles2.sort();
        let (mut p1, mut p2) = (0, 0);
        while p1 < handles1.len() && p2 < handles2.len() {
            match handles1[p1].cmp(&handles2[p2]) {
                std::cmp::Ordering::Equal => {
                    let item1 = state(db1, key, &handles1[p1])?;
                    let item2 = state(db2, key, &handles2[p2])?;
                    if diff_items(item, &item1, &item2) {
                        result.diffs.push((item, item1, item2));
                    }
                    p1 += 1;
                    p2 += 1;
                }
                std::cmp::Ordering::Less => {
                    result
                        .missing_from_new
                        .push((item, state(db1, key, &handles1[p1])?));
                    p1 += 1;
                }
                std::cmp::Ordering::Greater => {
                    result
                        .missing_from_old
                        .push((item, state(db2, key, &handles2[p2])?));
                    p2 += 1;
                }
            }
        }
        for handle in &handles1[p1..] {
            result
                .missing_from_new
                .push((item, state(db1, key, handle)?));
        }
        for handle in &handles2[p2..] {
            result
                .missing_from_old
                .push((item, state(db2, key, handle)?));
        }
    }
    Ok(result)
}

/// `diff_db_to_file(old_db, filename, user)`: read the file into a new database in memory with `import`, then [`diff_dbs`]; `None` when the import fails, as `import_as_dict` returns `None`.
pub fn diff_db_to_file<E>(
    old_db: &DbGeneric,
    filename: &str,
    import: impl FnOnce(&mut DbGeneric, &str) -> Result<(), E>,
) -> Result<Option<Diffs>, DbError> {
    let mut new_db = DbGeneric::new();
    if import(&mut new_db, filename).is_err() {
        return Ok(None);
    }
    diff_dbs(old_db, &new_db).map(Some)
}
