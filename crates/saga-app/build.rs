//! Gives Saga the branch and the worktree it is built from, and its program its icon on Windows.

use std::path::{Path, PathBuf};

// The same file is a public module of the crate, whose tests call it.
#[allow(unreachable_pub)]
#[path = "src/start/checkout.rs"]
mod checkout;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/start/checkout.rs");
    let manifest_dir = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"),
    );
    checkout_names(&manifest_dir);
    #[cfg(windows)]
    windows_resources(&manifest_dir);
}

/// `SAGA_BRANCH` and `SAGA_WORKTREE`, for `saga_app::start::build_label`. A release is built from a tag or an archive, which have no branch.
fn checkout_names(manifest_dir: &Path) {
    let root = manifest_dir
        .join("../..")
        .canonicalize()
        .expect("the crate is two folders under the workspace");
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

/// The icon of the program, which GPUI also gives its windows, and its name.
#[cfg(windows)]
fn windows_resources(manifest_dir: &Path) {
    let folder = manifest_dir.join("../../packaging/windows");
    let resources = folder.join("saga.rc");
    println!("cargo::rerun-if-changed={}", resources.display());
    println!(
        "cargo::rerun-if-changed={}",
        folder.join("Saga.ico").display()
    );
    let version = |part: &str| {
        std::env::var(format!("CARGO_PKG_VERSION{part}")).expect("cargo sets the version")
    };
    let macros = [
        format!("SAGA_MAJOR={}", version("_MAJOR")),
        format!("SAGA_MINOR={}", version("_MINOR")),
        format!("SAGA_PATCH={}", version("_PATCH")),
        format!("SAGA_VERSION=\"{}\"", version("")),
    ];
    embed_resource::compile(
        &resources,
        embed_resource::ParamsMacrosAndIncludeDirs(macros, [&folder]),
    )
    .manifest_required()
    .expect("the resources of the Windows program compile");
}
