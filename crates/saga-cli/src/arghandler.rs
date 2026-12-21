//! Port of gramps/cli/arghandler.py: carries out a command line session, with `startcli` of gramps/cli/grampscli.py.
//!
//! What Saga has today: imports into a database in memory (where Gramps creates a temporary family tree), exports, and the formats Saga reads or writes (`ged`, `gw` and `gramps` in, `ged` and `gramps` out). Family trees on disk come with the storage (M5): until then Saga knows no family tree, and behaves as Gramps does with an empty database directory, except `-C`, which says it cannot create one. Reports, tools and books come with M8: Saga lists none. See `port/notes.md`, M3.

use std::io::Write;

use saga_db::DbGeneric;
use saga_gedcom::options::GedcomOptions;

use crate::argparser::{ArgParser, abs_user_path};
use crate::tr;
use crate::user::User;

/// The `get_extension()` of the import plugins Saga has.
pub const IMPORT_FORMATS: &[&str] = &["ged", "gw", "gramps"];
/// The `get_extension()` of the export plugins Saga has.
pub const EXPORT_FORMATS: &[&str] = &["ged", "gramps"];

/// `NAME_FILE` (gramps/cli/clidbman.py).
pub const NAME_FILE: &str = "name.txt";

/// The code of `sys.exit`.
pub type Exit = i32;

/// `os.path.splitext(fname)[-1][1:].lower()`.
fn extension(fname: &str) -> String {
    let base = fname.rsplit('/').next().unwrap_or(fname);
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

    /// `__handle_open_option`. Saga knows no family tree yet (M5).
    fn handle_open_option(
        &mut self,
        value: Option<&str>,
        create: Option<&str>,
        err: &mut dyn Write,
    ) -> Result<Option<String>, Exit> {
        let Some(value) = value else {
            return Ok(None);
        };
        let fullpath = abs_user_path(value);
        let is_tree = std::path::Path::new(&fullpath).join(NAME_FILE).is_file();
        if is_tree || create.is_some() {
            let _ = writeln!(
                err,
                "Saga: family trees on disk are not ported yet; use -i to import a file."
            );
            return Err(1);
        }
        let _ = writeln!(
            err,
            "{}",
            tr("Error: Input Family Tree \"%s\" does not exist.\nIf GEDCOM, Gramps-xml or grdb, use the -i option to import into a Family Tree instead.")
                .replacen("%s", value, 1)
        );
        Err(1)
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

    /// `__error` of `clidbman._errordialog`, printed on standard output.
    fn dbman_error(out: &mut dyn Write, title: &str, message: &str) {
        let _ = writeln!(
            out,
            "{}",
            tr("ERROR: %(title)s \n       %(message)s")
                .replace("%(title)s", title)
                .replace("%(message)s", message)
        );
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
            return Ok(());
        }
        if !self.removes.is_empty() {
            for name in self.removes.clone() {
                Self::dbman_error(
                    out,
                    "Family tree not found",
                    &format!("No matching family tree found: '{name}'"),
                );
            }
            return Ok(());
        }
        if self.list_more {
            let _ = writeln!(out, "{}", tr("Gramps Family Trees:"));
            return Ok(());
        }
        if self.list_table {
            let _ = writeln!(out, "{}", tr("Gramps Family Trees:"));
            return Ok(());
        }
        self.import_action(err)?;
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
            self.cl_action(&action, &op_string, err)?;
        }
        for (filename, format) in self.exports.clone() {
            let _ = writeln!(
                err,
                "{}",
                tr("Exporting: file %(filename)s, format %(format)s.")
                    .replace("%(filename)s", &filename)
                    .replace("%(format)s", &format)
            );
            self.cl_export(&filename, &format);
        }
        let _ = writeln!(err, "{}", tr("Cleaning up."));
        Ok(())
    }

    /// `__import_action`: the imports go into a database in memory, where Gramps makes a temporary family tree.
    fn import_action(&mut self, err: &mut dyn Write) -> Result<(), Exit> {
        if self.imports.is_empty() {
            return Ok(());
        }
        if self.open.is_none() {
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

    /// `cl_import`.
    pub fn cl_import(
        &mut self,
        filename: &str,
        format: &str,
        err: &mut dyn Write,
    ) -> Result<(), Exit> {
        match format {
            "ged" => {
                let outcome = saga_gedcom::importgedcom::import_data_with(
                    &mut self.db,
                    filename,
                    self.gedcom,
                );
                for (title, text) in &outcome.warnings {
                    self.user.warn(title, text);
                }
                for (title, text) in &outcome.notify_error {
                    self.user.notify_error(title, text);
                }
                if let Some(report) = &outcome.report {
                    self.user.info(&report.message, &report.errors);
                }
            }
            "gw" => {
                let outcome = saga_gedcom::importgeneweb::import_data(&mut self.db, filename);
                for (title, text) in &outcome.notify_error {
                    self.user.notify_error(title, text);
                }
                if let Some(exception) = outcome.exception {
                    // Gramps lets the exception out, and Python ends with its traceback.
                    let _ = writeln!(err, "{exception}");
                    return Err(1);
                }
            }
            "gramps" => {
                let options = saga_xml::importxml::ImportOptions::default();
                match saga_xml::importxml::import_data(&mut self.db, filename, &options) {
                    Ok(info) => {
                        for (title, text) in &info.messages {
                            self.user.warn(title, text);
                        }
                    }
                    Err(
                        saga_xml::importxml::ImportError::Open(a, b)
                        | saga_xml::importxml::ImportError::Gramps(a, b)
                        | saga_xml::importxml::ImportError::Read(a, b),
                    ) => {
                        self.user.notify_error(&a, &b);
                    }
                    Err(saga_xml::importxml::ImportError::Uncaught(msg)) => {
                        let _ = writeln!(err, "{msg}");
                        return Err(1);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// `cl_export`.
    pub fn cl_export(&mut self, filename: &str, format: &str) {
        match format {
            "ged" => {
                let outcome =
                    saga_gedcom::exportgedcom::export_data_with(&self.db, filename, self.gedcom);
                for error in &outcome.errors {
                    // `notify_error(title, message)`, which Saga's outcome keeps as one text.
                    let (title, text) = error.split_once('\n').unwrap_or((error, ""));
                    self.user.notify_error(title, text);
                }
            }
            "gramps" => {
                if let Err(error) = saga_xml::exportxml::export_data(&self.db, filename, true) {
                    match error {
                        saga_xml::exportxml::ExportError::Write(m1, m2) => {
                            self.user.notify_error(&format!("{m1}\n{m2}"), "");
                        }
                        saga_xml::exportxml::ExportError::Db(msg) => {
                            self.user.notify_db_error(&msg)
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// `cl_action`. Saga has no report, tool or book yet (M8): the lists of names are empty.
    pub fn cl_action(
        &mut self,
        action: &str,
        options_str: &str,
        err: &mut dyn Write,
    ) -> Result<(), Exit> {
        let msg = match action {
            "report" | "book" => {
                let mut dict = split_options(options_str);
                let name = dict.shift_remove("name");
                let (unknown, missing) = if action == "report" {
                    (
                        "Unknown report name.",
                        "Report name not given. Please use one of %(donottranslate)s=reportname",
                    )
                } else {
                    (
                        "Unknown book name.",
                        "Book name not given. Please use one of %(donottranslate)s=bookname.",
                    )
                };
                // `if name:`: an empty name is no name.
                match name.filter(|n| !n.is_empty()) {
                    Some(_) => tr(unknown),
                    None => tr(missing).replace("%(donottranslate)s", "[-p|--options] name"),
                }
            }
            "tool" => {
                let chunks: Vec<&str> = options_str.split(',').collect();
                let valid = chunks.iter().all(|c| c.split('=').count() == 2);
                let name = if valid {
                    chunks
                        .iter()
                        .rev()
                        .find_map(|c| c.strip_prefix("name=").map(str::to_owned))
                } else {
                    let _ = writeln!(err, "{}", tr("Ignoring invalid options string."));
                    None
                };
                match name.filter(|n| !n.is_empty()) {
                    Some(_) => tr("Unknown tool name."),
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
        Ok(())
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
            .cl_action(action, options, &mut err)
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
            "Ignoring invalid options string.\nTool name not given. Please use one of [-p|--options] name=toolname.\n Available names are:\n"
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
