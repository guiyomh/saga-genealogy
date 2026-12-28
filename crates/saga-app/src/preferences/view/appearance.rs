//! The colours and the symbols.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Window, div, px, rgb};
use gpui_component::input::Input;

use crate::i18n::tr;
use crate::preferences::components::form::{choices, heading, hint, row};
use crate::preferences::panels::{COLOR_GROUPS, COLORS, SYMBOLS};
use crate::preferences::settings::{
    get_bool, get_int, parse_hex, scheme_color, set, set_scheme_color,
};
use crate::preferences::view::{Preferences, PreferencesEvent};
use crate::ui::form::chip;
use crate::ui::theme;

impl Preferences {
    /// The colour fields shown again, after a change of scheme or a restore.
    fn reload_colors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (key, state) in self.colors.clone() {
            let color = scheme_color(key, false);
            state.update(cx, |state, cx| state.set_value(color, window, cx));
        }
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// `color_scheme_changed`.
    pub fn set_color_scheme(&mut self, scheme: i64, window: &mut Window, cx: &mut Context<Self>) {
        set("colors.scheme", scheme);
        self.reload_colors(window, cx);
    }

    /// `restore_colors`: the colours of the current scheme put back to their defaults.
    pub fn restore_colors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (key, _) in &self.colors {
            let default = scheme_color(key, true);
            set_scheme_color(key, &default);
        }
        self.reload_colors(window, cx);
    }

    pub(super) fn render_colors(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let scheme = get_int("colors.scheme");
        let mut body = div()
            .flex()
            .flex_col()
            .child(heading(tr("Colors")))
            .child(hint(tr("Colors used for boxes in the graphical views")))
            .child(hint(tr(
                "Saga's tree has its own colours for people: a colour you change here takes their place; the family colours colour the family view.",
            )))
            .child(row(
                tr("Color scheme"),
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(
                        div().flex().gap_2().children(
                            [tr("Light colors"), tr("Dark colors")]
                                .into_iter()
                                .enumerate()
                                .map(|(i, text)| {
                                    chip(format!("pref-scheme-{i}"), text, scheme == i as i64)
                                        .debug_selector(move || format!("pref-scheme-{i}"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.set_color_scheme(i as i64, window, cx)
                                        }))
                                }),
                        ),
                    )
                    .child(
                        crate::ui::form::link("pref-colors-restore", tr("Restore to defaults"))
                            .debug_selector(|| "pref-colors-restore".to_owned())
                            .on_click(
                                cx.listener(|this, _, window, cx| this.restore_colors(window, cx)),
                            ),
                    ),
            ));
        for (group, title) in COLOR_GROUPS {
            let mut list = div().flex().flex_wrap().gap_x(px(24.)).gap_y_2();
            for ((label, _, g), (key, state)) in COLORS.iter().zip(self.colors.iter()) {
                if *g != group {
                    continue;
                }
                let color = parse_hex(&scheme_color(key, false)).unwrap_or(0xffffff);
                list = list.child(
                    div()
                        .w(px(300.))
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(22.))
                                .flex_none()
                                .rounded(px(6.))
                                .border_1()
                                .border_color(rgb(theme::LINE))
                                .bg(rgb(color)),
                        )
                        .child(div().w(px(96.)).flex_none().child(Input::new(state)))
                        .child(div().text_size(px(13.)).child(tr(label))),
                );
            }
            body = body.child(row(tr(title), list));
        }
        body.into_any_element()
    }

    /// `utf8_update_death_symbol`.
    pub fn set_death_symbol(&mut self, index: usize, cx: &mut Context<Self>) {
        set("utf8.death-symbol", index as i64);
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// `reset_substitution_symbol`.
    pub fn reset_symbols(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (_, key, default) in SYMBOLS {
            set(key, default);
            if let Some(state) = self.field(key).cloned() {
                state.update(cx, |state, cx| state.set_value(default, window, cx));
            }
        }
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    pub(super) fn render_symbols(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let symbols = saga_calc::symbols::Symbols::new();
        let in_use = get_bool("utf8.in-use");
        let death = get_int("utf8.death-symbol").max(0) as usize;
        let deaths: Vec<(String, bool)> = symbols
            .get_death_symbols()
            .iter()
            .enumerate()
            .map(|(i, (name, character, _))| (format!("{character} {name}"), i == death))
            .collect();
        let sample = symbols
            .all_symbols
            .iter()
            .map(|(_, character, _)| character.as_str())
            .chain(
                symbols
                    .get_death_symbols()
                    .get(death)
                    .map(|(_, character, _)| character.as_str()),
            )
            .collect::<Vec<_>>()
            .join("  ");
        let mut replacements = div().flex().flex_wrap().gap_x(px(24.)).gap_y_2();
        for (label, key, _) in SYMBOLS {
            replacements = replacements.child(
                div()
                    .w(px(260.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .w(px(150.))
                            .flex_none()
                            .text_size(px(13.))
                            .child(tr(label)),
                    )
                    .child(
                        div()
                            .w(px(90.))
                            .children(self.field(key).map(|s| Input::new(s).disabled(in_use))),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .child(heading(tr("Genealogical Symbols")))
            .child(row(
                tr("Use symbols"),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.checkbox("utf8.in-use", "Use symbols", cx))
                    .child(hint(tr(
                        "If checked, use the standard genealogic symbols (death symbol is user selectable).\nIf not checked, you can use the lower panel to customize the symbols yourself.",
                    ))),
            ))
            .child(row(
                tr("Select default death symbol"),
                choices("pref-death-symbol", deaths, cx, |this, i, cx| {
                    this.set_death_symbol(i, cx)
                }),
            ))
            .child(row(
                tr("Symbols"),
                div()
                    .text_size(px(20.))
                    .line_height(px(30.))
                    .child(sample),
            ))
            .child(row(
                tr("Default genealogy symbols replacement"),
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(replacements)
                    .child(
                        crate::ui::form::link("pref-symbols-restore", tr("Restore to defaults"))
                            .debug_selector(|| "pref-symbols-restore".to_owned())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.reset_symbols(window, cx)
                            })),
                    ),
            ))
            .into_any_element()
    }
}
