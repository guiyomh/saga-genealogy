//! Starting Saga: the application, the splash screen, the import and export, the About window.

pub mod about;
pub mod app;
pub mod build_label;
pub mod checkout;
pub mod dock;
pub mod exchange_view;
pub mod lock_dialog;
pub mod splash;
pub mod updates;

/// The name of the application for the system: the bundle's identifier on macOS, the name of the desktop file and of its icon on Linux (`packaging/`).
pub const APP_ID: &str = "io.github.guiyomh.saga";
