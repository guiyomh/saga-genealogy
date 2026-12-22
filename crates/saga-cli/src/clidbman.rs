//! Port of gramps/cli/clidbman.py, for `.saga` files
//!
//! Gramps' manager lists the tree directories of its database path, each titled by its `name.txt`. Saga's trees are `.saga` files anywhere, and the manager lists the recent files that still exist (`saga_db::recentfiles`), titled as the list remembers them (`port/notes.md`, M5). What changes:
//! - `create_new_db_cli` creates the `.saga` file at the path given, titled with its file name without `.saga`, rather than a directory with a generated name in the database path;
//! - `remove_database` takes the matching trees out of the recent list, after the same confirmation, and never deletes a file;
//! - the lock is the file beside the tree (`saga_db::utils::lock_path`); there is no recovery file (`needs_recovery` is always false: SQLite's journal recovers by itself) and one backend (`backend_unavailable` is always false);
//! - the last access time is the `.saga` file's modification time, where Gramps reads that of `meta_data.db`, which its `close` touches;
//! - the summary opens the tree read-only, where Gramps opens it with `update=False`, which neither writes the metadata nor, here, the lock.
//!
//! `import_new_db` and `rename_database` serve the GUI and are in `saga_app::exchange` (M7); `icon_values` chooses the icons of Gramps' tree manager, which Saga does not have.

use std::io::Write;
use std::path::Path;

use indexmap::IndexMap;
use saga_db::DbGeneric;
use saga_db::recentfiles::{RecentFiles, name_matches};
use saga_db::utils::{SAGA_EXTENSION, clear_lock_file, lock_path};

use crate::tr;
use crate::user::User;

/// The name of Saga's backend, as `get_backend_name_from_dbid` gives the plugin's name.
pub const BACKEND_NAME: &str = "SQLite";

/// The error of `_errordialog`, printed on standard output; Gramps then calls `sys.exit()`, whose code is 0.
pub fn errordialog(out: &mut dyn Write, title: &str, errormessage: &str) {
    let _ = writeln!(
        out,
        "{}",
        tr("ERROR: %(title)s \n       %(message)s")
            .replace("%(title)s", title)
            .replace("%(message)s", errormessage)
    );
}

/// `CLIDbManager`, over the recent files.
#[derive(Debug, Clone, Default)]
pub struct CliDbManager {
    /// `current_names`: the title and path of each tree, sorted.
    pub current_names: Vec<(String, String)>,
}

impl CliDbManager {
    /// `CLIDbManager(dbstate)`: reads the list (`_populate_cli`).
    pub fn new() -> Self {
        let mut manager = Self::default();
        manager.populate_cli();
        manager
    }

    /// `_populate_cli`: the recent trees whose file exists, sorted by title then path.
    fn populate_cli(&mut self) {
        self.current_names = RecentFiles::new()
            .gramps_recent_files
            .into_iter()
            .map(|item| (item.name, item.path))
            .collect();
        self.current_names.sort();
    }

    /// `get_family_tree_path`: the path of the tree titled `name`.
    pub fn get_family_tree_path(&self, name: &str) -> Option<String> {
        self.current_names
            .iter()
            .find(|(title, _)| title == name)
            .map(|(_, path)| path.clone())
    }

    /// `family_tree_list`: the title and path of each tree.
    pub fn family_tree_list(&self) -> Vec<(String, String)> {
        self.current_names.clone()
    }

    fn selected<'a>(
        &'a self,
        database_names: Option<&'a [String]>,
    ) -> impl Iterator<Item = &'a (String, String)> + 'a {
        self.current_names.iter().filter(move |(name, _)| {
            database_names.is_none_or(|names| names.iter().any(|n| name_matches(n, name)))
        })
    }

    /// `get_dbdir_summary`: the tree's own summary (`get_summary`), or why it is unavailable, with its title, path, backend, last access and lock.
    pub fn get_dbdir_summary(&self, dirpath: &str, name: &str) -> IndexMap<String, String> {
        let path = Path::new(dirpath);
        let locked = self.is_locked(path);
        let mut retval = if locked {
            IndexMap::from([(tr("Unavailable"), "locked".to_owned())])
        } else {
            match DbGeneric::load(path, true) {
                Ok(mut database) => {
                    let summary = database.get_summary();
                    let _ = database.close();
                    summary
                }
                Err(msg) => {
                    let text: String = msg.to_string().chars().take(74).collect();
                    IndexMap::from([(tr("Unavailable"), format!("{text}..."))])
                }
            }
        };
        retval.insert(tr("Family Tree"), name.to_owned());
        retval.insert(tr("Path"), dirpath.to_owned());
        retval.insert(tr("Database"), BACKEND_NAME.to_owned());
        retval.insert(tr("Last accessed"), time_val(path).1);
        retval.insert(
            tr("Locked?"),
            if locked { "True" } else { "False" }.to_owned(),
        );
        retval
    }

    /// `print_family_tree_summaries`: `-L`.
    pub fn print_family_tree_summaries(
        &self,
        database_names: Option<&[String]>,
        out: &mut dyn Write,
    ) {
        let _ = writeln!(out, "{}", tr("Gramps Family Trees:"));
        for (name, dirpath) in self.selected(database_names) {
            let summary = self.get_dbdir_summary(dirpath, name);
            let _ = writeln!(
                out,
                "{}",
                tr("Family Tree \"%s\":").replacen("%s", &summary[&tr("Family Tree")], 1)
            );
            let mut keys: Vec<&String> = summary.keys().collect();
            keys.sort();
            for item in keys {
                // Gramps compares with the untranslated key, so a translated "Family Tree" is printed too.
                if item != "Family Tree" {
                    let _ = writeln!(
                        out,
                        "   {}",
                        tr("%(str1)s: %(str2)s")
                            .replace("%(str1)s", item)
                            .replace("%(str2)s", &summary[item])
                    );
                }
            }
        }
    }

    /// `family_tree_summary`: `-t`.
    pub fn family_tree_summary(
        &self,
        database_names: Option<&[String]>,
    ) -> Vec<IndexMap<String, String>> {
        self.selected(database_names)
            .map(|(name, dirpath)| self.get_dbdir_summary(dirpath, name))
            .collect()
    }

    /// `create_new_db_cli`: create the `.saga` file at `path`, titled with its file name without the extension, and add it to the trees. Returns the path and the title.
    pub fn create_new_db_cli(&mut self, path: &str) -> Result<(String, String), saga_db::DbError> {
        let title = Path::new(path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut db = saga_db::utils::create_database(Path::new(path), &title)?;
        db.close()?;
        self.current_names.push((title.clone(), path.to_owned()));
        Ok((path.to_owned(), title))
    }

    /// `is_locked`.
    pub fn is_locked(&self, dbpath: &Path) -> bool {
        lock_path(dbpath).is_file()
    }

    /// `needs_recovery`: never, SQLite recovers by itself.
    pub fn needs_recovery(&self, _dbpath: &Path) -> bool {
        false
    }

    /// `backend_unavailable`: never, Saga has one backend.
    pub fn backend_unavailable(&self, _dbpath: &Path) -> bool {
        false
    }

    /// `remove_database`: after confirmation, take the trees whose title matches `dbname` out of the recent list; the files stay. No match is Gramps' error, which ends the session with code 0 (`Err(0)`).
    pub fn remove_database(
        &mut self,
        dbname: &str,
        user: &mut User,
        out: &mut dyn Write,
    ) -> Result<(), i32> {
        let match_list: Vec<(String, String)> = self
            .current_names
            .iter()
            .filter(|(name, _)| name_matches(dbname, name))
            .cloned()
            .collect();
        if match_list.is_empty() {
            errordialog(
                out,
                "Family tree not found",
                &format!("No matching family tree found: '{dbname}'"),
            );
            return Err(0);
        }
        let mut recent = RecentFiles::new();
        for (name, path) in match_list {
            let no = tr("no");
            if user.prompt(
                &tr("Remove family tree warning"),
                &tr("Are you sure you want to remove the family tree named\n\"%s\"?")
                    .replacen("%s", &name, 1),
                &tr("yes"),
                &no,
                Some(&no),
            ) {
                recent.remove_path(&path);
                self.current_names.retain(|(_, p)| *p != path);
            }
        }
        recent.save();
        Ok(())
    }

    /// `break_lock`.
    pub fn break_lock(&self, dbpath: &Path) {
        clear_lock_file(dbpath);
    }
}

/// The path `-C` creates: `.saga` added when the name has another extension or none.
pub fn saga_path(path: &str) -> String {
    let has_extension = Path::new(path)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(SAGA_EXTENSION));
    if has_extension {
        path.to_owned()
    } else {
        format!("{path}.{SAGA_EXTENSION}")
    }
}

/// `time_val`: the modification time of the tree and its text (`%x %X`), or 0 and "Never" for a missing file.
pub fn time_val(dirpath: &Path) -> (i64, String) {
    let mtime = std::fs::metadata(dirpath)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    match mtime {
        Some(d) => {
            let tval = d.as_secs() as i64;
            (tval, saga_db::clock::strftime_x_x_of(tval))
        }
        None => (0, tr("Never")),
    }
}

/// `find_locker_name`: "Locked by" the owner the lock names, or "Unknown".
pub fn find_locker_name(dirpath: &Path) -> String {
    match std::fs::read_to_string(lock_path(dirpath)) {
        Ok(username) => tr("Locked by %s").replacen("%s", username.trim(), 1),
        Err(_) => tr("Unknown"),
    }
}
