//! The bar of the tree: the generations, the zoom, the layout, and the panel of its settings.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Role, div, px, rgb};

use crate::i18n::{gramps, tr};
use crate::tree::pedigree::{MAX_GENERATIONS, MIN_GENERATIONS};
use crate::tree::tree_settings::{TreeSettings, WheelColors};
use crate::tree::tree_view::{MAX_ZOOM, MIN_ZOOM, TreeEvent, TreeView};
use crate::ui::{colors, fonts, theme};

impl TreeView {
    pub(super) fn generations(&self) -> usize {
        self.pedigree.as_ref().map_or(4, |p| p.generations)
    }

    pub(super) fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let generations = self.generations();
        let button = |id: &'static str, label: String, glyph: &'static str, enabled: bool| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .px_2p5()
                .py_0p5()
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(0xd5dadf))
                .bg(rgb(theme::PANEL))
                .text_color(rgb(if enabled { theme::INK } else { theme::LINE }))
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(glyph)
        };
        let print = if self.settings.wheel {
            tr("Print this wheel…")
        } else {
            tr("Print this tree…")
        };
        let fewer = generations > MIN_GENERATIONS;
        let more = generations < MAX_GENERATIONS;
        div()
            .h(px(56.))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px_6()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(0xfbfbf9))
            .text_size(px(13.))
            .text_color(rgb(colors::TEXT_2))
            .child(
                div()
                    .font_family(fonts::TITLE)
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::INK))
                    .mr_2()
                    .child(tr("Ancestors")),
            )
            .child(self.render_finder(cx))
            .child(tr("Generations"))
            .child(
                button("gen-fewer", tr("One generation fewer"), "−", fewer).on_click(cx.listener(
                    move |_, _, _, cx| {
                        if fewer {
                            cx.emit(TreeEvent::Generations(generations - 1));
                        }
                    },
                )),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(generations.to_string()),
            )
            .child(
                button("gen-more", tr("One generation more"), "+", more).on_click(cx.listener(
                    move |_, _, _, cx| {
                        if more {
                            cx.emit(TreeEvent::Generations(generations + 1));
                        }
                    },
                )),
            )
            .child(div().w(px(6.)))
            .child(tr("Zoom"))
            .child(
                button("zoom-out", tr("Zoom out"), "−", self.zoom > MIN_ZOOM)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1. / 1.2, cx))),
            )
            .child(format!("{:.0} %", self.zoom * 100.))
            .child(
                button("zoom-in", tr("Zoom in"), "+", self.zoom < MAX_ZOOM)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1.2, cx))),
            )
            .child(
                button("zoom-reset", tr("Show the whole tree"), "⟲", true)
                    .on_click(cx.listener(|this, _, _, cx| this.reset_view(cx))),
            )
            .child(self.render_modes(cx))
            .child(
                div()
                    .id("tree-print")
                    .debug_selector(|| "tree-print".to_owned())
                    .role(Role::Button)
                    .flex_none()
                    .whitespace_nowrap()
                    .aria_label(print.clone())
                    .px_2p5()
                    .py_0p5()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(0xd5dadf))
                    .bg(rgb(theme::PANEL))
                    .text_color(rgb(theme::INK))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .child(print)
                    .on_click(
                        cx.listener(move |_, _, _, cx| cx.emit(TreeEvent::Print(generations))),
                    ),
            )
            .child(
                button("tree-settings", tr("Layout"), "⚙", true)
                    .debug_selector(|| "tree-settings".to_owned())
                    .when(self.settings_open, |d| d.bg(rgb(theme::ACCENT_TINT)))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_settings(cx))),
            )
    }

    /// The choice between the tree and the wheel.
    pub(super) fn render_modes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = |id: &'static str, label: String, wheel: bool| {
            let on = self.settings.wheel == wheel;
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .px_2p5()
                .py_0p5()
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(rgb(theme::ACCENT_TINT))
                        .text_color(rgb(theme::ACCENT))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut settings = this.settings;
                    settings.wheel = wheel;
                    this.set_settings(settings, cx);
                }))
        };
        div()
            .ml_auto()
            .flex_none()
            .flex()
            .rounded(px(8.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(0xd5dadf))
            .bg(rgb(theme::PANEL))
            .child(mode("tree-mode-tree", tr("Tree"), false))
            .child(mode("tree-mode-wheel", tr("Wheel"), true))
    }

    /// The settings panel: Gramps' `PedigreeView.config_panel` ("Layout"), with the wheel's options in its place when the wheel is on show, and Saga's extended style. The tree size is the toolbar's generations.
    pub(super) fn render_settings(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.settings_open {
            return None;
        }
        let s = self.settings;
        let check =
            |id: &'static str, label: String, on: bool, set: fn(&mut TreeSettings, bool)| {
                div()
                    .id(id)
                    .debug_selector(move || id.to_owned())
                    .role(Role::CheckBox)
                    .aria_label(label.clone())
                    .flex()
                    .items_center()
                    .gap_2()
                    .py_1()
                    .cursor_pointer()
                    .child(
                        div()
                            .size(px(16.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(if on { theme::ACCENT } else { 0xb8c0c6 }))
                            .bg(rgb(if on { theme::ACCENT } else { theme::PANEL }))
                            .text_size(px(11.))
                            .text_color(rgb(0xffffff))
                            .when(on, |d| d.child("✓")),
                    )
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut settings = this.settings;
                        set(&mut settings, !on);
                        this.set_settings(settings, cx);
                    }))
            };
        let choice = |id: &'static str, label: String, on: bool, set: fn(&mut TreeSettings)| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .px_3()
                .py_1()
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(if on { theme::ACCENT } else { theme::LINE }))
                .bg(rgb(if on { theme::ACCENT_TINT } else { theme::PANEL }))
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut settings = this.settings;
                    set(&mut settings);
                    this.set_settings(settings, cx);
                }))
        };
        let title = |text: String| {
            div()
                .mt_2()
                .text_size(px(12.))
                .text_color(rgb(colors::MUTED_2))
                .child(text)
        };
        let choices = || div().flex().flex_wrap().gap_2();
        let unknown = check(
            "tree-opt-unknown",
            tr("Show unknown people"),
            s.show_unknown,
            |s, v| s.show_unknown = v,
        );
        let panel = div()
            .id("tree-settings-panel")
            .debug_selector(|| "tree-settings-panel".to_owned())
            .role(Role::Dialog)
            .aria_label(tr("Layout"))
            .absolute()
            .top(px(64.))
            .right(px(16.))
            .w(px(310.))
            .flex()
            .flex_col()
            .gap_1()
            .p_4()
            .rounded(px(12.))
            .bg(rgb(theme::PANEL))
            .border_1()
            .border_color(rgb(theme::LINE))
            .shadow_lg()
            .occlude()
            .text_size(px(13.))
            .text_color(rgb(theme::INK))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(tr("Layout")));
        let panel = if s.wheel {
            panel
                .child(title(tr("Shape of the wheel")))
                .child(
                    choices()
                        .child(choice(
                            "wheel-half",
                            tr("Half circle"),
                            !s.full_circle,
                            |s| s.full_circle = false,
                        ))
                        .child(choice(
                            "wheel-full",
                            tr("Full circle"),
                            s.full_circle,
                            |s| s.full_circle = true,
                        )),
                )
                .child(title(tr("Colours")))
                .child(
                    choices()
                        .child(choice(
                            "wheel-lines",
                            tr("One for each line"),
                            s.colors == WheelColors::Lines,
                            |s| s.colors = WheelColors::Lines,
                        ))
                        .child(choice(
                            "wheel-generations",
                            tr("One for each generation"),
                            s.colors == WheelColors::Generations,
                            |s| s.colors = WheelColors::Generations,
                        ))
                        .child(choice(
                            "wheel-genders",
                            tr("Men and women"),
                            s.colors == WheelColors::Genders,
                            |s| s.colors = WheelColors::Genders,
                        )),
                )
                .child(title(tr("What is shown")))
                .child(unknown)
        } else {
            panel
                .child(title(tr("Direction of the tree")))
                .child(
                    choices()
                        .child(choice(
                            "tree-horizontal",
                            tr("Horizontal"),
                            !s.vertical,
                            |s| s.vertical = false,
                        ))
                        .child(choice("tree-vertical", tr("Vertical"), s.vertical, |s| {
                            s.vertical = true
                        })),
                )
                .child(title(tr("What is shown")))
                .child(check(
                    "tree-opt-images",
                    tr("Show images"),
                    s.show_images,
                    |s, v| s.show_images = v,
                ))
                .child(check(
                    "tree-opt-marriage",
                    tr("Show marriage data"),
                    s.show_marriage,
                    |s, v| s.show_marriage = v,
                ))
                .child(unknown)
                .child(check(
                    "tree-opt-tags",
                    tr("Show tags"),
                    s.show_tags,
                    |s, v| s.show_tags = v,
                ))
                .child(title(tr("Tree style")))
                .child(
                    choices()
                        .child(choice(
                            "tree-style-standard",
                            gramps("Standard"),
                            !s.extended,
                            |s| s.extended = false,
                        ))
                        .child(choice(
                            "tree-style-extended",
                            tr("Extended: siblings and spouses"),
                            s.extended,
                            |s| s.extended = true,
                        )),
                )
        };
        Some(
            panel
                .child(title(tr(
                    "The tree size is the number of generations, in the toolbar.",
                )))
                .into_any_element(),
        )
    }
}
