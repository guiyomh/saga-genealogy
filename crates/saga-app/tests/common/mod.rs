//! What the tests of `saga-app` share: a temporary directory, a recent list of its own, and `example.gramps` as a `.saga` file.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use saga_db::DbGeneric;
use saga_xml::importxml::{ImportOptions, import_data};

/// A directory removed when dropped. The recent list of the process is moved into it, so the tests never touch the user's.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "saga-app-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        saga_db::recentfiles::set_path_override(Some(path.join("recent-files.json")));
        TempDir(path)
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Gramps' `example.gramps` (2,157 people), imported into a closed `.saga` file at `path`.
pub fn example_saga(path: &Path) -> PathBuf {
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
