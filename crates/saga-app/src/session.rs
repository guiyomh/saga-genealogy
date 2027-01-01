//! An open family tree and the data the views show, without GPUI.
//!
//! Opening and creating a tree are `saga_usecases::tree`; here are the person list the window shows with it, read first on a background thread, and the tree to open at start, from gramps/cli/arghandler.py (`ArgHandler.handle_args_gui`, which opens the tree given on the command line, or the last tree when the `behavior.autoload` preference is set). The welcome screen's list of trees (D8) follows `DbManager` of gramps/gui/dbman.py over `CLIDbManager` of gramps/cli/clidbman.py: [`recent_tree_rows`] (`current_names`), [`is_locked`], [`lock_holder`] (`find_locker_name`), [`break_lock`], [`tree_summary`] (`get_dbdir_summary`), [`remove_tree`] (`__really_delete_db`), and the demonstration tree ([`prepare_demo`]).

use std::path::{Path, PathBuf};

use saga_calc::sagalocale::saga_locale;
use saga_db::exceptions::DbException;
use saga_db::recentfiles::{RecentFiles, RecentItem};
use saga_db::sqlite::SqliteStorage;
use saga_db::storage::PersonListRow;
use saga_db::{DbError, DbGeneric};
use saga_usecases::tree::{self, OpenError, OpenedTree, load_error};

use crate::failure::Failure;
use crate::i18n::{gramps, tr};
use crate::search::model::with_particle;

/// One row of the person list: the light row of `saga-db` and its sort key.
#[derive(Debug, Clone)]
pub struct ListRow {
    pub row: PersonListRow,
    /// "Surname, Given", as Gramps' default name format sorts and shows the list.
    pub label: String,
    /// The text the list's filter searches: the particle, the label and the Gramps ID, folded (`crate::i18n::fold`).
    pub search: String,
}

impl ListRow {
    /// Whether the row holds every word of `text`, in any order, accents and case aside, as the Search section reads a query.
    pub fn matches(&self, text: &str) -> bool {
        crate::i18n::fold(text)
            .split_whitespace()
            .all(|word| self.search.contains(word))
    }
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
    let locale = saga_locale();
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
            let search = crate::i18n::fold(&format!(
                "{} {}",
                with_particle(&row.prefix, &label),
                row.saga_id
            ));
            (key, ListRow { row, label, search })
        })
        .collect();
    rows.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.row.saga_id.cmp(&b.1.row.saga_id))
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
    pub people: Vec<ListRow>,
    force_unlock: bool,
    /// The copy of a tree another computer shares ([`tree::open_shared`]).
    shared: bool,
}

/// [`read_tree`] of the copy of a tree another computer shares.
pub fn read_shared_tree(path: &Path) -> Result<PreparedTree, OpenError> {
    Ok(PreparedTree {
        shared: true,
        ..read_tree(path, false)?
    })
}

/// The first half of the opening, for any thread: refuse a missing or locked tree, read its person list.
pub fn read_tree(path: &Path, force_unlock: bool) -> Result<PreparedTree, OpenError> {
    let started = std::time::Instant::now();
    let db = tree::read(path, force_unlock)?;
    log::debug!(
        "{} loaded read-only in {} ms",
        path.display(),
        started.elapsed().as_millis()
    );
    Ok(PreparedTree {
        path: path.to_owned(),
        people: person_list(&db),
        force_unlock,
        shared: false,
    })
}

/// The second half, on the thread that keeps the tree: open it ([`tree::open`]), breaking its lock if asked.
pub fn open_prepared(prepared: PreparedTree) -> Result<Tree, OpenError> {
    let PreparedTree {
        path,
        people,
        force_unlock,
        shared,
    } = prepared;
    let OpenedTree {
        db,
        title,
        readonly,
    } = if shared {
        tree::open_shared(&path)?
    } else {
        tree::open(&path, force_unlock)?
    };
    Ok(Tree {
        path,
        title,
        db,
        people,
        readonly,
    })
}

/// Both halves at once.
pub fn open_tree(path: &Path, force_unlock: bool) -> Result<Tree, OpenError> {
    open_prepared(read_tree(path, force_unlock)?)
}

/// New…: create the tree named `path` ([`tree::create`]), then open it.
pub fn create_tree(path: &Path) -> Result<Tree, OpenError> {
    let (path, _) = tree::create(path)?;
    open_tree(&path, false)
}

/// The recent trees that still exist, most recent first.
pub fn recent_trees() -> Vec<RecentItem> {
    RecentFiles::new().recent_files
}

/// Forget the recent trees (File > Open Recent > Clear Menu).
pub fn clear_recent_trees() {
    let mut recent = RecentFiles::new();
    recent.recent_files.clear();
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
pub fn remove_tree(path: &Path) -> Result<(), Failure> {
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

/// Gramps' `example.gramps`, which the demonstration tree copies: where the packages put it (`packaging/`), else in the source tree's `upstream/` it was built from. `None` when neither is there.
pub fn demo_source() -> Option<PathBuf> {
    let installed = std::env::current_exe()
        .ok()
        .map(|exe| installed_demo_sources(&exe))
        .unwrap_or_default();
    let built =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/example/gramps/example.gramps");
    installed.into_iter().chain([built]).find(|p| p.is_file())
}

/// Where an installed Saga, whose program is `exe`, may have `example.gramps`: beside the program, in the resources of a macOS bundle, in `share/saga-genealogy` on Linux.
pub fn installed_demo_sources(exe: &Path) -> Vec<PathBuf> {
    let Some(dir) = exe.parent() else {
        return Vec::new();
    };
    let above = dir.parent().unwrap_or(dir);
    vec![
        dir.join("example.gramps"),
        above.join("Resources/example.gramps"),
        above.join("share/saga-genealogy/example.gramps"),
    ]
}

/// Whether the tree at `path` is of a format older than this version of Saga reads.
fn is_outdated(path: &Path) -> bool {
    matches!(
        SqliteStorage::open(path, true),
        Err(DbError::Exception(DbException::Version(version, min, _))) if version < min
    )
}

/// Keep a tree this version no longer reads beside its place, under a free name: `Example.old.saga`, then `Example.old2.saga`…
fn set_aside(path: &Path) -> std::io::Result<()> {
    let free = (1..)
        .map(|n| match n {
            1 => path.with_extension("old.saga"),
            n => path.with_extension(format!("old{n}.saga")),
        })
        .find(|p| !p.exists())
        .expect("a free name");
    std::fs::rename(path, free)
}

/// Make the demonstration tree, if it is not there yet: import `example.gramps` into a new tree at [`demo_path`] (`import_new_db`), titled "Demonstration tree". One of a format this version no longer reads is set aside, not deleted: the user may have changed it. Returns its path.
pub fn prepare_demo(source: &Path) -> Result<PathBuf, Failure> {
    let path = demo_path();
    if path.is_file() {
        // A locked tree is open in another Saga: opening it says so.
        if is_locked(&path) || !is_outdated(&path) {
            return Ok(path);
        }
        set_aside(&path)?;
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let (path, _, _) =
        saga_usecases::exchange::import_new_db(source, &path, Box::new(saga_db::user::NoUser))
            .map_err(|failure| {
                failure
                    .messages()
                    .into_iter()
                    .map(|m| format!("{} {}", m.title, m.detail).trim().to_owned())
                    .collect::<Vec<_>>()
                    .join("\n")
            })?;
    let mut db = DbGeneric::load(&path, false)?;
    saga_usecases::exchange::rename_database(&mut db, &path, &tr("Demonstration tree"));
    db.close()?;
    Ok(path)
}

/// `DbManager.__rename_db` on a closed tree: give it `title` with the rules of `rename_database`. A locked tree is refused.
pub fn rename_closed_tree(path: &Path, title: &str) -> Result<(), OpenError> {
    if is_locked(path) {
        return Err(OpenError::Locked(path.to_owned()));
    }
    let mut db = DbGeneric::load(path, false).map_err(load_error)?;
    saga_usecases::exchange::rename_database(&mut db, path, title);
    db.close().map_err(load_error)
}

/// The user's home directory, where New… proposes to save.
pub(crate) fn dirs_home() -> PathBuf {
    saga_db::file::process_home().map_or_else(|| PathBuf::from("."), PathBuf::from)
}
