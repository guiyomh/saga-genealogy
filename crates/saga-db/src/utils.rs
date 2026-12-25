//! Port of gramps/gen/db/utils.py, for `.saga` files
//!
//! A Gramps family tree is a directory, holding the database, a `name.txt` with its title, a `database.txt` with its backend and, while it is open for writing, a `lock` file. A Saga family tree is one `.saga` file (`port/notes.md`, M5): its title is in its metadata, its backend is always SQLite, and its lock is a file beside it, `family.sagalock`, holding `user@host` as Gramps' lock does. `make_database` and `open_database` become [`create_database`] and [`open_database`], on a path rather than a backend name or a tree title; `lookup_family_tree` and `get_dbid_from_path` have no counterpart (the recent files of `crate::recentfiles` give the titles, and there is one backend). `import_as_dict` and `import_from_filename` take the importers by extension, which `saga-db` cannot see (they are in `saga-xml` and `saga-gedcom`), and `import_as_dict` the ID prefixes, which Gramps reads from the preferences (`saga-calc`).

use std::path::{Path, PathBuf};

use crate::generic::{DbError, DbGeneric};

/// The extension of a Saga family tree.
pub const SAGA_EXTENSION: &str = "saga";

/// `DBLOCKFN`, as a suffix: the lock of `family.saga` is `family.sagalock`. An extension of its own, for which the systems can show an icon (`packaging/`).
pub const LOCK_SUFFIX: &str = "lock";

/// The suffix of the lock until 2026-12-24: `family.saga.lock`. Such a lock, left or held by an earlier Saga, still locks the tree.
const FORMER_LOCK_SUFFIX: &str = ".lock";

fn with_suffix(tree: &Path, suffix: &str) -> PathBuf {
    let mut name = tree.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// The lock file of a tree: the tree's path with [`LOCK_SUFFIX`], or the one an earlier Saga wrote, when it is there.
pub fn lock_path(tree: &Path) -> PathBuf {
    let former = with_suffix(tree, FORMER_LOCK_SUFFIX);
    if former.is_file() {
        former
    } else {
        with_suffix(tree, LOCK_SUFFIX)
    }
}

/// `clear_lock_file`: remove the tree's lock, if any.
pub fn clear_lock_file(tree: &Path) {
    for suffix in [LOCK_SUFFIX, FORMER_LOCK_SUFFIX] {
        let _ = std::fs::remove_file(with_suffix(tree, suffix));
    }
}

/// `write_lock_file`: write `user@host` in the tree's lock.
pub fn write_lock_file(tree: &Path) -> std::io::Result<()> {
    clear_lock_file(tree);
    std::fs::write(with_suffix(tree, LOCK_SUFFIX), lock_owner())
}

/// What `write_lock_file` writes: `user@host`, or `user` when the host is unknown. The user is `$USER`, or `%USERNAME%` on Windows (Gramps tries `os.getlogin()` first, which needs the C library), else `noUSER`; the host is `$HOSTNAME`, or `%COMPUTERNAME%` on Windows, else `/etc/hostname`, else what `uname -n` prints (Gramps reads `os.uname()`).
pub fn lock_owner() -> String {
    let user = ["USER", "USERNAME"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|u| !u.is_empty()))
        .unwrap_or_else(|| "noUSER".to_owned());
    match host_name() {
        Some(host) => format!("{user}@{host}"),
        None => user,
    }
}

fn host_name() -> Option<String> {
    let clean = |s: String| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
    for name in ["HOSTNAME", "COMPUTERNAME"] {
        if let Some(host) = std::env::var(name).ok().and_then(clean) {
            return Some(host);
        }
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

/// An importer, as `import_from_filename` finds it among the registered import plugins: the extension it reads, and its import function, which returns `false` when Gramps' returns `None` (no result).
pub struct Importer<'a> {
    pub extension: &'a str,
    pub import: &'a dyn Fn(&mut DbGeneric, &str, &mut dyn crate::user::User) -> bool,
}

/// `import_from_filename`: import `filename` with the importer of its extension (the text after the last dot of its name, in lower case); `false` when no importer reads it or the import gives no result.
pub fn import_from_filename(
    db: &mut DbGeneric,
    filename: &str,
    user: &mut dyn crate::user::User,
    importers: &[Importer<'_>],
) -> bool {
    let name = Path::new(filename)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    // `os.path.splitext`: a leading dot does not start an extension.
    let stem = name.trim_start_matches('.');
    let extension = match stem.rfind('.') {
        Some(i) => stem[i + 1..].to_lowercase(),
        None => String::new(),
    };
    match importers
        .iter()
        .find(|importer| importer.extension == extension)
    {
        Some(importer) => (importer.import)(db, filename, user),
        None => false,
    }
}

/// `import_as_dict`: import `filename` into a new SQLite database in memory, with the feature `skip-import-additions` set to `skp_imp_adds` and the ID prefixes `prefixes` (person, media, family, source, citation, place, event, repository, note, as `set_prefixes` takes them; Gramps reads them from the preferences); `None` when the import fails.
pub fn import_as_dict(
    filename: &str,
    user: &mut dyn crate::user::User,
    skp_imp_adds: bool,
    prefixes: [Option<&str>; 9],
    importers: &[Importer<'_>],
) -> Result<Option<DbGeneric>, DbError> {
    let storage = crate::sqlite::SqliteStorage::in_memory()?;
    let mut db = DbGeneric::with_storage(Box::new(storage));
    db.set_feature(
        "skip-import-additions",
        serde_json::Value::Bool(skp_imp_adds),
    );
    let [
        person,
        media,
        family,
        source,
        citation,
        place,
        event,
        repository,
        note,
    ] = prefixes;
    db.set_prefixes(
        person, media, family, source, citation, place, event, repository, note,
    );
    let status = import_from_filename(&mut db, filename, user, importers);
    Ok(status.then_some(db))
}

/// `find_surname_name`: the surnames of the list joined by spaces, but the patronymic and matronymic ones, which change at each generation; for sorting and indexing.
pub fn find_surname_name(surname_list: &[saga_model::surname::Surname]) -> String {
    use saga_model::nameorigintype::NameOriginType;
    use saga_model::sagatype::SagaType;
    surname_list
        .iter()
        .filter(|surname| {
            ![NameOriginType::PATRONYMIC, NameOriginType::MATRONYMIC]
                .contains(&surname.origintype.value())
        })
        .map(|surname| surname.surname.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}
