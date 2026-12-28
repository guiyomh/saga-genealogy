//! The Tools section: "Normalise places".
//!
//! A part of [`ToolsView`], the Tools section (`tools/view.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::tools::components::parts::{banner, card, small};
use crate::tools::model::places::link_span;

impl ToolsView {
    /// "Normalise places": what is sent to Wikidata, Use only the answers kept, Preview, the lookup's progress, the numbers of what Apply writes, the hierarchy with its tick boxes, the places left alone, Copy the preview and Apply.
    pub(super) fn render_places(
        &self,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let tool = ToolId::NormalizePlaces;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let looking = self.places_lookup.is_some();
        let offline = self.places_offline;
        let intro = card("places-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(muted(tr(
                "The names and codes of the places are sent to Wikidata, never the people; its answers are kept on this computer, so that a second run needs no network.",
            )))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(
                        checkbox(
                            "places-offline",
                            tr("Use only the answers kept from earlier runs"),
                            offline,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.places_offline = !this.places_offline;
                            cx.notify();
                        })),
                    )
                    .child(div().flex_1())
                    .child(
                        small("places-forget", tr("Forget Wikidata's answers"))
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| {
                                let lookup = WikidataLookup::new(Some(WikidataLookup::default_cache()), true);
                                if let Err(error) = lookup.clear_cache() {
                                    this.errors.insert(ToolId::NormalizePlaces, error.to_string());
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        button("places-preview", tr("Preview"), !looking)
                            .flex_none()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !looking {
                                    this.request(vec![ToolRequest::PlacesPreview], cx)
                                }
                            })),
                    ),
            );
        let mut column = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap_4()
            .child(self.render_heading(tool, None))
            .children(self.error_banner(tool))
            .child(intro);
        if running {
            return column.children(self.render_progress()).into_any_element();
        }
        if let Some(status) = &self.places_lookup {
            let progress = lookup_progress(&status.lock(), Instant::now());
            return column
                .child(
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
                                .gap_3()
                                .text_size(px(14.))
                                .child(
                                    div()
                                        .id("places-progress")
                                        .role(Role::Status)
                                        .min_w_0()
                                        .truncate()
                                        .child(progress.title),
                                )
                                .child(muted(progress.counts).flex_none()),
                        )
                        .child(
                            div()
                                .id("places-progress-bar")
                                .role(Role::ProgressIndicator)
                                .h(px(4.))
                                .w_full()
                                .rounded_full()
                                .bg(rgb(0xdfe6e3))
                                .child(
                                    div()
                                        .h_full()
                                        .rounded_full()
                                        .bg(rgb(if progress.pause.is_some() {
                                            0xc9a227
                                        } else {
                                            theme::ACCENT
                                        }))
                                        .w(gpui::relative(progress.share)),
                                ),
                        )
                        .children(progress.pause.map(|text| {
                            div()
                                .id("places-pause")
                                .role(Role::Status)
                                .text_size(px(13.))
                                .text_color(rgb(0x8a6d00))
                                .child(text)
                        })),
                )
                .into_any_element();
        }
        if let Some((title, text)) = self.messages.get(&tool) {
            column = column.child(banner(false, Some(title.clone()), text.clone()));
        }
        let Some(model) = &self.places else {
            return column.into_any_element();
        };
        let s = model.current().summary();
        let numbers = [
            (tr("Places created"), s.created.to_string()),
            (tr("Places changed"), (s.changed + s.reused).to_string()),
            (tr("Places merged"), s.merged.to_string()),
            (
                tr("Doubtful merges, unticked"),
                model.plan.doubtful().len().to_string(),
            ),
            (
                tr("Places left alone"),
                model.plan.left_alone.len().to_string(),
            ),
        ];
        let mut summary = div().flex().flex_wrap().gap_3();
        for (index, (title, value)) in numbers.into_iter().enumerate() {
            summary = summary.child(
                div()
                    .id(SharedString::from(format!("places-number-{index}")))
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
        let tab = self.places_tab;
        let count = match tab {
            PlacesTab::Preview => model.rows().len(),
            PlacesTab::LeftAlone => model.left_alone().len(),
        };
        let mut tabs = div().flex().flex_wrap().gap_2();
        for (index, (which, text)) in [
            (PlacesTab::Preview, tr("Preview")),
            (
                PlacesTab::LeftAlone,
                format!(
                    "{} · {}",
                    tr("Places left as they are"),
                    model.plan.left_alone.len()
                ),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            tabs = tabs.child(
                chip(format!("places-tab-{index}"), text, tab == which).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.places_tab = which;
                        cx.notify();
                    },
                )),
            );
        }
        let enabled = !model.current().nodes.is_empty() && !info.readonly;
        let report = model.current().report().join("\n");
        let actions = card("places-actions").py_3().child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .child(div().flex_1().min_w_0().child(muted(format!(
                    "{} {}",
                    tr("Untick a place to leave it out with what it encloses, or a merge to leave that place as it is. The doubtful merges start unticked."),
                    tr("Applying is one change, which Undo takes back.")
                ))))
                .child(small("places-copy", tr("Copy the preview")).flex_none().on_click(
                    move |_, _, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(report.clone()))
                    },
                ))
                .child(
                    button("places-apply", tr("Apply"), enabled).flex_none().on_click(cx.listener(
                        move |this, _, _, cx| {
                            if !enabled {
                                return;
                            }
                            if let Some(model) = &this.places {
                                let plan = model.current().clone();
                                this.request(vec![ToolRequest::PlacesApply(plan)], cx);
                            }
                        },
                    )),
                ),
        );
        column = column.child(actions).child(tabs);
        let mut panel = card("places-results").h(px(560.)).flex_none().p_0().gap_0();
        if count == 0 && tab == PlacesTab::Preview {
            panel = panel.child(div().p_5().child(muted(tr("No place needs normalising."))));
        } else if count == 0 {
            panel = panel.child(div().p_5().child(muted(tr("None."))));
        } else {
            panel = panel.child(
                uniform_list(
                    "places-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, _window, cx| {
                        this.render_places_rows(range, cx)
                    }),
                )
                .track_scroll(&self.places_scroll)
                .flex_1(),
            );
        }
        column = column.child(panel);
        column.into_any_element()
    }

    fn render_places_rows(
        &self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.places else {
            return Vec::new();
        };
        if self.places_tab == PlacesTab::LeftAlone {
            let lines = model.left_alone();
            return range
                .filter_map(|index| lines.get(index).map(|line| (index, line.clone())))
                .map(|(index, (handle, text))| {
                    div()
                        .id(SharedString::from(format!("places-line-{index}")))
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
                                cx.emit(ToolsEvent::Open(ObjKey::Place, handle.clone()));
                            }
                        }))
                        .child(div().min_w_0().truncate().child(text))
                        .into_any_element()
                })
                .collect();
        }
        let rows = model.rows();
        let plan = &model.plan;
        range
            .filter_map(|index| rows.get(index).map(|row| (index, *row)))
            .map(|(index, row)| {
                let applied = model.applied(row);
                let depth = match row {
                    PlacesRow::Node(_, depth) | PlacesRow::Original(_, _, depth) => depth,
                };
                let line = div()
                    .id(SharedString::from(format!("places-row-{index}")))
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .gap_2()
                    .pl(px(12. + 22. * depth as f32))
                    .pr_3()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .when(!applied, |d| d.opacity(0.45));
                let tick = checkbox(
                    format!("places-tick-{index}"),
                    String::new(),
                    model.ticked(row),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_places(row, cx)));
                match row {
                    PlacesRow::Node(n, _) => {
                        let node = &plan.nodes[n];
                        let kind = places::place_type(node.kind, &plan.options).string();
                        let state = match (&node.reuse, node.kept()) {
                            (Some(e), _) => format!("{} {}", tr("reused"), e.saga_id),
                            (None, Some(e)) => tr("keeps %s").replace("%s", &e.saga_id),
                            (None, None) => tr("new"),
                        };
                        let mut details = Vec::new();
                        if !node.code.is_empty() {
                            details.push(node.code.clone());
                        }
                        if let Some(id) = &node.wikidata {
                            details.push(id.clone());
                        } else if node.kind != NodeKind::Locality {
                            details.push(tr("not found on Wikidata"));
                        }
                        let dated: Vec<String> = node
                            .parents
                            .iter()
                            .filter(|p| p.start.is_some() || p.end.is_some())
                            .filter_map(|p| {
                                plan.nodes
                                    .iter()
                                    .find(|n| n.key == p.key)
                                    .map(|parent| format!("{} {}", parent.name, link_span(p)))
                            })
                            .collect();
                        if !dated.is_empty() {
                            details.push(dated.join("; "));
                        }
                        line.when(depth == 0, |d| d.bg(rgb(0xfbfbf9)))
                            .child(tick)
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .flex_none()
                                    .child(node.name.clone()),
                            )
                            .child(muted(kind))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(13.))
                                    .text_color(rgb(theme::MUTED))
                                    .child(details.join(" · ")),
                            )
                            .child(chip(format!("places-state-{index}"), state, false))
                            .into_any_element()
                    }
                    PlacesRow::Original(n, o, _) => {
                        let merged = &plan.nodes[n].originals[o];
                        let handle = merged.original.place.handle.clone();
                        line.text_size(px(13.))
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                            .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
                                if event.click_count() > 1 {
                                    cx.emit(ToolsEvent::Open(ObjKey::Place, handle.clone()));
                                }
                            }))
                            .child(tick)
                            .child(
                                div()
                                    .w(px(70.))
                                    .flex_none()
                                    .child(merged.original.place.saga_id.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(rgb(theme::MUTED))
                                    .child(merged.original.text.clone()),
                            )
                            .child(muted(if merged.original.refs == 1 {
                                tr("1 reference")
                            } else {
                                tr("%d references").replace("%d", &merged.original.refs.to_string())
                            }))
                            .when(merged.doubtful, |d| {
                                d.child(chip(
                                    format!("places-doubt-{index}"),
                                    tr("doubtful"),
                                    false,
                                ))
                            })
                            .into_any_element()
                    }
                }
            })
            .collect()
    }
}
