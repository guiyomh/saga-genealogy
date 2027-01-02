//! Saga's own commands: `saga export`, `saga person find`, `saga person add`, `saga person edit`, `saga transcribe`, `saga mcp`, which lets an AI assistant read a tree and change it (`crate::mcp`), and `saga completions`, which writes the script a shell completes them with. A Saga addition, read by clap.
//!
//! The first word decides: one of [`NAMES`] is a command, anything else is Gramps' command line (`crate::argparser`), unchanged. A tree is a `.saga` file or the title of a recent tree, as for `-O`; a tree that is open elsewhere is refused, even for reading, except by `saga mcp`, which reads a copy, and writes only when the tree is closed. The results go to standard output, the errors to standard error; the exit code is 0, 1 for a failure and 2 for a command line that does not parse.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum, ValueHint};
use clap_complete::Shell;
use saga_db::DbGeneric;
use saga_db::user::NoUser;
use saga_model::person::Person;
use saga_transcribe::{Model, TranscribeError};
use saga_usecases::edit::{SaveError, gid};
use saga_usecases::exchange::{self, Content, ExportChoice, ExportFormat, GedcomVersion};
use saga_usecases::i18n::tr;
use saga_usecases::labels::years;
use saga_usecases::person::{self, Change, PersonEdit, VitalEdit};
use saga_usecases::tree::{self, OpenError};

use crate::clidbman::{CliDbManager, find_locker_name};

/// The first words that are commands.
pub const NAMES: &[&str] = &["completions", "export", "mcp", "person", "transcribe"];

#[derive(Debug, Parser)]
#[command(name = "saga", disable_help_subcommand = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Export a family tree to a GEDCOM or Gramps XML file
    Export(ExportArgs),
    /// Let an AI assistant read a family tree, and change it with --write: a Model Context Protocol server on standard input and output
    ///
    /// The assistant starts this command itself; see its documentation to declare it. The tree may be open in Saga. With --write it can also change the tree: it shows what would change, and the assistant asks before saving. What the assistant reads is sent to the company that runs it. The living people and the records marked private are left out unless asked for.
    Mcp(McpArgs),
    /// Find, add or edit people
    #[command(subcommand)]
    Person(PersonCommand),
    /// Read the handwriting of a record's image with a model on this computer, and print the text
    ///
    /// Nothing is sent over the Internet, and no tree is changed. The text is a draft: check the names, the dates and the ages.
    Transcribe(TranscribeArgs),
    /// Print the script that completes these commands in a shell
    Completions {
        /// The shell
        shell: Shell,
    },
}

#[derive(Debug, Args)]
struct McpArgs {
    /// The .saga file, or the title of a recent tree
    #[arg(value_hint = ValueHint::FilePath)]
    tree: String,
    /// Show the living people too
    #[arg(long)]
    with_living: bool,
    /// Show the records marked private too
    #[arg(long)]
    with_private: bool,
    /// Let the assistant change the tree too, after showing each change to you
    #[arg(long)]
    write: bool,
}

#[derive(Debug, Args)]
struct ExportArgs {
    /// The .saga file, or the title of a recent tree
    #[arg(value_hint = ValueHint::FilePath)]
    tree: String,
    /// The file to write; its extension gives the format: .ged or .gramps
    #[arg(short, long, value_name = "FILE", value_hint = ValueHint::FilePath)]
    output: PathBuf,
    /// The version of a GEDCOM file [default: 5.5.1]
    #[arg(long, value_name = "VERSION", value_parser = GedcomVersion::ALL.map(GedcomVersion::name))]
    gedcom_version: Option<String>,
    /// Leave out the records marked private [default: the export preferences]
    #[arg(long)]
    no_private: bool,
    /// Leave out the living people [default: the export preferences]
    #[arg(long)]
    no_living: bool,
    /// Export only this person and their ancestors
    #[arg(long, value_name = "ID", conflicts_with = "filter")]
    ancestors: Option<String>,
    /// Export only the people of this custom filter
    #[arg(long, value_name = "NAME")]
    filter: Option<String>,
    /// Overwrite the file if it exists
    #[arg(long)]
    force: bool,
}

#[derive(Debug, Args)]
struct TranscribeArgs {
    /// The image, JPEG or PNG, of one record or one page rather than a double page
    #[arg(value_hint = ValueHint::FilePath)]
    image: PathBuf,
    /// The folder of the model: llama.cpp's llama-mtmd-cli, the model and its mmproj file (.gguf) [default: the folder "transcribe" of Saga's data]
    #[arg(long, value_name = "FOLDER", value_hint = ValueHint::DirPath)]
    model: Option<PathBuf>,
    /// What is known of the record: the place, the year, the type, the people. It helps, but the model may copy a name that looks like the one written: "Commune de Villeneuve, département de l'Yonne, 1850"
    #[arg(
        long,
        value_name = "TEXT",
        default_value = "",
        hide_default_value = true
    )]
    context: String,
}

#[derive(Debug, Subcommand)]
enum PersonCommand {
    /// List the people whose name holds every word of a text, with their IDs
    Find {
        /// The .saga file, or the title of a recent tree
        #[arg(value_hint = ValueHint::FilePath)]
        tree: String,
        /// The words to look for, in any case
        text: String,
    },
    /// Add a person, and print their ID
    Add {
        /// The .saga file, or the title of a recent tree
        #[arg(value_hint = ValueHint::FilePath)]
        tree: String,
        /// The gender
        #[arg(long, value_enum)]
        gender: Gender,
        #[command(flatten)]
        fields: Fields,
    },
    /// Change the given fields of a person, and no other
    Edit {
        /// The .saga file, or the title of a recent tree
        #[arg(value_hint = ValueHint::FilePath)]
        tree: String,
        /// The person's ID, such as I0042
        id: String,
        /// The gender
        #[arg(long, value_enum)]
        gender: Option<Gender>,
        #[command(flatten)]
        fields: Fields,
        /// Show what would change, and save nothing
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Args)]
struct Fields {
    /// The given name
    #[arg(long)]
    given: Option<String>,
    /// The surname
    #[arg(long)]
    surname: Option<String>,
    /// The birth date, in your language: "12 mars 1850", "about 1850", 1850-03-12
    #[arg(long, value_name = "DATE")]
    birth: Option<String>,
    /// The birth place, by its ID, such as P0012
    #[arg(long, value_name = "ID")]
    birth_place: Option<String>,
    /// The death date
    #[arg(long, value_name = "DATE")]
    death: Option<String>,
    /// The death place, by its ID
    #[arg(long, value_name = "ID")]
    death_place: Option<String>,
}

impl Fields {
    fn edit(self, gender: Option<Gender>) -> PersonEdit {
        PersonEdit {
            given: self.given,
            surname: self.surname,
            gender: gender.map(Gender::value),
            birth: VitalEdit {
                date: self.birth,
                place: self.birth_place,
            },
            death: VitalEdit {
                date: self.death,
                place: self.death_place,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Gender {
    Female,
    Male,
    Other,
    Unknown,
}

impl Gender {
    fn value(self) -> saga_model::person::Gender {
        match self {
            Gender::Female => Person::FEMALE,
            Gender::Male => Person::MALE,
            Gender::Other => Person::OTHER,
            Gender::Unknown => Person::UNKNOWN,
        }
    }
}

/// Why a command stopped: its exit code and its message.
struct Failure(i32, String);

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure(1, message)
    }
}

impl From<SaveError> for Failure {
    fn from(error: SaveError) -> Self {
        Failure(
            1,
            match error {
                SaveError::Dialog { title, text } if text.is_empty() => title,
                SaveError::Dialog { title, text } => format!("{title}\n{text}"),
                SaveError::Db(error) => error.to_string(),
            },
        )
    }
}

/// Whether `args` (`args[0]` is the program) is a command of Saga rather than Gramps' command line.
pub fn is_command(args: &[String]) -> bool {
    args.get(1).is_some_and(|a| NAMES.contains(&a.as_str()))
}

/// Run the command of `args`; the code to exit with.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(error) => {
            // `--help` is an error for clap, but goes to standard output.
            let to: &mut dyn Write = if error.use_stderr() { err } else { out };
            let _ = write!(to, "{}", error.render());
            return error.exit_code();
        }
    };
    let result = match cli.command {
        Command::Export(args) => export(args, out),
        Command::Mcp(args) => mcp(&args, out),
        Command::Transcribe(args) => transcribe(&args, out, err),
        Command::Completions { shell } => {
            // Into memory first: `generate` panics when it cannot write, as in a closed pipe.
            let mut script = Vec::new();
            clap_complete::generate(shell, &mut Cli::command(), "saga", &mut script);
            let _ = out.write_all(&script);
            Ok(())
        }
        Command::Person(PersonCommand::Find { tree, text }) => find(&tree, &text, out, err),
        Command::Person(PersonCommand::Add {
            tree,
            gender,
            fields,
        }) => add(&tree, &fields.edit(Some(gender)), out),
        Command::Person(PersonCommand::Edit {
            tree,
            id,
            gender,
            fields,
            dry_run,
        }) => edit(&tree, &id, &fields.edit(gender), dry_run, out),
    };
    match result {
        Ok(()) => 0,
        Err(Failure(code, message)) => {
            let _ = writeln!(err, "{}", tr("Error: %s").replacen("%s", &message, 1));
            code
        }
    }
}

/// The path of the tree the user names.
fn tree_path(tree: &str) -> Result<PathBuf, Failure> {
    CliDbManager::new()
        .deduce_db_path(tree)
        .map(PathBuf::from)
        .ok_or_else(|| {
            Failure(
                1,
                tr("The family tree “%s” does not exist.").replace("%s", tree),
            )
        })
}

fn open_failure(path: &Path, error: &OpenError) -> Failure {
    match error {
        OpenError::Locked(_) => Failure(
            1,
            format!(
                "{}\n{}",
                tr("The family tree is open elsewhere: close it in Saga, then try again."),
                find_locker_name(path)
            ),
        ),
        error => Failure(1, error.message()),
    }
}

/// The tree, for reading only: no lock, and out of the recent list.
fn read(tree: &str) -> Result<DbGeneric, Failure> {
    let path = tree_path(tree)?;
    let mut db = tree::read(&path, false).map_err(|error| open_failure(&path, &error))?;
    tree::apply_preferences(&mut db);
    Ok(db)
}

/// Do `work` on the tree opened for writing, then close it whatever the result, which removes its lock.
fn write<R>(
    tree: &str,
    work: impl FnOnce(&mut DbGeneric) -> Result<R, SaveError>,
) -> Result<R, Failure> {
    let path = tree_path(tree)?;
    let mut opened = tree::open(&path, false).map_err(|error| open_failure(&path, &error))?;
    let result = if opened.readonly {
        Err(Failure(
            1,
            crate::tr("You do not have write access to the selected file."),
        ))
    } else {
        work(&mut opened.db).map_err(Failure::from)
    };
    let closed = opened.db.close();
    let result = result?;
    closed.map_err(|error| Failure(1, error.to_string()))?;
    Ok(result)
}

fn mcp(args: &McpArgs, out: &mut dyn Write) -> Result<(), Failure> {
    let path = tree_path(&args.tree)?;
    let shown = crate::mcp::Shown {
        living: args.with_living,
        private: args.with_private,
    };
    crate::mcp::serve(&path, shown, args.write, &mut std::io::stdin().lock(), out)
        .map_err(|error| Failure(1, error.to_string()))
}

fn export(args: ExportArgs, out: &mut dyn Write) -> Result<(), Failure> {
    let format = args
        .output
        .extension()
        .and_then(|ext| ExportFormat::from_extension(&ext.to_string_lossy().to_lowercase()))
        .ok_or_else(|| {
            Failure(
                2,
                tr("The file to write must end with .ged or .gramps: “%s”.")
                    .replace("%s", &args.output.display().to_string()),
            )
        })?;
    if args.gedcom_version.is_some() && format != ExportFormat::Gedcom {
        return Err(Failure(
            2,
            tr("--gedcom-version goes with a .ged file: a .gramps file has no version to choose."),
        ));
    }
    if args.output.exists() && !args.force {
        return Err(Failure(
            1,
            tr("The file “%s” exists already; --force overwrites it.")
                .replace("%s", &args.output.display().to_string()),
        ));
    }
    let db = read(&args.tree)?;
    let content = match (args.ancestors, args.filter) {
        (Some(id), _) => {
            Content::Ancestors(person::find_person(&db, &id)?.handle.unwrap_or_default())
        }
        (None, Some(name)) => Content::Filter(name),
        (None, None) => Content::Whole,
    };
    let version = args.gedcom_version.as_deref();
    let mut choice = ExportChoice {
        format,
        version: version
            .and_then(GedcomVersion::from_name)
            .unwrap_or_default(),
        content,
        ..ExportChoice::default()
    };
    choice.private |= args.no_private;
    choice.hide_living |= args.no_living;
    let report = exchange::export_tree(&db, &args.output, &choice, &mut NoUser)
        .map_err(|errors| errors.join("\n"))?;
    let _ = writeln!(
        out,
        "{}",
        tr("%(file)s: %(people)s people, %(families)s families")
            .replace("%(people)s", &report.people.to_string())
            .replace("%(families)s", &report.families.to_string())
            .replace("%(file)s", &report.path.display().to_string())
    );
    if choice.private {
        let _ = writeln!(out, "{}", tr("Without the records marked private"));
    }
    if choice.hide_living {
        let _ = writeln!(out, "{}", tr("Without the living people"));
    }
    Ok(())
}

impl From<TranscribeError> for Failure {
    fn from(error: TranscribeError) -> Self {
        let path =
            |message: &str, path: &Path| tr(message).replace("%s", &path.display().to_string());
        Failure(
            1,
            match &error {
                TranscribeError::NoProgram(dir) => path(
                    "The folder “%s” has no llama-mtmd-cli, the program that runs the model. The Preferences of Saga install it, under “Reading records”.",
                    dir,
                ),
                TranscribeError::NoModel(dir) => path(
                    "The folder “%s” must have one model (.gguf) and its mmproj file.",
                    dir,
                ),
                TranscribeError::NoImage(image) => path("The image “%s” does not exist.", image),
                TranscribeError::NoText => tr("The model read no text on this image."),
                TranscribeError::Failed(message) => {
                    tr("The image could not be read.") + "\n" + message
                }
                TranscribeError::Cancelled => tr("The reading was stopped."),
            },
        )
    }
}

/// The text alone on standard output, to be sent to a file; what to know of it on standard error.
fn transcribe(
    args: &TranscribeArgs,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), Failure> {
    let dir = args.model.clone().unwrap_or_else(|| {
        Path::new(&saga_calc::config::user_dirs().user_data).join(saga_transcribe::install::FOLDER)
    });
    let model = Model::in_dir(&dir)?;
    // Ctrl+C stops the program with Saga: both belong to the terminal's foreground group.
    let read = model.read(&args.image, &args.context, &AtomicBool::new(false))?;
    let _ = writeln!(out, "{}", read.text);
    if !read.complete {
        let _ = writeln!(
            err,
            "{}",
            tr("The text is cut: read a smaller part of the image.")
        );
    }
    let _ = writeln!(
        err,
        "{}",
        tr("This text is a draft: check the names, the dates and the ages.")
    );
    Ok(())
}

/// A person on a line: the ID, the name and the years, separated by tabs.
fn line(db: &DbGeneric, person: &Person) -> String {
    let name = saga_calc::display_name::displayer()
        .display(person)
        .unwrap_or_default();
    format!("{}\t{name}\t{}", gid(person), years(db, person))
        .trim_end()
        .to_owned()
}

fn find(tree: &str, text: &str, out: &mut dyn Write, err: &mut dyn Write) -> Result<(), Failure> {
    let db = read(tree)?;
    let people = person::search_people(&db, text).map_err(|error| Failure(1, error.to_string()))?;
    if people.is_empty() {
        let _ = writeln!(err, "{}", tr("No person found."));
    }
    for person in &people {
        let _ = writeln!(out, "{}", line(&db, person));
    }
    Ok(())
}

fn add(tree: &str, edit: &PersonEdit, out: &mut dyn Write) -> Result<(), Failure> {
    let named = |name: &Option<String>| name.as_ref().is_some_and(|n| !n.trim().is_empty());
    if !named(&edit.given) && !named(&edit.surname) {
        return Err(Failure(2, tr("Give at least --given or --surname.")));
    }
    let added = write(tree, |db| {
        let prepared = person::prepare(db, None, edit)?;
        let person = person::save(db, prepared)?;
        Ok(line(db, &person))
    })?;
    let _ = writeln!(out, "{added}");
    Ok(())
}

fn edit(
    tree: &str,
    id: &str,
    edit: &PersonEdit,
    dry_run: bool,
    out: &mut dyn Write,
) -> Result<(), Failure> {
    if *edit == PersonEdit::default() {
        return Err(Failure(2, tr("Give at least one field to change.")));
    }
    let (person, changes) = if dry_run {
        let db = read(tree)?;
        let base = person::find_person(&db, id)?;
        let shown = line(&db, &base);
        (shown, person::prepare(&db, Some(base), edit)?.changes)
    } else {
        write(tree, |db| {
            let base = person::find_person(db, id)?;
            let prepared = person::prepare(db, Some(base), edit)?;
            let changes = prepared.changes.clone();
            let person = person::save(db, prepared)?;
            Ok((line(db, &person), changes))
        })?
    };
    let _ = writeln!(out, "{person}");
    for Change {
        field,
        before,
        after,
    } in &changes
    {
        let _ = writeln!(out, "  {field}: “{before}” → “{after}”");
    }
    if changes.is_empty() {
        let _ = writeln!(out, "{}", tr("Nothing to change."));
    } else if dry_run {
        let _ = writeln!(out, "{}", tr("Nothing was saved (--dry-run)."));
    }
    Ok(())
}
