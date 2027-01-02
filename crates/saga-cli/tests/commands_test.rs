//! Saga's own commands (`saga_cli::commands`): `saga export`, `saga person find`, `saga person add`, `saga person edit` and `saga transcribe`.

use std::path::{Path, PathBuf};

use saga_db::user::NoUser;
use saga_db::{DbGeneric, recentfiles};
use saga_model::event::Event;
use saga_model::person::Person;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_usecases::exchange;

/// A directory for one test, with a tree of Gramps' example (`upstream/data/tests/example.gramps`) and its own list of recent trees; removed when dropped.
struct Session {
    dir: PathBuf,
}

impl Session {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("saga-commands-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directory");
        recentfiles::set_path_override(Some(dir.join("recent-files.json")));
        let session = Session { dir };
        let example =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/example.gramps");
        exchange::import_new_db(&example, &session.dir.join("family.saga"), Box::new(NoUser))
            .expect("import example.gramps");
        session
    }

    fn path(&self, name: &str) -> String {
        self.dir.join(name).to_string_lossy().into_owned()
    }

    fn tree(&self) -> String {
        self.path("family.saga")
    }

    /// One command: exit code, standard output, standard error.
    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let mut argv = vec!["saga".to_owned()];
        argv.extend(args.iter().map(|a| (*a).to_owned()));
        assert!(saga_cli::commands::is_command(&argv), "{args:?}");
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = saga_cli::commands::run(&argv, &mut out, &mut err);
        assert!(
            !self.dir.join("family.sagalock").exists() || err_is_lock(&err),
            "the lock is removed: {args:?}"
        );
        (
            code,
            String::from_utf8(out).expect("utf-8"),
            String::from_utf8(err).expect("utf-8"),
        )
    }

    fn ok(&self, args: &[&str]) -> String {
        let (code, out, err) = self.run(args);
        assert_eq!((code, err.as_str()), (0, ""), "{args:?}");
        out
    }

    fn db(&self) -> DbGeneric {
        DbGeneric::load(&self.dir.join("family.saga"), true).expect("open")
    }

    fn person(&self, id: &str) -> Person {
        self.db()
            .get_from_saga_id::<Person>(id)
            .expect("read")
            .expect("person")
    }
}

fn err_is_lock(err: &[u8]) -> bool {
    String::from_utf8_lossy(err).contains("open elsewhere")
}

impl Drop for Session {
    fn drop(&mut self) {
        recentfiles::set_path_override(None);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn birth(db: &DbGeneric, person: &Person) -> Event {
    let handle = person.get_birth_ref().expect("birth").r#ref.clone();
    db.get_from_handle(&handle.unwrap()).expect("event")
}

#[test]
fn add_saves_the_person_with_their_birth_and_death() {
    let s = Session::new("add");
    let places = s.db().get_number_of_places();
    let out = s.ok(&[
        "person",
        "add",
        &s.tree(),
        "--given",
        "Marie",
        "--surname",
        "Dupontel",
        "--gender",
        "female",
        "--birth",
        "1850-03-12",
        "--birth-place",
        "P0000",
        "--death",
        "1911",
    ]);
    let id = out.split('\t').next().unwrap();
    assert_eq!(out, format!("{id}\tDupontel, Marie\t1850–1911\n"));
    let person = s.person(id);
    assert_eq!(person.gender, Person::FEMALE);
    assert_eq!(person.event_ref_list.len(), 2);
    let db = s.db();
    let birth = birth(&db, &person);
    assert_eq!(birth.date.get_ymd(), (1850, 3, 12));
    assert!(!birth.place.is_empty());
    assert_eq!(db.get_number_of_places(), places);
}

/// Nothing is left in the tree when a person is refused, whichever field is wrong.
#[test]
fn add_refuses_without_writing() {
    let s = Session::new("refuse");
    let count = |s: &Session| (s.db().get_number_of_people(), s.db().get_number_of_events());
    let before = count(&s);
    let tree = s.tree();
    let base = [
        "person", "add", &tree, "--given", "Marie", "--gender", "female",
    ];
    for (more, code, message) in [
        (["--birth", "sometime"], 1, "is not understood"),
        (["--birth", ""], 1, "is not understood"),
        (["--death-place", "P99999"], 1, "No place has the ID"),
        (["--gender", "nobody"], 2, ""),
    ] {
        let args: Vec<&str> = base.iter().copied().chain(more).collect();
        let (got, out, err) = s.run(&args);
        assert_eq!((got, out.as_str()), (code, ""), "{more:?} {err}");
        assert!(err.contains(message), "{more:?} {err}");
    }
    let (code, _, err) = s.run(&["person", "add", &tree, "--given", "Marie"]);
    assert!(code == 2 && err.contains("--gender"), "{err}");
    let (code, _, err) = s.run(&["person", "add", &tree, "--gender", "male"]);
    assert!(code == 2 && err.contains("--surname"), "{err}");
    assert_eq!(count(&s), before);
}

#[test]
fn edit_changes_the_given_fields_only() {
    let s = Session::new("edit");
    let tree = s.tree();
    let before = s.person("I0044");
    let event = birth(&s.db(), &before);
    let events = s.db().get_number_of_events();
    let args = [
        "person",
        "edit",
        &tree,
        "I0044",
        "--surname",
        "Durand",
        "--birth",
        "1851-01-02",
    ];

    let mut dry: Vec<&str> = args.to_vec();
    dry.push("--dry-run");
    let shown = s.ok(&dry);
    assert!(shown.contains("→ “Durand”"), "{shown}");
    assert!(shown.contains("--dry-run"), "{shown}");
    assert_eq!(s.person("I0044"), before);

    let out = s.ok(&args);
    assert!(out.starts_with("I0044\tDurand "), "{out}");
    let after = s.person("I0044");
    let changed = birth(&s.db(), &after);
    assert_eq!(
        changed.handle, event.handle,
        "the birth is changed, not added"
    );
    assert_eq!(changed.date.get_ymd(), (1851, 1, 2));
    assert_eq!(changed.place, event.place);
    assert_eq!(s.db().get_number_of_events(), events);
    let mut expected = before.clone();
    expected.primary_name.surname_list = after.primary_name.surname_list.clone();
    expected.change = after.change;
    assert_eq!(after, expected);

    let again = s.ok(&args);
    assert!(again.contains("Nothing to change."), "{again}");
    let (code, _, err) = s.run(&["person", "edit", &tree, "I99999", "--given", "X"]);
    assert!(code == 1 && err.contains("I99999"), "{err}");
    assert_eq!(s.run(&["person", "edit", &tree, "I0044"]).0, 2);
}

#[test]
fn find_lists_the_people_whose_name_holds_every_word() {
    let s = Session::new("find");
    let person = s.person("I0044");
    let given = person.primary_name.first_name.to_uppercase();
    // The tree by its title too, as for `-O`: the import names it after its file.
    for tree in [s.tree().as_str(), "example"] {
        let out = s.ok(&["person", "find", tree, &format!("{given} garner")]);
        assert!(out.lines().any(|l| l.starts_with("I0044\t")), "{out}");
        assert!(out.lines().all(|l| l.contains("Garner")), "{out}");
    }
    let (code, out, err) = s.run(&["person", "find", &s.tree(), "zzzz"]);
    assert_eq!(
        (code, out.as_str(), err.as_str()),
        (0, "", "No person found.\n")
    );
}

#[test]
fn export_writes_the_format_of_the_extension_and_filters() {
    let s = Session::new("export");
    let tree = s.tree();
    let (ged, xml) = (s.path("all.ged"), s.path("some.gramps"));
    let out = s.ok(&["export", &tree, "-o", &ged]);
    let people = s.db().get_number_of_people();
    assert!(out.contains(&format!("{people} people")), "{out}");
    assert!(std::fs::read_to_string(&ged).unwrap().starts_with("0 HEAD"));

    let (code, _, err) = s.run(&["export", &tree, "-o", &ged]);
    assert!(code == 1 && err.contains("--force"), "{err}");
    let out = s.ok(&[
        "export",
        &tree,
        "-o",
        &ged,
        "--force",
        "--no-private",
        "--no-living",
    ]);
    assert!(out.contains("private") && out.contains("living"), "{out}");
    assert!(!out.contains(&format!(" {people} people")), "{out}");

    s.ok(&["export", &tree, "-o", &xml, "--ancestors", "I0044"]);
    let mut db = DbGeneric::new();
    exchange::import_file(&mut db, Path::new(&xml), None, Box::new(NoUser)).unwrap();
    assert!(db.get_from_saga_id::<Person>("I0044").unwrap().is_some());
    assert!(db.get_number_of_people() < 100);

    let seven = s.path("seven.ged");
    s.ok(&["export", &tree, "-o", &seven, "--gedcom-version", "7.0"]);
    let text = std::fs::read_to_string(&seven).unwrap();
    assert!(text.contains("\n1 GEDC\n2 VERS 7.0\n"));
    let text = std::fs::read_to_string(&ged).unwrap();
    assert!(text.contains("\n2 VERS 5.5.1\n"));
    let version = ["--gedcom-version", "7.0", "--force"];
    let (code, _, err) = s.run(&[&["export", &tree, "-o", &xml], &version[..]].concat());
    assert!(code == 2 && err.contains("--gedcom-version"), "{err}");
    let (code, ..) = s.run(&["export", &tree, "-o", &seven, "--gedcom-version", "6"]);
    assert_eq!(code, 2);

    let (code, _, err) = s.run(&["export", &tree, "-o", &s.path("tree.txt")]);
    assert!(code == 2 && err.contains(".gramps"), "{err}");
    assert!(!Path::new(&s.path("tree.txt")).exists());
}

/// A tree open in the application is refused, for reading as for writing, and its lock stays.
#[test]
fn a_tree_open_elsewhere_is_refused() {
    let s = Session::new("locked");
    let tree = s.tree();
    let before = s.db().get_number_of_people();
    let lock = s.path("family.sagalock");
    std::fs::write(&lock, "someone@mac").unwrap();
    let ged = s.path("out.ged");
    for args in [
        vec!["export", &tree, "-o", &ged],
        vec!["person", "find", &tree, "Garner"],
        vec!["person", "add", &tree, "--given", "M", "--gender", "male"],
        vec!["person", "edit", &tree, "I0044", "--given", "M"],
    ] {
        let (code, out, err) = s.run(&args);
        assert_eq!((code, out.as_str()), (1, ""), "{args:?}");
        assert!(
            err.contains("open elsewhere") && err.contains("someone@mac"),
            "{err}"
        );
    }
    assert!(Path::new(&lock).exists() && !Path::new(&ged).exists());
    std::fs::remove_file(&lock).unwrap();
    assert_eq!(s.db().get_number_of_people(), before);
    let (code, _, err) = s.run(&["person", "find", &s.path("none.saga"), "x"]);
    assert!(code == 1 && err.contains("does not exist"), "{err}");
}

/// The program itself: the commands speak the language of the environment, dates included; Gramps' options do not change.
#[test]
fn the_program_speaks_the_language_of_the_environment() {
    let s = Session::new("french");
    let saga = |args: &[&str]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_saga"))
            .args(args)
            .env("SAGAHOME", s.dir.join("home"))
            .env_remove("LC_ALL")
            .env_remove("LC_MESSAGES")
            .env_remove("LC_TIME")
            .env_remove("LANGUAGE")
            .env("LANG", "fr_FR.UTF-8")
            .output()
            .expect("saga");
        (
            output.status.code(),
            String::from_utf8(output.stdout).unwrap() + &String::from_utf8(output.stderr).unwrap(),
        )
    };
    let (code, text) = saga(&[
        "person",
        "add",
        &s.tree(),
        "--given",
        "Marie",
        "--surname",
        "Dupontel",
        "--gender",
        "female",
        "--birth",
        "12 mars 1850",
        "--death",
        "vers 1910",
    ]);
    assert_eq!(code, Some(0), "{text}");
    let person = s.person(text.split('\t').next().unwrap());
    assert_eq!(birth(&s.db(), &person).date.get_ymd(), (1850, 3, 12));
    let (_, text) = saga(&["person", "find", &s.tree(), "zzzz"]);
    assert_eq!(text, "Aucun individu trouvé.\n");
    let (code, text) = saga(&["-O", "export"]);
    assert_eq!(code, Some(1));
    assert!(
        text.contains("Saga has no graphical interface yet"),
        "{text}"
    );
    assert_eq!(person.get_saga_id().map(String::is_empty), Some(false));
}

/// Each shell accepts the script made for it, and bash and fish complete the commands, the options and the genders with theirs. A shell that is not installed is left out.
#[test]
fn completion_scripts_work_in_their_shells() {
    let dir = std::env::temp_dir().join(format!("saga-completions-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = |shell: &str| {
        let argv = ["saga", "completions", shell].map(str::to_owned);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(saga_cli::commands::run(&argv, &mut out, &mut err), 0);
        let path = dir.join(shell);
        std::fs::write(&path, out).unwrap();
        saga_model::path::text(&path)
    };
    let shell = |program: &str, args: &[&str]| -> Option<String> {
        // Windows has a `bash` that only starts a Linux, which may not be installed.
        let works = std::process::Command::new(program)
            .args(["-c", "exit 0"])
            .output()
            .is_ok_and(|output| output.status.success());
        if !works {
            return None;
        }
        let output = std::process::Command::new(program)
            .args(args)
            .output()
            .ok()?;
        let err = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(output.status.success(), "{program}: {err}");
        Some(String::from_utf8(output.stdout).unwrap())
    };
    let check = |text: Option<String>, words: &[&str]| {
        for word in words {
            if let Some(text) = &text {
                assert!(
                    text.lines().any(|l| l.split('\t').next() == Some(word)),
                    "{word}: {text}"
                );
            }
        }
    };
    let bash = script("bash");
    let complete = |words: &str, index: usize| {
        shell(
            "bash",
            &[
                "--norc",
                "-c",
                &format!(
                    "source {bash}; COMP_WORDS=({words}); COMP_CWORD={index}; _saga saga \"${{COMP_WORDS[{index}]}}\" \"${{COMP_WORDS[{index}-1]}}\"; printf '%s\\n' \"${{COMPREPLY[@]}}\""
                ),
            ],
        )
    };
    check(
        complete("saga ''", 1),
        &["export", "person", "transcribe", "completions"],
    );
    check(complete("saga person ''", 2), &["find", "add", "edit"]);
    check(
        complete("saga export --no", 2),
        &["--no-private", "--no-living"],
    );
    check(
        complete("saga person add --gender ''", 4),
        &["female", "male", "other", "unknown"],
    );
    let fish = script("fish");
    let complete = |line: &str| {
        shell(
            "fish",
            &[
                "--no-config",
                "-c",
                &format!("source {fish}; complete -C '{line}'"),
            ],
        )
    };
    check(
        complete("saga "),
        &["export", "person", "transcribe", "completions"],
    );
    check(complete("saga person "), &["find", "add", "edit"]);
    check(
        complete("saga export --no"),
        &["--no-private", "--no-living"],
    );
    check(
        complete("saga person add --gender "),
        &["female", "male", "other", "unknown"],
    );
    shell("zsh", &["-n", &script("zsh")]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The folder of the script that stands for llama.cpp's program in the tests of `saga-transcribe`.
#[cfg(unix)]
fn transcribe(name: &str, more: &[&str]) -> (i32, String, String) {
    let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("../saga-transcribe/tests/data/model");
    let dir = std::env::temp_dir().join(format!("saga-transcribe-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("directory");
    let image = dir.join(name);
    std::fs::write(&image, "the image").expect("image");
    let mut argv = vec!["saga", "transcribe", image.to_str().expect("utf-8")];
    argv.extend(["--model", model.to_str().expect("utf-8")]);
    argv.extend(more);
    let argv: Vec<String> = argv.into_iter().map(str::to_owned).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = saga_cli::commands::run(&argv, &mut out, &mut err);
    let _ = std::fs::remove_file(&image);
    let text = |bytes| String::from_utf8(bytes).expect("utf-8");
    (code, text(out), text(err))
}

#[cfg(unix)]
#[test]
fn transcribe_prints_the_text_and_nothing_else_on_standard_output() {
    let (code, out, err) = transcribe("record.jpg", &[]);
    assert_eq!((code, out.as_str()), (0, "the image\n"));
    assert_eq!(
        err,
        "This text is a draft: check the names, the dates and the ages.\n"
    );
    let (_, out, _) = transcribe("context.jpg", &["--context", "Villeneuve, Yonne, 1850"]);
    assert_eq!(out, "Context: Villeneuve, Yonne, 1850\n");
    let (code, out, err) = transcribe("cut.jpg", &[]);
    assert_eq!((code, out.as_str()), (0, "L’an mil\n"));
    assert!(err.starts_with("The text is cut"), "{err}");
}

#[cfg(unix)]
#[test]
fn transcribe_says_why_it_cannot_read() {
    let (code, out, err) = transcribe("fails.jpg", &[]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("failed to decode buffer"), "{err}");
    let argv = ["saga", "transcribe", "record.jpg", "--model", "/nowhere"].map(str::to_owned);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(saga_cli::commands::run(&argv, &mut out, &mut err), 1);
    let err = String::from_utf8(err).expect("utf-8");
    assert!(err.contains("“/nowhere” has no llama-mtmd-cli"), "{err}");
}
