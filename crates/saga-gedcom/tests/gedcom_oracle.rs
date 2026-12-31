//! GEDCOM import replayed against Gramps, on the files `port/tools/oracle/gedcom_fixture.py` recorded in `data/gedcom/`: the import's result and report, then the database dump.

use std::path::PathBuf;

use saga_db::dump::dump;
use saga_db::sqlite::SqliteStorage;
use saga_db::{DbGeneric, clock, id};
use saga_gedcom::exportgedcom::export_data_with;
use saga_gedcom::importgedcom::{GedcomOptions, import_data_with};
use serde_json::Value;

/// `saga_cli.FIXED_TIME`.
const FIXED_TIME: f64 = 1775692800.0;

/// The repository, as Python's `Path.resolve()` gives it.
fn root() -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    saga_model::path::text(&root.canonicalize().expect("repository root"))
}

/// The recorded cases: `tests/data/gedcom`, or the directory `SAGA_GEDCOM_FIXTURES` names, for files that stay out of the repository (a real tree in `private/`).
fn fixtures() -> Vec<(String, Value)> {
    let dir = std::env::var_os("SAGA_GEDCOM_FIXTURES").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/gedcom"),
        PathBuf::from,
    );
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .expect("run `just oracle` to write tests/data/gedcom")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|p| {
            let text = std::fs::read_to_string(&p).expect("fixture");
            (
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                serde_json::from_str(&text).expect("valid JSON"),
            )
        })
        .collect()
}

/// Where an import goes: the database in memory, or a `.saga` file that is closed and opened again before the comparison (the storage oracle of M5).
#[derive(Clone, Copy, PartialEq)]
enum Store {
    Memory,
    Saga,
}

/// A directory removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "saga-gedcom-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temporary directory");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A new database for `store`, in `dir` for a `.saga` file.
fn new_db(store: Store, dir: &TempDir) -> DbGeneric {
    match store {
        Store::Memory => DbGeneric::new(),
        Store::Saga => {
            let path = dir.0.join("tree.saga");
            let _ = std::fs::remove_file(&path);
            DbGeneric::with_storage(Box::new(SqliteStorage::create(&path).expect("create")))
        }
    }
}

/// The database to compare: a `.saga` file is closed and opened again.
fn reopen(mut db: DbGeneric, store: Store, dir: &TempDir) -> DbGeneric {
    match store {
        Store::Memory => db,
        Store::Saga => {
            db.close().expect("close");
            let path = dir.0.join("tree.saga");
            DbGeneric::with_storage(Box::new(SqliteStorage::open(&path, false).expect("open")))
        }
    }
}

/// The first difference between two JSON values, as a path.
fn diff(path: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for (k, v) in x {
                match y.get(k) {
                    Some(w) => {
                        if let Some(d) = diff(&format!("{path}.{k}"), v, w) {
                            return Some(d);
                        }
                    }
                    None => return Some(format!("{path}.{k}: missing in Gramps")),
                }
            }
            y.keys()
                .find(|k| !x.contains_key(*k))
                .map(|k| format!("{path}.{k}: missing in Saga"))
        }
        (Value::Array(x), Value::Array(y)) => {
            for (i, (v, w)) in x.iter().zip(y).enumerate() {
                if let Some(d) = diff(&format!("{path}[{i}]"), v, w) {
                    return Some(d);
                }
            }
            (x.len() != y.len()).then(|| format!("{path}: {} items != {}", x.len(), y.len()))
        }
        // Python's `bool` is an `int`: the GeneWeb importer gives a date's slash flags as `0`, which equals `False`.
        (Value::Bool(x), Value::Number(n)) | (Value::Number(n), Value::Bool(x))
            if n.as_i64() == Some(i64::from(*x)) =>
        {
            None
        }
        _ => (a != b).then(|| format!("{path}: {a} != {b}")),
    }
}

/// The database exported to GEDCOM, its path replaced by `$OUT` as the fixture does.
fn export_text(db: &DbGeneric, name: &str) -> String {
    // Two tests of this program export the same name at the same time, each in its thread.
    let dir = std::env::temp_dir().canonicalize().expect("temp dir");
    let dir = dir.join(format!(
        "saga-gedcom-{}-{:?}-{name}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let target = dir.join("export.ged");
    let target_str = saga_model::path::text(&target);
    let outcome = export_data_with(db, &target_str, GedcomOptions::gramps());
    assert!(outcome.ok, "{name}: export failed: {:?}", outcome.errors);
    let text = std::fs::read_to_string(&target).expect("export");
    let _ = std::fs::remove_dir_all(&dir);
    let media = format!(
        "{}/",
        saga_db::file::media_path(db, None, &saga_db::file::FileEnv::from_process())
            .expect("media path")
    );
    text.replace(&target_str, "$OUT").replace(&media, "$MEDIA/")
}

/// The first line where two texts differ.
fn first_line_diff(got: &str, want: &str) -> Option<String> {
    let (g, w): (Vec<_>, Vec<_>) = (got.lines().collect(), want.lines().collect());
    for (i, (a, b)) in g.iter().zip(&w).enumerate() {
        if a != b {
            return Some(format!("line {}: {a:?} != {b:?}", i + 1));
        }
    }
    (g.len() != w.len()).then(|| format!("{} lines != {}", g.len(), w.len()))
}

#[test]
fn gedcom_imports_match_gramps() {
    check_gedcom(Store::Memory);
}

/// The storage oracle: each GEDCOM file imported into a `.saga` file, closed and opened again, gives Gramps' database and export.
#[test]
fn gedcom_imports_saved_match_gramps() {
    check_gedcom(Store::Saga);
}

fn check_gedcom(store: Store) {
    let dir = TempDir::new("ged");
    let root = root();
    let mut failures = Vec::new();
    for (name, case) in fixtures() {
        let file = case["file"].as_str().expect("file").replace("$ROOT", &root);
        if !file.ends_with(".ged") {
            continue;
        }
        id::set_det_id(true);
        clock::set_fixed(Some(FIXED_TIME));
        let mut db = new_db(store, &dir);
        let outcome = import_data_with(&mut db, &file, GedcomOptions::gramps());
        let db = reopen(db, store, &dir);
        let result = outcome.info.as_ref().map(|i| {
            Value::Object(
                i.info
                    .iter()
                    .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                    .collect(),
            )
        });
        if result.as_ref() != Some(&case["result"]).filter(|v| !v.is_null()) {
            failures.push(format!("{name}: result {result:?} != {}", case["result"]));
        }
        let report = &case["report"];
        if let Some(r) = &outcome.report {
            if r.message != report["message"] {
                failures.push(format!(
                    "{name}: message {:?} != {}",
                    r.message, report["message"]
                ));
            }
            let errors = r.errors.replace(&root, "$ROOT");
            if errors != report["errors"].as_str().unwrap_or("") {
                failures.push(format!(
                    "{name}: errors\n{errors}\n!=\n{}",
                    report["errors"].as_str().unwrap_or("")
                ));
            }
        }
        let got: Value = serde_json::from_str(
            &serde_json::to_string(&dump(&db))
                .expect("dump")
                .replace(&root, "$ROOT"),
        )
        .expect("dump");
        // To look at a difference: `SAGA_DUMP_DIR=/some/dir cargo test`.
        if let Ok(dir) = std::env::var("SAGA_DUMP_DIR") {
            let text = serde_json::to_string_pretty(&got).expect("dump");
            std::fs::write(PathBuf::from(dir).join(&name), text).expect("write dump");
        }
        if let Some(d) = diff("dump", &got, &case["dump"]) {
            failures.push(format!("{name}: {d}"));
        }
        let export = export_text(&db, &name).replace(&root, "$ROOT");
        if let Some(d) = first_line_diff(&export, case["export"].as_str().expect("export")) {
            failures.push(format!("{name}: export {d}"));
        }
    }
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The answers for GeneWeb are Saga's own since it reads what Gramps lost or misread (docs/specs/import-geneweb.md): the numbers of people of one name are not in their names, the deaths without a date are kept, and the file in Latin-1 is read. `SAGA_DUMP_DIR` writes them again.
#[test]
fn geneweb_imports_match_the_recorded_answers() {
    check_geneweb(Store::Memory);
}

/// The storage oracle for GeneWeb, through a `.saga` file closed and opened again.
#[test]
fn geneweb_imports_saved_match_the_recorded_answers() {
    check_geneweb(Store::Saga);
}

fn check_geneweb(store: Store) {
    let dir = TempDir::new("gw");
    let root = root();
    let mut failures = Vec::new();
    let mut count = 0;
    for (name, case) in fixtures() {
        let file = case["file"].as_str().expect("file").replace("$ROOT", &root);
        if !file.ends_with(".gw") {
            continue;
        }
        count += 1;
        id::set_det_id(true);
        clock::set_fixed(Some(FIXED_TIME));
        let mut db = new_db(store, &dir);
        let outcome = saga_gedcom::importgeneweb::import_data(&mut db, &file);
        let db = reopen(db, store, &dir);
        if outcome.exception.as_deref() != case["exception"].as_str() {
            failures.push(format!(
                "{name}: exception {:?} != {}",
                outcome.exception, case["exception"]
            ));
        }
        let result = outcome.info.as_ref().map(|i| {
            Value::Object(
                i.info
                    .iter()
                    .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                    .collect(),
            )
        });
        if result.as_ref() != Some(&case["result"]).filter(|v| !v.is_null()) {
            failures.push(format!("{name}: result {result:?} != {}", case["result"]));
        }
        let got: Value = serde_json::from_str(
            &serde_json::to_string(&dump(&db))
                .expect("dump")
                .replace(&root, "$ROOT"),
        )
        .expect("dump");
        if let Some(d) = diff("dump", &got, &case["dump"]) {
            failures.push(format!("{name}: {d}"));
        }
        let export = export_text(&db, &name).replace(&root, "$ROOT");
        if let Ok(dir) = std::env::var("SAGA_DUMP_DIR") {
            let mut case = case.clone();
            case["result"] = result.unwrap_or_default();
            case["exception"] = outcome.exception.into();
            case["dump"] = got.clone();
            case["export"] = export.clone().into();
            let text = serde_json::to_string(&case).expect("case");
            std::fs::write(PathBuf::from(dir).join(&name), text).expect("write case");
        }
        if let Some(d) = first_line_diff(&export, case["export"].as_str().expect("export")) {
            failures.push(format!("{name}: export {d}"));
        }
    }
    assert!(count > 0, "no GeneWeb fixture");
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
