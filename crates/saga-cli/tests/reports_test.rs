//! Port of gramps/plugins/test/reports_test.py: the reports, exports and tools of the command line on `data/tests/data.gramps`, imported into the tree `Test_reporttest`, each run in its own process.
//!
//! As in Gramps, each report is written into the current directory under its default name (the report's id and the tree's name) and the test checks that the standard error has no "Failed to write report." and that the files Gramps lists were written. Not ported, as Saga does not make them yet (`port/notes.md`, M8): `test_navwebpage` and `test_WebCal` (the web reports), and the exports `test_export_gw`, `test_export_gpkg`, `test_export_vcs` and `test_export_vcf`.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::{Mutex, OnceLock};

const TREE_NAME: &str = "Test_reporttest";

/// `ReportControl`: the tree, created once and imported from `data.gramps`, in a directory of its own; the reports are written there. The runs are serialised, as Gramps runs its tests one after the other on one tree.
struct ReportControl {
    cwd: PathBuf,
    home: PathBuf,
    lock: Mutex<()>,
}

fn reports() -> &'static ReportControl {
    static CONTROL: OnceLock<ReportControl> = OnceLock::new();
    CONTROL.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("saga-reports-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (cwd, home) = (dir.join("cwd"), dir.join("home"));
        std::fs::create_dir_all(&cwd).expect("directory");
        let control = ReportControl {
            cwd,
            home,
            lock: Mutex::new(()),
        };
        let example =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/data.gramps");
        let out = control.call(&[
            "-C",
            TREE_NAME,
            "--import",
            example.to_str().expect("utf-8"),
        ]);
        assert_eq!(out.status.code(), Some(0), "the tree is created: {out:?}");
        control
    })
}

impl ReportControl {
    /// `call(*args)`.
    fn call(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_saga"))
            .args(args)
            .current_dir(&self.cwd)
            .env("SAGAHOME", &self.home)
            .env("SAGAHOME", &self.home)
            .env("LANGUAGE", "en")
            // As Gramps' `setup.py test`: the media path of data.gramps, `{GRAMPS_RESOURCES}/example/gramps`, is then relative to the tree's directory, where the media are not.
            .env("SAGA_RESOURCES", ".")
            .stdin(std::process::Stdio::null())
            .output()
            .expect("saga runs")
    }

    /// `addreport`'s test: the report `report_name` with `options`, then `check` on its output and the files it wrote, which are removed.
    fn report(&self, report_name: &str, options: &[(&str, &str)], files: &[String], check: Check) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut opts = format!("name={report_name}");
        for (k, v) in options {
            opts += &format!(",{k}={v}");
        }
        let out = self.call(&[
            "--force",
            "-O",
            TREE_NAME,
            "--action",
            "report",
            "--options",
            &opts,
        ]);
        let off = options
            .iter()
            .find(|(k, _)| *k == "off")
            .map(|(_, v)| *v)
            .unwrap_or("");
        let default = format!("{report_name} {TREE_NAME}.{off}");
        let contents = std::fs::read_to_string(self.cwd.join(&default)).unwrap_or_default();
        let files: Vec<String> = if files.is_empty() {
            vec![default.clone()]
        } else {
            files.to_vec()
        };
        for file in &files {
            let path = self.cwd.join(file);
            assert!(
                path.is_file(),
                "can't find '{file}' in order to delete it: {out:?}"
            );
            std::fs::remove_file(path).expect("removed");
        }
        check.assert(&out, &contents);
    }

    /// `addcli`'s test: the command `args`, then `check`; the files it wrote are removed.
    fn cli(&self, args: &[&str], files: &[&str], check: Check) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let out = self.call(args);
        for file in files {
            let path = self.cwd.join(file);
            assert!(
                path.is_file(),
                "can't find '{file}' in order to delete it: {out:?}"
            );
            std::fs::remove_file(path).expect("removed");
        }
        check.assert(&out, "");
    }
}

/// The checks of `reports_test.py`.
enum Check<'a> {
    /// `report_contains(text)`: the report's file holds the text.
    ReportContains(&'a str),
    /// `err_does_not_contain(text)`.
    ErrDoesNotContain(&'a str),
    /// `err_does_contain(text)`.
    ErrDoesContain(&'a str),
    /// `out_does_contain(lines)`.
    OutDoesContain(&'a [&'a str]),
}

impl Check<'_> {
    fn assert(&self, out: &Output, contents: &str) {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        let ok = match self {
            Check::ReportContains(text) => contents.contains(text),
            Check::ErrDoesNotContain(text) => !stderr.contains(text),
            Check::ErrDoesContain(text) => stderr.contains(text),
            Check::OutDoesContain(lines) => lines.iter().all(|line| stdout.contains(line)),
        };
        assert!(ok, "{stdout}{stderr}");
    }
}

fn numbered(report: &str, pages: usize) -> Vec<String> {
    let mut files = vec![format!("{report} {TREE_NAME}.svg")];
    files.extend((2..=pages).map(|n| format!("{report} {TREE_NAME}-{n}.svg")));
    files
}

#[test]
fn test_tag_report() {
    reports().report(
        "tag_report",
        &[("off", "txt"), ("tag", "tag1")],
        &[],
        Check::ReportContains("I0037  Smith, Edwin Michael"),
    );
}

#[test]
fn test_export_gedcom() {
    reports().cli(
        &["--force", "-O", TREE_NAME, "--export", "test_export.ged"],
        &["test_export.ged"],
        Check::ErrDoesContain("Cleaning up."),
    );
}

/// `report_list`: each report in its format, with the files Gramps writes.
fn report_in(report_name: &str, off: &str, files: &[String]) {
    reports().report(
        report_name,
        &[("off", off)],
        files,
        Check::ErrDoesNotContain("Failed to write report."),
    );
}

/// Gramps prints this tree over 6 pages; Saga tiles it over sheets with an assembly plan first, 3 files (`port/notes.md`, M8, "Batch 4: tiling" and "Thin margins for the charts").
#[test]
fn test_ancestor_chart() {
    report_in("ancestor_chart", "svg", &numbered("ancestor_chart", 3));
}

#[test]
fn test_ancestor_report() {
    report_in("ancestor_report", "txt", &[]);
}

#[test]
fn test_birthday_report() {
    report_in("birthday_report", "txt", &[]);
}

#[test]
fn test_calendar() {
    report_in("calendar", "svg", &numbered("calendar", 12));
}

#[test]
fn test_descend_chart() {
    report_in("descend_chart", "svg", &[]);
}

#[test]
fn test_descend_report() {
    report_in("descend_report", "txt", &[]);
}

#[test]
fn test_det_ancestor_report() {
    report_in("det_ancestor_report", "txt", &[]);
}

#[test]
fn test_det_descendant_report() {
    report_in("det_descendant_report", "txt", &[]);
}

#[test]
fn test_endofline_report() {
    report_in("endofline_report", "txt", &[]);
}

#[test]
fn test_family_descend_chart() {
    report_in("family_descend_chart", "svg", &[]);
}

#[test]
fn test_family_group() {
    report_in("family_group", "txt", &[]);
}

#[test]
fn test_fan_chart() {
    report_in("fan_chart", "svg", &[]);
}

#[test]
fn test_indiv_complete() {
    report_in("indiv_complete", "txt", &[]);
}

#[test]
fn test_kinship_report() {
    report_in("kinship_report", "txt", &[]);
}

#[test]
fn test_notelinkreport() {
    report_in("notelinkreport", "txt", &[]);
}

#[test]
fn test_number_of_ancestors() {
    report_in("number_of_ancestors", "txt", &[]);
}

#[test]
fn test_records() {
    report_in("records", "txt", &[]);
}

#[test]
fn test_statistics_chart() {
    report_in("statistics_chart", "svg", &numbered("statistics_chart", 3));
}

#[test]
fn test_summary() {
    report_in("summary", "txt", &[]);
}

#[test]
fn test_timeline() {
    report_in("timeline", "svg", &numbered("timeline", 2));
}

#[test]
fn test_tool_verify() {
    reports().cli(
        &[
            "--force",
            "-O",
            TREE_NAME,
            "-y",
            "--action",
            "tool",
            "--options",
            "name=verify",
        ],
        &[],
        Check::OutDoesContain(&[
            "W: Early marriage, Family: F0000, Smith, Martin and Jefferson, Elna",
            "W: Multiple parents, Person: I0061, Jones, Roberta Michele",
            "W: Multiple parents, Person: I0063, Jones, Frank Albert",
            "W: Multiple parents, Person: I0076, Smith, Marie Astri",
            "W: Multiple parents, Person: I0077, Smith, Susan Elizabeth",
            "W: Old age but no death, Person: I0004, Smith, Ingeman",
            "W: Old age but no death, Person: I0009, Smith, Emil",
            "W: Old age but no death, Person: I0011, Smith, Hanna",
            "W: Old age but no death, Person: I0058, Smith, Elaine Marie",
            "W: Old age but no death, Person: I0072, Iverson, Alice Hannah",
        ]),
    );
}

/// Gramps runs this test after the reports, in the order of the test names; it repairs the tree, so here it runs on a tree of its own, imported from the same file.
#[test]
fn test_tool_check() {
    let control = reports();
    let example =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/data.gramps");
    let tree = format!("{TREE_NAME}_check");
    // Each run writes the list of recent trees, by which `-O` finds one: two at a time, one loses what the other wrote.
    let guard = control.lock.lock().unwrap_or_else(|e| e.into_inner());
    let out = control.call(&["-C", &tree, "--import", example.to_str().expect("utf-8")]);
    drop(guard);
    assert_eq!(out.status.code(), Some(0), "the tree is created: {out:?}");
    control.cli(
        &[
            "--force",
            "-O",
            &tree,
            "-y",
            "--action",
            "tool",
            "--options",
            "name=check",
        ],
        &[],
        Check::OutDoesContain(&[
            "6 media objects were referenced, but not found",
            "References to 6 missing media objects were kept",
        ]),
    );
}
