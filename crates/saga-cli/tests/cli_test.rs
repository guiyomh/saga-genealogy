//! Port of gramps/cli/test/cli_test.py. `Gramps.py` and `python -m gramps` are both the `saga` binary here. A family tree is a `.saga` file (`port/notes.md`, M5): `UnicodeTest` creates one in a directory with a Unicode name, titled with its file name; `CLITest` creates a tree titled `Test: test1_cli` with `-C`, which here makes the file `Test: test1_cli.saga` in the working directory, then opens it by its title. Each run of the binary gets a user data directory of its own (`SAGAHOME`), so that the user's list of recent trees is never read nor written.

use std::path::PathBuf;
use std::process::Command;

/// `min1r`, which Gramps writes in `setUpClass`.
fn min1r() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/min1r.ged")
}

/// `out_ged`, in a directory of its own.
fn out_ged(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("saga-cli-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("directory");
    dir.join("test_out.ged")
}

#[test]
fn test1_setup_works() {
    let out = out_ged("setup");
    assert!(min1r().exists(), "data file {:?} exists", min1r());
    assert!(!out.exists(), "NO out file {out:?} yet");
}

/// `test2_exec_CLI` and `test2_exec_cli_m`: read trivial GEDCOM input, write GEDCOM output (Gramps bug #1331-1334).
#[test]
fn test2_exec_cli() {
    let ofile = out_ged("exec");
    let output = Command::new(env!("CARGO_BIN_EXE_saga"))
        .arg("-i")
        .arg(min1r())
        .arg("-e")
        .arg(&ofile)
        .output()
        .expect("saga runs");
    assert_eq!(
        output.status.code(),
        Some(0),
        "executed CLI command: {output:?}"
    );
    assert!(ofile.is_file(), "output file created");
    let content = std::fs::read_to_string(&ofile).expect("output");
    assert!(content.contains("INDI"), "found 'INDI' in output file");
    let _ = std::fs::remove_dir_all(ofile.parent().expect("directory"));
}

/// A directory of its own for a test, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("saga-cli-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directory");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `UnicodeTest.test4_arbitrary_uncode_path`: a tree is created in a directory whose name is not ASCII, and keeps a title that is not ASCII.
#[test]
fn test4_arbitrary_uncode_path() {
    let scratch = Scratch::new("unicode");
    let newpath = scratch
        .0
        .join("\u{0393}\u{03c1}\u{03b1}\u{03bc}\u{03c3}\u{03c0}");
    std::fs::create_dir_all(&newpath).expect("directory");
    let newtitle = "Gr\u{00e4}mps T\u{00e9}st";
    saga_db::recentfiles::set_path_override(Some(scratch.0.join("recent-files.json")));
    let mut cli = saga_cli::clidbman::CliDbManager::new();
    let file = newpath.join(format!("{newtitle}.saga"));
    let (dbpath, title) = cli
        .create_new_db_cli(file.to_str().expect("utf-8"))
        .expect("tree created");
    saga_db::recentfiles::set_path_override(None);
    assert_eq!(
        newpath,
        PathBuf::from(&dbpath).parent().expect("directory"),
        "Compare paths {newpath:?} and {dbpath:?}"
    );
    assert_eq!(newtitle, title, "Compare titles {newtitle:?} and {title:?}");
}

/// `CLITest.call`: run the binary in `cwd`, with the user data of `home`.
fn call(cwd: &std::path::Path, home: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_saga"))
        .args(args)
        .current_dir(cwd)
        .env("SAGAHOME", home)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("saga runs")
}

fn example() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../upstream/example/gramps/data.gramps")
}

/// `CLITest.test1a_cli` then `test1b_cli`: create a tree and import the example into it, then open the tree by its title and export it. Gramps runs them in that order, as separate tests on the same tree; here they are one test, with `tearDown` (`--remove`) at the end.
#[test]
fn test1_cli() {
    let scratch = Scratch::new("clitest");
    let (cwd, home) = (scratch.0.join("cwd"), scratch.0.join("home"));
    std::fs::create_dir_all(&cwd).expect("directory");
    let example_copy = scratch.0.join("copy.gramps");

    let output = call(
        &cwd,
        &home,
        &[
            "-C",
            "Test: test1_cli",
            "--import",
            example().to_str().expect("utf-8"),
        ],
    );
    assert_eq!(output.status.code(), Some(0), "test1a_cli: {output:?}");
    assert!(cwd.join("Test: test1_cli.saga").is_file(), "tree created");

    let output = call(
        &cwd,
        &home,
        &[
            "-O",
            "Test: test1_cli",
            "--export",
            example_copy.to_str().expect("utf-8"),
        ],
    );
    assert_eq!(output.status.code(), Some(0), "test1b_cli: {output:?}");
    assert!(example_copy.is_file(), "example exported");
    assert!(
        !cwd.join("Test: test1_cli.sagalock").exists(),
        "lock removed"
    );

    // `tearDown`: without an answer on standard input, the removal is refused, as in Gramps.
    let output = call(&cwd, &home, &["--remove", "Test: test1_cli"]);
    assert_eq!(output.status.code(), Some(0), "tearDown: {output:?}");
    let output = call(&cwd, &home, &["-y", "--remove", "Test: test1_cli"]);
    assert_eq!(output.status.code(), Some(0), "tearDown: {output:?}");
    assert!(cwd.join("Test: test1_cli.saga").is_file(), "the file stays");
    let output = call(&cwd, &home, &["-l"]);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "List of known Family Trees in your database path\n\n"
    );
}

/// "Normalise sources from web links" (Saga's `normalizesources`): a dry run by default, `apply=1` writes, `exclude=` leaves sites out.
#[test]
fn normalizesources_previews_then_applies() {
    use saga_model::citation::Citation;
    use saga_model::src::Source;
    let mut db = saga_db::DbGeneric::new();
    let mut trans = db.transaction_begin("setup", false);
    for url in [
        "https://archives.aisne.fr/ark:/63271/vta0000000001/daogrp/0/4",
        "https://www.geneanet.org/registres/view/1000001/12",
    ] {
        let mut source = Source::new();
        source.title = url.to_owned();
        let handle = db.add_source(&mut source, &mut trans, true).unwrap();
        let mut citation = Citation::new();
        citation.source_handle = Some(handle);
        db.add_citation(&mut citation, &mut trans, true).unwrap();
    }
    db.transaction_commit(&mut trans).unwrap();
    let mut user = saga_cli::user::User::new(true, true);
    let run =
        |db: &mut saga_db::DbGeneric, user: &mut saga_cli::user::User, opts: &[(&str, &str)]| {
            let options = opts
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect();
            let (mut out, mut err) = (Vec::new(), Vec::new());
            assert_eq!(
                saga_cli::tool::cli_tool(db, user, "normalizesources", options, &mut out, &mut err),
                saga_cli::tool::Outcome::Done
            );
            String::from_utf8(out).unwrap()
        };
    let out = run(&mut db, &mut user, &[]);
    assert!(out.starts_with("Repositories: 2 new, 0 reused\n"), "{out}");
    assert!(out.contains("Nothing was written"), "{out}");
    assert_eq!(db.get_number_of_repositories(), 0);
    let out = run(
        &mut db,
        &mut user,
        &[("exclude", "geneanet"), ("apply", "1")],
    );
    assert!(out.contains("Applied: 1 repositories and 1 sources created, 1 citations moved, 0 created, 1 sources removed."), "{out}");
    let out = run(&mut db, &mut user, &[]);
    assert!(out.starts_with("Repositories: 1 new, 0 reused\n"), "{out}");
}

/// "Normalise places" (Saga's `normalizeplaces`): with `offline=1` the run sends nothing to Wikidata; a place it does not find is left alone and listed, and nothing is written.
#[test]
fn normalizeplaces_offline_writes_nothing() {
    use saga_model::place::Place;
    let mut db = saga_db::DbGeneric::new();
    let mut trans = db.transaction_begin("setup", false);
    let mut place = Place::new();
    place.title = "Nulle Part, 99999, Nowhere".to_owned();
    place.name.value = place.title.clone();
    db.add(&mut place, &mut trans, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
    let mut user = saga_cli::user::User::new(true, true);
    let options = [("offline", "1"), ("apply", "1")]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(
        saga_cli::tool::cli_tool(
            &mut db,
            &mut user,
            "normalizeplaces",
            options,
            &mut out,
            &mut err
        ),
        saga_cli::tool::Outcome::Done
    );
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("Nulle Part"), "{out}");
    assert_eq!(db.get_number_of_places(), 1);
}

/// What fails ends the command with a code that is not 0, where Gramps ends with 0 (`port/notes.md`, M9): an export that cannot be written, a name that is not a report's; the rest of the command is done all the same.
#[test]
fn a_failure_is_the_code_of_the_command() {
    let example = format!(
        "{}/../../upstream/example/gramps/example.gramps",
        env!("CARGO_MANIFEST_DIR")
    );
    let run = |args: &[&str]| {
        let mut args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        args.insert(0, "saga".to_owned());
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = saga_cli::run_program(args, &mut out, &mut err);
        (code, String::from_utf8_lossy(&err).into_owned())
    };
    let dir = std::env::temp_dir().join(format!("saga-cli-code-{}", std::process::id()));
    // A folder where the file should go: the export cannot be written.
    let blocked = dir.join("blocked.ged");
    std::fs::create_dir_all(&blocked).unwrap();
    let written = dir.join("written.ged");
    let (code, err) = run(&[
        "-y",
        "-i",
        &example,
        "-e",
        &blocked.to_string_lossy(),
        "-e",
        &written.to_string_lossy(),
    ]);
    assert_eq!(code, 1, "{err}");
    // The export after the one that failed is made.
    assert!(written.is_file(), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
    let (code, err) = run(&["-i", &example, "-a", "report", "-p", "name=no_such_report"]);
    assert_eq!(code, 1, "{err}");
    // No name is the way to ask for the list: not a failure.
    let (code, err) = run(&["-i", &example, "-a", "report"]);
    assert_eq!(code, 0, "{err}");
}
