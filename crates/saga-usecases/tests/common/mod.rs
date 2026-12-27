//! What the tests of the use cases share: a temporary directory, and Gramps' example in memory.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use saga_db::DbGeneric;
use saga_xml::importxml::{ImportOptions, import_data};

/// A directory removed when dropped, which holds the recent list of the test: the user's is never touched.
pub(crate) struct TempDir(pub PathBuf);

impl TempDir {
    pub(crate) fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "saga-usecases-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        saga_db::recentfiles::set_path_override(Some(path.join("recent-files.json")));
        TempDir(path)
    }

    pub(crate) fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `import_as_dict(EXAMPLE, User())`: Gramps' `data/tests/example.gramps` (2,128 people) in a database in memory, as Gramps' tests and the fixtures of `port/tools/oracle/` load it.
pub(crate) fn example_db() -> DbGeneric {
    let example =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/example.gramps");
    let mut db = DbGeneric::new();
    import_data(
        &mut db,
        &example.to_string_lossy(),
        &ImportOptions::default(),
    )
    .expect("import example.gramps");
    db
}

/// Gramps' `example.gramps` (2,157 people), imported into a closed `.saga` file at `path`.
pub(crate) fn example_saga(path: &Path) -> PathBuf {
    let example =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/example/gramps/example.gramps");
    let mut db = DbGeneric::create(path, "Example").unwrap();
    import_data(
        &mut db,
        &example.to_string_lossy(),
        &ImportOptions::default(),
    )
    .expect("import example.gramps");
    db.close().unwrap();
    path.to_owned()
}

/// A fixture of `crates/saga-usecases/tests/data/`.
pub(crate) fn fixture(name: &str) -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}
