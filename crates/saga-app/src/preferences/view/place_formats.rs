//! The formats of places, and their editor.

use std::sync::atomic::Ordering;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Entity, FontWeight, Window, div, px, rgb};
use gpui_component::input::{Input, InputEvent, InputState};

use crate::i18n::tr;
use crate::preferences::components::form::{check, choices};
use crate::preferences::formats::levels_valid;
use crate::preferences::settings::{FILE, get_int};
use crate::preferences::view::{PlaceEditor, Preferences, PreferencesEvent};
use crate::ui::form::{chip, text_input, value};
use crate::ui::theme;

impl Preferences {
    /// "Edit…" of the place format (`cb_place_fmt_dialog`): the editor on the format chosen, or closed.
    pub fn toggle_place_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.place_editor.take().is_none() {
            let index = get_int("preferences.place-format").max(0) as usize;
            self.select_place_format(index, window, cx);
        }
        cx.notify();
    }

    /// `__format_changed`: the fields of the format at `index`.
    pub fn select_place_format(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let fmt = {
            let pd = saga_calc::display_place::displayer();
            let formats = pd.get_formats();
            formats.get(index).or_else(|| formats.first()).cloned()
        };
        let Some(fmt) = fmt else {
            return;
        };
        let index = index.min(saga_calc::display_place::displayer().get_formats().len() - 1);
        let field = |this: &mut Self, text: &str, window: &mut Window, cx: &mut Context<Self>| {
            let state = text_input(window, cx, text, String::new());
            cx.subscribe(&state, |this: &mut Self, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    this.save_place_format(cx);
                }
            })
            .detach();
            let _ = this;
            state
        };
        let name = field(self, &fmt.name, window, cx);
        let levels = field(self, &fmt.levels, window, cx);
        let language = field(self, &fmt.language, window, cx);
        self.place_editor = Some(PlaceEditor {
            index,
            name,
            levels,
            language,
            error: !levels_valid(&fmt.levels),
        });
        cx.notify();
    }

    /// `__save_format`, then `save_formats`: the fields written into the format, at once.
    pub fn save_place_format(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.place_editor else {
            return;
        };
        if editor.index == 0 {
            return;
        }
        let levels = value(&editor.levels, cx);
        editor.error = !levels_valid(&levels);
        let name = value(&editor.name, cx);
        let language = value(&editor.language, cx);
        let error = editor.error;
        let index = editor.index;
        self.edit_place_format(index, cx, |fmt| {
            fmt.name = name;
            fmt.language = language;
            if !error {
                fmt.levels = levels;
            }
        });
    }

    fn edit_place_format(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut saga_calc::display_place::PlaceFormat),
    ) {
        {
            let mut pd = saga_calc::display_place::displayer();
            let mut formats = pd.get_formats().to_vec();
            if let Some(fmt) = formats.get_mut(index) {
                change(fmt);
            }
            pd.set_formats(formats);
            if FILE.load(Ordering::Relaxed) {
                let _ = pd.save_formats();
            }
        }
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    pub fn set_place_street(&mut self, street: i64, cx: &mut Context<Self>) {
        if let Some(index) = self
            .place_editor
            .as_ref()
            .map(|e| e.index)
            .filter(|i| *i > 0)
        {
            self.edit_place_format(index, cx, |fmt| fmt.street = street);
        }
    }

    pub fn set_place_reverse(&mut self, reverse: bool, cx: &mut Context<Self>) {
        if let Some(index) = self
            .place_editor
            .as_ref()
            .map(|e| e.index)
            .filter(|i| *i > 0)
        {
            self.edit_place_format(index, cx, |fmt| fmt.reverse = reverse);
        }
    }

    /// `__add`: a new format, "New", chosen.
    pub fn add_place_format(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = {
            let mut pd = saga_calc::display_place::displayer();
            let mut formats = pd.get_formats().to_vec();
            formats.push(saga_calc::display_place::PlaceFormat::new(
                &tr("New"),
                ":",
                "",
                0,
                false,
            ));
            let index = formats.len() - 1;
            pd.set_formats(formats);
            if FILE.load(Ordering::Relaxed) {
                let _ = pd.save_formats();
            }
            index
        };
        self.select_place_format(index, window, cx);
        cx.emit(PreferencesEvent::Changed);
    }

    /// `__remove`: the format chosen removed (never the first), the last one chosen.
    pub fn remove_place_format(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self
            .place_editor
            .as_ref()
            .map(|e| e.index)
            .filter(|i| *i > 0)
        else {
            return;
        };
        let last = {
            let mut pd = saga_calc::display_place::displayer();
            let mut formats = pd.get_formats().to_vec();
            formats.remove(index);
            let last = formats.len() - 1;
            pd.set_formats(formats);
            if FILE.load(Ordering::Relaxed) {
                let _ = pd.save_formats();
            }
            last
        };
        let chosen = get_int("preferences.place-format").max(0) as usize;
        if chosen == index {
            self.set_place_format(0, cx);
        } else if chosen > index {
            self.set_place_format(chosen - 1, cx);
        }
        self.select_place_format(last, window, cx);
        cx.emit(PreferencesEvent::Changed);
    }

    pub(super) fn render_place_editor(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let editor = self.place_editor.as_ref()?;
        let formats = saga_calc::display_place::displayer().get_formats().to_vec();
        let current = formats.get(editor.index).cloned()?;
        let fixed = editor.index == 0;
        let mut tabs = div().flex().flex_wrap().gap_2();
        for (i, f) in formats.iter().enumerate() {
            tabs = tabs.child(
                chip(
                    format!("pref-place-fmt-{i}"),
                    f.name.clone(),
                    i == editor.index,
                )
                .debug_selector(move || format!("pref-place-fmt-{i}"))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.select_place_format(i, window, cx)),
                ),
            );
        }
        let field = |label: String, state: &Entity<InputState>| {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .w(px(130.))
                        .flex_none()
                        .text_size(px(13.))
                        .child(label),
                )
                .child(div().flex_1().child(Input::new(state).disabled(fixed)))
        };
        let streets = [tr("Number Street"), tr("Street Number")];
        let reverse = current.reverse;
        Some(
            div()
                .id("pref-place-editor")
                .debug_selector(|| "pref-place-editor".to_owned())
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
                        .child(tr("Place Format Editor")),
                )
                .child(tabs)
                .child(field(tr("Name:"), &editor.name))
                .child(field(tr("Levels:"), &editor.levels))
                .when(editor.error, |d| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::DANGER))
                            .child(tr("Invalid format string")),
                    )
                })
                .child(field(tr("Language:"), &editor.language))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .w(px(130.))
                                .flex_none()
                                .text_size(px(13.))
                                .child(tr("Street format:")),
                        )
                        .child(choices(
                            "pref-place-street",
                            streets
                                .into_iter()
                                .enumerate()
                                .map(|(i, s)| (s, i as i64 == current.street))
                                .collect(),
                            cx,
                            |this, i, cx| this.set_place_street(i as i64, cx),
                        )),
                )
                .child(
                    check(
                        "pref-place-reverse".into(),
                        tr("Reverse display order"),
                        reverse,
                    )
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.set_place_reverse(!reverse, cx)),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            crate::ui::form::button("pref-place-add", tr("Add"), false).on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.add_place_format(window, cx)
                                }),
                            ),
                        )
                        .when(!fixed, |d| {
                            d.child(
                                crate::ui::form::button("pref-place-remove", tr("Remove"), false)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.remove_place_format(window, cx)
                                    })),
                            )
                        }),
                )
                .into_any_element(),
        )
    }
}
