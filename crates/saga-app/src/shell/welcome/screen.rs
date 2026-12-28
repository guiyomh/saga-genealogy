//! The welcome screen: the recent trees, and how to start.

use gpui::prelude::*;
use gpui::{Context, ExternalPaths, FontWeight, Role, div, img, px, rgb};
use gpui_component::input::Input;

use crate::i18n::{gramps, tr};
use crate::session;
use crate::session::TreeState;
use crate::shell::Workspace;
use crate::shell::welcome::menu::render_menu;
use crate::start::{lock_dialog, splash};
use crate::ui::{fonts, theme};

/// Width of the last column of the recent trees: the Open button and the ⋯ menu, kept on every row so that the columns line up.
const ACTIONS_WIDTH: f32 = 120.;

/// Widths of the people, last opening and state columns; the name takes the rest, and is cut short.
const PEOPLE_WIDTH: f32 = 120.;
const OPENED_WIDTH: f32 = 115.;
const STATE_WIDTH: f32 = 180.;

/// A shortcut's key cap.
fn kbd(text: &'static str) -> impl IntoElement {
    div()
        .px_1p5()
        .py_0p5()
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(theme::LINE))
        .bg(rgb(0xfbfbf9))
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::MUTED))
        .child(text)
}

/// One of the three actions on the left: an icon, a label, what it does, its shortcut.
fn action_card(
    id: &'static str,
    icon: &'static str,
    tint: (u32, u32),
    label: String,
    text: String,
    key: &'static str,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Button)
        .aria_label(label.clone())
        .w_full()
        .flex()
        .items_center()
        .gap(px(14.))
        .px_4()
        .py(px(14.))
        .rounded(px(14.))
        .border_1()
        .border_color(rgb(theme::LINE))
        .bg(rgb(theme::PANEL))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(
            div()
                .size(px(40.))
                .flex_none()
                .rounded(px(11.))
                .bg(rgb(tint.0))
                .text_color(rgb(tint.1))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(18.))
                .child(icon),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::INK))
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(text),
                ),
        )
        .when(!key.is_empty(), |d| d.child(kbd(key)))
}

/// The ⌘ of the shortcuts, or Ctrl.
pub(crate) fn shortcut(key: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        match key {
            "n" => "⌘N",
            "o" => "⌘O",
            _ => "⇧⌘I",
        }
    } else {
        match key {
            "n" => "Ctrl+N",
            "o" => "Ctrl+O",
            _ => "Shift+Ctrl+I",
        }
    }
}

/// The welcome screen.
pub fn render(ws: &Workspace, cx: &mut Context<Workspace>) -> impl IntoElement {
    let welcome = ws.welcome().clone();
    welcome.update(cx, |w, _| w.refresh());
    let (rows, filter, menu, renaming, demo_busy, error) = {
        let w = welcome.read(cx);
        (
            w.rows(cx),
            w.filter.clone(),
            w.menu.clone(),
            w.renaming.clone(),
            w.demo_busy,
            w.error.clone(),
        )
    };
    let demo = session::demo_source().is_some();
    let aside = div()
        .id("welcome-start")
        .role(Role::Complementary)
        .aria_label(tr("Start"))
        .w(px(440.))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(14.))
        .px(px(48.))
        .pt(px(56.))
        .pb_8()
        .border_r_1()
        .border_color(rgb(theme::LINE))
        .bg(rgb(0xfbfbf9))
        .child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .mb_1p5()
                .child(img(splash::logo()).size(px(56.)).aria_label("Saga"))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .font_family(fonts::TITLE)
                                .text_size(px(30.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::INK))
                                .child(tr("Welcome to Saga")),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(theme::MUTED))
                                .child(
                                    tr("Version %s · no tree open")
                                        .replace("%s", env!("CARGO_PKG_VERSION")),
                                ),
                        ),
                ),
        )
        .child(
            div()
                .mb_3()
                .text_size(px(14.))
                .text_color(rgb(0x3d474f))
                .child(tr("Open a recent tree on the right, or start with one of these actions.")),
        )
        .child(
            action_card(
                "welcome-new",
                "+",
                (0xe3efec, theme::ACCENT),
                tr("New Family Tree…"),
                tr("An empty tree, to fill in by hand"),
                shortcut("n"),
            )
            .on_click(cx.listener(|this, _, window, cx| this.new_tree(window, cx))),
        )
        .child(
            action_card(
                "welcome-open",
                "▭",
                (0xe4ecf7, 0x3b6aa8),
                tr("Open…"),
                tr("A Saga tree saved elsewhere"),
                shortcut("o"),
            )
            .on_click(cx.listener(|this, _, window, cx| this.open_dialog(window, cx))),
        )
        .child(
            action_card(
                "welcome-join",
                "⇥",
                (0xede5f3, 0x7a4f9e),
                tr("Join…"),
                tr("A tree shared by another computer"),
                "",
            )
            .on_click(cx.listener(|this, _, window, cx| {
                let join = crate::sharing::collaboration::CollaborationDialog::Join;
                this.show_collaboration(Some(join), window, cx)
            })),
        )
        .child(
            action_card(
                "welcome-import",
                "↓",
                (0xf6efe0, 0x8a5a12),
                tr("Import…"),
                tr("GEDCOM, Gramps XML, GeneWeb"),
                shortcut("i"),
            )
            .on_click(cx.listener(|this, _, window, cx| this.import_dialog(window, cx))),
        )
        .when(demo, |d| {
            d.child(
                div()
                    .mt_2()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::MUTED))
                            .child(tr("To discover").to_uppercase()),
                    )
                    .child(
                        crate::ui::form::link(
                            "welcome-demo",
                            if demo_busy {
                                tr("Preparing the demonstration tree…")
                            } else {
                                tr("Open the demonstration tree")
                            },
                        )
                        .text_size(px(14.))
                        .on_click(cx.listener(|this, _, window, cx| this.open_demo(window, cx))),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::MUTED))
                            .child(tr("A fictional family of 2,157 people, from Gramps. Your changes stay in a copy.")),
                    ),
            )
        })
        .child(div().flex_1())
        .child(
            div().flex().gap(px(18.)).child(
                crate::ui::form::link("welcome-about", tr("About Saga"))
                    .on_click(cx.listener(|this, _, _, cx| this.show_about(cx))),
            ),
        );

    let header = |text: String, width: Option<f32>| {
        div()
            .map(|d| match width {
                Some(width) => d.flex_none().w(px(width)),
                None => d.flex_1().min_w_0(),
            })
            .whitespace_nowrap()
            .px(px(14.))
            .py(px(10.))
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme::MUTED))
            .child(text.to_uppercase())
    };
    let mut table = div()
        .id("recent")
        .role(Role::Table)
        .aria_label(tr("Recent family trees"))
        .flex()
        .flex_col()
        .rounded(px(14.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(0xe8ebe8))
        .child(
            div()
                .flex()
                .border_b_1()
                .border_color(rgb(0xe3e6e2))
                .child(header(tr("Tree"), None))
                .child(header(gramps("People"), Some(PEOPLE_WIDTH)))
                .child(header(tr("Last opened"), Some(OPENED_WIDTH)))
                .child(header(tr("State"), Some(STATE_WIDTH)))
                .child(div().flex_none().w(px(ACTIONS_WIDTH))),
        );
    if rows.is_empty() {
        table = table.child(
            div()
                .p_4()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child(tr("No recent family tree")),
        );
    }
    let count = rows.len();
    for (i, row) in rows.into_iter().enumerate() {
        let highlight = row.state == TreeState::LastOpened;
        let open_path = row.path.clone();
        let name_cell = match &renaming {
            Some((path, field)) if *path == row.path => {
                div().child(Input::new(field)).into_any_element()
            }
            _ => div()
                .truncate()
                .font_family(fonts::TITLE)
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(row.name.clone())
                .into_any_element(),
        };
        let state = match row.state {
            TreeState::Locked => div()
                .flex()
                .items_center()
                .gap_1p5()
                .px_2p5()
                .py_0p5()
                .rounded_full()
                .bg(rgb(0xfbefdf))
                .text_color(rgb(0x8a4a12))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .child("🔒")
                .child(row.state_text())
                .into_any_element(),
            TreeState::LastOpened => div()
                .px_2p5()
                .py_0p5()
                .rounded_full()
                .bg(rgb(0xd9ece8))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(0x0b4f49))
                .child(row.state_text())
                .into_any_element(),
            _ => div()
                .text_size(px(13.))
                .text_color(rgb(theme::MUTED))
                .child(row.state_text())
                .into_any_element(),
        };
        let menu_path = row.path.clone();
        let more = div()
            .id(("recent-more", i))
            .debug_selector(move || format!("recent-more-{i}"))
            .role(Role::Button)
            .aria_label(tr("Other actions for %s").replace("%s", &row.name))
            .px(px(10.))
            .py_1p5()
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(0xd5dadf))
            .bg(rgb(0xf0f2ef))
            .cursor_pointer()
            .child("⋯")
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                cx.stop_propagation();
                this.open_welcome_menu(menu_path.clone(), event.position(), cx)
            }));
        let open_button =
            lock_dialog::button("recent-open", tr("Open"), true, false).on_click(cx.listener({
                let path = row.path.clone();
                move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.open_path(path.clone(), false, window, cx)
                }
            }));
        table = table.child(
            div()
                .id(("recent-item", i))
                .debug_selector(move || format!("recent-item-{i}"))
                .role(Role::Row)
                .aria_label(row.name.clone())
                .flex()
                .items_center()
                .when(i + 1 < count, |d| {
                    d.border_b_1().border_color(rgb(0xeef0ed))
                })
                .when(highlight, |d| d.bg(rgb(0xeef6f4)))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_path(open_path.clone(), false, window, cx)
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .px(px(14.))
                        .py_3()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(name_cell)
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.))
                                .text_color(rgb(theme::MUTED))
                                .child(if row.state == TreeState::Example {
                                    tr("from Gramps · local copy")
                                } else {
                                    row.path.display().to_string()
                                }),
                        ),
                )
                .child(two_lines(PEOPLE_WIDTH, row.counts_lines()))
                .child(two_lines(OPENED_WIDTH, row.last_opened_lines()))
                .child(
                    div()
                        .flex_none()
                        .w(px(STATE_WIDTH))
                        .debug_selector(move || format!("recent-state-{i}"))
                        .px(px(14.))
                        .flex()
                        .whitespace_nowrap()
                        .child(state),
                )
                .child(
                    div()
                        .flex_none()
                        .w(px(ACTIONS_WIDTH))
                        .pr(px(14.))
                        .flex()
                        .justify_end()
                        .gap_2()
                        .when(highlight, |d| d.child(open_button))
                        .child(more),
                ),
        );
    }

    let drop_zone = div()
        .id("welcome-drop")
        .role(Role::Button)
        .aria_label(tr("Drop a file here to import it into a new tree"))
        .flex_1()
        .min_h(px(120.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1p5()
        .p_5()
        .rounded(px(14.))
        .border_2()
        .border_dashed()
        .border_color(rgb(0xc9d3cf))
        .text_size(px(14.))
        .text_color(rgb(theme::MUTED))
        .drag_over::<ExternalPaths>(|style, _, _, _| style.bg(rgb(theme::ACCENT_TINT)))
        .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
            if let Some(path) = paths.paths().first() {
                this.import_path(path.clone(), window, cx);
            }
        }))
        .child(
            div()
                .text_size(px(26.))
                .text_color(rgb(theme::ACCENT))
                .child("⇪"),
        )
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::INK))
                .child(tr("Drop a file here to import it into a new tree")),
        )
        .child(".ged · .gramps · .gw");

    let main = div()
        .id("welcome-recent")
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .h_full()
        .flex()
        .flex_col()
        .gap(px(18.))
        .px(px(48.))
        .pt(px(48.))
        .pb_8()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.))
                .child(
                    div()
                        .flex_1()
                        .font_family(fonts::TITLE)
                        .text_size(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(tr("Recent trees")),
                )
                .child(div().w(px(240.)).child(
                    Input::new(&filter).prefix(div().text_color(rgb(theme::MUTED)).child("⌕")),
                )),
        )
        .child(table)
        .children(ws.render_joined(cx))
        .when_some(error, |d, error| {
            d.child(
                div()
                    .id("welcome-error")
                    .role(Role::Alert)
                    .text_size(px(13.))
                    .text_color(rgb(0xa3302a))
                    .child(error),
            )
        })
        .when_some(ws.opening(), |d, _| {
            d.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::MUTED))
                    .child(ws.status().clone()),
            )
        })
        .child(drop_zone);

    div()
        .id("welcome")
        .role(Role::Main)
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .child(aside)
        .child(main)
        .children(menu.and_then(|(path, at)| render_menu(&welcome, &path, at, cx)))
}

/// A cell of the recent trees on two lines that do not wrap: the first in ink, the second muted.
fn two_lines(width: f32, (first, second): (String, String)) -> gpui::Div {
    div()
        .flex_none()
        .w(px(width))
        .px(px(14.))
        .flex()
        .flex_col()
        .whitespace_nowrap()
        .child(
            div()
                .text_size(px(14.))
                .text_color(rgb(theme::INK))
                .child(first),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(second),
        )
}
