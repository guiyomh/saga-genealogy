//! An open family tree and the data the views show, without GPUI.
//!
//! Opening a tree ports the GUI side of `gramps/cli/grampscli.py` (`CLIDbLoader.read_file`, `CLIManager.open_activate` and `_post_load_newdb`) and of `gramps/cli/arghandler.py` (`ArgHandler.handle_args_gui`, which opens the tree given on the command line, or the last tree when the `behavior.autoload` preference is set). Gramps' dialogs become [`OpenError`] values that the window shows. Creating a tree ports `make_database` and `CLIDbManager.create_new_db_cli` for a `.saga` file (`port/notes.md`, M5).

use std::path::{Path, PathBuf};

use saga_calc::grampslocale::gramps_locale;
use saga_db::exceptions::DbException;
use saga_db::recentfiles::{RecentFiles, RecentItem, recent_files};
use saga_db::storage::PersonListRow;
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
                "Gramps believes that someone else is actively editing this database. You cannot edit this database while it is locked. If no one is editing the database you may safely break the lock. However, if someone else is editing the database and you break the lock, you may corrupt the database.",
            ),
            OpenError::Exists(path) => path.display().to_string(),
            OpenError::Database(message) => message.clone(),
        }
    }
}

/// The title of the tree at `path` for a dialog: its recent-list title, else its file name.
fn tree_title(path: &Path) -> String {
    let key = path.to_string_lossy();
    recent_trees()
        .into_iter()
        .find(|item| item.path == key)
        .map(|item| item.name)
        .unwrap_or_else(|| {
            path.file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
}

/// One row of the person list: the light row of `saga-db` and its sort key.
#[derive(Debug, Clone)]
pub struct ListRow {
    pub row: PersonListRow,
    /// "Surname, Given", as Gramps' default name format sorts and shows the list.
    pub label: String,
    /// The text the list's filter searches: the label and the Gramps ID, lower case.
    pub search: String,
}

/// An open tree.
pub struct Tree {
    pub path: PathBuf,
    pub title: String,
    pub db: DbGeneric,
    /// The person list, sorted by surname then given name with the locale's collation.
    pub people: Vec<ListRow>,
    /// Opened read-only because the file is not writable.
    pub readonly: bool,
}

impl std::fmt::Debug for Tree {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tree")
            .field("path", &self.path)
            .field("title", &self.title)
            .field("people", &self.people.len())
            .finish()
    }
}

impl Tree {
    /// Close the tree: write its metadata and remove the lock, as `DbGeneric.close`.
    pub fn close(mut self) {
        if let Err(error) = self.db.close() {
            log::error!("closing {}: {error}", self.path.display());
        }
    }

    /// Read the person list again, after a change.
    pub fn reload_people(&mut self) {
        self.people = person_list(&self.db);
    }
}

/// The person list of `db`, sorted.
pub fn person_list(db: &DbGeneric) -> Vec<ListRow> {
    let started = std::time::Instant::now();
    let locale = gramps_locale();
    let read = db.get_person_list_rows();
    log::debug!(
        "person list: {} rows read in {} ms",
        read.len(),
        started.elapsed().as_millis()
    );
    let mut rows: Vec<(String, ListRow)> = read
        .into_iter()
        .map(|row| {
            let label = match (row.surname.is_empty(), row.given_name.is_empty()) {
                (false, false) => format!("{}, {}", row.surname, row.given_name),
                (false, true) => row.surname.clone(),
                (true, false) => row.given_name.clone(),
                (true, true) => String::new(),
            };
            let key = format!(
                "{}\u{1}{}",
                locale.sort_key(&row.surname),
                locale.sort_key(&row.given_name)
            );
            let search = format!("{} {}", label, row.gramps_id).to_lowercase();
            (key, ListRow { row, label, search })
        })
        .collect();
    rows.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.row.gramps_id.cmp(&b.1.row.gramps_id))
    });
    log::debug!(
        "person list: keyed and sorted at {} ms",
        started.elapsed().as_millis()
    );
    rows.into_iter().map(|(_, row)| row).collect()
}

/// A tree read on a background thread, ready to open: its person list, read from a read-only connection. `DbGeneric` is not `Send` (its storage and signal callbacks are trait objects without that bound), so the slow part, the person list, is read away from the interface and the tree is then opened again where it is used, which costs a few milliseconds (`port/notes.md`, M7).
#[derive(Debug)]
pub struct PreparedTree {
    pub path: PathBuf,
    pub title: String,
    pub people: Vec<ListRow>,
    force_unlock: bool,
}

/// The first half of `CLIManager.open_activate`, for any thread: refuse a missing or locked tree, read its title and person list.
pub fn read_tree(path: &Path, force_unlock: bool) -> Result<PreparedTree, OpenError> {
    if !path.is_file() {
        return Err(OpenError::Missing(path.to_owned()));
    }
    if saga_db::utils::lock_path(path).is_file() && !force_unlock {
        return Err(OpenError::Locked(path.to_owned()));
    }
    let started = std::time::Instant::now();
    let db = DbGeneric::load(path, true).map_err(load_error)?;
    log::debug!(
        "{} loaded read-only in {} ms",
        path.display(),
        started.elapsed().as_millis()
    );
    Ok(PreparedTree {
        path: path.to_owned(),
        title: title_of(path, &db),
        people: person_list(&db),
        force_unlock,
    })
}

/// The second half, on the thread that keeps the tree: open it for writing (read-only if the file is not writable), break the lock if asked, put it first in the recent list.
pub fn open_prepared(prepared: PreparedTree) -> Result<Tree, OpenError> {
    let PreparedTree {
        path,
        title,
        people,
        force_unlock,
    } = prepared;
    if force_unlock {
        saga_db::utils::clear_lock_file(&path);
    } else if saga_db::utils::lock_path(&path).is_file() {
        return Err(OpenError::Locked(path));
    }
    let readonly = std::fs::metadata(&path).is_ok_and(|m| m.permissions().readonly());
    let db = DbGeneric::load(&path, readonly).map_err(load_error)?;
    recent_files(&path.to_string_lossy(), &title);
    Ok(Tree {
        path,
        title,
        db,
        people,
        readonly,
    })
}

/// `CLIManager.open_activate` for the GUI: open the tree at `path`, breaking its lock if `force_unlock`, then put it first in the recent list.
pub fn open_tree(path: &Path, force_unlock: bool) -> Result<Tree, OpenError> {
    open_prepared(read_tree(path, force_unlock)?)
}

/// New…: create the `.saga` file at `path` (the extension is added if missing), titled by the file name.
pub fn create_tree(path: &Path) -> Result<Tree, OpenError> {
    let path = if path.extension().is_some_and(|e| e == "saga") {
        path.to_owned()
    } else {
        path.with_extension("saga")
    };
    if path.exists() {
        return Err(OpenError::Exists(path));
    }
    let title = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let db = saga_db::utils::create_database(&path, &title).map_err(load_error)?;
    Ok(post_load(&path, db, false))
}

/// The title of a tree: its metadata, else its file name.
fn title_of(path: &Path, db: &DbGeneric) -> String {
    db.get_dbname().unwrap_or_else(|| {
        path.file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    })
}

/// `_post_load_newdb`: the title, the recent list, the person list.
fn post_load(path: &Path, db: DbGeneric, readonly: bool) -> Tree {
    let title = title_of(path, &db);
    recent_files(&path.to_string_lossy(), &title);
    let people = person_list(&db);
    Tree {
        path: path.to_owned(),
        title,
        db,
        people,
        readonly,
    }
}

/// The messages of `CLIDbLoader.read_file` for a database that does not open.
fn load_error(error: DbError) -> OpenError {
    match error {
        DbError::Exception(
            DbException::Version(..)
            | DbException::UpgradeRequired(..)
            | DbException::Python(..)
            | DbException::Connection(..)
            | DbException::Supported(..),
        )
        | DbError::NotSagaTree(_) => OpenError::Database(error.to_string()),
        DbError::Storage(message) => OpenError::Database(message),
        other => OpenError::Database(format!(
            "{}\n{}\n\n{other}",
            gramps("Low level database corruption detected"),
            gramps(
                "Gramps has detected a problem in the underlying database. This can sometimes be repaired from the Family Tree Manager. Select the database and click on the Repair button"
            )
        )),
    }
}

/// The recent trees that still exist, most recent first.
pub fn recent_trees() -> Vec<RecentItem> {
    RecentFiles::new().gramps_recent_files
}

/// Forget the recent trees (File > Open Recent > Clear Menu).
pub fn clear_recent_trees() {
    let mut recent = RecentFiles::new();
    recent.gramps_recent_files.clear();
    recent.save();
}

/// `ArgHandler.handle_args_gui`: the tree to open at start, the one given on the command line, else the most recent one when `behavior.autoload` is set.
pub fn tree_to_open_at_start(argument: Option<PathBuf>) -> Option<PathBuf> {
    if argument.is_some() {
        return argument;
    }
    let autoload = saga_calc::config::config()
        .get("behavior.autoload")
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if autoload {
        recent_trees().first().map(|item| PathBuf::from(&item.path))
    } else {
        None
    }
}
