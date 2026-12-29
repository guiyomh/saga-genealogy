//! gramps/cli replayed against Gramps, on what `port/tools/oracle/cli_fixture.py` recorded in `data/cli_oracle.json`: the parser's fields for each command line, then whole command line sessions (exit code, output, files written).

use std::cell::RefCell;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use saga_cli::argparser::ArgParser;
use saga_cli::user::User;
use saga_db::{clock, id};
use saga_gedcom::options::GedcomOptions;
use serde_json::{Value, json};

/// `saga_cli.FIXED_TIME`.
const FIXED_TIME: f64 = 1775692800.0;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repository root")
}

fn record() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/cli_oracle.json");
    let text = std::fs::read_to_string(path).expect("run `just oracle` to write cli_oracle.json");
    serde_json::from_str(&text).expect("cli_oracle.json")
}

/// A fresh directory for a case, resolved as Python's `Path.resolve()` does.
fn fresh_dir(kind: &str, ix: usize) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("saga-cli-{kind}-{}-{ix}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temporary directory");
    dir.canonicalize().expect("temporary directory")
}

struct Paths {
    dir: String,
    data: String,
    example: String,
    legacy: String,
    root: String,
}

impl Paths {
    fn new(dir: &Path) -> Self {
        let root = root();
        Paths {
            dir: saga_model::path::text(dir),
            data: saga_model::path::text(&root.join("crates/saga-cli/tests/data")),
            example: saga_model::path::text(&root.join("upstream/example/gramps/data.gramps")),
            legacy: saga_model::path::text(
                &root.join("crates/saga-gedcom/tests/data/header/legacy.ged"),
            ),
            root: saga_model::path::text(&root),
        }
    }

    /// `substitute`.
    fn argv(&self, argv: &Value) -> Vec<String> {
        let mut args = vec!["gramps".to_owned()];
        for a in argv.as_array().expect("argv") {
            args.push(
                a.as_str()
                    .expect("arg")
                    .replace("$DIR", &self.dir)
                    .replace("$DATA", &self.data)
                    .replace("$EXAMPLE", &self.example)
                    .replace("$LEGACY", &self.legacy),
            );
        }
        args
    }

    /// `normalize`, then what `main` replaces in the whole record.
    fn normalize(&self, text: &str) -> String {
        let example_dir = Path::new(&self.example)
            .parent()
            .expect("examples")
            .to_string_lossy()
            .into_owned();
        let legacy_dir = Path::new(&self.legacy)
            .parent()
            .expect("legacy")
            .to_string_lossy()
            .into_owned();
        text.replace(&self.dir, "$DIR")
            .replace(&self.data, "$DATA")
            .replace(&example_dir, "$EXAMPLES")
            .replace(&legacy_dir, "$LEGACYDIR")
            .replace(&self.root, "$ROOT")
    }
}

/// Standard error, shared by the session and its `User`, so their lines keep their order.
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

fn pair(value: &(String, Option<String>)) -> Value {
    json!([value.0, value.1])
}

/// The fields `parse_case` records.
fn parser_fields(ap: &mut ArgParser, paths: &Paths) -> Value {
    let mut fields = json!({
        "open_gui": ap.open_gui,
        "open": ap.open,
        "username": ap.username,
        "password": ap.password,
        "exports": ap.exports.iter().map(pair).collect::<Vec<_>>(),
        "actions": ap.actions.iter().map(|(a, o)| json!([a, o])).collect::<Vec<_>>(),
        "imports": ap.imports.iter().map(pair).collect::<Vec<_>>(),
        "removes": ap.removes,
        "imp_db_path": ap.imp_db_path,
        "list": ap.list,
        "list_more": ap.list_more,
        "list_table": ap.list_table,
        "database_names": ap.database_names,
        "help": ap.help,
        "usage": ap.usage,
        "force_unlock": ap.force_unlock,
        "create": ap.create,
        "quiet": ap.quiet,
        "auto_accept": ap.auto_accept,
        "errors": ap.errors.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>(),
    });
    fields["need_gui"] = json!(ap.need_gui());
    fields["open_after_need_gui"] = json!(ap.open);
    serde_json::from_str(&paths.normalize(&fields.to_string())).expect("fields")
}

/// Keys compared regardless of order.
fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<_> = map.keys().cloned().collect();
            keys.sort();
            Value::Object(
                keys.into_iter()
                    .map(|k| (k.clone(), sorted(&map[&k])))
                    .collect(),
            )
        }
        other => other.clone(),
    }
}

#[test]
fn argparser_matches_gramps() {
    config_home();
    let mut failures = Vec::new();
    for (ix, case) in record()["parse"]
        .as_array()
        .expect("parse")
        .iter()
        .cloned()
        .map(in_sagas_words)
        .enumerate()
    {
        let dir = fresh_dir("parse", ix);
        let paths = Paths::new(&dir);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut ap = ArgParser::new(paths.argv(&case["argv"]), &mut out, &mut err);
        let mut got = json!({
            "argv": case["argv"],
            "exit": ap.exit,
        });
        if ap.exit.is_none() {
            got["parser"] = parser_fields(&mut ap, &paths);
        }
        got["stdout"] = json!(paths.normalize(&String::from_utf8(out).expect("utf-8")));
        got["stderr"] = json!(paths.normalize(&String::from_utf8(err).expect("utf-8")));
        if sorted(&got) != sorted(&case) {
            failures.push(format!(
                "{}\n  gramps: {case}\n  saga:   {got}",
                case["argv"]
            ));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The files of the directory, as `cli_case` records them.
fn files(dir: &Path, paths: &Paths) -> Value {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .expect("directory")
        .map(|e| e.expect("entry").path())
        .collect();
    names.sort();
    let mut files = serde_json::Map::new();
    for path in names {
        let mut data = std::fs::read(&path).expect("file");
        if data.starts_with(&[0x1f, 0x8b]) {
            let mut plain = Vec::new();
            flate2::read::GzDecoder::new(&data[..])
                .read_to_end(&mut plain)
                .expect("gzip");
            data = plain;
        }
        let name = path
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        files.insert(
            name,
            json!(paths.normalize(&String::from_utf8(data).expect("utf-8"))),
        );
    }
    Value::Object(files)
}

/// A whole session of `cli_fixture.py`, run by Saga, recorded as the fixture records Gramps'.
fn run_cli_case(case: &Value, kind: &str, ix: usize) -> Value {
    config_home();
    let dir = fresh_dir(kind, ix);
    let paths = Paths::new(&dir);
    // Gramps runs with an empty database path; Saga with an empty list of recent trees, outside the case's directory.
    let recent = fresh_dir(&format!("{kind}-recent"), ix);
    saga_db::recentfiles::set_path_override(Some(recent.join("recent-files.json")));
    id::set_det_id(true);
    clock::set_fixed(Some(FIXED_TIME));
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut ap = ArgParser::new(paths.argv(&case["argv"]), &mut out, &mut err);
    let code = if let Some(code) = ap.exit {
        json!(code)
    } else if ap.need_gui() {
        json!("gui")
    } else if let Some(help) = ap.help_text() {
        out.extend(format!("{help}\n").bytes());
        json!(0)
    } else if let Some(usage) = ap.usage_text() {
        out.extend(format!("{usage}\n").bytes());
        json!(0)
    } else {
        let shared = Shared::default();
        let user = User::with_io(
            ap.auto_accept,
            ap.quiet,
            Box::new(shared.clone()),
            Box::new(|| None),
        );
        let code = saga_cli::arghandler::startcli(
            &ap,
            user,
            GedcomOptions::gramps(),
            &mut out,
            &mut shared.clone(),
        );
        err.extend(shared.0.borrow().iter());
        // Gramps' `startcli` ends with `sys.exit(0)`.
        json!(code)
    };
    let got = json!({
        "argv": case["argv"],
        "exit": code,
        "stdout": paths.normalize(&String::from_utf8(out).expect("utf-8")),
        "stderr": paths.normalize(&String::from_utf8(err).expect("utf-8")),
        "files": files(&dir, &paths),
    });
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&recent);
    saga_db::recentfiles::set_path_override(None);
    clock::set_fixed(None);
    got
}

/// Gramps' output as Saga writes it: where it names Gramps, Saga does, and what failed is the code of the command (`port/notes.md`, M9).
fn in_sagas_words(mut case: Value) -> Value {
    for stream in ["stdout", "stderr"] {
        if let Some(text) = case[stream].as_str() {
            let text: String = text
                .split_inclusive('\n')
                .map(|line| saga_i18n::saga_words(line, line))
                .collect();
            case[stream] = json!(text);
        }
    }
    // What Gramps says failed and ends with 0, Saga ends with 1 (`port/notes.md`, M9).
    const FAILURES: [&str; 5] = [
        "Unknown tool name.",
        "Unknown report name.",
        "Unknown book name.",
        "Failed to write report. ",
        "Failed to start tool.",
    ];
    let said_failed = case["stderr"]
        .as_str()
        .is_some_and(|text| FAILURES.iter().any(|failure| text.contains(failure)));
    if said_failed && case["exit"] == json!(0) {
        case["exit"] = json!(1);
    }
    if let Some(errors) = case
        .pointer_mut("/parser/errors")
        .and_then(Value::as_array_mut)
    {
        for error in errors {
            let text = error[1].as_str().expect("message");
            error[1] = json!(text.replace("Type gramps --help", "Type saga --help"));
        }
    }
    case
}

fn assert_cases(kind: &str, expected: impl Fn(&Value) -> Value) {
    let mut failures = Vec::new();
    for (ix, case) in record()[kind].as_array().expect(kind).iter().enumerate() {
        let case = in_sagas_words(expected(case));
        let got = run_cli_case(&case, kind, ix);
        if sorted(&got) != sorted(&case) {
            failures.push(format!(
                "{}\n  gramps: {case}\n  saga:   {got}",
                case["argv"]
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn command_line_matches_gramps() {
    assert_cases("cli", Value::clone);
}

/// The tools Gramps lists for the command line that Saga has not ported (`chtype`, `evname`, `reorder_ids`), or that are Gramps' debugging tools (`dgenstats`, `test_for_date_parser_and_displayer`, `testcasegenerator`, registered when Python runs without `-O`).
const NOT_PORTED: [&str; 6] = [
    "   chtype ",
    "   dgenstats ",
    "   evname ",
    "   reorder_ids ",
    "   test_for_date_parser_and_displayer\t",
    "   testcasegenerator ",
];

#[test]
fn tool_actions_match_gramps() {
    assert_cases("tool", |case| {
        let mut case = case.clone();
        let stderr: String = case["stderr"]
            .as_str()
            .expect("stderr")
            .split_inclusive('\n')
            .filter(|line| !NOT_PORTED.iter().any(|p| line.starts_with(p)))
            // What `check.py` writes on Python's log (`logging.warning`), which Saga does not port.
            .filter(|line| !line.starts_with("WARNING:root:"))
            .collect();
        // Saga's own tools, Saga additions (`port/notes.md`), list after `check`.
        let stderr = stderr.replace(
            "   check                     - Check and Repair Database\n",
            "   check                     - Check and Repair Database\n   normalizeplaces           - Normalise places\n   normalizesources          - Normalise sources from web links\n",
        );
        case["stderr"] = json!(stderr);
        case
    });
}

/// The user directories of this test process: a fresh home as `SAGAHOME`, where the oracle's GLib directories are too. Every test that reads the preferences asks for it first: the tests run together, and the directories can only be chosen before the first read.
fn config_home() -> &'static PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let home = fresh_dir("config-home", 0);
        let vars = [
            ("SAGAHOME".to_owned(), home.to_string_lossy().into_owned()),
            (
                "XDG_CACHE_HOME".to_owned(),
                home.to_string_lossy().into_owned(),
            ),
        ]
        .into();
        assert!(
            saga_calc::config::init(saga_calc::config::UserDirs::from_vars(&vars)),
            "the preferences were read before their directories were chosen"
        );
        home
    })
}

/// A path of Saga's user directories as Gramps names it: `saga/saga<version>/saga.ini` is `gramps/gramps60/gramps.ini`.
fn gramps_name(rel: &str) -> String {
    let version = saga_calc::config::version_dir_name();
    rel.replacen(
        &format!("saga/{version}/saga.ini"),
        "gramps/gramps60/gramps.ini",
        1,
    )
    .replacen(&format!("saga/{version}/"), "gramps/gramps60/", 1)
    .replacen("saga/", "gramps/", 1)
}

/// The converse of [`gramps_name`].
fn saga_name(rel: &str) -> String {
    let version = saga_calc::config::version_dir_name();
    rel.replacen(
        "gramps/gramps60/gramps.ini",
        &format!("saga/{version}/saga.ini"),
        1,
    )
    .replacen("gramps/gramps60/", &format!("saga/{version}/"), 1)
    .replacen("gramps/", "saga/", 1)
}

fn files_under(dir: &Path, base: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, base, out);
        } else {
            out.push(saga_model::path::text(path.strip_prefix(base).unwrap()));
        }
    }
}

#[test]
fn config_options_match_gramps() {
    let home = config_home();
    let record = record();
    let inifile = saga_calc::config::user_dirs().inifile.clone();
    let mut failures = Vec::new();
    for case in record["config"].as_array().expect("config") {
        let case = &in_sagas_words(case.clone());
        let argv: Vec<String> = std::iter::once("gramps".to_owned())
            .chain(
                case["argv"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| a.as_str().unwrap().to_owned()),
            )
            .collect();
        let resets = argv
            .iter()
            .any(|a| a.starts_with("-D") || a.starts_with("--default"));
        if resets {
            let _ = std::fs::remove_dir_all(home.join("saga"));
            for rel in record["config_files"].as_array().unwrap() {
                let rel = rel.as_str().unwrap();
                let path = home.join(saga_name(rel));
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, rel).unwrap();
            }
        }
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let ap = ArgParser::new(argv, &mut out, &mut err);
        let norm = |bytes: Vec<u8>| {
            String::from_utf8(bytes)
                .unwrap()
                .replace(&inifile, "$INIFILE")
                .replace(&saga_model::path::text(home), "$HOME")
        };
        let (stdout, stderr) = (norm(out), norm(err));
        let mut got =
            json!({"argv": case["argv"], "exit": ap.exit, "stdout": stdout, "stderr": stderr});
        if let Some(exception) = case["exception"].as_str() {
            // Gramps stops with a traceback; Saga prints the exception's name and message, and exits with 1.
            let printed = stderr.lines().last().unwrap_or_default().to_owned();
            if ap.exit == Some(1) && printed.starts_with(&format!("{exception}: ")) {
                let kept: String = stderr
                    .lines()
                    .take(stderr.lines().count() - 1)
                    .map(|l| format!("{l}\n"))
                    .collect();
                got = json!({"argv": case["argv"], "exit": null, "stdout": stdout, "stderr": kept, "exception": exception});
            }
        }
        if resets {
            let mut left = Vec::new();
            files_under(&home.join("saga"), home, &mut left);
            let mut left: Vec<String> = left.iter().map(|rel| gramps_name(rel)).collect();
            left.sort();
            got["files"] = json!(left);
        }
        if sorted(&got) != sorted(case) {
            failures.push(format!(
                "{}\n  gramps: {case}\n  saga:   {got}",
                case["argv"]
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
