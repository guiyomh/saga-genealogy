//! What a click does, as the components receive it.

use gpui::{App, ClickEvent, ExternalPaths, Window};

/// What a click on a person does: open their sheet.
pub type Navigate = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What a click outside an element does (`on_mouse_down_out`).
pub type MouseDownOut = Box<dyn Fn(&gpui::MouseDownEvent, &mut Window, &mut App)>;

/// What dropping files on an element does (`on_drop`).
pub type DropFiles = Box<dyn Fn(&ExternalPaths, &mut Window, &mut App)>;
