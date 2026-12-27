//! Saga's command line: a port of gramps/cli.
//!
//! `saga -i FILE -e FILE` imports and exports as `gramps -i FILE -e FILE` does; `saga -i FILE -C family.saga` imports into a new family tree, and `saga -O family.saga -e FILE` exports it. The entry point Gramps has in gramps/grampsapp.py (`run`), which chooses between the graphical and the command line session, is [`run`] here, reduced to the command line. Saga adds commands of its own (`saga export`, `saga person`…), in [`commands`].

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub mod arghandler;
pub mod argparser;
pub mod clidbman;
pub mod commands;
pub mod getopt;
pub mod mcp;
pub mod plug;
pub mod sagacli;
pub mod tool;
pub mod user;

use std::io::Write;

use saga_gedcom::options::GedcomOptions;

use crate::argparser::ArgParser;
use crate::user::User;

/// `_()`: the Gramps translation of a message.
pub fn tr(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}

/// The command line `args` (`args[0]` is the program), run with Saga's options; the code to exit with.
pub fn run(args: Vec<String>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    start(args, saga_usecases::i18n::init_from_environment, out, err)
}

/// [`run`] for the program itself: the language comes from the settings of the system where the environment has none. The tests call [`run`], so as not to speak the language of the computer they run on.
pub fn run_program(args: Vec<String>, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    start(args, saga_usecases::i18n::init_from_system, out, err)
}

fn start(
    args: Vec<String>,
    choose_language: fn(),
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    if commands::is_command(&args) {
        // Gramps' command line stays in English; Saga's commands speak the user's language, which also reads the dates.
        choose_language();
        return commands::run(&args, out, err);
    }
    run_with(args, GedcomOptions::default(), User::new, out, err)
}

/// [`run`] with the GEDCOM options and the user given: `GedcomOptions::gramps()` behaves as Gramps, for the oracle tests.
pub fn run_with(
    args: Vec<String>,
    gedcom: GedcomOptions,
    make_user: impl FnOnce(bool, bool) -> User,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    // Gramps prints the versions of its libraries (`show_settings`); Saga prints its own.
    if args.iter().skip(1).any(|a| a == "-v" || a == "--version") {
        let _ = writeln!(out, "Saga {}", env!("CARGO_PKG_VERSION"));
        return 0;
    }
    let mut parser = ArgParser::new(args, out, err);
    if let Some(code) = parser.exit {
        return code;
    }
    if parser.need_gui() {
        let _ = writeln!(
            err,
            "Saga has no graphical interface yet. Type saga --help for the command line."
        );
        return 1;
    }
    if let Some(help) = parser.help_text() {
        let _ = writeln!(out, "{help}");
        let _ = writeln!(
            out,
            "Saga's own commands\n  saga export --help                     Export a family tree, whole or filtered\n  saga person --help                     Find, add or edit people\n  saga transcribe --help                 Read the handwriting of a record's image\n  saga completions bash|zsh|fish         Print the completion script of these commands for a shell"
        );
        return 0;
    }
    if let Some(usage) = parser.usage_text() {
        let _ = writeln!(out, "{usage}");
        return 0;
    }
    let user = make_user(parser.auto_accept, parser.quiet);
    arghandler::startcli(&parser, user, gedcom, out, err)
}
