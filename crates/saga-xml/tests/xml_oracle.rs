//! Replays `port/tools/oracle/xml_fixture.py`: Gramps' XML import and export of the example and test files of `upstream/`, compared with Saga's.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use saga_db::file::FileEnv;
use saga_db::generic::DbGeneric;
use saga_db::sqlite::SqliteStorage;
use saga_db::{clock, dump::dump, id};
use saga_xml::exportxml::{ExportError, GrampsXmlWriter, VERSION, export_data};
use saga_xml::importxml::{ImportOptions, import_bytes};
use serde_json::Value;

/// `saga_cli.FIXED_TIME`.
const FIXED_TIME: f64 = 1775692800.0;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn gunzip(path: &Path) -> Vec<u8> {
    let mut out = Vec::new();
    GzDecoder::new(std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
        .read_to_end(&mut out)
        .unwrap();
    out
}

/// The source file of a fixture name, as `xml_fixture.name_of` makes it.
fn source(name: &str) -> PathBuf {
    match name.strip_prefix("tests-") {
        Some(stem) => root()
            .join("upstream/data/tests")
            .join(format!("{stem}.gramps")),
        None => root()
            .join("upstream/example/gramps")
            .join(format!("{name}.gramps")),
    }
}

/// The environment of the oracle: a home without pictures, `SAGA_RESOURCES` at `upstream/`.
fn options() -> ImportOptions {
    let home = "/nonexistent-saga-home".to_owned();
    let mut vars = BTreeMap::new();
    vars.insert(
        "SAGA_RESOURCES".to_owned(),
        root().join("upstream").to_string_lossy().into_owned(),
    );
    vars.insert("SAGAHOME".to_owned(), home.clone());
    vars.insert("USER_HOME".to_owned(), home.clone());
    vars.insert("USER_DATA".to_owned(), home.clone());
    ImportOptions {
        env: FileEnv {
            former_data: None,
            user_home: home.clone(),
            user_pictures: home,
            vars,
        },
        save_path: None,
    }
}

/// Import a fixture's source file as the oracle did: new database, handles from 1, fixed clock.
fn import(name: &str) -> (DbGeneric, String) {
    import_into(name, DbGeneric::new())
}

/// [`import`] into the database given.
fn import_into(name: &str, mut db: DbGeneric) -> (DbGeneric, String) {
    id::set_det_id(true);
    clock::set_fixed(Some(FIXED_TIME));
    let path = source(name);
    let data = std::fs::read(&path).unwrap();
    let result = match import_bytes(
        &mut db,
        &path.to_string_lossy(),
        &data,
        FIXED_TIME,
        &options(),
    ) {
        Ok(_) => "ok".to_owned(),
        Err(err) => format!("{err:?}"),
    };
    (db, result)
}

/// The first difference between two JSON values, as a path and both sides.
fn first_diff(path: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for (k, v) in x {
                match y.get(k) {
                    Some(w) => {
                        if let Some(d) = first_diff(&format!("{path}/{k}"), v, w) {
                            return Some(d);
                        }
                    }
                    None => return Some(format!("{path}/{k}: only in Saga")),
                }
            }
            y.keys()
                .find(|k| !x.contains_key(*k))
                .map(|k| format!("{path}/{k}: only in Gramps"))
        }
        (Value::Array(x), Value::Array(y)) => {
            for (i, (v, w)) in x.iter().zip(y).enumerate() {
                if let Some(d) = first_diff(&format!("{path}/{i}"), v, w) {
                    return Some(d);
                }
            }
            (x.len() != y.len())
                .then(|| format!("{path}: {} items in Saga, {} in Gramps", x.len(), y.len()))
        }
        _ => (a != b).then(|| format!("{path}: Saga {a}, Gramps {b}")),
    }
}

/// What Gramps read, with the name Saga gives the ID (`port/notes.md`, M9).
fn recorded(path: &Path) -> Value {
    let text = String::from_utf8(gunzip(path)).expect("UTF-8");
    serde_json::from_str(&text.replace("\"gramps_id\"", "\"saga_id\"")).expect("JSON")
}

fn check_import(name: &str) -> Result<(), String> {
    let oracle = recorded(&root().join(format!("crates/saga-xml/tests/data/{name}.json.gz")));
    let (db, result) = import(name);
    if oracle["result"] != "ok" || result != "ok" {
        return Err(format!(
            "{name}: Saga {result}, Gramps {}",
            oracle["result"]
        ));
    }
    match first_diff("", &dump(&db), &oracle["dump"]) {
        Some(d) => Err(format!("{name}: {d}")),
        None => Ok(()),
    }
}

fn fixture_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root().join("crates/saga-xml/tests/data"))
        .unwrap()
        .filter_map(|e| {
            e.ok()?
                .file_name()
                .to_str()?
                .strip_suffix(".json.gz")
                .map(str::to_owned)
        })
        .collect();
    names.sort();
    names
}

#[test]
fn import_example_matches_gramps() {
    check_import("example").unwrap();
}

#[test]
fn import_data_matches_gramps() {
    check_import("data").unwrap();
}

#[test]
fn import_test_files_match_gramps() {
    let failures: Vec<String> = fixture_names()
        .iter()
        .filter(|n| n.starts_with("tests-"))
        .filter_map(|n| check_import(n).err())
        .collect();
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The first line where two documents differ.
fn first_line_diff(saga: &str, gramps: &str) -> Option<String> {
    let (a, b): (Vec<&str>, Vec<&str>) = (saga.lines().collect(), gramps.lines().collect());
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or("<end>"),
            b.get(i).copied().unwrap_or("<end>"),
        );
        if x != y {
            return Some(format!("line {}:\n  Saga   {x}\n  Gramps {y}", i + 1));
        }
    }
    (saga != gramps).then(|| "line ends differ".to_owned())
}

fn check_export(name: &str) -> Result<(), String> {
    let oracle = String::from_utf8(gunzip(
        &root().join(format!("crates/saga-xml/tests/data/{name}.gramps.gz")),
    ))
    .unwrap();
    let (db, result) = import(name);
    if result != "ok" {
        return Err(format!("{name}: {result}"));
    }
    let xml = GrampsXmlWriter::new(&db, 0, false, VERSION)
        .write_xml_data()
        .map_err(|e| format!("{name}: {e:?}"))?;
    match first_line_diff(&xml, &oracle) {
        Some(d) => Err(format!("{name}: {d}")),
        None => Ok(()),
    }
}

#[test]
fn export_example_matches_gramps() {
    check_export("example").unwrap();
}

#[test]
fn export_data_matches_gramps() {
    check_export("data").unwrap();
}

#[test]
fn export_test_files_match_gramps() {
    let failures: Vec<String> = fixture_names()
        .iter()
        .filter(|n| n.starts_with("tests-"))
        .filter_map(|n| check_export(n).err())
        .collect();
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// `export_data` writes the document to a file, compressed or not, and backs up the file it replaces.
#[test]
fn export_data_writes_files() {
    let (db, _) = import("data");
    let expected = GrampsXmlWriter::new(&db, 0, false, VERSION)
        .write_xml_data()
        .unwrap();
    let dir = std::env::temp_dir().join(format!("saga-xml-export-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plain = dir.join("plain.gramps");
    let packed = dir.join("packed.gramps");
    export_data(&db, &plain.to_string_lossy(), false).unwrap();
    export_data(&db, &packed.to_string_lossy(), true).unwrap();
    assert_eq!(std::fs::read_to_string(&plain).unwrap(), expected);
    assert_eq!(String::from_utf8(gunzip(&packed)).unwrap(), expected);
    std::fs::write(&plain, "old").unwrap();
    export_data(&db, &plain.to_string_lossy(), false).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("plain.gramps.bak")).unwrap(),
        "old"
    );
    let missing = dir.join("missing/out.gramps");
    assert!(matches!(
        export_data(&db, &missing.to_string_lossy(), false),
        Err(ExportError::Write(..))
    ));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The storage oracle (M5): every fixture imported into a `.saga` file, closed and opened again, gives Gramps' database dump and Gramps' export.
#[test]
fn saved_trees_match_gramps() {
    let dir = std::env::temp_dir().join(format!(
        "saga-xml-saved-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    for name in fixture_names() {
        let path = dir.join(format!("{name}.saga"));
        let db = DbGeneric::with_storage(Box::new(SqliteStorage::create(&path).unwrap()));
        let (mut db, result) = import_into(&name, db);
        db.close().unwrap();
        let db = DbGeneric::with_storage(Box::new(SqliteStorage::open(&path, false).unwrap()));
        let oracle = recorded(&root().join(format!("crates/saga-xml/tests/data/{name}.json.gz")));
        if oracle["result"] != "ok" || result != "ok" {
            failures.push(format!(
                "{name}: Saga {result}, Gramps {}",
                oracle["result"]
            ));
            continue;
        }
        if let Some(d) = first_diff("", &dump(&db), &oracle["dump"]) {
            failures.push(format!("{name}: {d}"));
        }
        let export = String::from_utf8(gunzip(
            &root().join(format!("crates/saga-xml/tests/data/{name}.gramps.gz")),
        ))
        .unwrap();
        match GrampsXmlWriter::new(&db, 0, false, VERSION).write_xml_data() {
            Ok(xml) => {
                if let Some(d) = first_line_diff(&xml, &export) {
                    failures.push(format!("{name}: export {d}"));
                }
            }
            Err(e) => failures.push(format!("{name}: export {e:?}")),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
