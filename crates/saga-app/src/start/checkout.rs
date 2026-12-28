//! The git checkout a build is made from: its branch, and its worktree when it is not the main one. A Saga addition.
//!
//! `build.rs` includes this file and reads the checkout when it compiles Saga, so the names shown are those of the build that runs, not of what the folder has become since. It reads git's files itself: a build needs neither git nor a checkout.

use std::fs;
use std::path::{Path, PathBuf};

/// The branch and the worktree of a checkout.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checkout {
    /// The branch checked out; `None` on a detached HEAD (a tag, a commit).
    pub branch: Option<String>,
    /// The folder of a linked worktree (`git worktree add`); `None` in the main checkout.
    pub worktree: Option<String>,
}

/// The `HEAD` file of the checkout at `root`, and whether it is a linked worktree. `None` when `root` is not a checkout, as in an unpacked archive.
pub fn head_file(root: &Path) -> Option<(PathBuf, bool)> {
    let git = root.join(".git");
    let (dir, linked) = if git.is_dir() {
        (git, false)
    } else {
        // In a linked worktree, `.git` is a file: "gitdir: <main>/.git/worktrees/<name>".
        let text = fs::read_to_string(&git).ok()?;
        let dir = root.join(text.trim().strip_prefix("gitdir:")?.trim());
        let linked = dir
            .parent()
            .is_some_and(|parent| parent.ends_with("worktrees"));
        (dir, linked)
    };
    let head = dir.join("HEAD");
    head.is_file().then_some((head, linked))
}

/// The branch and the worktree of the checkout at `root`, both empty without one.
pub fn read(root: &Path) -> Checkout {
    let Some((head, linked)) = head_file(root) else {
        return Checkout::default();
    };
    let branch = fs::read_to_string(head).ok().and_then(|text| {
        text.trim()
            .strip_prefix("ref: refs/heads/")
            // What HEAD names in a repository that keeps its references in a "reftable".
            .filter(|branch| !branch.is_empty() && *branch != ".invalid")
            .map(str::to_owned)
    });
    let worktree = linked
        .then(|| root.file_name())
        .flatten()
        .map(|name| name.to_string_lossy().into_owned());
    Checkout { branch, worktree }
}
