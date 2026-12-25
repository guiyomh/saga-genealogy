//! The preferences of an earlier Saga, taken by a new version. A Saga addition (`port/notes.md`, M9).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use saga_calc::config::{UserDirs, configman};

fn home(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("saga-former-version-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn dirs(home: &Path) -> UserDirs {
    UserDirs::from_vars(&BTreeMap::from([(
        "SAGAHOME".to_owned(),
        home.to_string_lossy().into_owned(),
    )]))
}

/// Saga 0.0, whose directory is `saga00`, had an autoload preference and custom filters.
fn earlier_saga(dirs: &UserDirs) -> PathBuf {
    let former = Path::new(&dirs.version_dir).with_file_name("saga00");
    std::fs::create_dir_all(&former).unwrap();
    std::fs::write(former.join("saga.ini"), "[behavior]\nautoload=True\n").unwrap();
    std::fs::write(former.join("custom_filters.xml"), "<filters/>").unwrap();
    former
}

#[test]
fn a_new_version_takes_the_files_of_the_earlier_one() {
    let home = home("new");
    let dirs = dirs(&home);
    let former = earlier_saga(&dirs);
    let cm = configman(&dirs);
    assert!(cm.get("behavior.autoload").unwrap().truth());
    assert_eq!(
        std::fs::read_to_string(&dirs.custom_filters).unwrap(),
        "<filters/>"
    );
    assert!(former.join("saga.ini").exists());
}

#[test]
fn a_version_that_has_its_files_keeps_them() {
    let home = home("own");
    let dirs = dirs(&home);
    earlier_saga(&dirs);
    std::fs::create_dir_all(&dirs.version_dir).unwrap();
    let cm = configman(&dirs);
    assert!(!Path::new(&dirs.inifile).exists());
    assert!(!Path::new(&dirs.custom_filters).exists());
    drop(cm);
}
