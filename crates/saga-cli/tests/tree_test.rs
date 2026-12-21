//! Saga's own tests of family trees on the command line (M5): `-C`, `-O`, `-l`, `-L`, `-t`, `-r`, `-u` and the lock, on `.saga` files and the list of recent trees (`port/notes.md`, M5). Gramps' messages are kept; the oracle of `cli_oracle.rs` covers the sessions without a tree.

use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use saga_cli::argparser::ArgParser;
use saga_cli::user::User;
use saga_db::{clock, id, recentfiles};
use saga_gedcom::options::GedcomOptions;

/// `gramps_cli.FIXED_TIME`.
const FIXED_TIME: f64 = 1775692800.0;

/// A directory for one test, with its own list of recent trees; removed when dropped.
struct Session {
    dir: PathBuf,
}

impl Session {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("saga-tree-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directory");
        let dir = dir.canonicalize().expect("directory");
        recentfiles::set_path_override(Some(dir.join("home/recent-files.json")));
        id::set_det_id(true);
        clock::set_fixed(Some(FIXED_TIME));
        Session { dir }
    }

    fn path(&self, name: &str) -> String {
        self.dir.join(name).to_string_lossy().into_owned()
    }

    /// One command line: exit code, standard output, standard error. `answers` are the lines typed at prompts.
    fn run(&self, args: &[&str], answers: &[&str]) -> (i32, String, String) {
        let mut argv = vec!["saga".to_owned()];
        argv.extend(args.iter().map(|a| (*a).to_owned()));
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut ap = ArgParser::new(argv, &mut out, &mut err);
        assert!(ap.exit.is_none() && ap.errors.is_empty(), "{args:?}");
        // As `saga_cli::run`: `need_gui` makes `-C` the tree to open.
        assert!(!ap.need_gui(), "{args:?}");
        let shared = Shared::default();
        let answers: RefCell<Vec<String>> =
            RefCell::new(answers.iter().rev().map(|a| (*a).to_owned()).collect());
        let user = User::with_io(
            ap.auto_accept,
            true,
            Box::new(shared.clone()),
            Box::new(move || answers.borrow_mut().pop()),
        );
        let code = saga_cli::arghandler::startcli(
            &ap,
            user,
            GedcomOptions::gramps(),
            &mut out,
            &mut shared.clone(),
        );
        err.extend(shared.0.borrow().iter());
        let text = |bytes: Vec<u8>| {
            String::from_utf8(bytes)
                .expect("utf-8")
                .replace(&self.dir.to_string_lossy().into_owned(), "$DIR")
        };
        (code, text(out), text(err))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        recentfiles::set_path_override(None);
        clock::set_fixed(None);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Standard error, shared by the session and its `User`.
#[derive(Clone, Default)]
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn min1r() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/min1r.ged")
        .to_string_lossy()
        .into_owned()
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).expect("file")
}

/// `saga -i tree.ged -C family.saga` then `saga -O family.saga -e out.ged` export what `saga -i tree.ged -e out.ged` exports, which the oracle checks against Gramps.
#[test]
fn import_into_a_new_tree_then_export_it() {
    let s = Session::new("roundtrip");
    let (code, _, err) = s.run(&["-q", "-i", &min1r(), "-C", &s.path("family")], &[]);
    assert_eq!(code, 0, "{err}");
    assert!(Path::new(&s.path("family.saga")).is_file(), ".saga added");
    assert!(
        !Path::new(&s.path("family.saga.lock")).exists(),
        "lock removed at the end"
    );
    assert_eq!(
        err,
        "Opened successfully!\nImporting: file $ROOT, format ged.\nGEDCOM import report: No errors detected \nCleaning up.\n"
            .replace("$ROOT", &min1r())
    );

    // The header names the file written: both exports write `out.ged`, one after the other.
    let (code, _, err) = s.run(&["-q", "-i", &min1r(), "-e", &s.path("out.ged")], &[]);
    assert_eq!(code, 0, "{err}");
    let memory = read(&s.path("out.ged"));
    std::fs::remove_file(s.path("out.ged")).expect("remove");
    let (code, _, err) = s.run(
        &["-q", "-O", &s.path("family.saga"), "-e", &s.path("out.ged")],
        &[],
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(read(&s.path("out.ged")), memory);
}

/// A tree joins the recent list when opened, under its title (the file name without `.saga`): `-O` finds it by title, and `-l`, `-L`, `-t` list it with Gramps' messages.
#[test]
fn recent_trees_are_listed() {
    let s = Session::new("list");
    assert_eq!(
        s.run(&["-C", &s.path("Smith.saga"), "-i", &min1r(), "-q"], &[])
            .0,
        0
    );

    let (code, out, _) = s.run(&["-l"], &[]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "List of known Family Trees in your database path\n\n$DIR/Smith.saga with name \"Smith\"\n"
    );
    assert_eq!(
        s.run(&["-l", "Jones"], &[]).1,
        "List of known Family Trees in your database path\n\n"
    );
    assert_eq!(s.run(&["-l", "Sm.*"], &[]).1, out);

    let (code, _, err) = s.run(&["-q", "-O", "Smith", "-e", &s.path("out.ged")], &[]);
    assert_eq!(code, 0, "{err}");
    assert!(Path::new(&s.path("out.ged")).is_file());

    let mtime = saga_cli::clidbman::time_val(Path::new(&s.path("Smith.saga"))).1;
    let (code, out, _) = s.run(&["-L"], &[]);
    assert_eq!(code, 0);
    let expected = format!(
        "Gramps Family Trees:\nFamily Tree \"Smith\":\n   Database: SQLite\n   Database version: {sqlite}\n   Last accessed: {mtime}\n   Locked?: False\n   Number of citations: 0\n   Number of events: 0\n   Number of families: 0\n   Number of media: 0\n   Number of notes: 0\n   Number of people: 1\n   Number of places: 0\n   Number of repositories: 0\n   Number of sources: 0\n   Number of tags: 0\n   Path: $DIR/Smith.saga\n   Schema version: 1\n",
        sqlite = rusqlite_version(),
    );
    assert_eq!(out, expected);

    let (code, out, _) = s.run(&["-t"], &[]);
    assert_eq!(code, 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "Gramps Family Trees:");
    assert_eq!(
        lines[1],
        "Family Tree\tDatabase\tDatabase version\tLast accessed\tLocked?\tNumber of citations\tNumber of events\tNumber of families\tNumber of media\tNumber of notes\tNumber of people\tNumber of places\tNumber of repositories\tNumber of sources\tNumber of tags\tPath\tSchema version"
    );
    assert!(
        lines[2].starts_with("\"Smith\"\t\"SQLite\"\t"),
        "{}",
        lines[2]
    );
    assert!(
        lines[2].ends_with("\t\"$DIR/Smith.saga\"\t\"1\""),
        "{}",
        lines[2]
    );
}

/// The version of SQLite, as the summary gives it.
fn rusqlite_version() -> String {
    let mut db = saga_db::DbGeneric::with_storage(Box::new(
        saga_db::sqlite::SqliteStorage::in_memory().expect("sqlite"),
    ));
    let version = db.get_summary()["Database version"].clone();
    db.close().expect("close");
    version
}

/// A tree open for writing is locked; another session refuses it with Gramps' message, unless `-u` breaks the lock. `-L` shows it locked.
#[test]
fn a_locked_tree_is_refused() {
    let s = Session::new("lock");
    assert_eq!(
        s.run(&["-q", "-C", &s.path("tree.saga"), "-i", &min1r()], &[])
            .0,
        0
    );
    std::fs::write(s.path("tree.saga.lock"), "someone@somewhere").expect("lock");

    let (code, _, err) = s.run(&["-O", &s.path("tree.saga"), "-e", &s.path("out.ged")], &[]);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "Database is locked, cannot open it!\n  Info: Locked by someone@somewhere\n"
    );
    let (code, out, _) = s.run(&["-L"], &[]);
    assert_eq!(code, 0);
    assert!(out.contains("   Locked?: True\n"), "{out}");
    assert!(out.contains("   Unavailable: locked\n"), "{out}");

    let (code, _, err) = s.run(
        &[
            "-q",
            "-u",
            "-O",
            &s.path("tree.saga"),
            "-e",
            &s.path("out.ged"),
        ],
        &[],
    );
    assert_eq!(code, 0, "{err}");
    assert!(!Path::new(&s.path("tree.saga.lock")).exists());
}

/// `-C` refuses a tree that exists, by path or by title, with Gramps' message; `-O` refuses what does not exist, and a file that is not a Saga tree.
#[test]
fn create_and_open_errors() {
    let s = Session::new("errors");
    assert_eq!(
        s.run(&["-q", "-C", &s.path("tree"), "-i", &min1r()], &[]).0,
        0
    );

    let (code, _, err) = s.run(&["-C", &s.path("tree"), "-i", &min1r()], &[]);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        format!(
            "Error: Family Tree '{}' already exists.\nThe '-C' option cannot be used.\n",
            s.path("tree")
        )
        .replace(&s.dir.to_string_lossy().into_owned(), "$DIR")
    );
    let (code, _, err) = s.run(&["-C", "tree", "-i", &min1r()], &[]);
    assert_eq!(code, 1, "the title of a recent tree: {err}");

    let (code, _, err) = s.run(
        &["-O", &s.path("nothing.saga"), "-e", &s.path("out.ged")],
        &[],
    );
    assert_eq!(code, 1);
    assert!(
        err.starts_with("Error: Input Family Tree \"$DIR/nothing.saga\" does not exist."),
        "{err}"
    );

    std::fs::write(s.path("notes.txt"), "not a tree").expect("file");
    let (code, _, err) = s.run(&["-O", &s.path("notes.txt"), "-e", &s.path("out.ged")], &[]);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "ERROR: $DIR/notes.txt: not a Saga family tree\nError opening the file.\nExiting...\n"
    );
}

/// `-r` asks, then takes the matching trees out of the recent list and leaves their files; no match is Gramps' error, on standard output, with code 0.
#[test]
fn remove_takes_a_tree_out_of_the_list() {
    let s = Session::new("remove");
    assert_eq!(
        s.run(&["-q", "-C", &s.path("Smith.saga"), "-i", &min1r()], &[])
            .0,
        0
    );
    assert_eq!(
        s.run(&["-q", "-C", &s.path("Smythe.saga"), "-i", &min1r()], &[])
            .0,
        0
    );

    let (code, out, _) = s.run(&["-r", "Jones"], &[]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "ERROR: Family tree not found \n       No matching family tree found: 'Jones'\n"
    );

    let (code, _, err) = s.run(&["-r", "Smith"], &["no"]);
    assert_eq!(code, 0);
    assert_eq!(
        err,
        "Remove family tree warning\nAre you sure you want to remove the family tree named\n\"Smith\"? (yes/[no]): \n"
    );
    assert_eq!(s.run(&["-l"], &[]).1.lines().count(), 4, "nothing removed");

    let (code, _, _) = s.run(&["-r", "Sm.*"], &["yes", "yes"]);
    assert_eq!(code, 0);
    assert_eq!(
        s.run(&["-l"], &[]).1,
        "List of known Family Trees in your database path\n\n"
    );
    assert!(Path::new(&s.path("Smith.saga")).is_file(), "files stay");
    assert!(Path::new(&s.path("Smythe.saga")).is_file(), "files stay");
}
