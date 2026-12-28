//! The main window's rail: the sections, and what is at its foot.

use super::*;

impl Workspace {
    /// The width of the rail, folded or not.
    pub fn rail_width(&self) -> f32 {
        if self.rail_collapsed {
            RAIL_FOLDED
        } else {
            RAIL_WIDTH
        }
    }

    /// Fold the rail to its icons, or unfold it.
    pub fn toggle_rail(&mut self, cx: &mut Context<Self>) {
        self.rail_collapsed = !self.rail_collapsed;
        cx.notify();
    }

    pub fn rail_collapsed(&self) -> bool {
        self.rail_collapsed
    }

    pub(super) fn render_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let folded = self.rail_collapsed;
        let toggle_label = if folded {
            tr("Show the menu")
        } else {
            tr("Fold the menu")
        };
        let rail = div()
            .id("rail")
            .role(Role::Navigation)
            .aria_label(tr("Views"))
            .w(px(self.rail_width()))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .when(folded, |d| d.px_2().items_center())
            .bg(rgb(theme::PANEL))
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .when(!folded, |d| d.justify_between().pl_2())
                    .when(folded, |d| d.flex_col().gap_2().pb_4())
                    // The logo of the splash screen (D0), with the name when the rail is open.
                    .child(
                        div()
                            .id("rail-logo")
                            .debug_selector(|| "rail-logo".to_owned())
                            .when(folded, |d| {
                                d.tooltip(|window, cx| {
                                    let checkout = build_label::checkout();
                                    Tooltip::new(build_label::full(&checkout)).build(window, cx)
                                })
                            })
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                gpui::img(crate::start::splash::logo())
                                    .size(px(30.))
                                    .flex_none()
                                    .aria_label("Saga"),
                            )
                            .when(!folded, |d| {
                                d.child(
                                    div()
                                        .font_family(fonts::TITLE)
                                        .text_xl()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme::ACCENT))
                                        .child("Saga"),
                                )
                            }),
                    )
                    .child(
                        fold_button(
                            "rail-toggle",
                            toggle_label,
                            if folded { "expand" } else { "collapse" },
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_rail(cx))),
                    ),
            )
            // Which Saga is open: the version, or the branch and the worktree of a development build. The end of a long branch name is what tells it from another, so the middle is cut.
            .when(!folded, |d| {
                let checkout = build_label::checkout();
                let full = SharedString::from(build_label::full(&checkout));
                let tip = full.clone();
                d.child(
                    div()
                        .id("rail-build")
                        .debug_selector(|| "rail-build".to_owned())
                        .aria_label(full)
                        .w_full()
                        .pl_2()
                        .pb_4()
                        .text_size(px(11.))
                        .text_color(rgb(theme::MUTED))
                        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                        .children(build_label::lines(&checkout).into_iter().map(|line| {
                            div()
                                .w_full()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis_middle()
                                .child(line)
                        })),
                )
            });
        // In a low window the sections scroll, and the foot stays in sight.
        let mut sections = div()
            .id("rail-sections")
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .pb_2()
            .when(folded, |d| d.items_center());
        for section in Section::ALL {
            if section.after_gap() {
                sections = sections.child(div().h(px(18.)).flex_none());
            }
            let shown = self.tree.is_some() || section.without_tree();
            let active = self.section == section && shown;
            let enabled = self.section_enabled(section)
                && shown
                && (!self.busy() || section == Section::Exchange);
            let color = if active {
                theme::ACCENT
            } else if enabled {
                theme::INK
            } else {
                theme::LINE
            };
            sections = sections.child(
                div()
                    .id(SharedString::from(format!("rail-{section:?}")))
                    .flex_none()
                    .debug_selector(move || format!("rail-{section:?}"))
                    .role(Role::Button)
                    .aria_label(section.label())
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .when(folded, |d| {
                        d.py_1p5().tooltip(move |window, cx| {
                            Tooltip::new(section.label()).build(window, cx)
                        })
                    })
                    .rounded_md()
                    .text_sm()
                    .when(active, |d| {
                        d.bg(rgb(theme::ACCENT_TINT)).text_color(rgb(theme::ACCENT))
                    })
                    .when(!active && enabled, |d| {
                        d.text_color(rgb(theme::INK))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                    })
                    .when(!enabled, |d| d.text_color(rgb(theme::LINE)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if enabled {
                            this.set_section(section, cx);
                        }
                    }))
                    .child(
                        svg()
                            .path(section.icon())
                            .size(px(if folded { 20. } else { 16. }))
                            .flex_none()
                            .text_color(rgb(color)),
                    )
                    .when(!folded, |d| d.child(section.label())),
            );
        }
        rail.child(sections)
            .children(self.render_update_notice(cx))
            .when(!self.question_replaces_collaboration(), |d| {
                d.child(self.render_collaboration_box(folded, cx))
            })
            .child(self.render_rail_foot(cx))
    }

    /// The foot of the rail: Undo, Redo and a menu with the Preferences, the tree's name, Close and About. On Linux and Windows Saga has no menu bar, so these were reachable by their shortcuts only (a Saga addition, `port/notes.md`, M9).
    fn render_rail_foot(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let folded = self.rail_collapsed;
        let (undo, redo) = self.undo_labels();
        let step = |id: &'static str, icon: &str, label: Option<String>, fallback: String| {
            let enabled = label.is_some();
            let label = label.unwrap_or(fallback).replace('_', "");
            let tip = label.clone();
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(label)
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .size(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(
                    svg()
                        .path(crate::ui::assets::icon(icon))
                        .size(px(16.))
                        .text_color(rgb(if enabled { theme::INK } else { theme::LINE })),
                )
        };
        let item = |id: &'static str, text: String, enabled: bool| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::MenuItem)
                .aria_label(text.clone())
                .px_3()
                .py_1p5()
                .rounded(px(8.))
                .text_size(px(14.))
                .text_color(rgb(if enabled { theme::INK } else { theme::LINE }))
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(text)
        };
        let can_rename = self.tree.as_ref().is_some_and(|t| !t.readonly) && !self.busy();
        let has_tree = self.tree.is_some();
        // The mark of a new version whose notice was closed.
        let update = self.updates.known().is_some() && self.updates.announced().is_none();
        let dot = || div().size(px(7.)).rounded_full().bg(rgb(theme::ACCENT));
        let menu =
            self.rail_menu_open.then(|| {
                let menu =
                    div()
                        .id("rail-menu")
                        .debug_selector(|| "rail-menu".to_owned())
                        .occlude()
                        .role(Role::Menu)
                        .w(px(240.))
                        .p_1p5()
                        .flex()
                        .flex_col()
                        .rounded(px(12.))
                        .bg(rgb(theme::PANEL))
                        .border_1()
                        .border_color(rgb(theme::LINE))
                        .shadow_lg()
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.rail_menu_open = false;
                            cx.notify();
                        }))
                        .child(
                            item("rail-menu-preferences", tr("Preferences…"), true).on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.rail_menu_open = false;
                                    this.open_preferences(window, cx);
                                }),
                            ),
                        )
                        .child(
                            item("rail-menu-rename", tr("Rename Family Tree…"), can_rename)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if can_rename {
                                        this.rail_menu_open = false;
                                        this.rename_dialog(window, cx);
                                    }
                                })),
                        )
                        .child(
                            item("rail-menu-close", tr("Close the tree"), has_tree).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    if has_tree {
                                        this.rail_menu_open = false;
                                        this.close_tree(cx);
                                    }
                                }),
                            ),
                        )
                        .child(div().my_1().h(px(1.)).bg(rgb(theme::LINE)))
                        .child(
                            item("rail-menu-updates", tr("Check for Updates…"), true)
                                .flex()
                                .items_center()
                                .justify_between()
                                .when(update, |d| d.child(dot()))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rail_menu_open = false;
                                    this.look_for_updates(cx);
                                })),
                        )
                        .child(item("rail-menu-about", tr("About Saga"), true).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.rail_menu_open = false;
                                this.show_about(cx);
                            }),
                        ));
                div().absolute().bottom_full().left_0().child(
                    deferred(
                        anchored()
                            .anchor(gpui::Anchor::BottomLeft)
                            .snap_to_window()
                            .child(div().mb_1().child(menu)),
                    )
                    .with_priority(1),
                )
            });
        div()
            .id("rail-foot")
            .w_full()
            .flex()
            .when(folded, |d| d.flex_col())
            .items_center()
            .gap_1()
            .child(
                step("rail-undo", "undo", undo, tr("Undo"))
                    .on_click(cx.listener(|this, _, window, cx| this.undo(window, cx))),
            )
            .child(
                step("rail-redo", "redo", redo, tr("Redo"))
                    .on_click(cx.listener(|this, _, window, cx| this.redo(window, cx))),
            )
            .when(!folded, |d| d.child(div().flex_1()))
            .child(
                div()
                    .relative()
                    .child(
                        step(
                            "rail-more",
                            "more",
                            Some(tr("Preferences, tree, About")),
                            String::new(),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.rail_menu_open = !this.rail_menu_open;
                            cx.notify();
                        })),
                    )
                    .when(update, |d| {
                        d.child(dot().absolute().top(px(2.)).right(px(2.)))
                    })
                    .children(menu),
            )
    }
}
