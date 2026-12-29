//! The Tools section: "Normalise sources from web links".
//!
//! A part of [`ToolsView`], the Tools section (`tools/view.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::tools::components::parts::{banner, card, small};

impl ToolsView {
    /// "Normalise sources from web links": Preview, the numbers of what Apply writes, the repositories, registers and citations with their tick boxes, the sources removed or kept, the links not recognised, the citations left, Apply and Copy the preview.
    pub(super) fn render_normalize(
        &self,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let tool = ToolId::NormalizeSources;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let intro = card("normalize-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(muted(tr(
                        "Nothing is written until you apply: the preview shows every repository, source and citation the run creates, changes or removes.",
                    ))))
                    .child(
                        button("normalize-preview", tr("Preview"), self.normalize.is_none())
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request(vec![ToolRequest::NormalizePreview], cx)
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
        let Some(model) = &self.normalize else {
            return column.into_any_element();
        };
        let s = model.summary();
        let numbers = [
            (
                tr("Repositories"),
                tr("%(new)d new, %(reused)d reused")
                    .replace("%(new)d", &s.repositories_new.to_string())
                    .replace("%(reused)d", &s.repositories_reused.to_string()),
            ),
            (
                tr("Register sources"),
                tr("%(new)d new, %(reused)d reused")
                    .replace("%(new)d", &s.sources_new.to_string())
                    .replace("%(reused)d", &s.sources_reused.to_string()),
            ),
            (
                tr("Citations"),
                tr("%(moved)d moved, %(new)d new")
                    .replace("%(moved)d", &s.citations_moved.to_string())
                    .replace("%(new)d", &s.citations_new.to_string()),
            ),
            (
                tr("Original sources"),
                tr("%(removed)d removed, %(kept)d kept")
                    .replace("%(removed)d", &s.sources_removed.to_string())
                    .replace("%(kept)d", &s.sources_kept.to_string()),
            ),
            (tr("Links not recognised"), s.unrecognised.to_string()),
        ];
        let mut summary = div().flex().flex_wrap().gap_3();
        for (index, (title, value)) in numbers.into_iter().enumerate() {
            summary = summary.child(
                div()
                    .id(SharedString::from(format!("normalize-number-{index}")))
                    .flex()
                    .flex_col()
                    .px_4()
                    .py_2()
                    .rounded(px(10.))
                    .bg(rgb(theme::PANEL))
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .child(muted(title))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(value),
                    ),
            );
        }
        column = column.child(summary);
        let tab = self.normalize_tab;
        let count = match tab {
            NormalizeTab::Preview => model.rows().len(),
            _ => model.lines(tab).len(),
        };
        let mut tabs = div().flex().flex_wrap().gap_2();
        for (index, (which, title)) in [
            (NormalizeTab::Preview, tr("Preview")),
            (NormalizeTab::Removed, tr("Sources removed")),
            (
                NormalizeTab::Kept,
                tr("Sources kept: they hold more than their links"),
            ),
            (
                NormalizeTab::Unrecognised,
                tr("Links not recognised, left as they are"),
            ),
            (NormalizeTab::Left, tr("Citations left where they are")),
        ]
        .into_iter()
        .enumerate()
        {
            let text = match which {
                NormalizeTab::Preview => title,
                _ => format!("{title} · {}", model.lines(which).len()),
            };
            tabs = tabs.child(
                chip(format!("normalize-tab-{index}"), text, tab == which).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.normalize_tab = which;
                        cx.notify();
                    },
                )),
            );
        }
        column = column.child(tabs);
        let enabled = !model.current().is_empty() && !info.readonly;
        let mut panel = card("normalize-results")
            .flex_1()
            .min_h(px(320.))
            .p_0()
            .gap_0();
        if count == 0 && tab == NormalizeTab::Preview {
            panel = panel.child(
                div()
                    .p_5()
                    .child(muted(tr("No source has a web link the tool recognises."))),
            );
        } else if count == 0 {
            panel = panel.child(div().p_5().child(muted(tr("None."))));
        } else {
            panel = panel.child(
                uniform_list(
                    "normalize-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, _window, cx| {
                        this.render_normalize_rows(range, cx)
                    }),
                )
                .track_scroll(&self.normalize_scroll)
                .flex_1(),
            );
        }
        let report = model.current().report().join("\n");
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
                    tr("Untick a repository or a register to leave it out: the sources with a link to it are left as they are."),
                    tr("Applying is one change, which Undo takes back.")
                ))))
                .child(small("normalize-copy", tr("Copy the preview")).flex_none().on_click(
                    move |_, _, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(report.clone()))
                    },
                ))
                .child(
                    button("normalize-apply", tr("Apply"), enabled).flex_none().on_click(cx.listener(
                        move |this, _, _, cx| {
                            if !enabled {
                                return;
                            }
                            if let Some(model) = &this.normalize {
                                let plan = model.current().clone();
                                this.request(vec![ToolRequest::NormalizeApply(plan)], cx);
                            }
                        },
                    )),
                ),
        );
        column = column.child(panel);
        column.into_any_element()
    }

    fn render_normalize_rows(
        &self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.normalize else {
            return Vec::new();
        };
        if self.normalize_tab != NormalizeTab::Preview {
            let lines = model.lines(self.normalize_tab);
            let class = match self.normalize_tab {
                NormalizeTab::Left => ObjKey::Citation,
                _ => ObjKey::Source,
            };
            return range
                .filter_map(|index| lines.get(index).map(|line| (index, line.clone())))
                .map(|(index, (handle, text))| {
                    div()
                        .id(SharedString::from(format!("normalize-line-{index}")))
                        .w_full()
                        .h(px(ROW))
                        .flex()
                        .items_center()
                        .px_3()
                        .border_b_1()
                        .border_color(rgb(0xeef0ed))
                        .text_size(px(13.))
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                            if event.click_count() > 1 {
                                cx.emit(ToolsEvent::Open(class, handle.clone()));
                            }
                        }))
                        .child(div().min_w_0().truncate().child(text))
                        .into_any_element()
                })
                .collect();
        }
        let rows = model.rows();
        let state = |existing: bool| if existing { tr("reused") } else { tr("new") };
        range
            .filter_map(|index| rows.get(index).map(|row| (index, *row)))
            .map(|(index, row)| {
                let applied = model.applied(row);
                let line = div()
                    .id(SharedString::from(format!("normalize-row-{index}")))
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .when(!applied, |d| d.opacity(0.45));
                match row {
                    NormalizeRow::Repository(r) => {
                        let repo = &model.tree[r];
                        line.bg(rgb(0xfbfbf9))
                            .child(
                                checkbox(
                                    format!("normalize-tick-{index}"),
                                    String::new(),
                                    model.ticked(row),
                                )
                                .on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.toggle_normalize(row, cx)
                                    }),
                                ),
                            )
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(repo.site.name),
                            )
                            .child(muted(repo.site.home.to_owned()))
                            .child(div().flex_1())
                            .child(chip(
                                format!("normalize-state-{index}"),
                                match &repo.existing {
                                    Some(e) => format!("{} {}", state(true), e.saga_id),
                                    None => state(false),
                                },
                                false,
                            ))
                            .into_any_element()
                    }
                    NormalizeRow::Register(r, g) => {
                        let register = &model.tree[r].registers[g];
                        line.pl(px(32.))
                            .child(
                                checkbox(
                                    format!("normalize-tick-{index}"),
                                    String::new(),
                                    model.ticked(row),
                                )
                                .on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.toggle_normalize(row, cx)
                                    }),
                                ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(register.title.clone()),
                            )
                            .child(muted(
                                tr("%d citations")
                                    .replace("%d", &register.citations.len().to_string()),
                            ))
                            .child(chip(
                                format!("normalize-state-{index}"),
                                match &register.existing {
                                    Some(e) => format!("{} {}", state(true), e.saga_id),
                                    None => state(false),
                                },
                                false,
                            ))
                            .into_any_element()
                    }
                    NormalizeRow::Citation(r, g, c) => {
                        let citation = &model.tree[r].registers[g].citations[c];
                        let handle = citation.citation.handle.clone();
                        let what = if citation.copy {
                            tr("new, copy of %s").replace("%s", &citation.citation.saga_id)
                        } else {
                            citation.citation.saga_id.clone()
                        };
                        let by = citation
                            .cited_by
                            .iter()
                            .map(|(class, id)| format!("{} {id}", gramps(class)))
                            .collect::<Vec<_>>()
                            .join(", ");
                        let url = citation
                            .note_text
                            .lines()
                            .last()
                            .unwrap_or_default()
                            .to_owned();
                        line.pl(px(64.))
                            .text_size(px(13.))
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                            .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                                if event.click_count() > 1 {
                                    cx.emit(ToolsEvent::Open(ObjKey::Citation, handle.clone()));
                                }
                            }))
                            .child(div().w(px(150.)).flex_none().truncate().child(what))
                            .child(
                                div()
                                    .w(px(130.))
                                    .flex_none()
                                    .truncate()
                                    .child(citation.page.clone()),
                            )
                            .child(
                                div()
                                    .w(px(170.))
                                    .flex_none()
                                    .truncate()
                                    .text_color(rgb(theme::MUTED))
                                    .child(tr("from %s").replace("%s", &citation.from.saga_id)),
                            )
                            .child(
                                div()
                                    .w(px(220.))
                                    .flex_none()
                                    .truncate()
                                    .text_color(rgb(theme::MUTED))
                                    .child(by),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(rgb(theme::ACCENT))
                                    .child(url),
                            )
                            .into_any_element()
                    }
                }
            })
            .collect()
    }
}
