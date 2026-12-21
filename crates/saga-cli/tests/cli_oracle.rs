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

/// `gramps_cli.FIXED_TIME`.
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
            dir: dir.to_string_lossy().into_owned(),
            data: root
                .join("crates/saga-cli/tests/data")
                .to_string_lossy()
                .into_owned(),
            example: root
                .join("upstream/example/gramps/data.gramps")
                .to_string_lossy()
                .into_owned(),
            legacy: root
                .join("crates/saga-gedcom/tests/data/header/legacy.ged")
                .to_string_lossy()
                .into_owned(),
            root: root.to_string_lossy().into_owned(),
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
    let mut failures = Vec::new();
    for (ix, case) in record()["parse"]
        .as_array()
        .expect("parse")
        .iter()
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
        if sorted(&got) != sorted(case) {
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

#[test]
fn command_line_matches_gramps() {
    let mut failures = Vec::new();
    for (ix, case) in record()["cli"].as_array().expect("cli").iter().enumerate() {
        let dir = fresh_dir("cli", ix);
        let paths = Paths::new(&dir);
        // Gramps runs with an empty database path; Saga with an empty list of recent trees, outside the case's directory.
        let recent = fresh_dir("cli-recent", ix);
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
        if sorted(&got) != sorted(case) {
            failures.push(format!(
                "{}\n  gramps: {case}\n  saga:   {got}",
                case["argv"]
            ));
        }
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&recent);
    }
    saga_db::recentfiles::set_path_override(None);
    clock::set_fixed(None);
    assert!(
        failures.is_empty(),
        "{} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
