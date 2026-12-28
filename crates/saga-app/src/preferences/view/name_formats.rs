//! The formats of names, and their editor.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Window, div, px, rgb};
use gpui_component::input::{Input, InputEvent};

use crate::i18n::tr;
use crate::preferences::components::form::hint;
use crate::preferences::formats::{pattern_of, translate_format};
use crate::preferences::panels::NEW_NAME_FORMAT;
use crate::preferences::settings::custom_formats;
use crate::preferences::view::{NameRow, Preferences, PreferencesEvent};
use crate::ui::form::{text_input, value};
use crate::ui::theme;

impl Preferences {
    fn name_row(
        &self,
        num: i64,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> NameRow {
        let state = text_input(window, cx, text, String::new());
        // Taken on Enter or when the field is left, as Gramps' cell editor (`edited`): not at each key, which would store every step of the typing.
        cx.subscribe(&state, move |this, state, event: &InputEvent, cx| {
            if let InputEvent::PressEnter { .. } | InputEvent::Blur = event {
                let text = value(&state, cx);
                this.change_name_format(num, &text, cx);
            }
        })
        .detach();
        NameRow {
            num,
            text: state,
            error: None,
        }
    }

    /// "Edit…" of the name format: the custom formats of the open tree, or the editor closed.
    pub fn toggle_name_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.name_editor.take().is_none() {
            let rows = custom_formats()
                .into_iter()
                .filter(|(_, _, _, act)| *act)
                .map(|(num, name, _, _)| self.name_row(num, &name, window, cx))
                .collect();
            self.name_editor = Some(rows);
        }
        cx.notify();
    }

    /// `__new_name`: a new custom format, its text to edit.
    pub fn add_name_format(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = translate_format(NEW_NAME_FORMAT);
        let num = saga_calc::display_name::displayer().add_name_format(&name, NEW_NAME_FORMAT);
        let row = self.name_row(num, &name, window, cx);
        row.text.update(cx, |state, cx| state.focus(window, cx));
        if let Some(rows) = &mut self.name_editor
            && !rows.iter().any(|r| r.num == num)
        {
            rows.push(row);
        }
        cx.emit(PreferencesEvent::NameFormats(custom_formats()));
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// `__change_name`: the format typed, taken when it is new and can be read.
    pub fn change_name_format(&mut self, num: i64, text: &str, cx: &mut Context<Self>) {
        let text = text.trim();
        let (pattern, translation) = pattern_of(text);
        let error = {
            let nd = saga_calc::display_name::displayer();
            let exists = nd
                .get_name_format(true, false, false)
                .iter()
                .any(|(n, name, _, act)| *n != num && *act && *name == translation);
            let readable = match self.tree.as_ref().and_then(|t| t.example.as_ref()) {
                Some(name) => nd.format_str(name, &pattern).is_ok(),
                None => nd
                    .format_str(&saga_model::name::Name::default(), &pattern)
                    .is_ok(),
            };
            if text.is_empty() {
                Some(String::new())
            } else if exists {
                Some(tr("This format exists already."))
            } else if !readable {
                Some(tr("Invalid or incomplete format definition."))
            } else {
                None
            }
        };
        if error.is_none() {
            saga_calc::display_name::displayer().edit_name_format(num, &translation, &pattern);
            cx.emit(PreferencesEvent::NameFormats(custom_formats()));
            cx.emit(PreferencesEvent::Changed);
        }
        if let Some(row) = self
            .name_editor
            .as_mut()
            .and_then(|rows| rows.iter_mut().find(|r| r.num == num))
        {
            row.error = error.filter(|e| !e.is_empty());
        }
        cx.notify();
    }

    /// `cb_del_fmt_str`: the format made inactive; the default format goes back to the first one if it was this one.
    pub fn remove_name_format(&mut self, num: i64, cx: &mut Context<Self>) {
        let first = {
            let mut nd = saga_calc::display_name::displayer();
            let was_default = nd.get_default_format() == num;
            nd.set_format_inactive(num);
            was_default.then(|| nd.get_name_format(false, false, true).first().map(|f| f.0))
        };
        if let Some(Some(first)) = first {
            self.set_name_format(first, cx);
        }
        if let Some(rows) = &mut self.name_editor {
            rows.retain(|r| r.num != num);
        }
        cx.emit(PreferencesEvent::NameFormats(custom_formats()));
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    pub(super) fn render_name_editor(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let rows = self.name_editor.as_ref()?;
        let example = self.tree.as_ref().and_then(|t| t.example.clone());
        let keywords = saga_calc::keyword::keywords_table()
            .into_iter()
            .map(|k| saga_calc::keyword::get_translation_from_keyword(k.keyword))
            .collect::<Vec<_>>()
            .join(", ");
        let mut list = div().flex().flex_col().gap_2();
        for (i, row) in rows.iter().enumerate() {
            let num = row.num;
            let shown = {
                let nd = saga_calc::display_name::displayer();
                let pattern = nd
                    .get_name_format(false, true, false)
                    .into_iter()
                    .find(|f| f.0 == num)
                    .map(|f| f.2)
                    .unwrap_or_default();
                example
                    .as_ref()
                    .and_then(|name| nd.format_str(name, &pattern).ok())
                    .unwrap_or_default()
            };
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&row.text)))
                            .child(
                                crate::ui::form::link(
                                    format!("pref-name-remove-{i}"),
                                    tr("Remove"),
                                )
                                .debug_selector(move || format!("pref-name-remove-{i}"))
                                .text_color(rgb(theme::DANGER))
                                .on_click(cx.listener(
                                    move |this, _, _, cx| this.remove_name_format(num, cx),
                                )),
                            ),
                    )
                    .child(match &row.error {
                        Some(error) => div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::DANGER))
                            .child(error.clone()),
                        None => div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .child(shown),
                    }),
            );
        }
        Some(
            div()
                .id("pref-name-editor")
                .debug_selector(|| "pref-name-editor".to_owned())
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .rounded(px(12.))
                .border_1()
                .border_color(rgb(theme::LINE))
                .bg(rgb(theme::PANEL))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(14.))
                        .child(tr("Display Name Editor")),
                )
                .child(hint(format!("{} {keywords}", tr("Keywords:"))))
                .child(hint(tr(
                    "UPPERCASE keyword forces uppercase. Extra parentheses, commas are removed. Other text appears literally.",
                )))
                .child(list)
                .child(hint(tr("Custom name display options are unique to each family tree.")))
                .child(
                    div().flex().gap_2().child(
                        crate::ui::form::button("pref-name-add", tr("Add"), false).on_click(
                            cx.listener(|this, _, window, cx| this.add_name_format(window, cx)),
                        ),
                    ),
                )
                .into_any_element(),
        )
    }
}
