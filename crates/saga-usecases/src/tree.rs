//! Opening and creating a family tree.
//!
//! Ports what the command line and the window of Gramps share: `CLIDbLoader.read_file`, `CLIManager.open_activate` and `CLIManager._post_load_newdb_nongui` of gramps/cli/grampscli.py ([`open`]), `CLIDbManager.create_new_db_cli` of gramps/cli/clidbman.py ([`create`]) and `DbState.change_database_noclose` of gramps/gen/dbstate.py ([`apply_prefixes`]), for `.saga` files (`port/notes.md`, M5). Gramps' dialogs are [`OpenError`] values that each interface shows its own way.

use std::path::{Path, PathBuf};

use saga_db::exceptions::DbException;
use saga_db::recentfiles::RecentFiles;
use saga_db::utils::SAGA_EXTENSION;
use saga_db::{DbError, DbGeneric};

use crate::i18n::{gramps, tr};

/// Why a tree did not open: the title and message of Gramps' error dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    /// The file does not exist (any more).
    Missing(PathBuf),
    /// The tree is locked by another session; it can be opened by breaking the lock, as the question of `DbManager.__ask_to_break_lock` in gramps/gui/dbman.py offers.
    Locked(PathBuf),
    /// The file exists already (New…).
    Exists(PathBuf),
    /// The database refused to open or to be created.
    Database(String),
}

impl OpenError {
    /// The dialog's title.
    pub fn title(&self) -> String {
        match self {
            OpenError::Locked(path) => {
                tr("Break the lock on the '%s' database?").replace("%s", &tree_title(path))
            }
            OpenError::Exists(_) => tr("A file with this name exists already"),
            _ => gramps("Cannot open database"),
        }
    }

    /// The dialog's message.
    pub fn message(&self) -> String {
        match self {
            OpenError::Missing(_) => gramps("Family Tree does not exist, as it has been deleted."),
            OpenError::Locked(_) => tr(
                "Saga believes that someone else is actively editing this database. You cannot edit this database while it is locked. If no one is editing the database you may safely break the lock. However, if someone else is editing the database and you break the lock, you may corrupt the database.",
            ),
            OpenError::Exists(path) => path.display().to_string(),
            OpenError::Database(message) => message.clone(),
        }
    }
}

/// The title of the tree at `path` for a dialog: its recent-list title, else its file name.
pub fn tree_title(path: &Path) -> String {
    let key = path.to_string_lossy();
    RecentFiles::new()
        .recent_files
        .into_iter()
        .find(|item| item.path == key)
        .map(|item| item.name)
        .unwrap_or_else(|| file_title(path))
}

/// The title of a tree that has none: its file name, without the extension.
fn file_title(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The file of a new tree named `path`: `.saga` added unless the name ends with it, in any case. Another extension is part of the name: `family.v2` is the file `family.v2.saga`.
pub fn saga_path(path: &Path) -> PathBuf {
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(SAGA_EXTENSION))
    {
        return path.to_owned();
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(SAGA_EXTENSION);
    PathBuf::from(name)
}

/// `CLIDbManager.create_new_db_cli`: create the file of a new tree named `path` ([`saga_path`]), titled by its file name without the extension. The tree is left closed, and out of the recent list, until it is opened ([`open`]). Returns its path and its title. A file that exists is refused.
pub fn create(path: &Path) -> Result<(PathBuf, String), OpenError> {
    let path = saga_path(path);
    if path.exists() {
        return Err(OpenError::Exists(path));
    }
    let title = file_title(&path);
    saga_db::utils::create_database(&path, &title)
        .and_then(|mut db| db.close())
        .map_err(load_error)?;
    Ok((path, title))
}

/// A tree that has just been opened.
#[derive(Debug)]
pub struct OpenedTree {
    pub db: DbGeneric,
    /// Its title, else its file name.
    pub title: String,
    /// Opened read-only because the file is not writable.
    pub readonly: bool,
}

/// `CLIManager.open_activate`: open the tree at `path`, read-only if its file is not writable, then do what follows an opening (`_post_load_newdb_nongui`): [`apply_preferences`], and the tree first in the recent list. A missing tree is refused, and so is a locked one, unless `force_unlock` asks to break its lock.
pub fn open(path: &Path, force_unlock: bool) -> Result<OpenedTree, OpenError> {
    check(path, force_unlock)?;
    if force_unlock {
        saga_db::utils::clear_lock_file(path);
    }
    let readonly = is_readonly(path);
    let mut db = DbGeneric::load(path, readonly).map_err(load_error)?;
    apply_preferences(&mut db);
    db.signals().enable_signals();
    let title = db
        .get_dbname()
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| file_title(path));
    let filename = path.to_string_lossy();
    let _ = saga_calc::config::config().set("paths.recent-file", &*filename);
    saga_db::recentfiles::recent_files(&filename, &title);
    Ok(OpenedTree {
        db,
        title,
        readonly,
    })
}

/// Open the copy of a tree another computer shares: out of the recent list, for the file goes away at the end of the visit.
pub fn open_shared(path: &Path) -> Result<OpenedTree, OpenError> {
    check(path, false)?;
    let mut db = DbGeneric::load(path, false).map_err(load_error)?;
    apply_preferences(&mut db);
    db.signals().enable_signals();
    let title = db.get_dbname().unwrap_or_default();
    Ok(OpenedTree {
        db,
        title,
        readonly: false,
    })
}

/// The file of the tree at `path` as it is now, for another computer or a copy; the tree may be open in the application ([`snapshot`]).
pub fn shared_bytes(path: &Path) -> std::io::Result<Vec<u8>> {
    saga_db::sqlite::SqliteStorage::bytes(path).map_err(std::io::Error::other)
}

/// The tree at `path` for reading only, with the checks of [`open`] and nothing of what follows an opening: what an interface reads on another thread before it opens the tree, `DbGeneric` not being `Send` (`port/notes.md`, M7). No lock is written nor broken.
pub fn read(path: &Path, force_unlock: bool) -> Result<DbGeneric, OpenError> {
    check(path, force_unlock)?;
    DbGeneric::load(path, true).map_err(load_error)
}

/// A copy in memory of the tree at `path`, for reading it while it is open in the application: the lock does not refuse it, for nothing is written, not even the caches a tree writes back when it closes. What is saved afterwards is not in the copy.
pub fn snapshot(path: &Path) -> Result<DbGeneric, OpenError> {
    check(path, true)?;
    DbGeneric::load_snapshot(path).map_err(load_error)
}

/// A [`snapshot`] that can be changed, to see what a change would do: the file never is.
pub fn rehearsal(path: &Path) -> Result<DbGeneric, OpenError> {
    let mut db = snapshot(path)?;
    db.readonly = false;
    Ok(db)
}

/// Copy the file of a tree before something else than the application changes it, and return the copy: `<name>-<date>.saga`, a tree that opens like another, in the folder of the preferences for the backups (`database.backup-path`), or beside the tree while that is Gramps' default, the home folder. The caller holds the tree open, so that nothing writes to it meanwhile.
pub fn safety_copy(path: &Path) -> std::io::Result<PathBuf> {
    let copy = new_copy_path(path);
    std::fs::copy(path, &copy)?;
    Ok(copy)
}

/// A [`safety_copy`] of a tree the application has open: the tree as its last change left it.
pub fn safety_copy_of_open(path: &Path) -> std::io::Result<PathBuf> {
    let copy = new_copy_path(path);
    std::fs::write(&copy, shared_bytes(path)?)?;
    Ok(copy)
}

/// Where the next safety copy of the tree at `path` goes.
fn new_copy_path(path: &Path) -> PathBuf {
    let config = saga_calc::config::config();
    let text = |value: Option<&str>| value.map(str::to_owned);
    let default = config.get_default("database.backup-path").ok();
    let default = default.and_then(|value| text(value.as_str()));
    let chosen = config.get("database.backup-path").ok();
    let chosen = chosen
        .and_then(|value| text(value.as_str()))
        .filter(|dir| !dir.is_empty() && Some(dir) != default.as_ref())
        .map(PathBuf::from);
    let dir = chosen.unwrap_or_else(|| path.parent().unwrap_or(Path::new("")).to_owned());
    let stem = format!("{}-{}", file_title(path), saga_db::clock::file_stamp());
    let mut copy = dir.join(format!("{stem}.{SAGA_EXTENSION}"));
    let mut number = 2;
    while copy.exists() {
        copy = dir.join(format!("{stem} ({number}).{SAGA_EXTENSION}"));
        number += 1;
    }
    copy
}

/// The checks of `CLIManager._read_recent_file`: the tree exists and is not locked, unless its lock is to be broken.
fn check(path: &Path, force_unlock: bool) -> Result<(), OpenError> {
    if !path.is_file() {
        return Err(OpenError::Missing(path.to_owned()));
    }
    if !force_unlock && saga_db::utils::lock_path(path).is_file() {
        return Err(OpenError::Locked(path.to_owned()));
    }
    Ok(())
}

/// Whether [`open`] opens the tree at `path` read-only: its file is not writable.
pub fn is_readonly(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly())
}

/// What the preferences give a tree at its opening: the ID formats ([`apply_prefixes`]); the preferred researcher, when the tree is empty and has no owner; its name formats and the preferred one, to the name displayer. Nothing is written to the file here: a tree open for writing saves its owner when it is closed, a read-only tree does not.
pub fn apply_preferences(db: &mut DbGeneric) {
    apply_prefixes(db);
    let owner = saga_calc::utils_config::get_researcher();
    if db.get_researcher().is_empty() && !owner.is_empty() && db.get_total() == 0 {
        db.set_researcher(&owner);
    }
    let fmt_default = saga_calc::config::config()
        .get("preferences.name-format")
        .ok()
        .and_then(|value| value.as_int())
        .unwrap_or(1);
    let mut name_displayer = saga_calc::display_name::displayer();
    name_displayer.clear_custom_formats();
    name_displayer.set_name_format(&saga_calc::display_name::name_formats_of_db(
        &db.name_formats,
    ));
    name_displayer.set_default_format(fmt_default);
}

/// `DbState.change_database_noclose` (gramps/gen/dbstate.py): `set_prefixes` from the ID formats of the preferences.
pub fn apply_prefixes(db: &mut DbGeneric) {
    let p = |key: &str| {
        saga_calc::config::config()
            .get(key)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    };
    let (i, o, f, s, c, pl, e, r, n) = (
        p("preferences.iprefix"),
        p("preferences.oprefix"),
        p("preferences.fprefix"),
        p("preferences.sprefix"),
        p("preferences.cprefix"),
        p("preferences.pprefix"),
        p("preferences.eprefix"),
        p("preferences.rprefix"),
        p("preferences.nprefix"),
    );
    fn some(v: &str) -> Option<&str> {
        (!v.is_empty()).then_some(v)
    }
    db.set_prefixes(
        some(&i),
        some(&o),
        some(&f),
        some(&s),
        some(&c),
        some(&pl),
        some(&e),
        some(&r),
        some(&n),
    );
}

/// The messages of `CLIDbLoader.read_file` for a database that does not open.
pub fn load_error(error: DbError) -> OpenError {
    match error {
        DbError::Exception(
            DbException::Version(..)
            | DbException::UpgradeRequired(..)
            | DbException::Python(..)
            | DbException::Connection(..)
            | DbException::Supported(..),
        )
        | DbError::NotSagaTree(_) => OpenError::Database(error.to_string()),
        DbError::Storage(error) => OpenError::Database(error.to_string()),
        other => OpenError::Database(format!(
            "{}\n{}\n\n{other}",
            gramps("Low level database corruption detected"),
            saga_i18n::own(
                "Gramps has detected a problem in the underlying database. This can sometimes be repaired from the Family Tree Manager. Select the database and click on the Repair button"
            )
        )),
    }
}
