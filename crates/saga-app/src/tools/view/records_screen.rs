//! The Tools section: "Find duplicate records".
//!
//! A part of [`ToolsView`], the Tools section (`tools/view.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::tools::components::parts::{banner, card, small};

impl ToolsView {
    /// "Find duplicate records": Search, the groups by kind with their tick boxes, and Merge.
    pub(super) fn render_records(
        &self,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let tool = ToolId::DuplicateRecords;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let intro = card("records-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(muted(tr(
                        "Nothing is written until you merge. The notes, images and links of the citations ticked in a group go to the first one ticked, and the others are removed.",
                    ))))
                    .child(
                        button("records-search", tr("Search"), self.records.is_none())
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request(vec![ToolRequest::RecordsSearch], cx)
                            })),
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
            .child(intro);
        if running {
            return column.children(self.render_progress()).into_any_element();
        }
        if let Some((title, text)) = self.messages.get(&tool) {
            column = column.child(banner(false, Some(title.clone()), text.clone()));
        }
        let Some(model) = &self.records else {
            return column.into_any_element();
        };
        let kind = self.records_kind;
        let mut tabs = div().flex().flex_wrap().gap_2();
        for (index, (which, title)) in [
            (GroupKind::Same, tr("Same record")),
            (GroupKind::SameLink, tr("Same link")),
            (GroupKind::Pages, tr("Record over several views")),
            (GroupKind::Doubtful, tr("To check")),
            (GroupKind::NoNumber, tr("Number missing")),
        ]
        .into_iter()
        .enumerate()
        {
            tabs = tabs.child(
                chip(
                    format!("records-tab-{index}"),
                    format!("{title} · {}", model.count(which)),
                    kind == which,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.records_kind = which;
                    cx.notify();
                })),
            );
        }
        let help = match kind {
            GroupKind::Same => tr("The same source, view, number, year and kind of record."),
            GroupKind::SameLink => {
                tr("The same page of a web site, by its link: citing it once is enough.")
            }
            GroupKind::Pages => tr(
                "The same source and the same events, on views that follow each other. The citation kept names all the views, with their images and links.",
            ),
            GroupKind::Doubtful => tr(
                "The same number, but the view, the year, the date or the kind of record differs or is not known.",
            ),
            GroupKind::NoNumber => tr(
                "The same view, which can hold several records: give each its number, or tick those that are the same record.",
            ),
        };
        column = column.child(tabs).child(muted(help));
        let count = model.rows(kind).len();
        let mut panel = card("records-results")
            .flex_1()
            .min_h(px(320.))
            .p_0()
            .gap_0();
        panel = if count == 0 {
            panel.child(div().flex_1().p_5().child(muted(tr("None."))))
        } else {
            panel.child(
                uniform_list(
                    "records-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, _window, cx| {
                        this.render_records_rows(range, cx)
                    }),
                )
                .track_scroll(&self.records_scroll)
                .flex_1(),
            )
        };
        let lists = model.lists();
        let merged: usize = lists.iter().map(|l| l.len() - 1).sum();
        let enabled = merged > 0 && !info.readonly;
        panel = panel.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py_3()
                .border_t_1()
                .border_color(rgb(0xeef0ed))
                .child(div().flex_1().min_w_0().child(muted(format!(
                    "{} {}",
                    tr("%d citations will be merged into another.")
                        .replace("%d", &merged.to_string()),
                    tr("Merging is one change, which Undo takes back.")
                ))))
                .child(
                    button("records-merge", tr("Merge"), enabled)
                        .flex_none()
                        .when(!enabled, |d| d.opacity(0.45))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if enabled {
                                this.request(vec![ToolRequest::RecordsMerge(lists.clone())], cx);
                            }
                        })),
                ),
        );
        column.child(panel).into_any_element()
    }

    fn render_records_rows(
        &self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.records else {
            return Vec::new();
        };
        let rows = model.rows(self.records_kind);
        range
            .filter_map(|index| rows.get(index).map(|row| (index, *row)))
            .map(|(index, row)| {
                let (g, ticked) = match row {
                    RecordsRow::Group(g) => (g, model.group_ticked(g)),
                    RecordsRow::Citation(g, c) => {
                        (g, model.ticked(g, &model.groups[g].citations[c].handle))
                    }
                };
                let group = &model.groups[g];
                let line = div()
                    .id(SharedString::from(format!("records-row-{index}")))
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .child(
                        checkbox(format!("records-tick-{index}"), String::new(), ticked).on_click(
                            cx.listener(move |this, _, _, cx| {
                                if let Some(model) = &mut this.records {
                                    model.toggle(row);
                                    cx.notify();
                                }
                            }),
                        ),
                    );
                let RecordsRow::Citation(_, c) = row else {
                    return line
                        .bg(rgb(0xfbfbf9))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(group.source_title.clone()),
                        )
                        .child(muted(
                            tr("%d citations").replace("%d", &group.citations.len().to_string()),
                        ))
                        .into_any_element();
                };
                let citation = &group.citations[c];
                let mut text = Vec::new();
                if let Some(number) = &citation.page.number {
                    text.push(saga_usecases::labels::record_number(number));
                }
                text.push(citation.page.place.clone());
                text.push(
                    saga_usecases::labels::record_title(&citation.subjects)
                        .unwrap_or_else(|| tr("No person")),
                );
                let year = citation
                    .subjects
                    .iter()
                    .filter_map(|s| s.event.as_ref())
                    .map(|e| e.2)
                    .find(|y| *y != 0);
                text.extend(year.map(|y| y.to_string()));
                text.retain(|t| !t.is_empty());
                let date = saga_date::datehandler::display(&citation.date);
                let mut held = vec![citation.saga_id.clone()];
                if !date.is_empty() {
                    held.push(date);
                }
                if citation.notes > 0 {
                    held.push(tr("%d notes").replace("%d", &citation.notes.to_string()));
                }
                if citation.media > 0 {
                    held.push(tr("%d images").replace("%d", &citation.media.to_string()));
                }
                let open = citation.handle.clone();
                let view = citation.handle.clone();
                line.pl(px(32.))
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .child(
                        div()
                            .id(SharedString::from(format!("records-view-{index}")))
                            .debug_selector(move || format!("records-view-{index}"))
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .hover(|d| d.underline().text_color(rgb(theme::ACCENT)))
                            .child(text.join(" · "))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(ToolsEvent::ViewCitation(view.clone()))
                            })),
                    )
                    .child(muted(held.join(" · ")).flex_none())
                    .child(
                        small(
                            format!("records-open-{index}"),
                            if citation.page.number.is_none() && group.kind != GroupKind::SameLink {
                                tr("+ record no.")
                            } else {
                                tr("Edit")
                            },
                        )
                        .flex_none()
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(ToolsEvent::Open(ObjKey::Citation, open.clone()))
                        })),
                    )
                    .into_any_element()
            })
            .collect()
    }
}
