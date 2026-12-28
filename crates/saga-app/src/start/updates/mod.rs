//! The new versions of Saga: a menu that looks for them, a notice in the rail and the windows that tell what changes and how to install. A Saga addition, by decision of the user (2026-12-28), from an approved mock-up (`port/notes.md`, M9).
//!
//! The list comes from GitHub (`saga_net::releases`, `saga_calc::releases`). Saga installs nothing itself: it opens the file in the browser. The main window's part is `crate::shell::updates`.

pub mod dialogs;
pub mod model;
