//! Choosing an object of the tree in a field.

use gpui::prelude::*;
use gpui::{Context, Entity, Role, Window, div, rgb};
use gpui_component::input::{Input, InputState};
use saga_model::baseobj::Handle;

use crate::records::editor::choices::matches;
use crate::ui::form::{text_input, value};
use crate::ui::theme;

/// A search among the tree's objects, which offers the matches of its query.
pub struct Picker {
    pub choices: Vec<(Handle, String)>,
    pub query: Entity<InputState>,
}

impl Picker {
    pub fn new<T: 'static>(
        choices: Vec<(Handle, String)>,
        placeholder: String,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Self {
        Picker {
            choices,
            query: text_input(window, cx, "", placeholder),
        }
    }

    /// The query field and its matches, but those in `skip`; a click on a match calls `pick`.
    pub fn render<T: 'static>(
        &self,
        id: &str,
        skip: &[Handle],
        pick: impl Fn(&mut T, (Handle, String), &mut Window, &mut Context<T>) + Clone + 'static,
        cx: &mut Context<T>,
    ) -> gpui::Div {
        let found: Vec<(Handle, String)> = matches(&self.choices, &value(&self.query, cx), 12)
            .into_iter()
            .filter(|(h, _)| !skip.contains(h))
            .take(6)
            .cloned()
            .collect();
        let mut list = div().flex().flex_col();
        for (i, (handle, text)) in found.into_iter().enumerate() {
            let choice = (handle, text.clone());
            let query = self.query.clone();
            let pick = pick.clone();
            list = list.child(
                div()
                    .id(gpui::ElementId::Name(format!("{id}-match-{i}").into()))
                    .role(Role::ListBoxOption)
                    .aria_label(text.clone())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        query.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                        pick(this, choice.clone(), window, cx);
                        cx.notify();
                    }))
                    .child(text),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(Input::new(&self.query))
            .child(list)
    }
}
