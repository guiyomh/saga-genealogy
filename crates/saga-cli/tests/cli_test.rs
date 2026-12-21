//! Port of gramps/cli/test/cli_test.py. `Gramps.py` and `python -m gramps` are both the `saga` binary here. `UnicodeTest` and `CLITest` create and open family trees on disk: they wait for the storage (M5).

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
