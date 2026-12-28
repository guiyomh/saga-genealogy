//! The rules of a list, after Gramps' sidebar filter.

use std::collections::HashSet;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Role, SharedString, Window, div, px, rgb};
use gpui_component::input::Input;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::records::editor;
use crate::records::list::texts::field_text;
use crate::records::list::view::{ListEvent, ListView};
use crate::ui::theme;

impl ListView {
    /// The rules of the tab shown.
    pub fn rules(&self) -> &[(usize, String)] {
        &self.rules
    }

    /// Fill a field of the sidebar filter: it replaces the field's earlier text; an empty text removes it.
    pub fn add_rule(&mut self, field: usize, text: &str, cx: &mut Context<Self>) {
        self.rules.retain(|(f, _)| *f != field);
        let text = text.trim();
        if !text.is_empty() {
            self.rules.push((field, text.to_owned()));
        }
        self.rule_form = None;
        self.rules_dirty = true;
        cx.emit(ListEvent::Reload);
        cx.notify();
    }

    /// Remove the rule at `index`.
    pub fn remove_rule(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.rules.len() {
            self.rules.remove(index);
            self.rules_dirty = true;
            cx.emit(ListEvent::Reload);
            cx.notify();
        }
    }

    pub(super) fn open_rule_form(
        &mut self,
        field: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rule_form = Some(field);
        let text = field_text(&self.rules, field);
        self.rule_input.update(cx, |input, cx| {
            input.set_value(text, window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    /// The rows the rules keep: Gramps' sidebar filter of the fields given, applied to the tree.
    pub(super) fn apply_rules(&self, db: &DbGeneric) -> Option<HashSet<Handle>> {
        if self.rules.is_empty() {
            return None;
        }
        let filter = self.model.rule_filter(&self.rules)?;
        match filter.apply(db, None, false) {
            Ok(handles) => Some(handles.into_iter().collect()),
            Err(error) => {
                log::warn!("list rules: {error:?}");
                Some(HashSet::new())
            }
        }
    }

    /// The rules as chips ("Place: Lanvézec ×") and "+ Rule".
    pub(super) fn render_rules(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let fields = self.model.rule_fields();
        if fields.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<AnyElement> = self
            .rules
            .iter()
            .enumerate()
            .map(|(i, (field, text))| {
                let label = format!(
                    "{} : {text}",
                    fields.get(*field).cloned().unwrap_or_default()
                );
                div()
                    .id(("list-rule", i))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .bg(rgb(theme::ACCENT_TINT))
                    .text_color(rgb(theme::ACCENT))
                    .text_size(px(13.))
                    .child(label.clone())
                    .child(
                        div()
                            .id(("list-rule-remove", i))
                            .role(Role::Button)
                            .aria_label(format!("{} {label}", tr("Remove")))
                            .cursor_pointer()
                            .child("×")
                            .on_click(cx.listener(move |this, _, _, cx| this.remove_rule(i, cx))),
                    )
                    .into_any_element()
            })
            .collect();
        out.push(
            div()
                .id("list-add-rule")
                .debug_selector(|| "list-add-rule".to_owned())
                .role(Role::Button)
                .aria_label(tr("+ Rule"))
                .px_3()
                .py_1()
                .rounded_full()
                .border_1()
                .border_dashed()
                .border_color(rgb(theme::LINE))
                .text_size(px(13.))
                .text_color(rgb(theme::MUTED))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, window, cx| {
                    if this.rule_form.is_some() {
                        this.rule_form = None;
                        cx.notify();
                    } else {
                        this.open_rule_form(0, window, cx);
                    }
                }))
                .child(tr("+ Rule"))
                .into_any_element(),
        );
        out
    }

    /// The "+ Rule" form: the fields of the sidebar filter, the text, and Add.
    pub(super) fn render_rule_form(
        &self,
        field: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let fields = self.model.rule_fields();
        div()
            .id("list-rule-form")
            .occlude()
            .absolute()
            .top(px(130.))
            .left(px(24.))
            .w(px(420.))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(fields.into_iter().enumerate().map(|(i, label)| {
                        editor::chip(
                            SharedString::from(format!("list-rule-field-{i}")),
                            label,
                            i == field,
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| this.open_rule_form(i, window, cx),
                        ))
                    })),
            )
            .child(Input::new(&self.rule_input))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        editor::button("list-rule-cancel", tr("Cancel"), false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.rule_form = None;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        editor::button("list-rule-add", tr("Add"), true).on_click(cx.listener(
                            move |this, _, _, cx| {
                                let text = this.rule_input.read(cx).value().to_string();
                                this.add_rule(field, &text, cx);
                            },
                        )),
                    ),
            )
    }
}
