//! Saga's command line: a port of gramps/cli.
//!
//! `saga -i FILE -e FILE` imports and exports as `gramps -i FILE -e FILE` does; `saga -i FILE -C family.saga` imports into a new family tree, and `saga -O family.saga -e FILE` exports it. The entry point Gramps has in gramps/grampsapp.py (`run`), which chooses between the graphical and the command line session, is [`run`] here, reduced to the command line.

#![forbid(unsafe_code)]

pub mod arghandler;
pub mod argparser;
pub mod clidbman;
pub mod getopt;
pub mod grampscli;
pub mod plug;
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
        return 0;
    }
    if let Some(usage) = parser.usage_text() {
        let _ = writeln!(out, "{usage}");
        return 0;
    }
    let user = make_user(parser.auto_accept, parser.quiet);
    arghandler::startcli(&parser, user, gedcom, out, err)
}
