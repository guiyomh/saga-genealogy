//! The options of reports: port of gramps/gen/plug/menu/.
//!
//! The option types are data (label, value, help, availability and what each type adds), with no widget: Saga's interface draws them from that data later. Gramps' options emit signals through `Callback` (`value-changed`, `avail-changed`, `options-changed`), which the reports connect to change other options; here the [`Menu`] holds the options and the handlers, and the methods of [`Menu`] that change an option emit its signals (`port/notes.md`, M8).

/// Port of gramps/gen/plug/menu/_menu.py, named as Gramps names it.
#[allow(clippy::module_inception)]
pub mod menu;
pub mod option;

pub use menu::{Handler, Menu, Signal};
pub use option::{EnumItems, MenuOption, OptionKind, SetValue};
