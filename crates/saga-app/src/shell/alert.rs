//! The error said in a box of the system.

use gpui::{App, PromptLevel};
use saga_usecases::tree::OpenError;

use crate::i18n::tr;

/// A short error dialog in `window`.
pub(super) fn error_dialog(window: &mut gpui::Window, error: &OpenError, cx: &mut App) {
    drop(window.prompt(
        PromptLevel::Critical,
        &error.title(),
        Some(&error.message()),
        &[tr("Close").as_str()],
        cx,
    ));
}
