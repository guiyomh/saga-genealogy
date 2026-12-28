//! The Saga desktop application, on GPUI and gpui-component (stage 7, `port/plans/etape-7.md`).
//!
//! The interface is new and ports no file of `gramps/gui` (`n/a` in the ledger). Where Gramps keeps a rule in its GTK code, the module that ports it names the Gramps file and function in its header. The view data (`session`) is built without GPUI and tested with plain `cargo test`; the views are tested with GPUI's headless test context.

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

mod background;
pub mod callman;
pub mod failure;
pub mod family;
pub mod i18n;
pub mod media;
pub mod open_tree;
pub mod person;
pub mod places;
pub mod preferences;
pub mod records;
pub mod reports;
pub mod search;
pub mod session;
pub mod settings;
pub mod sharing;
pub mod shell;
pub mod start;
pub mod todo;
pub mod tools;
pub mod tree;
pub mod ui;

/// Install the logger. GPUI logs through the `log` crate and prints nothing without one (`port/plans/etape-6-framework.md`). `RUST_LOG` chooses the levels; by default, warnings, and information from Saga.
pub fn install_logger() {
    let env = env_logger::Env::default().default_filter_or("warn,saga_app=info");
    let _ = env_logger::Builder::from_env(env)
        .format_timestamp_millis()
        .try_init();
}
