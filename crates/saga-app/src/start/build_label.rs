//! What the rail shows under the logo, to tell which Saga is open: the version, or the branch and the worktree of a development build. A Saga addition (user's request, 2026-12-23; `port/notes.md`, M9).

use crate::start::checkout::Checkout;

/// The checkout this build was made from, read by `build.rs`.
pub fn checkout() -> Checkout {
    Checkout {
        branch: option_env!("SAGA_BRANCH").map(str::to_owned),
        worktree: option_env!("SAGA_WORKTREE").map(str::to_owned),
    }
}

/// The lines under the logo: the branch, then the worktree when there is one; the version alone for a build that has neither.
pub fn lines(checkout: &Checkout) -> Vec<String> {
    let lines: Vec<String> = [&checkout.branch, &checkout.worktree]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    if lines.is_empty() {
        vec![env!("CARGO_PKG_VERSION").to_owned()]
    } else {
        lines
    }
}

/// The same in full, for the tooltip: "Saga 0.1.0 · branch main · worktree cli-commands".
pub fn full(checkout: &Checkout) -> String {
    let mut text = format!("Saga {}", env!("CARGO_PKG_VERSION"));
    if let Some(branch) = &checkout.branch {
        text.push_str(&format!(" · branch {branch}"));
    }
    if let Some(worktree) = &checkout.worktree {
        text.push_str(&format!(" · worktree {worktree}"));
    }
    text
}
