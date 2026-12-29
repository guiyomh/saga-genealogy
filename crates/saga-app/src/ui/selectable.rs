//! Texts the user selects with the mouse and copies with ⌘C or Ctrl+C (a Saga addition; Gramps' labels are `selectable` in places). `gpui_component::Root` holds the selection of the window, and answers the shortcut when something has the keyboard; `copy_selection` does it the rest of the time.

use std::ops::Range;

use gpui::{
    App, ClickEvent, ClipboardItem, Div, HighlightStyle, IntoElement, Pixels, Point, SharedString,
    Window, div, prelude::*,
};
use gpui_base::{ElementExt, GlobalState, SelectableText, TextSelection};

use crate::ui::click::Navigate;

/// A text to select, in the style of its parent. `id` is unique among its siblings.
pub(crate) fn selectable(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Div {
    selectable_styled(id, text, Vec::new())
}

/// A text to select, with a style of its own for some of its ranges.
pub(crate) fn selectable_styled(
    id: impl Into<SharedString>,
    text: impl Into<SharedString>,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
) -> Div {
    div().min_w_0().max_w_full().cursor_text().child(
        SelectableText::new(id.into(), text)
            .in_paint_order()
            .highlights(highlights),
    )
}

/// How far the pointer moves, in pixels, in a click of a hand that shook: further, it selects text.
const SHAKE: f32 = 5.;

/// Whether the button, released now after it was pressed at `pressed`, selected text: a link then does nothing. The few letters a hand that shook selected are let go.
fn has_selected(pressed: Point<Pixels>, window: &mut Window, cx: &mut App) -> bool {
    let moved = window.mouse_position() - pressed;
    let selected = f32::from(moved.x).hypot(f32::from(moved.y)) > SHAKE
        && TextSelection::has_selection(window, cx);
    if !selected {
        TextSelection::clear(window, cx);
    }
    selected
}

/// What the click on a text to select does, unless it selected text.
pub(crate) fn unless_selecting(on_click: Navigate) -> Navigate {
    Box::new(move |event, window, cx| {
        let selected = match event {
            ClickEvent::Mouse(click) => has_selected(click.down.position, window, cx),
            _ => false,
        };
        if !selected {
            on_click(event, window, cx);
        }
    })
}

/// Keeps the selection started in `page` inside it, and the others out of it: pulling the pointer over a dialog or a list selects nothing of the page behind.
pub(crate) fn selection_page(
    id: &'static str,
    page: impl ParentElement + IntoElement,
) -> impl IntoElement {
    page.contain_text_selection(id)
}

/// The press that is being answered moves something, a map for example: it selects no text.
pub(crate) fn no_selection(cx: &mut App) {
    GlobalState::suppress_text_selection(cx);
}

/// Edit > Copy and its shortcut when nothing has the keyboard, as on a sheet just opened: GPUI does not ask the window's `Root` then.
pub(crate) fn copy_selection(window: &mut Window, cx: &mut App) {
    let text = TextSelection::selected_text(window, cx).trim().to_owned();
    if !text.is_empty() {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }
}
