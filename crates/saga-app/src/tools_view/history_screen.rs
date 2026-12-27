//! The Tools section: the history of the places asked of Wikidata, its search and its progress.
//!
//! A part of [`ToolsView`], the Tools section (`tools_view.rs`), which says what it follows of Gramps; moved here whole.

use super::*;

impl ToolsView {
    /// Read the areas of the tree and what the tables have of them. No request is made.
    pub fn refresh_history(&mut self, cx: &mut Context<Self>) {
        self.history = self.workspace.upgrade().and_then(|workspace| {
            let workspace = workspace.read(cx);
            let tree = workspace.tree()?;
            let mut store = saga_calc::history::store::Store::open(&workspace.history_path).ok()?;
            Some(crate::history::tree_rows(&tree.db, &mut store))
        });
    }

    /// Whether a search of history runs.
    pub fn history_running(&self) -> bool {
        self.history_job.is_some()
    }

    /// Stop the search after the area it is at.
    pub fn stop_history(&mut self, cx: &mut Context<Self>) {
        if let Some(job) = &self.history_job {
            job.stop();
        }
        cx.notify();
    }

    /// Ask Wikidata for the areas the tables do not have, on a thread of its own, one after the other.
    pub fn search_history(&mut self, cx: &mut Context<Self>) {
        let (Some(rows), None) = (&self.history, &self.history_job) else {
            return;
        };
        let areas: Vec<_> = rows
            .iter()
            .filter(|row| row.to_search())
            .map(|row| row.area.clone())
            .collect();
        let Some((path, maker)) = self.workspace.upgrade().map(|workspace| {
            let workspace = workspace.read(cx);
            (
                workspace.history_path.clone(),
                workspace.history_source.clone(),
            )
        }) else {
            return;
        };
        if areas.is_empty() {
            return;
        }
        let job = crate::history::Job::default();
        self.history_job = Some(job.clone());
        self.history_outcome = None;
        let rx = crate::background::thread(move || {
            crate::history::search(&path, &maker, &areas, false, &job)
        });
        cx.spawn(async move |this, cx| {
            let mut seen = 0;
            let result = match crate::background::answer(&rx, Duration::from_millis(50), cx, |cx| {
                // The table follows the search: an area done shows its events.
                let _ = this.update(cx, |this, cx| {
                    let at = this
                        .history_job
                        .as_ref()
                        .map(|job| job.status.lock().done)
                        .unwrap_or_default();
                    if at != seen {
                        seen = at;
                        this.refresh_history(cx);
                    }
                    cx.notify();
                });
            })
            .await
            {
                Some(answer) => answer,
                None => Err(Failure(String::new())),
            };
            let _ = this.update(cx, |this, cx| {
                this.history_job = None;
                this.history_outcome = Some(result);
                this.refresh_history(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// "Preload the history of the places": what it does, the number of areas to search with the button, the progress with "Stop", then the areas of the tree with what the tables have of each.
    pub(super) fn render_history(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        use crate::history::AreaState;
        let tool = ToolId::History;
        let rows = self.history.as_deref().unwrap_or_default();
        let to_search = rows.iter().filter(|row| row.to_search()).count();
        let mut intro = card("history-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(muted(tr(
                "Saga sends Wikidata the code or the name of these places, never the names nor the dates of the people. The answers are kept on this computer, for all your trees.",
            )));
        let flat = |row: &crate::history::AreaRow| {
            matches!(row.area, saga_calc::history::places::AreaRef::Name { .. })
        };
        if rows.iter().any(flat) {
            intro = intro.child(
                muted(tr(
                    "Some of these names come from places written on one line: the tool “Tidy the places” puts them in order.",
                ))
                .debug_selector(|| "history-flat".to_owned()),
            );
        }
        let name = |area: &saga_calc::history::places::AreaRef| {
            if area.name().is_empty() {
                tr("World")
            } else {
                area.name().to_owned()
            }
        };
        if let Some(job) = &self.history_job {
            intro = intro.child(history_progress(
                "history",
                &job.progress(),
                job.stopping(),
                Box::new(cx.listener(|this, _, _, cx| this.stop_history(cx))),
            ));
        } else {
            let text = match to_search {
                0 => tr("Every place of this tree has been searched."),
                1 => tr("1 place to search on Wikidata"),
                n => tr("%d places to search on Wikidata").replace("%d", &n.to_string()),
            };
            let mut line = div().flex().items_center().gap_3().child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text),
            );
            if to_search > 0 {
                let label = match to_search {
                    1 => tr("Search this place"),
                    n => tr("Search the %d places").replace("%d", &n.to_string()),
                };
                line = line.child(
                    button("history-search", label, true)
                        .flex_none()
                        .on_click(cx.listener(|this, _, _, cx| this.search_history(cx))),
                );
            }
            intro = intro.child(line);
        }
        let mut column = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_heading(tool, None))
            .child(intro);
        match &self.history_outcome {
            Some(Ok(outcome)) => {
                if let Some(error) = &outcome.stopped {
                    column = column.child(banner(
                        true,
                        Some(tr("The search stopped before the end")),
                        tr("%s. What was found is kept: run the search again later for the rest.")
                            .replace("%s", error),
                    ));
                } else {
                    column = column.child(banner(
                        false,
                        None,
                        tr("%(places)d places searched, %(events)d events kept.")
                            .replace("%(places)d", &outcome.asked.to_string())
                            .replace("%(events)d", &outcome.events.to_string()),
                    ));
                }
                if !outcome.failed.is_empty() {
                    let names: Vec<&str> = outcome.failed.iter().map(|(n, _)| n.as_str()).collect();
                    column = column.child(banner(
                        true,
                        None,
                        tr("Wikidata could not answer in time for: %s. Its history is too large for one question.")
                            .replace("%s", &names.join(", ")),
                    ));
                }
            }
            Some(Err(Failure(error))) if !error.is_empty() => {
                column = column.child(banner(
                    true,
                    Some(tr("The tool stopped on an error")),
                    error.clone(),
                ));
            }
            _ => {}
        }
        /// The most lines drawn: a tree of flat places can name thousands of areas.
        const SHOWN: usize = 400;
        let columns = [
            (tr("Place"), 0.5),
            (tr("People"), 0.15),
            (tr("History"), 0.35),
        ];
        let searching = self
            .history_job
            .as_ref()
            .map(|job| job.status.lock().current.clone());
        let mut table = card("history-table").p_0().gap_0().child(header(&columns));
        for (index, row) in rows.iter().take(SHOWN).enumerate() {
            let kind = match row.area.kind() {
                saga_calc::history::AreaKind::World => String::new(),
                saga_calc::history::AreaKind::Country => tr("Country"),
                saga_calc::history::AreaKind::Region => tr("Region"),
            };
            let now = searching.as_deref() == Some(row.area.name()) && row.to_search();
            let (text, color) = match &row.state {
                _ if now => (tr("Searching…"), theme::ACCENT),
                AreaState::Found(1) => (tr("✓ 1 event"), theme::ACCENT),
                AreaState::Found(n) => (
                    tr("✓ %d events").replace("%d", &n.to_string()),
                    theme::ACCENT,
                ),
                AreaState::ToSearch => (tr("To search"), theme::INK),
                AreaState::Failed(_) => (tr("No answer in time"), theme::DANGER),
                AreaState::Unknown => (tr("Not found on Wikidata"), theme::MUTED),
            };
            let selector = format!("history-row-{index}");
            table = table.child(
                div()
                    .debug_selector(move || selector.clone())
                    .flex()
                    .items_center()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .child(
                        div()
                            .w(gpui::relative(0.5))
                            .flex()
                            .items_baseline()
                            .gap_2()
                            .child(name(&row.area))
                            .child(id_text(kind)),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.15))
                            .child(row.people.map(|n| n.to_string()).unwrap_or_default()),
                    )
                    .child(
                        div()
                            .w(gpui::relative(0.35))
                            .text_color(rgb(color))
                            .child(text),
                    ),
            );
        }
        if rows.len() > SHOWN {
            table = table.child(div().px_3().py_2().child(muted(
                tr("… and %d more").replace("%d", &(rows.len() - SHOWN).to_string()),
            )));
        }
        column.child(table).into_any_element()
    }
}
