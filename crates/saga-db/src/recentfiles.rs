//! Port of gramps/gen/recentfiles.py
//!
//! The list of recently opened family trees: path, title and time of each, most recent first. Gramps keeps it in `recent-files-gramps.xml` of its user data directory, for its menu; Saga keeps it in `recent-files.json` of its own (`port/notes.md`, M5), and it is also what the command line knows of trees, in place of Gramps' directory of trees (`gramps/cli/clidbman.py`). Saga's user data directory is `$SAGAHOME/saga` when `SAGAHOME` is set, as Gramps uses `GRAMPSHOME` (`$GRAMPSHOME/saga` when only that one is), else `saga` in the XDG data directory (`$XDG_DATA_HOME`, or `~/.local/share`), as GLib gives Gramps; on Windows, `saga` in `%APPDATA%`. Saga never writes in Gramps' directory.

use std::cell::RefCell;
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::clock;

/// The name of the file, in the user data directory.
pub const RECENT_FILENAME: &str = "recent-files.json";

/// `MAX_GRAMPS_ITEMS`. As in Gramps, `do_save` writes one more.
pub const MAX_ITEMS: usize = 10;

thread_local! {
    static PATH_OVERRIDE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// Saga's user data directory (`USER_DATA`), from the process environment.
pub fn user_data_dir() -> PathBuf {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    if let Some(home) = crate::file::home_var(&std::env::vars().collect()) {
        return Path::new(&home).join("saga");
    }
    if cfg!(windows)
        && let Some(appdata) = var("APPDATA")
    {
        return Path::new(&appdata).join("saga");
    }
    let data = var("XDG_DATA_HOME").map_or_else(
        || Path::new(&var("HOME").unwrap_or_default()).join(".local/share"),
        PathBuf::from,
    );
    data.join("saga")
}

/// `GRAMPS_FILENAME`: the file of the list, unless [`set_path_override`] gave another for this thread.
pub fn recent_filename() -> PathBuf {
    PATH_OVERRIDE
        .with(|p| p.borrow().clone())
        .unwrap_or_else(|| user_data_dir().join(RECENT_FILENAME))
}

/// Use `path` as the file of the list in this thread, or the default again with `None`: for tests, which must not touch the user's list.
pub fn set_path_override(path: Option<PathBuf>) {
    PATH_OVERRIDE.with(|p| *p.borrow_mut() = path);
}

/// `RecentItem`: a tree of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentItem {
    pub path: String,
    pub name: String,
    pub time: i64,
}

impl RecentItem {
    /// `RecentItem(p, n, t)`.
    pub fn new(path: &str, name: &str, time: i64) -> Self {
        Self {
            path: path.to_owned(),
            name: name.to_owned(),
            time,
        }
    }

    /// `get_path`.
    pub fn get_path(&self) -> &str {
        &self.path
    }

    /// `get_name`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `get_time`.
    pub fn get_time(&self) -> i64 {
        self.time
    }
}

/// `RecentFiles`: the list, read at construction.
#[derive(Debug, Clone, Default)]
pub struct RecentFiles {
    pub gramps_recent_files: Vec<RecentItem>,
}

impl RecentFiles {
    /// `RecentFiles()`: read the list (`RecentParser`), keeping the trees whose file still exists.
    pub fn new() -> Self {
        Self {
            gramps_recent_files: parse(&recent_filename()),
        }
    }

    /// `add`: a tree already listed gets the new time and keeps its place; another goes first.
    pub fn add(&mut self, item2add: RecentItem) {
        if let Some(item) = self
            .gramps_recent_files
            .iter_mut()
            .find(|item| item.path == item2add.path)
        {
            item.time = item2add.time;
            return;
        }
        self.gramps_recent_files.insert(0, item2add);
    }

    /// `rename_filename`: the first tree named `filename` is named `new_filename`.
    pub fn rename_filename(&mut self, filename: &str, new_filename: &str) {
        if let Some(item) = self
            .gramps_recent_files
            .iter_mut()
            .find(|item| item.name == filename)
        {
            item.name = new_filename.to_owned();
        }
    }

    /// `remove_filename`: the first tree named `filename` leaves the list.
    pub fn remove_filename(&mut self, filename: &str) {
        if let Some(index) = self
            .gramps_recent_files
            .iter()
            .position(|item| item.name == filename)
        {
            self.gramps_recent_files.remove(index);
        }
    }

    /// `remove_path`: the tree at `path` leaves the list. Saga's addition, for `-r`, which knows trees by path.
    pub fn remove_path(&mut self, path: &str) {
        self.gramps_recent_files.retain(|item| item.path != path);
    }

    /// `check_if_recent`.
    pub fn check_if_recent(&self, filename: &str) -> bool {
        self.gramps_recent_files
            .iter()
            .any(|item| item.name == filename)
    }

    /// `save`: write the list, never failing; a failure is a warning on standard error, as Gramps logs it.
    pub fn save(&self) {
        let fname = recent_filename();
        if let Err(err) = self.do_save(&fname) {
            eprintln!(
                "{}",
                tr("Unable to save list of recent DBs file {fname}: {error}")
                    .replace("{fname}", &fname.display().to_string())
                    .replace("{error}", &err.to_string())
            );
        }
    }

    /// `do_save`: the first `MAX_ITEMS + 1` trees, under an exclusive lock.
    pub fn do_save(&self, fname: &Path) -> std::io::Result<()> {
        if let Some(dir) = fname.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let items: Vec<Value> = self
            .gramps_recent_files
            .iter()
            .take(MAX_ITEMS + 1)
            .map(|item| json!({"path": item.path, "name": item.name, "time": item.time}))
            .collect();
        let mut text = serde_json::to_string_pretty(&items)
            .map_err(|err| std::io::Error::other(err.to_string()))?;
        text.push('\n');
        // Gramps locks the file while it writes (`fcntl.lockf`); `File::lock` is newer than Saga's minimum Rust, so Saga writes a file beside it and renames it over the list, which readers see whole or not at all.
        let tmp = fname.with_extension("json.tmp");
        let mut file = File::create(&tmp)?;
        file.write_all(text.as_bytes())?;
        drop(file);
        std::fs::rename(&tmp, fname)
    }
}

/// `RecentParser`: the trees of the file whose `.saga` file exists. A missing file is an empty list (the first run); an unreadable or damaged one is an empty list and a message, as Gramps logs.
fn parse(fname: &Path) -> Vec<RecentItem> {
    if !fname.exists() {
        return Vec::new();
    }
    let read = || -> std::io::Result<String> {
        let mut file = File::open(fname)?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        Ok(text)
    };
    let text = match read() {
        Ok(text) => text,
        Err(err) => {
            eprintln!(
                "{}",
                tr("Unable to open list of recent DBs file {fname}: {error}")
                    .replace("{fname}", &fname.display().to_string())
                    .replace("{error}", &err.to_string())
            );
            return Vec::new();
        }
    };
    let items = match serde_json::from_str::<Value>(&text) {
        Ok(Value::Array(items)) => items,
        Ok(_) | Err(_) => {
            let error = serde_json::from_str::<Value>(&text)
                .err()
                .map_or_else(|| "not a list".to_owned(), |e| e.to_string());
            eprintln!(
                "{}",
                saga_i18n::own("Error parsing list of recent DBs from file {fname}: {error}.\nThis might indicate a damage to your files.\nIf you're sure there is no problem with other files, delete it, and restart Gramps.")
                    .replace("{fname}", &fname.display().to_string())
                    .replace("{error}", &error)
            );
            return Vec::new();
        }
    };
    items
        .iter()
        .filter_map(|item| {
            let path = item["path"].as_str()?;
            Some(RecentItem::new(
                path,
                item["name"].as_str().unwrap_or_default(),
                item["time"].as_i64().unwrap_or(0),
            ))
        })
        .filter(|item| Path::new(&item.path).is_file())
        .collect()
}

/// `re.match("^" + dbname + "$", name) or dbname == name`, how `gramps/cli/clidbman.py` and `arghandler.py` select trees by title: a pattern Rust's regular expressions do not take matches only itself.
pub fn name_matches(dbname: &str, name: &str) -> bool {
    regex::Regex::new(&format!("^(?:{dbname})$")).is_ok_and(|re| re.is_match(name))
        || dbname == name
}

fn tr(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}

/// `recent_files`: put the tree first in the list, or give it the current time, and save.
pub fn recent_files(filename: &str, name: &str) {
    let mut rf = RecentFiles::new();
    rf.add(RecentItem::new(filename, name, clock::time() as i64));
    rf.save();
}

/// `remove_filename`: take the first tree named `filename` out of the list, and save.
pub fn remove_filename(filename: &str) {
    let mut rf = RecentFiles::new();
    rf.remove_filename(filename);
    rf.save();
}

/// `rename_filename`.
pub fn rename_filename(filename: &str, new_filename: &str) {
    let mut rf = RecentFiles::new();
    rf.rename_filename(filename, new_filename);
    rf.save();
}

/// `check_if_recent`.
pub fn check_if_recent(filename: &str) -> bool {
    RecentFiles::new().check_if_recent(filename)
}
