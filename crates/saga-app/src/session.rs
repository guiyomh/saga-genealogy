//! An open family tree and the data the views show, without GPUI.
//!
//! Opening a tree ports the GUI side of `gramps/cli/grampscli.py` (`CLIDbLoader.read_file`, `CLIManager.open_activate` and `_post_load_newdb`) and of `gramps/cli/arghandler.py` (`ArgHandler.handle_args_gui`, which opens the tree given on the command line, or the last tree when the `behavior.autoload` preference is set). Gramps' dialogs become [`OpenError`] values that the window shows. Creating a tree ports `make_database` and `CLIDbManager.create_new_db_cli` for a `.saga` file (`port/notes.md`, M5). The welcome screen's list of trees (D8) follows `DbManager` of gramps/gui/dbman.py over `CLIDbManager` of gramps/cli/clidbman.py: [`recent_tree_rows`] (`current_names`), [`is_locked`], [`lock_holder`] (`find_locker_name`), [`break_lock`], [`tree_summary`] (`get_dbdir_summary`), [`remove_tree`] (`__really_delete_db`), and the demonstration tree ([`prepare_demo`]).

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
pub fn tree_title(path: &Path) -> String {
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

// ---- The Family Trees manager, for the welcome screen (D8) ------------------
//
// gramps/gui/dbman.py (`DbManager`) over gramps/cli/clidbman.py (`CLIDbManager`), as `saga_cli::clidbman` ports the latter for the command line: Saga's trees are `.saga` files anywhere, and the manager's list is the recent list (`saga_db::recentfiles`), most recent first, where Gramps lists the tree directories of its database path, sorted by name.

/// Who holds a tree's lock: the `user@host` the lock file holds (`find_locker_name` of gramps/cli/clidbman.py), and since when, the lock file's modification time (a Saga addition: Gramps shows no time).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockHolder {
    /// The user, empty when the lock cannot be read (Gramps' "Unknown").
    pub user: String,
    pub host: Option<String>,
    /// Seconds since 1970.
    pub since: Option<i64>,
}

impl LockHolder {
    /// "user on host", the user alone, or Gramps' "Unknown".
    pub fn who(&self) -> String {
        match (&self.host, self.user.is_empty()) {
            (_, true) => gramps("Unknown"),
            (Some(host), false) => tr("%(user)s on %(host)s")
                .replace("%(user)s", &self.user)
                .replace("%(host)s", host),
            (None, false) => self.user.clone(),
        }
    }

    /// The time the lock was taken, as `format_time` writes it, or empty.
    pub fn since_text(&self) -> String {
        self.since
            .map(saga_date::datehandler::format_time)
            .unwrap_or_default()
    }
}

/// `CLIDbManager.is_locked`: the tree has a lock file beside it.
pub fn is_locked(path: &Path) -> bool {
    saga_db::utils::lock_path(path).is_file()
}

/// `CLIDbManager.break_lock`.
pub fn break_lock(path: &Path) {
    saga_db::utils::clear_lock_file(path);
}

/// The holder of the tree's lock, `None` when it is not locked: `find_locker_name` of gramps/cli/clidbman.py, which reads the `user@host` that `write_lock_file` (gramps/gen/db/utils.py) wrote.
pub fn lock_holder(path: &Path) -> Option<LockHolder> {
    let lock = saga_db::utils::lock_path(path);
    if !lock.is_file() {
        return None;
    }
    let since = std::fs::metadata(&lock)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64);
    let text = std::fs::read_to_string(&lock).unwrap_or_default();
    let text = text.trim();
    let (user, host) = match text.rsplit_once('@') {
        Some((user, host)) => (user.to_owned(), Some(host.to_owned())),
        None => (text.to_owned(), None),
    };
    Some(LockHolder { user, host, since })
}

/// The state column of the recent trees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeState {
    None,
    /// The tree opened last, which Gramps' manager selects (`_populate_model`, `last_accessed_node`).
    LastOpened,
    /// Locked by another session (`ICON_LOCK`).
    Locked,
    /// The demonstration tree.
    Example,
}

/// A row of the recent trees: one item of `CLIDbManager.current_names`, with the counts that `get_dbdir_summary` gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentTree {
    pub name: String,
    pub path: PathBuf,
    /// The number of people and families, read without opening the tree for writing; `None` when it cannot be read.
    pub counts: Option<(usize, usize)>,
    /// When it was last opened, seconds since 1970.
    pub last_opened: i64,
    pub lock: Option<LockHolder>,
    pub state: TreeState,
}

impl RecentTree {
    /// "1,284 · 312 families", or empty.
    pub fn counts_text(&self) -> String {
        match self.counts {
            Some((people, families)) => format!(
                "{} · {}",
                people,
                tr("%d families").replace("%d", &families.to_string())
            ),
            None => String::new(),
        }
    }

    /// The people and the families on two lines, for the table: "1167 people", "504 families".
    pub fn counts_lines(&self) -> (String, String) {
        match self.counts {
            Some((people, families)) => (
                tr("%d people").replace("%d", &people.to_string()),
                tr("%d families").replace("%d", &families.to_string()),
            ),
            None => (String::new(), String::new()),
        }
    }

    /// The last opening on two lines, the date then the time.
    pub fn last_opened_lines(&self) -> (String, String) {
        let text = self.last_opened_text();
        match text.split_once(' ') {
            Some((date, time)) => (date.to_owned(), time.to_owned()),
            None => (text, String::new()),
        }
    }

    /// The last opening, as `format_time` writes it.
    pub fn last_opened_text(&self) -> String {
        if self.last_opened > 0 {
            saga_date::datehandler::format_time(self.last_opened)
        } else {
            gramps("Never")
        }
    }

    /// The state column's text.
    pub fn state_text(&self) -> String {
        match self.state {
            TreeState::None => String::new(),
            TreeState::LastOpened => tr("Last opened tree"),
            TreeState::Locked => tr("Locked"),
            TreeState::Example => tr("Example"),
        }
    }

    /// The text the welcome screen's filter searches: the name and the path, lower case.
    pub fn matches(&self, filter: &str) -> bool {
        let filter = filter.trim().to_lowercase();
        filter.is_empty()
            || self.name.to_lowercase().contains(&filter)
            || self.path.to_string_lossy().to_lowercase().contains(&filter)
    }
}

/// The number of people and families of the tree at `path`, read through a read-only connection, which writes no lock (`get_dbdir_summary` opens the tree with `update=False`).
pub fn tree_counts(path: &Path) -> Option<(usize, usize)> {
    let db = DbGeneric::load(path, true).ok()?;
    Some((
        db.get_number_of(saga_db::dbconst::ObjKey::Person),
        db.get_number_of(saga_db::dbconst::ObjKey::Family),
    ))
}

/// The recent trees as the welcome screen lists them: `_populate_cli` over the recent list.
pub fn recent_tree_rows() -> Vec<RecentTree> {
    let demo = demo_path();
    recent_trees()
        .into_iter()
        .enumerate()
        .map(|(i, item)| {
            let path = PathBuf::from(&item.path);
            let lock = lock_holder(&path);
            let state = if lock.is_some() {
                TreeState::Locked
            } else if path == demo {
                TreeState::Example
            } else if i == 0 {
                TreeState::LastOpened
            } else {
                TreeState::None
            };
            RecentTree {
                name: item.name,
                counts: tree_counts(&path),
                path,
                last_opened: item.time,
                lock,
                state,
            }
        })
        .collect()
}

/// `CLIDbManager.get_dbdir_summary` for the Information dialog of `DbManager.__info_db`: the tree's summary (`get_summary`), or why it is unavailable, with its title, path, backend, last access and lock, sorted by key as `Information` shows them.
pub fn tree_summary(path: &Path, name: &str) -> Vec<(String, String)> {
    let locked = is_locked(path);
    let mut summary: Vec<(String, String)> = if locked {
        vec![(gramps("Unavailable"), "locked".to_owned())]
    } else {
        match DbGeneric::load(path, true) {
            Ok(db) => db.get_summary().into_iter().collect(),
            Err(msg) => {
                let text: String = msg.to_string().chars().take(74).collect();
                vec![(gramps("Unavailable"), format!("{text}..."))]
            }
        }
    };
    let modified = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| saga_date::datehandler::format_time(d.as_secs() as i64))
        .unwrap_or_else(|| gramps("Never"));
    summary.extend([
        (gramps("Family Tree"), name.to_owned()),
        (gramps("Path"), path.display().to_string()),
        (gramps("Database"), "SQLite".to_owned()),
        (gramps("Last accessed"), modified),
        (
            gramps("Locked?"),
            if locked { "True" } else { "False" }.to_owned(),
        ),
    ]);
    summary.sort();
    summary
}

/// The question of `DbManager.__remove_db`: its title and message, and the label of its button.
pub fn remove_question(name: &str) -> (String, String, String) {
    (
        tr("Remove the '%s' Family Tree?").replace("%s", name),
        tr("Removing this Family Tree will permanently destroy the data."),
        tr("Remove Family Tree"),
    )
}

/// `DbManager.__really_delete_db`: delete the tree's file, with its lock and SQLite's journal files, and take it out of the recent list. Gramps deletes the tree's directory.
pub fn remove_tree(path: &Path) -> Result<(), String> {
    std::fs::remove_file(path).map_err(|e| {
        format!(
            "{}\n{}",
            tr("Could not delete Family Tree"),
            e.to_string().trim()
        )
    })?;
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        let _ = std::fs::remove_file(PathBuf::from(name));
    }
    break_lock(path);
    forget_tree(path);
    Ok(())
}

/// Remove from list: the tree leaves the recent list, its file stays (`RecentFiles.remove_path`, as the command line's `remove_database` does).
pub fn forget_tree(path: &Path) {
    let mut recent = RecentFiles::new();
    recent.remove_path(&path.to_string_lossy());
    recent.save();
}

/// The demonstration tree's file: `demo/Example.saga` in Saga's user data directory, the directory of the recent list (which the tests move into a temporary directory), a copy of Gramps' `example.gramps` the user may change.
pub fn demo_path() -> PathBuf {
    let recent = saga_db::recentfiles::recent_filename();
    recent
        .parent()
        .map(Path::to_owned)
        .unwrap_or_else(saga_db::recentfiles::user_data_dir)
        .join("demo")
        .join("Example.saga")
}

/// Gramps' `example.gramps`, which the demonstration tree copies: beside the program, else in the source tree's `upstream/` it was built from. `None` when neither is there.
pub fn demo_source() -> Option<PathBuf> {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("example.gramps")));
    let built =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/example/gramps/example.gramps");
    beside.into_iter().chain([built]).find(|p| p.is_file())
}

/// Make the demonstration tree, if it is not there yet: import `example.gramps` into a new tree at [`demo_path`] (`import_new_db`), titled "Demonstration tree". Returns its path.
pub fn prepare_demo(source: &Path) -> Result<PathBuf, String> {
    let path = demo_path();
    if path.is_file() {
        return Ok(path);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let (path, _, _) =
        crate::exchange::import_new_db(source, &path, Box::new(saga_db::user::NoUser)).map_err(
            |failure| {
                failure
                    .messages()
                    .into_iter()
                    .map(|m| format!("{} {}", m.title, m.detail).trim().to_owned())
                    .collect::<Vec<_>>()
                    .join("\n")
            },
        )?;
    let mut db = DbGeneric::load(&path, false).map_err(|e| e.to_string())?;
    crate::exchange::rename_database(&mut db, &path, &tr("Demonstration tree"));
    db.close().map_err(|e| e.to_string())?;
    Ok(path)
}

/// `DbManager.__rename_db` on a closed tree: give it `title` with the rules of `rename_database`. A locked tree is refused.
pub fn rename_closed_tree(path: &Path, title: &str) -> Result<(), OpenError> {
    if is_locked(path) {
        return Err(OpenError::Locked(path.to_owned()));
    }
    let mut db = DbGeneric::load(path, false).map_err(load_error)?;
    crate::exchange::rename_database(&mut db, path, title);
    db.close().map_err(load_error)
}
