//! The Saga desktop application: `saga-app [TREE.saga]`.

use std::path::PathBuf;

fn main() {
    saga_app::install_logger();
    let tree = std::env::args_os().nth(1).map(PathBuf::from);
    saga_app::app::run(tree);
}
