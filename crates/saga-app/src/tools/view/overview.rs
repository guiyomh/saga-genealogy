//! The Tools section: the list of the tools, the overview of the tree, the heading and the progress of a tool.
//!
//! A part of [`ToolsView`], the Tools section (`tools/view.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::tools::components::parts::{banner, card};

impl ToolsView {
    pub(super) fn tree_info(&self, cx: &App) -> Option<TreeInfo> {
        let tree = self.tree.tree(cx)?;
        Some(TreeInfo {
            readonly: tree.readonly,
            path: tree.path.clone(),
        })
    }

    pub(super) fn render_list(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let mut list = div()
            .id("tools-list")
            .role(Role::Navigation)
            .aria_label(tr("Tools"))
            .w(px(270.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_5()
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(0xfbfbf9))
            .overflow_y_scroll()
            .child(
                div()
                    .id("tools-title")
                    .px_2()
                    .pb_3()
                    .font_family(fonts::TITLE)
                    .text_size(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.screen = Screen::Overview;
                        cx.notify();
                    }))
                    .child(tr("Tools")),
            );
        for (category, tools) in tools::grouped() {
            list = list.child(
                div()
                    .px_2()
                    .pt_3()
                    .pb_1()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::MUTED))
                    .child(category.label().to_uppercase()),
            );
            for tool in tools {
                let active = self.screen == Screen::Tool(tool);
                list = list.child(
                    div()
                        .id(SharedString::from(format!("tool-{tool:?}")))
                        .debug_selector(move || format!("tool-{tool:?}"))
                        .role(Role::Button)
                        .aria_label(tool.name())
                        .px_2()
                        .py_1()
                        .rounded(px(8.))
                        .text_size(px(14.))
                        .cursor_pointer()
                        .when(active, |d| {
                            d.bg(rgb(theme::ACCENT_TINT))
                                .text_color(rgb(theme::ACCENT))
                                .font_weight(FontWeight::SEMIBOLD)
                        })
                        .when(!active, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                        .on_click(cx.listener(move |this, _, _, cx| this.open(tool, cx)))
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            gpui::svg()
                                .path(crate::ui::assets::icon(tool.icon()))
                                .size(px(16.))
                                .flex_none()
                                .text_color(rgb(if active { theme::ACCENT } else { theme::MUTED })),
                        )
                        .child(div().min_w_0().child(tool.name())),
                );
            }
        }
        list
    }

    pub(super) fn render_overview(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut body = div().flex().flex_col().gap_4().max_w(px(820.));
        for (category, tools) in tools::grouped() {
            let mut group = card(format!("overview-{category:?}"))
                .gap_2()
                .child(label(category.label()));
            for tool in tools {
                group = group.child(
                    div()
                        .id(SharedString::from(format!("overview-{tool:?}")))
                        .role(Role::Button)
                        .aria_label(tool.name())
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .p_2()
                        .rounded(px(8.))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| this.open(tool, cx)))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    gpui::svg()
                                        .path(crate::ui::assets::icon(tool.icon()))
                                        .size(px(18.))
                                        .flex_none()
                                        .text_color(rgb(theme::ACCENT)),
                                )
                                .child(
                                    div()
                                        .text_size(px(15.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(tool.name()),
                                ),
                        )
                        .child(div().pl(px(26.)).child(muted(tool.description()))),
                );
            }
            body = body.child(group);
        }
        body.into_any_element()
    }

    pub(crate) fn render_heading(&self, tool: ToolId, aside: Option<String>) -> gpui::Div {
        div()
            .flex()
            .items_end()
            .gap_4()
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(muted(format!(
                        "{} › {}",
                        tr("Tools"),
                        tool.category().label()
                    )))
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(26.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tool.name()),
                    ),
            )
            .when_some(aside, |d, aside| d.child(muted(aside)))
    }

    pub(crate) fn render_progress(&self) -> Option<gpui::Div> {
        let running = self.running.as_ref()?;
        let steps = (running.steps > 1).then(|| {
            tr("step %(step)d of %(steps)d")
                .replace("%(step)d", &running.step.max(1).to_string())
                .replace("%(steps)d", &running.steps.to_string())
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_4()
                .rounded(px(12.))
                .bg(rgb(0xfbfbf9))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(14.))
                        .child(
                            div()
                                .id("tool-progress")
                                .role(Role::Status)
                                .child(running.text.clone()),
                        )
                        .children(steps.map(muted)),
                )
                .child(
                    div()
                        .id("tool-progress-bar")
                        .role(Role::ProgressIndicator)
                        .h(px(4.))
                        .w_full()
                        .rounded_full()
                        .bg(rgb(0xdfe6e3))
                        .child(div().h_full().rounded_full().bg(rgb(theme::ACCENT)).w(
                            gpui::relative(if running.steps > 1 {
                                running.step.max(1) as f32 / running.steps as f32
                            } else {
                                0.6
                            }),
                        )),
                ),
        )
    }

    /// The tree changed: the duplicate records shown are looked for again, with the ticks kept, and the corrections proposed are out of date; the comparison with another tree is made again when it is shown.
    pub fn refresh_records(&mut self, db: &saga_db::generic::DbGeneric, cx: &mut Context<Self>) {
        // The corrections proposed may no longer be those to make.
        let repairing = self
            .running
            .as_ref()
            .is_some_and(|r| r.tool == ToolId::Check);
        if let Some(done) = &mut self.check
            && !done.repaired
            && !repairing
        {
            done.stale = true;
            cx.notify();
        }
        if let Some(model) = &self.records {
            self.records = Some(model.refreshed(duplicaterecords::find(db)));
            cx.notify();
        }
        let (traced, by_another) = self.trace.tree_changed();
        if by_another {
            self.messages.remove(&ToolId::Trace);
        }
        if traced | self.browser.tree_changed() | self.compare.tree_changed() {
            cx.notify();
        }
    }

    pub(crate) fn error_banner(&self, tool: ToolId) -> Option<gpui::Div> {
        self.errors.get(&tool).map(|error| {
            banner(
                true,
                Some(tr("The tool stopped on an error")),
                error.clone(),
            )
        })
    }
}
