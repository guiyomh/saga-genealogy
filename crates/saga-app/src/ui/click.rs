//! What a click does, as the components receive it.

use gpui::{App, ClickEvent, Window};

/// What a click on a person does: open their sheet.
pub type Navigate = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What a click outside an element does (`on_mouse_down_out`).
pub type MouseDownOut = Box<dyn Fn(&gpui::MouseDownEvent, &mut Window, &mut App)>;
