//! Port of gramps/gen/db/utils.py, for `.saga` files
//!
//! A Gramps family tree is a directory, holding the database, a `name.txt` with its title, a `database.txt` with its backend and, while it is open for writing, a `lock` file. A Saga family tree is one `.saga` file (`port/notes.md`, M5): its title is in its metadata, its backend is always SQLite, and its lock is a file beside it, `family.saga.lock`, holding `user@host` as Gramps' lock does. `make_database` and `open_database` become [`create_database`] and [`open_database`], on a path rather than a backend name or a tree title; `lookup_family_tree` and `get_dbid_from_path` have no counterpart (the recent files of `crate::recentfiles` give the titles, and there is one backend). `import_as_dict`, `import_from_filename` and `find_surname_name` wait for their callers.

use std::path::{Path, PathBuf};

use crate::generic::{DbError, DbGeneric};

/// The extension of a Saga family tree.
pub const SAGA_EXTENSION: &str = "saga";

/// `DBLOCKFN`, as a suffix: the lock of `family.saga` is `family.saga.lock`.
pub const LOCK_SUFFIX: &str = ".lock";

/// The lock file of a tree: the tree's path with [`LOCK_SUFFIX`].
pub fn lock_path(tree: &Path) -> PathBuf {
    let mut name = tree.as_os_str().to_owned();
    name.push(LOCK_SUFFIX);
    PathBuf::from(name)
}

/// `clear_lock_file`: remove the tree's lock, if any.
pub fn clear_lock_file(tree: &Path) {
    let _ = std::fs::remove_file(lock_path(tree));
}

/// `write_lock_file`: write `user@host` in the tree's lock.
pub fn write_lock_file(tree: &Path) -> std::io::Result<()> {
    std::fs::write(lock_path(tree), lock_owner())
}

/// What `write_lock_file` writes: `user@host`, or `user` when the host is unknown. The user is `$USER` (Gramps tries `os.getlogin()` first, which needs the C library), else `noUSER`; the host is `$HOSTNAME`, else `/etc/hostname`, else what `uname -n` prints (Gramps reads `os.uname()`).
pub fn lock_owner() -> String {
    let user = std::env::var("USER")
        .ok()
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| "noUSER".to_owned());
    match host_name() {
        Some(host) => format!("{user}@{host}"),
        None => user,
    }
}

fn host_name() -> Option<String> {
    let clean = |s: String| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
    if let Some(host) = std::env::var("HOSTNAME").ok().and_then(clean) {
        return Some(host);
    }
    if let Some(host) = std::fs::read_to_string("/etc/hostname")
        .ok()
        .and_then(clean)
    {
        return Some(host);
    }
    std::process::Command::new("uname")
        .arg("-n")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(clean)
}

/// `make_database` then `load` of a new tree: create the `.saga` file, titled `title`, and open it for writing. Refuses an existing file.
pub fn create_database(path: &Path, title: &str) -> Result<DbGeneric, DbError> {
    DbGeneric::create(path, title)
}

/// `open_database`: open the tree at `path` unless it is locked; with `force_unlock`, a locked tree too. `Ok(None)` for a locked tree, as Gramps returns `None`.
pub fn open_database(path: &Path, force_unlock: bool) -> Result<Option<DbGeneric>, DbError> {
    if lock_path(path).exists() && !force_unlock {
        return Ok(None);
    }
    DbGeneric::load(path, false).map(Some)
}
