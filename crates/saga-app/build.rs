//! Gives Saga the branch and the worktree it is built from.

use std::path::{Path, PathBuf};

#[path = "src/checkout.rs"]
mod checkout;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/checkout.rs");
    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    checkout_names(&manifest_dir);
}

/// `SAGA_BRANCH` and `SAGA_WORKTREE`, for `saga_app::build_label`. A release is built from a tag or an archive, which have no branch.
fn checkout_names(manifest_dir: &Path) {
    let root = manifest_dir.join("../..").canonicalize().unwrap();
    // Git writes HEAD when the branch changes, and only then: a commit does not compile Saga again.
    if let Some((head, _)) = checkout::head_file(&root) {
        println!("cargo::rerun-if-changed={}", head.display());
    }
    let checkout = checkout::read(&root);
    if let Some(branch) = checkout.branch {
        println!("cargo::rustc-env=SAGA_BRANCH={branch}");
    }
    if let Some(worktree) = checkout.worktree {
        println!("cargo::rustc-env=SAGA_WORKTREE={worktree}");
    }
}
