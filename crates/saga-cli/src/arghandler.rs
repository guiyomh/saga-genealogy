//! Port of gramps/cli/arghandler.py: carries out a command line session, with `startcli` of gramps/cli/grampscli.py.
//!
//! What Saga has today: family trees as `.saga` files (`-O`, `-C`, `-l`, `-L`, `-t`, `-r`, `-u`, through `crate::clidbman` and `crate::sagacli`), imports into the open tree or, without one, into a database in memory (where Gramps creates a temporary family tree), exports, and the formats Saga reads or writes (`ged`, `gw` and `gramps` in, `ged` and `gramps` out). A tree given to `-O` is a `.saga` path or the title of a recent tree; `-C` creates the `.saga` file at the path given (`port/notes.md`, M5). Reports are those of `crate::plug` (M8), books come later and Saga lists none; the tools Saga runs from the command line are in `crate::tool` (M6). See `port/notes.md`, M3 and M5.

use std::io::Write;
use std::path::Path;

use indexmap::IndexMap;

use saga_db::DbGeneric;
use saga_db::recentfiles::name_matches;
use saga_db::user::NoUser;
use saga_gedcom::options::GedcomOptions;
use saga_usecases::exchange::{self, ExportFormat, Format, WriteError};
use saga_usecases::tree::{OpenError, apply_preferences, saga_path};

use crate::argparser::{ArgParser, abs_user_path};
use crate::clidbman::{CliDbManager, find_locker_name};
use crate::tool::Outcome;
use crate::tr;
use crate::user::User;

/// The `get_extension()` of the import plugins Saga has.
pub const IMPORT_FORMATS: &[&str] = &["ged", "gw", "gramps"];
/// The `get_extension()` of the export plugins Saga has.
pub const EXPORT_FORMATS: &[&str] = &["ged", "gramps"];

/// The code of `sys.exit`.
pub type Exit = i32;

/// `os.path.splitext(fname)[-1][1:].lower()`.
fn extension(fname: &str) -> String {
    let base = saga_model::path::basename(fname);
    let stem_start = base.len() - base.trim_start_matches('.').len();
    match base[stem_start..].rfind('.') {
        Some(i) => base[stem_start + i + 1..].to_lowercase(),
        None => String::new(),
    }
}

/// `_split_options`.
pub fn split_options(options_str: &str) -> indexmap::IndexMap<String, String> {
    let mut name = String::new();
    let mut value = String::new();
    let mut parsing_value = false;
    let mut in_quotes = false;
    let mut in_list = false;
    let mut quote_type = '\0';
    let mut dict = indexmap::IndexMap::new();
    for c in options_str.chars() {
        if !parsing_value {
            if c == '=' {
                parsing_value = true;
            } else {
                name.push(c);
            }
        } else if value.is_empty() && c == '[' {
            in_list = true;
            value.push(c);
        } else if in_list && c == ']' {
            in_list = false;
            value.push(c);
        } else if !in_quotes && (c == '"' || c == '\'') {
            in_quotes = true;
            quote_type = c;
            value.push(c);
        } else if in_quotes && c == quote_type {
            in_quotes = false;
            value.push(c);
        } else if !in_quotes && !in_list && c == ',' {
            dict.insert(std::mem::take(&mut name), std::mem::take(&mut value));
            parsing_value = false;
            in_quotes = false;
            in_list = false;
        } else {
            value.push(c);
        }
    }
    if parsing_value && !in_quotes && !in_list {
        dict.insert(name, value);
    }
    dict
}

/// `ArgHandler(dbstate, parser, sessionmanager)`, in the command line (`gui=False`).
pub struct ArgHandler {
    /// `dbstate.db`.
    pub db: DbGeneric,
    pub user: User,
    pub actions: Vec<(String, String)>,
    pub list: bool,
    pub list_more: bool,
    pub list_table: bool,
    pub database_names: Option<Vec<String>>,
    pub open: Option<String>,
    pub imports: Vec<(String, String)>,
    pub exports: Vec<(String, String)>,
    pub removes: Vec<String>,
    pub force_unlock: bool,
    /// `dbman`.
    pub dbman: CliDbManager,
    /// Saga: what the GEDCOM import and export do beyond Gramps.
    pub gedcom: GedcomOptions,
}

impl ArgHandler {
    /// `ArgHandler(...)`: checks the family tree to open and the files to import and export; `Err` is the code of `sys.exit`.
    pub fn new(
        parser: &ArgParser,
        user: User,
        gedcom: GedcomOptions,
        err: &mut dyn Write,
    ) -> Result<Self, Exit> {
        let mut handler = ArgHandler {
            db: DbGeneric::new(),
            user,
            actions: parser.actions.clone(),
            list: parser.list,
            list_more: parser.list_more,
            list_table: parser.list_table,
            database_names: parser.database_names.clone(),
            open: None,
            imports: Vec::new(),
            exports: Vec::new(),
            removes: parser.removes.clone(),
            force_unlock: parser.force_unlock,
            dbman: CliDbManager::new(),
            gedcom,
        };
        handler.open =
            handler.handle_open_option(parser.open.as_deref(), parser.create.as_deref(), err)?;
        for (value, format) in &parser.imports {
            handler.handle_import_option(value, format.as_deref(), err)?;
        }
        for (value, format) in &parser.exports {
            handler.handle_export_option(value, format.as_deref(), err)?;
        }
        Ok(handler)
    }

    /// `__handle_open_option`: `-O` and `-C`. The tree to open is checked (`check_db`); `-C` creates it, and refuses a tree that exists.
    fn handle_open_option(
        &mut self,
        value: Option<&str>,
        create: Option<&str>,
        err: &mut dyn Write,
    ) -> Result<Option<String>, Exit> {
        let Some(value) = value else {
            return Ok(None);
        };
        let created_path = create.map(|_| {
            saga_path(Path::new(&abs_user_path(value)))
                .to_string_lossy()
                .into_owned()
        });
        let db_path = self.dbman.deduce_db_path(value).or_else(|| {
            created_path
                .clone()
                .filter(|path| Path::new(path).is_file())
        });
        if let Some(db_path) = db_path {
            if !self.check_db(&db_path, self.force_unlock, err) {
                return Err(1);
            }
            if create.is_some() {
                Self::error(
                    err,
                    &tr("Error: Family Tree '%s' already exists.\nThe '-C' option cannot be used.")
                        .replacen("%s", value, 1),
                );
                return Err(1);
            }
            return Ok(Some(db_path));
        }
        if let Some(path) = created_path {
            return match self.dbman.create_new_db_cli(&path) {
                Ok((db_path, _title)) => Ok(Some(db_path)),
                Err(error) => {
                    let message = match &error {
                        OpenError::Exists(path) => format!("{}: file exists", path.display()),
                        _ => error.message(),
                    };
                    Self::error(err, &message);
                    Err(1)
                }
            };
        }
        Self::error(
            err,
            &saga_i18n::own("Error: Input Family Tree \"%s\" does not exist.\nIf GEDCOM, Gramps-xml or grdb, use the -i option to import into a Family Tree instead.")
                .replacen("%s", value, 1),
        );
        Err(1)
    }

    /// `__error`, without an error function: on standard error.
    fn error(err: &mut dyn Write, msg: &str) {
        let _ = writeln!(err, "{msg}");
    }

    /// `check_db`: break the lock with `-u`; refuse a locked tree.
    fn check_db(&self, dbpath: &str, force_unlock: bool, err: &mut dyn Write) -> bool {
        let path = Path::new(dbpath);
        if force_unlock {
            self.dbman.break_lock(path);
        }
        if self.dbman.is_locked(path) {
            Self::error(
                err,
                &format!(
                    "{}\n{}",
                    tr("Database is locked, cannot open it!"),
                    tr("  Info: %s")
                )
                .replacen("%s", &find_locker_name(path), 1),
            );
            return false;
        }
        if self.dbman.needs_recovery(path) {
            Self::error(err, &tr("Database needs recovery, cannot open it!"));
            return false;
        }
        if self.dbman.backend_unavailable(path) {
            Self::error(err, &tr("Database backend unavailable, cannot open it!"));
            return false;
        }
        true
    }

    /// `__handle_import_option`.
    fn handle_import_option(
        &mut self,
        fname: &str,
        format: Option<&str>,
        err: &mut dyn Write,
    ) -> Result<(), Exit> {
        let fullpath = abs_user_path(fname);
        if fname != "-" && !std::path::Path::new(&fullpath).exists() {
            let _ = writeln!(
                err,
                "{}",
                tr("Error: Import file %s not found.").replacen("%s", fname, 1)
            );
            return Err(1);
        }
        let format = format.map_or_else(|| extension(fname), str::to_owned);
        if IMPORT_FORMATS.contains(&format.as_str()) {
            self.imports.push((fname.to_owned(), format));
            Ok(())
        } else {
            let _ = writeln!(
                err,
                "{}",
                tr("Error: Unrecognized type: \"%(format)s\" for import file: %(filename)s")
                    .replace("%(format)s", &format)
                    .replace("%(filename)s", fname)
            );
            Err(1)
        }
    }

    /// `__handle_export_option`.
    fn handle_export_option(
        &mut self,
        fname: &str,
        format: Option<&str>,
        err: &mut dyn Write,
    ) -> Result<(), Exit> {
        let fullpath = if fname == "-" {
            "-".to_owned()
        } else {
            abs_user_path(fname)
        };
        if fname != "-" && std::path::Path::new(&fullpath).exists() {
            let message =
                tr("WARNING: Output file already exists!\nWARNING: It will be overwritten:\n   %s")
                    .replacen("%s", &fullpath, 1);
            let yes = tr("yes");
            let accepted = self.user.prompt(
                &tr("OK to overwrite?"),
                &message,
                &yes,
                &tr("no"),
                Some(&yes),
            );
            if accepted {
                let _ = writeln!(
                    err,
                    "{}",
                    tr("Will overwrite the existing file: %s").replacen("%s", &fullpath, 1)
                );
            } else {
                return Err(1);
            }
        }
        let format = format.map_or_else(|| extension(fname), str::to_owned);
        if EXPORT_FORMATS.contains(&format.as_str()) {
            self.exports.push((fullpath, format));
            Ok(())
        } else {
            let _ = writeln!(
                err,
                "{}",
                tr("ERROR: Unrecognized format for export file %s").replacen("%s", fname, 1)
            );
            Err(1)
        }
    }

    /// `handle_args_cli`, then `cleanup`.
    pub fn handle_args_cli(
        &mut self,
        out: &mut dyn Write,
        err: &mut dyn Write,
    ) -> Result<(), Exit> {
        if self.list {
            let _ = writeln!(
                out,
                "{}",
                tr("List of known Family Trees in your database path\n")
            );
            let mut trees = self.dbman.family_tree_list();
            trees.sort_by_key(|(name, _)| name.to_lowercase());
            for (name, dirname) in trees {
                let selected = self
                    .database_names
                    .as_ref()
                    .is_none_or(|names| names.iter().any(|n| name_matches(n, &name)));
                if selected {
                    let _ = writeln!(
                        out,
                        "{}",
                        tr("%(full_DB_path)s with name \"%(f_t_name)s\"")
                            .replace("%(full_DB_path)s", &dirname)
                            .replace("%(f_t_name)s", &name)
                    );
                }
            }
            return Ok(());
        }
        if !self.removes.is_empty() {
            for name in self.removes.clone() {
                self.dbman.remove_database(&name, &mut self.user, out)?;
            }
            return Ok(());
        }
        if self.list_more {
            self.dbman
                .print_family_tree_summaries(self.database_names.as_deref(), out);
            return Ok(());
        }
        if self.list_table {
            let _ = writeln!(out, "{}", saga_i18n::own("Gramps Family Trees:"));
            let mut summary_list = self
                .dbman
                .family_tree_summary(self.database_names.as_deref());
            let Some(first) = summary_list.first() else {
                return Ok(());
            };
            let family_tree = tr("Family Tree");
            let mut keys: Vec<String> = first.keys().cloned().collect();
            keys.sort();
            let mut line_list = vec![family_tree.clone()];
            line_list.extend(keys.into_iter().filter(|k| *k != family_tree));
            let _ = writeln!(out, "{}", line_list.join("\t"));
            summary_list.sort_by_key(|summary| summary[&family_tree].to_lowercase());
            let quoted = |text: &str| tr("\"%s\"").replacen("%s", text, 1);
            for summary in &summary_list {
                let mut line_list = vec![quoted(&summary[&family_tree])];
                let mut items: Vec<&String> = summary.keys().collect();
                items.sort();
                for item in items {
                    if *item != family_tree {
                        line_list.push(quoted(&summary[item]));
                    }
                }
                let _ = writeln!(out, "{}", line_list.join("\t"));
            }
            return Ok(());
        }
        self.open_action(err)?;
        self.import_action(err)?;
        let mut failed = false;
        for (action, op_string) in self.actions.clone() {
            let _ = writeln!(
                err,
                "{}",
                tr("Performing action: %s.").replacen("%s", &action, 1)
            );
            if !op_string.is_empty() {
                let _ = writeln!(
                    err,
                    "{}",
                    tr("Using options string: %s").replacen("%s", &op_string, 1)
                );
            }
            failed |= !self.cl_action(&action, &op_string, out, err)?;
        }
        for (filename, format) in self.exports.clone() {
            let _ = writeln!(
                err,
                "{}",
                tr("Exporting: file %(filename)s, format %(format)s.")
                    .replace("%(filename)s", &filename)
                    .replace("%(format)s", &format)
            );
            failed |= !self.cl_export(&filename, &format);
        }
        self.cleanup(err)?;
        // What failed was said as Gramps says it, and the rest was done as Gramps does it; the code tells a script that not all of it succeeded (`port/notes.md`, M9).
        if failed { Err(1) } else { Ok(()) }
    }

    /// `cleanup`: close the database; a storage error met since the last commit is reported (`port/notes.md`, M5).
    fn cleanup(&mut self, err: &mut dyn Write) -> Result<(), Exit> {
        let _ = writeln!(err, "{}", tr("Cleaning up."));
        if let Err(error) = self.db.close() {
            let _ = writeln!(err, "{error}");
            return Err(1);
        }
        Ok(())
    }

    /// `__open_action`: open the tree of `-O` or `-C`.
    fn open_action(&mut self, err: &mut dyn Write) -> Result<(), Exit> {
        let Some(path) = self.open.clone() else {
            return Ok(());
        };
        match crate::sagacli::open_activate(&path, err) {
            Ok(db) => {
                self.db = db;
                let _ = writeln!(err, "{}", tr("Opened successfully!"));
                Ok(())
            }
            Err(_) => {
                // Gramps' bare `except:` catches the `sys.exit(1)` of the loader's dialog.
                let _ = writeln!(err, "{}", tr("Error opening the file."));
                let _ = writeln!(err, "{}", tr("Exiting..."));
                Err(1)
            }
        }
    }

    /// `__import_action`: the imports go into the open tree or, without one, into a database in memory, where Gramps makes a temporary family tree.
    fn import_action(&mut self, err: &mut dyn Write) -> Result<(), Exit> {
        if self.imports.is_empty() {
            return Ok(());
        }
        if self.open.is_none() {
            // Gramps opens its temporary tree as any other (`open_activate`).
            apply_preferences(&mut self.db);
            let _ = writeln!(err, "{}", tr("Created empty Family Tree successfully"));
        }
        for (filename, format) in self.imports.clone() {
            let _ = writeln!(
                err,
                "{}",
                tr("Importing: file %(filename)s, format %(format)s.")
                    .replace("%(filename)s", &filename)
                    .replace("%(format)s", &format)
            );
            self.cl_import(&filename, &format, err)?;
        }
        Ok(())
    }

    /// `cl_import`: the importer of the format (`exchange::import_data`), and what it says as the command line's user shows it.
    pub fn cl_import(
        &mut self,
        filename: &str,
        format: &str,
        err: &mut dyn Write,
    ) -> Result<(), Exit> {
        let Some(format) = Format::from_extension(format) else {
            return Ok(());
        };
        let user = Box::new(NoUser);
        let imported =
            exchange::import_data(&mut self.db, filename, format, None, self.gedcom, user);
        for (title, text) in &imported.warnings {
            self.user.warn(title, text);
        }
        for (title, text) in &imported.errors {
            self.user.notify_error(title, text);
        }
        if let Some((message, errors)) = &imported.report {
            self.user.info(message, errors);
        }
        if let Some(exception) = imported.exception {
            // Gramps lets the exception out, and Python ends with its traceback.
            let _ = writeln!(err, "{exception}");
            return Err(1);
        }
        Ok(())
    }

    /// `cl_export`: the writer of the format (`exchange::write_file`), on the whole tree, and its error as the command line's user shows it. Whether the file was written.
    pub fn cl_export(&mut self, filename: &str, format: &str) -> bool {
        let Some(format) = ExportFormat::from_extension(format) else {
            return true;
        };
        let result =
            exchange::write_file(&self.db, filename, format, true, self.gedcom, &mut NoUser);
        match result {
            Ok(()) => return true,
            // `exportxml.py` gives the two messages as one, `exportgedcom.py` as a title and a text.
            Err(WriteError::File(title, text)) if format == ExportFormat::GrampsXml => {
                self.user.notify_error(&format!("{title}\n{text}"), "");
            }
            Err(WriteError::File(title, text)) => self.user.notify_error(&title, &text),
            Err(WriteError::Database(message)) => self.user.notify_db_error(&message),
        }
        // Gramps shows the error and ends with 0: a script could not tell that nothing was written (`port/notes.md`, M9).
        false
    }

    /// `cl_action`: whether the action succeeded; `Err` is Gramps' own `sys.exit`. The reports are those Saga makes (`saga_reports::registry`, `crate::plug`); the books are those of `books.xml` in the user data directory (`saga_reports::report::book`). The tools are those of `crate::tool`.
    pub fn cl_action(
        &mut self,
        action: &str,
        options_str: &str,
        out: &mut dyn Write,
        err: &mut dyn Write,
    ) -> Result<bool, Exit> {
        let mut names = String::new();
        // A name that is not one of Saga's ends the command with a code that is not 0, as a failure does; no name at all is the way to ask for the list (`port/notes.md`, M9).
        let mut unknown = false;
        let msg = match action {
            "report" => {
                let mut dict = split_options(options_str);
                let name = dict.shift_remove("name");
                let cl_list: Vec<_> = saga_reports::registry::get_reg_reports(false)
                    .into_iter()
                    .filter(|p| p.implemented())
                    .collect();
                let msg = match name.filter(|n| !n.is_empty()) {
                    Some(name) => {
                        if let Some(pdata) = cl_list.iter().find(|p| p.id == name) {
                            return Ok(crate::plug::cl_report(&self.db, pdata, dict, out, err));
                        }
                        unknown = true;
                        tr("Unknown report name.")
                    }
                    None => {
                        tr("Report name not given. Please use one of %(donottranslate)s=reportname")
                            .replace("%(donottranslate)s", "[-p|--options] name")
                    }
                };
                let mut sorted = cl_list;
                sorted.sort_by_key(|p| p.id.to_lowercase());
                for pdata in sorted {
                    let id = pdata.id;
                    if id.chars().count() <= 25 {
                        let pad = " ".repeat(26 - id.chars().count());
                        names.push_str(&format!("   {id}{pad}- {}\n", pdata.name()));
                    } else {
                        names.push_str(&format!("   {id}\t- {}\n", pdata.name()));
                    }
                }
                msg
            }
            "book" => {
                let mut dict = split_options(options_str);
                let name = dict.shift_remove("name");
                let db = &self.db;
                let mut book_list =
                    match saga_reports::report::book::BookList::new("books.xml", &|item| {
                        saga_reports::report::book::book_item(
                            db,
                            item,
                            &saga_reports::report::options::report_options_file(),
                        )
                    }) {
                        Ok(list) => list,
                        Err(exception) => {
                            // An error Gramps' book parser lets escape ends the command.
                            let _ = writeln!(err, "{exception}");
                            return Err(1);
                        }
                    };
                // `if name:`: an empty name is no name.
                let msg = match name.filter(|n| !n.is_empty()) {
                    Some(name) => {
                        if let Some(book) = book_list.take_book(&name) {
                            return Ok(crate::plug::cl_book(&self.db, &name, book, dict, out, err));
                        }
                        unknown = true;
                        tr("Unknown book name.")
                    }
                    None => {
                        tr("Book name not given. Please use one of %(donottranslate)s=bookname.")
                            .replace("%(donottranslate)s", "[-p|--options] name")
                    }
                };
                for name in book_list.get_book_names() {
                    names.push_str(&format!("   {name}\n"));
                }
                msg
            }
            "tool" => {
                let chunks: Vec<&str> = options_str.split(',').collect();
                let valid = chunks.iter().all(|c| c.split('=').count() == 2);
                // `dict([tuple(chunk.split("=")) ...])`: the last value of a key, at the place of its first.
                let mut dict: IndexMap<String, String> = IndexMap::new();
                if valid {
                    for chunk in &chunks {
                        let (key, value) = chunk.split_once('=').unwrap_or_default();
                        dict.insert(key.to_owned(), value.to_owned());
                    }
                } else {
                    let _ = writeln!(err, "{}", tr("Ignoring invalid options string."));
                }
                let name = dict.shift_remove("name");
                names = crate::tool::tool_names();
                match name.filter(|n| !n.is_empty()) {
                    Some(name) => {
                        match crate::tool::cli_tool(
                            &mut self.db,
                            &mut self.user,
                            &name,
                            dict,
                            out,
                            err,
                        ) {
                            Outcome::Done => return Ok(true),
                            Outcome::Failed => return Ok(false),
                            Outcome::Unknown => {}
                        }
                        unknown = true;
                        tr("Unknown tool name.")
                    }
                    None => {
                        tr("Tool name not given. Please use one of %(donottranslate)s=toolname.")
                            .replace("%(donottranslate)s", "[-p|--options] name")
                    }
                }
            }
            _ => {
                let _ = writeln!(
                    err,
                    "{}",
                    tr("Unknown action: %s.").replacen("%s", action, 1)
                );
                return Err(1);
            }
        };
        let _ = writeln!(
            err,
            "{}",
            tr("%s\n Available names are:").replacen("%s", &msg, 1)
        );
        let _ = write!(err, "{names}");
        Ok(!unknown)
    }
}

/// `startcli(errors, argparser)`: the code the session exits with.
pub fn startcli(
    parser: &ArgParser,
    user: User,
    gedcom: GedcomOptions,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Exit {
    if let Some((title, details)) = parser.errors.first() {
        let _ = writeln!(
            err,
            "{}",
            tr("Error encountered in argument parsing: %s").replacen("%s", title, 1)
        );
        let _ = writeln!(err, "{}", tr("  Details: %s").replacen("%s", details, 1));
        return 1;
    }
    let mut handler = match ArgHandler::new(parser, user, gedcom, err) {
        Ok(handler) => handler,
        Err(code) => return code,
    };
    match handler.handle_args_cli(out, err) {
        Ok(()) => 0,
        Err(code) => code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(action: &str, options: &str) -> String {
        let parser = ArgParser::default();
        let user = User::with_io(false, true, Box::new(std::io::sink()), Box::new(|| None));
        let mut handler =
            ArgHandler::new(&parser, user, GedcomOptions::gramps(), &mut std::io::sink())
                .expect("handler");
        let mut err = Vec::new();
        handler
            .cl_action(action, options, &mut std::io::sink(), &mut err)
            .expect("action");
        String::from_utf8(err).expect("utf-8")
    }

    /// `if name:` in `cl_action`: `name=` gives no name.
    #[test]
    fn empty_name_is_no_name() {
        assert!(action("report", "name=").starts_with("Report name not given."));
        assert!(action("book", "name=").starts_with("Book name not given."));
        assert!(action("tool", "name=").starts_with("Tool name not given."));
        assert!(action("report", "name=x").starts_with("Unknown report name."));
        assert!(action("tool", "name=x").starts_with("Unknown tool name."));
    }

    /// A tool's options are `key=value` pairs; anything else is ignored with a message.
    #[test]
    fn tool_without_options_is_ignored() {
        assert_eq!(
            action("tool", ""),
            format!(
                "Ignoring invalid options string.\nTool name not given. Please use one of [-p|--options] name=toolname.\n Available names are:\n{}",
                crate::tool::tool_names()
            )
        );
    }

    #[test]
    fn split_options_keeps_quotes_and_lists() {
        let dict = split_options("name=x,off=[a,b],title='c,d'");
        assert_eq!(dict["name"], "x");
        assert_eq!(dict["off"], "[a,b]");
        assert_eq!(dict["title"], "'c,d'");
    }
}
