//! Port of gramps/cli/grampscli.py: `CLIDbLoader` and `CLIManager`, which open a family tree for the command line
//!
//! [`open_activate`] does what `CLIManager.open_activate` does through `_read_recent_file`, `CLIDbLoader.read_file` and `_post_load_newdb_nongui`: refuse a missing or locked tree, open it (read-only, with a warning, when the file is not writable), then copy the preferred researcher into an empty tree that has no owner, give the name displayer the tree's name formats and the preferred one, turn the database's signals on, remember the tree in `paths.recent-file` and put it in the recent list under its title. Gramps' dialogs end the session with `sys.exit(1)`: here they print the same message and return the code. Not here (`port/notes.md`, M5): the progress bar of `read_file` and the signals of the database state (`signal_change`), which are the GUI's (`saga_app::session`, `saga_app::exchange::ProgressUser`); `db_name`, the title Gramps gives the open database, which a Saga tree keeps in its metadata; `do_reg_plugins`, which is `crate::plug`. `startcli` is `crate::arghandler::startcli`.

use std::io::Write;
use std::path::Path;

use saga_db::exceptions::DbException;
use saga_db::{DbError, DbGeneric};

use crate::arghandler::Exit;
use crate::tr;

/// `_errordialog` of `CLIDbLoader` and `CLIManager`: the message on standard error, then `sys.exit(1)`.
fn errordialog(err: &mut dyn Write, errormessage: &str) -> Exit {
    let _ = writeln!(err, "{}", tr("ERROR: %s").replacen("%s", errormessage, 1));
    1
}

/// `CLIManager.open_activate(path)`: the opened tree, or the code to exit with.
pub fn open_activate(path: &str, err: &mut dyn Write) -> Result<DbGeneric, Exit> {
    let file = Path::new(path);
    if !file.is_file() {
        return Err(errordialog(
            err,
            &tr("Family Tree does not exist, as it has been deleted."),
        ));
    }
    if saga_db::utils::lock_path(file).is_file() {
        return Err(errordialog(
            err,
            &tr("Use the --force-unlock option if you are sure that the database is not in use."),
        ));
    }
    let mut db = read_file(file, err)?;
    let title = db.get_dbname().unwrap_or_else(|| path.to_owned());
    post_load_newdb_nongui(&mut db, path, &title);
    Ok(db)
}

/// `CLIDbLoader.read_file`: open the tree, read-only with a warning when the file is not writable.
fn read_file(file: &Path, err: &mut dyn Write) -> Result<DbGeneric, Exit> {
    let readonly = std::fs::metadata(file).is_ok_and(|m| m.permissions().readonly());
    if readonly {
        let _ = writeln!(
            err,
            "{}",
            tr("WARNING: %s").replacen(
                "%s",
                &tr("You do not have write access to the selected file."),
                1
            )
        );
    }
    DbGeneric::load(file, readonly).map_err(|error| match error {
        DbError::Exception(
            DbException::Version(..)
            | DbException::UpgradeRequired(..)
            | DbException::Python(..)
            | DbException::Connection(..)
            | DbException::Supported(..),
        )
        | DbError::NotSagaTree(_) => errordialog(err, &error.to_string()),
        DbError::Storage(msg) => errordialog(err, &msg),
        other => errordialog(
            err,
            &format!(
                "{}\n{}\n\n{other}",
                tr("Low level database corruption detected"),
                tr("Gramps has detected a problem in the underlying database. This can sometimes be repaired from the Family Tree Manager. Select the database and click on the Repair button")
            ),
        ),
    })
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
