//! Port of gramps/cli/argparser.py: reads the command line and decides between a graphical and a command line session.
//!
//! Where Gramps calls `sys.exit` while parsing, [`ArgParser::exit`] holds the code and the parse stops. The options that read or reset the preferences (`-s`, `-c`, `-D`) work on Saga's preferences and directories (`saga_calc::config`), which are Saga's own, not Gramps'; see `port/notes.md`, M6.

use std::io::Write;

use saga_calc::cast::get_type_converter;
use saga_calc::config::{UserDirs, config, user_dirs};
use saga_calc::pyconv::PyException;
use saga_calc::pyvalue::PyValue;

use crate::getopt::{GetoptError, getopt};
use crate::tr;

/// `SHORTOPTS` (gramps/gen/const.py).
pub const SHORTOPTS: &str = "O:U:P:C:i:e:f:a:p:d:c:r:lLthuv?syqSD:";

/// `LONGOPTS` (gramps/gen/const.py). Gramps writes `"list" "name="`, which Python joins into one option, `listname=`: kept.
pub const LONGOPTS: &[&str] = &[
    "action=",
    "class=",
    "config=",
    "debug=",
    "default=",
    "display=",
    "disable-sound",
    "disable-crash-dialog",
    "enable-sound",
    "espeaker=",
    "export=",
    "force-unlock",
    "format=",
    "gdk-debug=",
    "gdk-no-debug=",
    "gtk-debug=",
    "gtk-no-debug=",
    "gtk-module=",
    "g-fatal-warnings",
    "help",
    "import=",
    "load-modules=",
    "listname=",
    "oaf-activate-iid=",
    "oaf-ior-fd=",
    "oaf-private",
    "open=",
    "username=",
    "password=",
    "create=",
    "options=",
    "safe",
    "screen=",
    "show",
    "sm-client-id=",
    "sm-config-prefix=",
    "sm-disable",
    "sync",
    "remove=",
    "usage",
    "version",
    "yes",
    "quiet",
];

/// The msgid of `_HELP`.
const HELP: &str = "\nUsage: gramps [OPTION...]\n  --load-modules=MODULE1,MODULE2,...     Dynamic modules to load\n\nHelp options\n  -?, --help                             Show this help message\n  --usage                                Display brief usage message\n\nApplication options\n  -O, --open=FAMILY_TREE                 Open Family Tree\n  -U, --username=USERNAME                Database username\n  -P, --password=PASSWORD                Database password\n  -C, --create=FAMILY_TREE               Create on open if new Family Tree\n  -i, --import=FILENAME                  Import file\n  -e, --export=FILENAME                  Export file\n  -r, --remove=FAMILY_TREE_PATTERN       Remove matching Family Tree(s) (use regular expressions)\n  -f, --format=FORMAT                    Specify Family Tree format\n  -a, --action=ACTION                    Specify action\n  -p, --options=OPTIONS_STRING           Specify options\n  -d, --debug=LOGGER_NAME                Enable debug logs\n  -l [FAMILY_TREE_PATTERN...]            List Family Trees\n  -L [FAMILY_TREE_PATTERN...]            List Family Trees in Detail\n  -t [FAMILY_TREE_PATTERN...]            List Family Trees, tab delimited\n  -u, --force-unlock                     Force unlock of Family Tree\n  -s, --show                             Show config settings\n  -c, --config=[config.setting[:value]]  Set config setting(s) and start Gramps\n  -y, --yes                              Don't ask to confirm dangerous actions (non-GUI mode only)\n  -q, --quiet                            Suppress progress indication output (non-GUI mode only)\n  -v, --version                          Show versions\n  -S, --safe                             Start Gramps in 'Safe mode'\n                                          (temporarily use default settings)\n  -D, --default=[APXFE]                  Reset settings to default;\n                 A - addons are cleared\n                 P - Preferences to default\n                 X - Books are cleared, reports and tool settings to default\n                 F - filters are cleared\n                 E - Everything is set to default or cleared\n";
/// The msgid of `_USAGE`.
const USAGE: &str = "\nExample of usage of Gramps command line interface\n\n1. To import four databases (whose formats can be determined from their names)\nand then check the resulting database for errors, one may type:\ngramps -i file1.ged -i file2.gpkg -i ~/db3.gramps -i file4.wft -a tool -p name=check.\n\n2. To explicitly specify the formats in the above example, append filenames with appropriate -f options:\ngramps -i file1.ged -f gedcom -i file2.gpkg -f gramps-pkg -i ~/db3.gramps -f gramps -i file4.wft -f wft -a tool -p name=check.\n\n3. To record the database resulting from all imports, supply -e flag\n(use -f if the filename does not allow Gramps to guess the format):\ngramps -i file1.ged -i file2.gpkg -e ~/new-package -f gramps-pkg\n\n4. To save any error messages of the above example into files outfile and errfile, run:\ngramps -i file1.ged -i file2.dpkg -e ~/new-package -f gramps-pkg >outfile 2>errfile\n\n5. To import three databases and start interactive Gramps session with the result:\ngramps -i file1.ged -i file2.gpkg -i ~/db3.gramps\n\n6. To open a database and, based on that data, generate timeline report in PDF format\nputting the output into the my_timeline.pdf file:\ngramps -O 'Family Tree 1' -a report -p name=timeline,off=pdf,of=my_timeline.pdf\n\n7. To generate a summary of a database:\ngramps -O 'Family Tree 1' -a report -p name=summary\n\n8. Listing report options\nUse the name=timeline,show=all to find out about all available options for the timeline report.\nTo find out details of a particular option, use show=option_name , e.g. name=timeline,show=off string.\nTo learn about available report names, use name=show string.\n\n9. To convert a Family Tree on the fly to a .gramps xml file:\ngramps -O 'Family Tree 1' -e output.gramps -f gramps\n\n10. To generate a web site into an other locale (in german):\nLANGUAGE=de_DE; LANG=de_DE.UTF-8 gramps -O 'Family Tree 1' -a report -p name=navwebpage,target=/../de\n\n11. Finally, to start normal interactive session type:\ngramps\n\nNote: These examples are for bash shell.\nSyntax may be different for other shells and for Windows.\n";

/// An error of the parse: (title, message).
pub type ArgError = (String, String);

/// `ArgParser(args)`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArgParser {
    pub args: Vec<String>,
    pub open_gui: Option<String>,
    pub open: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub exports: Vec<(String, Option<String>)>,
    pub actions: Vec<(String, String)>,
    pub imports: Vec<(String, Option<String>)>,
    pub removes: Vec<String>,
    pub imp_db_path: Option<String>,
    pub list: bool,
    pub list_more: bool,
    pub list_table: bool,
    pub database_names: Option<Vec<String>>,
    pub help: bool,
    pub usage: bool,
    pub force_unlock: bool,
    pub create: Option<String>,
    pub quiet: bool,
    pub auto_accept: bool,
    pub errors: Vec<ArgError>,
    /// Saga: the code Gramps gives `sys.exit` during the parse, which then stops.
    pub exit: Option<i32>,
}

/// `os.path.abspath(os.path.expanduser(path))`.
pub fn abs_user_path(path: &str) -> String {
    let home = saga_db::file::process_home();
    let expanded = saga_model::path::expanduser(path, home.as_deref());
    saga_db::file::abspath(&expanded)
}

/// Python's `OSError.strerror` and `OSError.errno`: the system's message without Rust's ` (os error N)`, and its number. Opening a file on Windows, Python gives the names and numbers of C, not those of the system.
fn os_error(err: &std::io::Error) -> (String, String) {
    if cfg!(windows) {
        let known = match err.kind() {
            std::io::ErrorKind::NotFound => Some(("No such file or directory", "2")),
            std::io::ErrorKind::PermissionDenied => Some(("Permission denied", "13")),
            _ => None,
        };
        if let Some((text, number)) = known {
            return (text.to_owned(), number.to_owned());
        }
    }
    let mut text = err.to_string();
    if let Some(end) = text.rfind(" (os error ") {
        text.truncate(end);
    }
    let number = err
        .raw_os_error()
        .map_or("None".to_owned(), |n| n.to_string());
    (text, number)
}

impl ArgParser {
    /// `ArgParser(args)`: `args[0]` is the program; what Gramps prints goes to `out` (standard output) and `err` (standard error).
    pub fn new(args: Vec<String>, out: &mut dyn Write, err: &mut dyn Write) -> Self {
        let mut parser = ArgParser {
            args,
            ..Self::default()
        };
        parser.parse_args(out, err);
        parser
    }

    /// `parse_args`.
    fn parse_args(&mut self, out: &mut dyn Write, err: &mut dyn Write) {
        let rest: Vec<String> = self.args.iter().skip(1).cloned().collect();
        let (mut options, mut leftargs) = match getopt(&rest, SHORTOPTS, LONGOPTS) {
            Ok(parsed) => parsed,
            Err(getopt_error) => {
                let error = self.construct_error(
                    "Type saga --help for an overview of commands, or read the manual pages.",
                    Some(&getopt_error),
                );
                self.errors.push(error);
                return;
            }
        };
        if !leftargs.is_empty() {
            for (option, _) in &options {
                if ["-L", "-l", "-t"].contains(&option.as_str()) {
                    self.database_names = Some(std::mem::take(&mut leftargs));
                }
            }
        }
        if let Some(first) = leftargs.first() {
            self.open_gui = Some(first.clone());
            let _ = writeln!(
                err,
                "{}",
                tr("Trying to open: %s ...").replacen("%s", first, 1)
            );
            if options
                .iter()
                .any(|(o, _)| o == "-u" || o == "--force-unlock")
            {
                self.force_unlock = true;
            }
            return;
        }
        let mut cleandbg: Vec<usize> = Vec::new();
        let mut need_to_quit = false;
        for opt_ix in 0..options.len() {
            let (option, value) = options[opt_ix].clone();
            let next = options
                .get(opt_ix + 1)
                .map(|(o, v)| (o.as_str(), v.clone()));
            match option.as_str() {
                "-O" | "--open" => self.open = Some(value),
                "-C" | "--create" => self.create = Some(value),
                "-U" | "--username" => self.username = Some(value),
                "-P" | "--password" => self.password = Some(value),
                "-i" | "--import" => {
                    let format = next
                        .filter(|(o, _)| *o == "-f" || *o == "--format")
                        .map(|(_, v)| v);
                    self.imports.push((value, format));
                }
                "-r" | "--remove" => self.removes.push(value),
                "-e" | "--export" => {
                    let format = next
                        .filter(|(o, _)| *o == "-f" || *o == "--format")
                        .map(|(_, v)| v);
                    let abs_name = abs_user_path(&value);
                    if !std::path::Path::new(&abs_name).exists() {
                        let probe = std::fs::File::create(&abs_name)
                            .and_then(|_| std::fs::remove_file(&abs_name));
                        if let Err(e) = probe {
                            let (strerr, errno) = os_error(&e);
                            let message =
                                tr("WARNING: %(strerr)s (errno=%(errno)s):\nWARNING: %(name)s\n")
                                    .replace("%(strerr)s", &strerr)
                                    .replace("%(errno)s", &errno)
                                    .replace("%(name)s", &abs_name);
                            let _ = writeln!(out, "{message}");
                            self.exit = Some(1);
                            return;
                        }
                    }
                    self.exports.push((value, format));
                }
                "-a" | "--action" => {
                    if !["report", "tool", "book"].contains(&value.as_str()) {
                        let _ = writeln!(
                            err,
                            "{}",
                            tr("Unknown action: %s. Ignoring.").replacen("%s", &value, 1)
                        );
                        continue;
                    }
                    let options_str = next
                        .filter(|(o, _)| *o == "-p" || *o == "--options")
                        .map(|(_, v)| v)
                        .unwrap_or_default();
                    self.actions.push((value, options_str));
                }
                "-d" | "--debug" => {
                    // Gramps also raises the level of the logger it names; Saga has no loggers yet.
                    let _ = writeln!(err, "{} {value}", tr("setup debugging"));
                    cleandbg.push(opt_ix);
                }
                "-l" => self.list = true,
                "-L" => self.list_more = true,
                "-t" => self.list_table = true,
                "-s" | "--show" => {
                    let cfg = config();
                    let _ = writeln!(
                        out,
                        "{}",
                        saga_i18n::own("Gramps config settings from %s:").replacen(
                            "%s",
                            &cfg.filename,
                            1
                        )
                    );
                    // Gramps prints the option's value, not the setting's.
                    let shown = PyValue::from(value.as_str()).repr();
                    for (sect, settings) in cfg.data.iter() {
                        for (setting, _) in settings.iter() {
                            let _ = writeln!(out, "{sect}.{setting}={shown}");
                        }
                        let _ = writeln!(out);
                    }
                    self.exit = Some(0);
                    return;
                }
                "-c" | "--config" => {
                    match config_option(&value, err) {
                        Ok(quit) => need_to_quit |= quit,
                        Err(message) => {
                            // Gramps stops with a traceback.
                            let _ = writeln!(err, "{message}");
                            self.exit = Some(1);
                            return;
                        }
                    }
                    cleandbg.push(opt_ix);
                }
                "-D" | "--default" => {
                    reset_to_default(&value, user_dirs());
                    self.exit = Some(0);
                    return;
                }
                "-h" | "-?" | "--help" => self.help = true,
                "-u" | "--force-unlock" => self.force_unlock = true,
                "--usage" => self.usage = true,
                "-y" | "--yes" => self.auto_accept = true,
                "-q" | "--quiet" => self.quiet = true,
                "-S" | "--safe" => cleandbg.push(opt_ix),
                _ => {}
            }
        }
        for ind in cleandbg.into_iter().rev() {
            options.remove(ind);
        }
        if !options.is_empty()
            && self.open.is_none()
            && self.imports.is_empty()
            && self.removes.is_empty()
            && !(self.list || self.list_more || self.list_table || self.help)
        {
            let error = self.construct_error(
                "To use in the command-line mode, supply at least one input file to process.",
                None,
            );
            self.errors.push(error);
        }
        if need_to_quit {
            self.exit = Some(0);
        }
    }

    /// `construct_error`.
    pub fn construct_error(
        &self,
        suggestion_message: &str,
        error: Option<&GetoptError>,
    ) -> ArgError {
        let cli_args = format!("[ {} ]", self.args[1..].join(" "));
        let error_message = "Error parsing the arguments: %s \n";
        let mut translated =
            tr(&format!("{error_message}{suggestion_message}")).replacen("%s", &cli_args, 1);
        if let Some(error) = error {
            translated = format!("{error}\n{translated}");
        }
        (tr("Error parsing the arguments"), translated)
    }

    /// `need_gui`.
    pub fn need_gui(&mut self) -> bool {
        if !self.errors.is_empty() {
            return false;
        }
        if !self.removes.is_empty() {
            return false;
        }
        if self.list || self.list_more || self.list_table || self.help {
            return false;
        }
        if self.open_gui.is_some() {
            return true;
        }
        if self.open.is_some() || !self.imports.is_empty() {
            if !self.exports.is_empty() || !self.actions.is_empty() {
                return false;
            } else if self.create.is_some() {
                if self.open.is_some() {
                    return true;
                }
                self.open = self.create.clone();
                return false;
            }
            return true;
        }
        true
    }

    /// `print_help`: the text Gramps prints before `sys.exit(0)`, if `--help` was given.
    pub fn help_text(&self) -> Option<String> {
        self.help.then(|| saga_i18n::own(HELP))
    }

    /// `print_usage`: the text Gramps prints before `sys.exit(0)`, if `--usage` was given.
    pub fn usage_text(&self) -> Option<String> {
        self.usage.then(|| saga_i18n::own(USAGE))
    }
}

/// `-c config.setting[:value]`: show a setting and, with a value, change it (`DEFAULT` for its default). `Ok(true)` when Gramps must quit after the parse; `Err` for the exceptions Gramps does not catch.
fn config_option(value: &str, err: &mut dyn Write) -> Result<bool, PyException> {
    if value.is_empty() {
        return Ok(false);
    }
    let (cfg_name, new_value) = match value.split_once(':') {
        Some((name, new)) => (name, Some(new)),
        None => (value, None),
    };
    let mut cfg = config();
    if !cfg.has_default(cfg_name) {
        let _ = writeln!(
            err,
            "{}",
            saga_i18n::own("Gramps: no such config setting: '%s'").replacen("%s", cfg_name, 1)
        );
        return Ok(true);
    }
    let setting_value = cfg
        .get(cfg_name)
        .map_err(|e| format!("AttributeError: {e}"))?;
    let _ = writeln!(
        err,
        "{}",
        saga_i18n::own("Current Gramps config setting: %(name)s:%(value)s")
            .replacen("%(name)s", cfg_name, 1)
            .replacen("%(value)s", &setting_value.repr(), 1)
    );
    let Some(new_value) = new_value else {
        return Ok(true);
    };
    let new_value = if new_value == "DEFAULT" || new_value == tr("DEFAULT") {
        cfg.get_default(cfg_name)
            .map_err(|e| format!("AttributeError: {e}"))?
    } else {
        get_type_converter(&setting_value)
            .ok_or_else(|| "TypeError: 'NoneType' object is not callable".to_owned())?
            .apply(new_value)
            .map_err(|e| format!("ValueError: {e}"))?
    };
    cfg.set(cfg_name, new_value)
        .map_err(|e| format!("AttributeError: {e}"))?;
    let current = cfg
        .get(cfg_name)
        .map_err(|e| format!("AttributeError: {e}"))?;
    let _ = writeln!(
        err,
        "{}",
        saga_i18n::own("    New Gramps config setting: %(name)s:%(value)s")
            .replacen("%(name)s", cfg_name, 1)
            .replacen("%(value)s", &current.repr(), 1)
    );
    Ok(false)
}

/// `glob(os.path.join(dir, pattern))` for `*` and `*.*`: the entries of `dir`, but hidden ones, whose name has a dot if `dotted`.
fn glob(dir: &str, dotted: bool) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<std::path::PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            !name.starts_with('.') && (!dotted || name.contains('.'))
        })
        .map(|e| e.path())
        .collect();
    paths.sort();
    paths
}

/// `glob(os.path.join(dir, "*" + suffix))`.
fn glob_suffix(dir: &str, suffix: &str) -> Vec<std::path::PathBuf> {
    glob(dir, false)
        .into_iter()
        .filter(|p| p.to_string_lossy().ends_with(suffix))
        .collect()
}

/// `-D`: clear the addons (`A`), the preferences (`P`), the custom filters (`F`), the report and tool options (`X`), the upgrade archives (`Z`), or everything (`E`). Where Gramps' `os.remove` fails on a directory a pattern matches, and stops, Saga leaves the directory.
fn reset_to_default(value: &str, dirs: &UserDirs) {
    let has = |c: char| value.contains('E') || value.contains(c);
    let rmtree = |path: &str| {
        if std::path::Path::new(path).is_dir() {
            let _ = std::fs::remove_dir_all(path);
        }
    };
    let remove = |path: &std::path::Path| {
        if path.is_file() {
            let _ = std::fs::remove_file(path);
        }
    };
    if has('A') {
        rmtree(&dirs.user_plugins);
    }
    if has('P') {
        for fil in glob(&dirs.version_dir, true) {
            if fil.to_string_lossy().contains("custom_filters.xml") {
                continue;
            }
            remove(&fil);
        }
        // An empty preferences file, so that an older version's is not read. Gramps creates the directory at start (`build_user_paths`).
        let _ = std::fs::create_dir_all(&dirs.version_dir);
        let _ = std::fs::write(&dirs.inifile, "");
    }
    if has('F') {
        remove(std::path::Path::new(&dirs.custom_filters));
    }
    if has('X') {
        for fil in glob_suffix(&dirs.user_data, ".xml") {
            remove(&fil);
        }
    }
    if has('Z') {
        for fil in glob_suffix(&dirs.user_data, ".zip") {
            remove(&fil);
        }
    }
    if value.contains('E') {
        rmtree(&dirs.thumb_dir);
        rmtree(&dirs.user_css);
        rmtree(&saga_db::file::join(&[&dirs.user_cache, "maps"]));
        let all: Vec<std::path::PathBuf> = [&dirs.user_cache, &dirs.user_config, &dirs.user_data]
            .iter()
            .flat_map(|dir| glob(dir, false))
            .collect();
        for fil in all {
            remove(&fil);
        }
    }
}
