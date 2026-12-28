//! The branch, the worktree or the version under the rail's logo (`saga_app::start::checkout`, `saga_app::start::build_label`), and the logo of the Dock.

mod common;

use std::fs;

use common::TempDir;
use saga_app::start::build_label::{full, lines};
use saga_app::start::checkout::{Checkout, read};
use saga_app::start::splash::version_line;

fn checkout(branch: Option<&str>, worktree: Option<&str>) -> Checkout {
    Checkout {
        branch: branch.map(str::to_owned),
        worktree: worktree.map(str::to_owned),
    }
}

#[test]
fn the_main_checkout_gives_its_branch() {
    let dir = TempDir::new("checkout-main");
    fs::create_dir(dir.file(".git")).unwrap();
    fs::write(dir.file(".git/HEAD"), "ref: refs/heads/claude/a-topic\n").unwrap();
    assert_eq!(read(&dir.0), checkout(Some("claude/a-topic"), None));
    // A tag or a commit checked out: no branch.
    fs::write(
        dir.file(".git/HEAD"),
        "2229e0a7f0c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5\n",
    )
    .unwrap();
    assert_eq!(read(&dir.0), Checkout::default());
}

#[test]
fn a_linked_worktree_gives_its_branch_and_folder() {
    let dir = TempDir::new("checkout-worktree");
    let git = dir.file("main/.git/worktrees/wt1");
    let root = dir.file("cli-commands");
    fs::create_dir_all(&git).unwrap();
    fs::create_dir(&root).unwrap();
    fs::write(git.join("HEAD"), "ref: refs/heads/topic\n").unwrap();
    fs::write(root.join(".git"), format!("gitdir: {}\n", git.display())).unwrap();
    assert_eq!(read(&root), checkout(Some("topic"), Some("cli-commands")));
}

#[test]
fn an_archive_without_git_gives_nothing() {
    let dir = TempDir::new("checkout-archive");
    assert_eq!(read(&dir.0), Checkout::default());
}

#[test]
fn a_development_build_shows_its_branch_and_a_release_its_version() {
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(lines(&checkout(None, None)), [version]);
    assert_eq!(full(&checkout(None, None)), format!("Saga {version}"));
    assert_eq!(
        version_line(&checkout(None, None)),
        format!("Version {version}")
    );
    assert_ne!(
        version_line(&checkout(Some("main"), None)),
        version_line(&checkout(None, None))
    );
    assert_eq!(lines(&checkout(Some("main"), None)), ["main"]);
    let linked = checkout(Some("topic"), Some("cli-commands"));
    assert_eq!(lines(&linked), ["topic", "cli-commands"]);
    assert_eq!(
        full(&linked),
        format!("Saga {version} · branch topic · worktree cli-commands")
    );
}

/// The Dock's logo is the splash screen's, with a margin.
#[test]
fn the_dock_logo_has_a_margin() {
    assert!(saga_app::start::dock::icon_svg().contains("viewBox=\"-7.75 -7.75 79.5 79.5\""));
}
