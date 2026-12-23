//! Opening and creating a family tree.
//!
//! Ports what the command line and the window of Gramps share: `CLIDbLoader.read_file` and `CLIManager._post_load_newdb_nongui` of gramps/cli/grampscli.py.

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
    RecentFiles::new()
        .gramps_recent_files
        .into_iter()
        .find(|item| item.path == key)
        .map(|item| item.name)
        .unwrap_or_else(|| {
            path.file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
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

/// `set_prefixes` from the ID formats of the preferences.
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

/// `_post_load_newdb_nongui`: what follows the opening of a tree.
pub fn post_load_newdb_nongui(db: &mut DbGeneric, filename: &str, title: &str) {
    if filename.is_empty() {
        return;
    }
    let filename = filename
        .strip_suffix(std::path::MAIN_SEPARATOR)
        .unwrap_or(filename);
    let name = if title.is_empty() {
        Path::new(filename)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        title.to_owned()
    };
    // The preferred researcher, when the tree has no owner and is empty.
    let res = db.get_researcher();
    let owner = saga_calc::utils_config::get_researcher();
    if res.is_empty() && !owner.is_empty() && db.get_total() == 0 {
        db.set_researcher(&owner);
    }
    let fmt_default = saga_calc::config::config()
        .get("preferences.name-format")
        .ok()
        .and_then(|value| value.as_int())
        .unwrap_or(1);
    {
        let mut name_displayer = saga_calc::display_name::displayer();
        name_displayer.clear_custom_formats();
        name_displayer.set_name_format(&saga_calc::display_name::name_formats_of_db(
            &db.name_formats,
        ));
        name_displayer.set_default_format(fmt_default);
    }
    db.signals().enable_signals();
    let _ = saga_calc::config::config().set("paths.recent-file", filename);
    saga_db::recentfiles::recent_files(filename, &name);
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
