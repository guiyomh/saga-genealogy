//! The Tools section: "Remove unused objects".
//!
//! A part of [`ToolsView`], the Tools section (`tools/view.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::tools::components::parts::{banner, card, header, id_text, small};

impl ToolsView {
    pub(super) fn render_unused(
        &self,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let tool = ToolId::RemoveUnused;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let mut search = div().flex().flex_wrap().items_center().gap_4().child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .child(tr("Search among")),
        );
        for (index, msgid) in UNUSED_LABELS.iter().enumerate() {
            search = search.child(
                checkbox(
                    format!("unused-option-{index}"),
                    tr(msgid),
                    self.unused_options[index],
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.unused_options[index] = !this.unused_options[index];
                    cx.notify();
                })),
            );
        }
        search = search.child(div().flex_1()).child(
            button("unused-find", menu_label("_Find"), self.unused.is_none()).on_click(
                cx.listener(|this, _, _, cx| {
                    let options = this.unused_options;
                    this.request(vec![ToolRequest::FindUnused(options)], cx)
                }),
            ),
        );
        let mut column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_4()
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool))
            .child(card("unused-search").py_3().child(search));
        if running {
            return column.children(self.render_progress()).into_any_element();
        }
        if let Some(model) = &self.unused {
            let marked = model.marked().len();
            let caption = tr("%(objects)d objects referenced by nothing · %(marked)d marked")
                .replace("%(objects)d", &model.rows.len().to_string())
                .replace("%(marked)d", &marked.to_string());
            let mut panel = card("unused-results")
                .flex_1()
                .min_h_0()
                .p_0()
                .gap_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_3()
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::MUTED))
                                .child(caption.to_uppercase()),
                        )
                        .child(small("unused-mark-all", menu_label("_Mark all")).on_click(
                            cx.listener(|this, _, _, cx| this.unused_marks(None, Some(true), cx)),
                        ))
                        .child(
                            small("unused-unmark-all", menu_label("_Unmark all")).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.unused_marks(None, Some(false), cx)
                                }),
                            ),
                        )
                        .child(
                            small("unused-invert", menu_label("In_vert marks")).on_click(
                                cx.listener(|this, _, _, cx| this.unused_marks(None, None, cx)),
                            ),
                        ),
                );
            if model.rows.is_empty() {
                panel = panel.child(div().p_5().child(muted(tr("No unused object was found."))));
            } else {
                let count = model.rows.len();
                panel = panel
                    .child(header(&[
                        (gramps("Mark"), 0.08),
                        (gramps("Type"), 0.16),
                        (tr("ID"), 0.12),
                        (gramps("Name"), 0.64),
                    ]))
                    .child(
                        uniform_list(
                            "unused-rows",
                            count,
                            cx.processor(|this, range: Range<usize>, _window, cx| {
                                this.render_unused_rows(range, cx)
                            }),
                        )
                        .track_scroll(&self.unused_scroll)
                        .flex_1(),
                    );
            }
            let enabled = marked > 0 && !info.readonly;
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(0xeef0ed))
                    .child(div().flex_1().child(muted(format!(
                        "{} {}",
                        tr("Double-click on a row to view/edit data"),
                        tr("The removal is one change, which Undo takes back.")
                    ))))
                    .child(
                        div()
                            .id("unused-remove")
                            .debug_selector(|| "unused-remove".to_owned())
                            .role(Role::Button)
                            .px_4()
                            .py_2()
                            .rounded_md()
                            .text_sm()
                            .bg(rgb(0xa3302a))
                            .text_color(rgb(theme::PANEL))
                            .when(!enabled, |d| d.opacity(0.5))
                            .when(enabled, |d| d.cursor_pointer())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !enabled {
                                    return;
                                }
                                let rows = this
                                    .unused
                                    .as_ref()
                                    .map(UnusedModel::marked)
                                    .unwrap_or_default();
                                this.request(vec![ToolRequest::RemoveUnused(rows)], cx);
                            }))
                            .child(
                                tr("Remove the %d marked objects")
                                    .replace("%d", &marked.to_string()),
                            ),
                    ),
            );
            column = column.child(panel);
        }
        column
            .child(banner(
                false,
                None,
                tr("An object is unused when no person, family, event or other object refers to it. Nothing is marked when the results open: mark what to remove. For a media object, only its record is removed, never the file on the disk."),
            ))
            .into_any_element()
    }

    fn render_unused_rows(
        &self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.unused else {
            return Vec::new();
        };
        range
            .filter_map(|index| model.rows.get(index).map(|row| (index, row)))
            .map(|(index, (row, marked))| {
                let key = unused_key(row);
                let handle = row.handle.clone();
                div()
                    .id(SharedString::from(format!("unused-row-{index}")))
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .px_3()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                        if event.click_count() > 1 {
                            cx.emit(ToolsEvent::Open(key, handle.clone()));
                        }
                    }))
                    .child(div().w(gpui::relative(0.08)).child(
                        checkbox(format!("unused-mark-{index}"), String::new(), *marked).on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.unused_marks(Some(index), None, cx);
                            }),
                        ),
                    ))
                    .child(div().w(gpui::relative(0.16)).child(type_name(key)))
                    .child(
                        div()
                            .w(gpui::relative(0.12))
                            .child(id_text(row.saga_id.clone())),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.64))
                            .truncate()
                            .child(row.text.clone()),
                    )
                    .into_any_element()
            })
            .collect()
    }
}
