//! Port of gramps/cli/grampscli.py: `CLIDbLoader` and `CLIManager`, which open a family tree for the command line
//!
//! [`open_activate`] does what `CLIManager.open_activate` does through `_read_recent_file`, `CLIDbLoader.read_file` and `_post_load_newdb_nongui`. Opening the tree and what follows is `saga_usecases::tree::open`, which the window calls too; here are the messages of the command line: Gramps' dialogs end the session with `sys.exit(1)`, so they print the same message and return the code, and a tree opened read-only is announced by a warning. Not here (`port/notes.md`, M5): the progress bar of `read_file` and the signals of the database state (`signal_change`), which are the GUI's (`saga_app::session`, `saga_usecases::exchange::ProgressUser`); `db_name`, the title Gramps gives the open database, which a Saga tree keeps in its metadata; `do_reg_plugins`, which is `crate::plug`. `startcli` is `crate::arghandler::startcli`.

use std::io::Write;
use std::path::Path;

use saga_db::DbGeneric;
use saga_usecases::tree::{self, OpenError};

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
    let readonly = tree::is_readonly(file);
    let result = tree::open(file, false);
    // Gramps warns before it loads the tree, so also when the loading then fails.
    if readonly && matches!(result, Ok(_) | Err(OpenError::Database(_))) {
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
    match result {
        Ok(tree) => Ok(tree.db),
        Err(OpenError::Locked(_)) => Err(errordialog(
            err,
            &tr("Use the --force-unlock option if you are sure that the database is not in use."),
        )),
        Err(error) => Err(errordialog(err, &error.message())),
    }
}
