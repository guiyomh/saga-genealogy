//! The Saga desktop application: `saga-app [TREE.saga]`.

// Without a console window on Windows; a build for development keeps it, for the log.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

fn main() {
    saga_app::install_logger();
    let tree = std::env::args_os().nth(1).map(PathBuf::from);
    saga_app::app::run(tree);
}
