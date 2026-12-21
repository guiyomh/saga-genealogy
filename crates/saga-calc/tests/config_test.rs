//! Port of gramps/gen/test/config_test.py.
//!
//! The `.ini` files go to a fresh temporary directory where Gramps writes `./temp.ini` and `./test2.ini`. The four `save` calls with comments that are not a list of strings, which raise `AttributeError` in Gramps, cannot be written in Rust: `save` takes a list of strings.

// Gramps' test registers 3.1415, a plain number, not an approximation of pi.
#![allow(clippy::approx_constant)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use saga_calc::configmanager::{ConfigError, ConfigManager};
use saga_calc::pyvalue::PyValue;

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("saga-config-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn get(cm: &ConfigManager, key: &str) -> PyValue {
    cm.get(key).unwrap()
}

fn eq(value: PyValue, want: impl Into<PyValue>) -> bool {
    value.py_eq(&want.into())
}

#[test]
fn test_all() {
    let dir = temp_dir();
    let temp_ini = dir.join("temp.ini").to_string_lossy().into_owned();
    let test2_ini = dir.join("test2.ini").to_string_lossy().into_owned();
    let mut cm = ConfigManager::new(&temp_ini, None);
    cm.register("section.setting1", 1i64).unwrap();
    cm.register("section.setting2", 3.1415).unwrap();
    cm.register("section.setting3", "String").unwrap();
    cm.register("section.setting4", false).unwrap();

    assert!(eq(get(&cm, "section.setting1"), 1i64));
    assert!(eq(get(&cm, "section.setting2"), 3.1415));
    assert!(eq(get(&cm, "section.setting3"), "String"));
    assert!(!get(&cm, "section.setting4").truth());

    cm.set("section.setting1", 2i64).unwrap();
    cm.set("section.setting2", 8.6).unwrap();
    cm.set("section.setting3", "Another String").unwrap();
    cm.set("section.setting4", true).unwrap();

    assert!(eq(get(&cm, "section.setting1"), 2i64));
    assert!(eq(get(&cm, "section.setting2"), 8.6));
    assert!(eq(get(&cm, "section.setting3"), "Another String"));
    assert!(get(&cm, "section.setting4").truth());

    assert!(matches!(
        cm.set("section.setting3", 6i64),
        Err(ConfigError::Attribute(_))
    ));
    assert!(matches!(
        cm.set("section.setting4", 1i64),
        Err(ConfigError::Attribute(_))
    ));

    assert!(eq(get(&cm, "section.setting1"), 2i64));
    assert!(eq(get(&cm, "section.setting2"), 8.6));
    assert!(eq(get(&cm, "section.setting3"), "Another String"));
    assert!(get(&cm, "section.setting4").truth());

    // Try to set one that doesn't exist:
    assert!(matches!(
        cm.set("section.setting5", 1i64),
        Err(ConfigError::Attribute(_))
    ));

    cm.save(None, None).unwrap();

    cm.reset(None).unwrap(); // to defaults

    assert!(eq(get(&cm, "section.setting1"), 1i64));
    assert!(eq(get(&cm, "section.setting2"), 3.1415));
    assert!(eq(get(&cm, "section.setting3"), "String"));
    assert!(!get(&cm, "section.setting4").truth());

    // `self.CM._x`, which the callback sets to its third argument.
    let x: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let callback = {
        let x = x.clone();
        Arc::new(move |_: &ConfigManager, value: &str| {
            *x.lock().unwrap() = Some(value.to_owned());
        })
    };
    let x_value = || x.lock().unwrap().clone();

    let cbid = cm.connect("section.setting1", callback.clone()).unwrap();
    assert_eq!(x_value(), None);

    cm.set("section.setting1", 1024i64).unwrap();
    assert_eq!(x_value().as_deref(), Some("1024"));

    cm.disconnect(cbid);

    cm.set("section.setting1", -1i64).unwrap();
    assert_eq!(x_value().as_deref(), Some("1024"));

    cm.reset(Some("section.setting1")).unwrap();
    assert!(eq(get(&cm, "section.setting1"), 1i64));

    // No callback:
    *x.lock().unwrap() = None;
    cm.set("section.setting1", 200i64).unwrap();
    assert_eq!(x_value(), None);
    // Now, set one:
    cm.connect("section.setting1", callback).unwrap();
    // Now, call it:
    cm.emit("section.setting1").unwrap();
    assert_eq!(x_value().as_deref(), Some("200"));

    cm.set("section.setting1", 2i64).unwrap();
    cm.set("section.setting2", 8.6).unwrap();
    cm.set("section.setting3", "Another String").unwrap();
    cm.set("section.setting4", true).unwrap();

    cm.register("section2.windows-file", r"c:\drive\path\o'malley\file.pdf")
        .unwrap();
    cm.register(
        "section2.list",
        PyValue::List((1..=4).map(PyValue::Int).collect()),
    )
    .unwrap();
    let dict = PyValue::Dict(vec![
        (PyValue::from("a"), PyValue::from("apple")),
        (PyValue::from("b"), PyValue::from("banana")),
    ]);
    cm.register("section2.dict", dict.clone()).unwrap();
    cm.register("section2.unicode", "Raötröme").unwrap();

    cm.save(Some(&test2_ini), None).unwrap();
    cm.reset(None).unwrap();

    assert!(eq(get(&cm, "section.setting1"), 1i64));
    assert!(eq(get(&cm, "section.setting2"), 3.1415));
    assert!(eq(get(&cm, "section.setting3"), "String"));
    assert!(!get(&cm, "section.setting4").truth());

    cm.load(Some(&test2_ini), false).unwrap();

    assert!(eq(get(&cm, "section.setting1"), 2i64));
    assert!(eq(get(&cm, "section.setting2"), 8.6));
    assert!(eq(get(&cm, "section.setting3"), "Another String"));
    assert!(get(&cm, "section.setting4").truth());

    assert!(eq(
        get(&cm, "section2.windows-file"),
        r"c:\drive\path\o'malley\file.pdf"
    ));
    assert!(eq(
        get(&cm, "section2.list"),
        PyValue::List((1..=4).map(PyValue::Int).collect())
    ));
    assert!(eq(get(&cm, "section2.dict"), dict));
    assert!(eq(get(&cm, "section2.unicode"), "Raötröme"));

    cm.save(Some(&test2_ini), Some(&["test comment1"])).unwrap();
    cm.load(Some(&test2_ini), false).unwrap();
    assert!(eq(get(&cm, "section.setting3"), "Another String"));

    cm.save(Some(&test2_ini), Some(&["test comment1", "test comment2"]))
        .unwrap();
    cm.load(Some(&test2_ini), false).unwrap();
    assert!(eq(get(&cm, "section.setting3"), "Another String"));

    let _ = std::fs::remove_dir_all(&dir);
}
