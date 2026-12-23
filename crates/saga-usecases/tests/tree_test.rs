//! Opening and creating a tree (`saga_usecases::tree`), as the command line and the window both do.

use std::path::{Path, PathBuf};

use saga_db::dbconst::ObjKey;
use saga_db::recentfiles::{self, RecentFiles};
use saga_db::utils::{clear_lock_file, create_database, lock_path, write_lock_file};
use saga_usecases::tree::{self, OpenError};

/// A directory removed when dropped, which holds the recent list of the test: the user's is never touched.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!("saga-usecases-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        recentfiles::set_path_override(Some(path.join("recent-files.json")));
        TempDir(path)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn recent() -> Vec<(String, String)> {
    RecentFiles::new()
        .gramps_recent_files
        .into_iter()
        .map(|item| (item.name, item.path))
        .collect()
}

#[test]
fn the_file_of_a_new_tree_keeps_the_name_typed() {
    for (name, file) in [
        ("family", "family.saga"),
        ("family.v2", "family.v2.saga"),
        ("family.ged", "family.ged.saga"),
        ("family.saga", "family.saga"),
        ("family.SAGA", "family.SAGA"),
        ("a.b/family", "a.b/family.saga"),
    ] {
        assert_eq!(tree::saga_path(Path::new(name)), Path::new(file));
    }
}

/// A new tree is closed and in no list until it is opened; an existing file is refused and left as it is.
#[test]
fn create_then_open() {
    let dir = TempDir::new("create");
    let (path, title) = tree::create(&dir.file("family.v2")).unwrap();
    assert_eq!(path, dir.file("family.v2.saga"));
    assert_eq!(title, "family.v2");
    assert!(!lock_path(&path).exists());
    assert!(recent().is_empty());
    let before = std::fs::read(&path).unwrap();
    assert_eq!(
        tree::create(&dir.file("family.v2")).unwrap_err(),
        OpenError::Exists(path.clone())
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);

    let mut opened = tree::open(&path, false).unwrap();
    assert_eq!(opened.title, "family.v2");
    assert!(!opened.readonly);
    assert!(lock_path(&path).is_file());
    assert_eq!(
        recent(),
        [("family.v2".to_owned(), path.to_string_lossy().into_owned())]
    );
    opened.db.close().unwrap();
}

/// A missing or locked tree is refused, by [`tree::read`] too; only [`tree::open`] breaks a lock, when it is asked to.
#[test]
fn missing_and_locked_trees() {
    let dir = TempDir::new("locked");
    let missing = dir.file("missing.saga");
    for force_unlock in [false, true] {
        let refused = OpenError::Missing(missing.clone());
        assert_eq!(tree::open(&missing, force_unlock).unwrap_err(), refused);
        assert_eq!(tree::read(&missing, force_unlock).err(), Some(refused));
    }
    let (path, _) = tree::create(&dir.file("locked")).unwrap();
    write_lock_file(&path).unwrap();
    let refused = OpenError::Locked(path.clone());
    assert_eq!(tree::open(&path, false).unwrap_err(), refused);
    assert_eq!(tree::read(&path, false).err(), Some(refused));
    assert!(tree::read(&path, true).is_ok());
    assert!(lock_path(&path).is_file(), "reading breaks no lock");
    assert!(recent().is_empty());
    tree::open(&path, true).unwrap().db.close().unwrap();
    assert!(!lock_path(&path).exists());
    clear_lock_file(&path);
}

/// The preferences give an opened tree its ID formats and, when it is empty, its owner. A read-only tree has them while it is open, and its file is not written to.
#[test]
fn the_preferences_and_a_read_only_tree() {
    let dir = TempDir::new("readonly");
    {
        let mut config = saga_calc::config::config();
        config.set("researcher.researcher-name", "Ann").unwrap();
        config.set("preferences.iprefix", "P%05d").unwrap();
    }
    let path = dir.file("empty.saga");
    create_database(&path, "Empty").unwrap().close().unwrap();
    let before = std::fs::read(&path).unwrap();
    let writable = std::fs::metadata(&path).unwrap().permissions();
    let mut readonly = writable.clone();
    readonly.set_readonly(true);
    std::fs::set_permissions(&path, readonly).unwrap();

    let mut opened = tree::open(&path, false).unwrap();
    assert!(opened.readonly);
    assert_eq!(opened.db.id_prefix(ObjKey::Person), "P%05d");
    assert_eq!(opened.db.get_researcher().get_name(), "Ann");
    assert!(!lock_path(&path).exists());
    opened.db.close().unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before);

    std::fs::set_permissions(&path, writable).unwrap();
    tree::open(&path, false).unwrap().db.close().unwrap();
    let db = tree::read(&path, false).unwrap();
    assert_eq!(db.get_researcher().get_name(), "Ann");
}
