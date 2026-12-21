//! Port of gramps/cli/argparser.py: reads the command line and decides between a graphical and a command line session.
//!
//! Where Gramps calls `sys.exit` while parsing, [`ArgParser::exit`] holds the code and the parse stops. The options that read or reset the preferences (`-s`, `-c`, `-D`) wait for the configuration manager (M6): Saga says so and exits with 1; see `port/notes.md`, M3.

use std::io::Write;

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
    let expanded = match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            format!("{}{rest}", std::env::var("HOME").unwrap_or_default())
        }
        _ => path.to_owned(),
    };
    saga_db::file::abspath(&expanded)
}

/// Python's `OSError.strerror`: the system's message without Rust's ` (os error N)`.
fn strerror(err: &std::io::Error) -> String {
    let text = err.to_string();
    match text.rfind(" (os error ") {
        Some(i) => text[..i].to_owned(),
        None => text,
    }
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
                    "Type gramps --help for an overview of commands, or read the manual pages.",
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
                            let message =
                                tr("WARNING: %(strerr)s (errno=%(errno)s):\nWARNING: %(name)s\n")
                                    .replace("%(strerr)s", &strerror(&e))
                                    .replace(
                                        "%(errno)s",
                                        &e.raw_os_error()
                                            .map_or("None".to_owned(), |n| n.to_string()),
                                    )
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
                "-s" | "--show" | "-c" | "--config" | "-D" | "--default" => {
                    let _ = writeln!(
                        err,
                        "Saga: {option} needs the preferences, which are not ported yet."
                    );
                    self.exit = Some(1);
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
        self.help.then(|| tr(HELP))
    }

    /// `print_usage`: the text Gramps prints before `sys.exit(0)`, if `--usage` was given.
    pub fn usage_text(&self) -> Option<String> {
        self.usage.then(|| tr(USAGE))
    }
}
