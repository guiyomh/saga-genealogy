//! The Tools section: "Add the images from Geneanet".
//!
//! A part of [`ToolsView`], the Tools section (`tools/view.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::tools::components::parts::{banner, card, small};

impl ToolsView {
    /// "Choose the file…": the platform's file dialog, then the file read.
    fn choose_geneanet_file(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(tr("Open"))),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| {
                    this.request(vec![ToolRequest::GeneanetRead(path)], cx)
                });
            }
        })
        .detach();
    }

    /// "Add the images from Geneanet": Choose the file, the people with who they are in the tree and their images with their tick boxes, and Add.
    pub(super) fn render_geneanet(
        &self,
        info: &TreeInfo,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let tool = ToolId::Geneanet;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let intro = card("geneanet-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(muted(tr(
                        "Nothing is written until you add the images, and this tool asks nothing of Geneanet. A record goes to the source of its event, a photo to the person.",
                    ))))
                    .child(
                        button(
                            "geneanet-choose",
                            tr("Choose the file…"),
                            self.geneanet.is_none(),
                        )
                        .flex_none()
                        .on_click(cx.listener(|this, _, _, cx| this.choose_geneanet_file(cx))),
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
        let Some(model) = &self.geneanet else {
            return column.into_any_element();
        };
        let (found, to_choose, missing) = model.counts();
        column = column.child(muted(
            tr("People found: %(found)d. To choose: %(choose)d. Not in the tree: %(missing)d.")
                .replace("%(found)d", &found.to_string())
                .replace("%(choose)d", &to_choose.to_string())
                .replace("%(missing)d", &missing.to_string()),
        ));
        let count = model.rows().len();
        let mut panel = card("geneanet-results")
            .flex_1()
            .min_h(px(320.))
            .p_0()
            .gap_0();
        panel = if count == 0 {
            panel.child(div().flex_1().p_5().child(muted(tr("None."))))
        } else {
            panel.child(
                uniform_list(
                    "geneanet-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, _window, cx| {
                        this.render_geneanet_rows(range, cx)
                    }),
                )
                .track_scroll(&self.geneanet_scroll)
                .flex_1(),
            )
        };
        let choices = model.choices();
        let enabled = !choices.is_empty() && !info.readonly;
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
                    tr("Images ticked: %d.").replace("%d", &choices.len().to_string()),
                    tr("Adding them is one change, which Undo takes back.")
                ))))
                .child(
                    button("geneanet-add", tr("Add"), enabled)
                        .flex_none()
                        .when(!enabled, |d| d.opacity(0.45))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if enabled {
                                this.request(vec![ToolRequest::GeneanetAdd(choices.clone())], cx);
                            }
                        })),
                ),
        );
        column.child(panel).into_any_element()
    }

    fn render_geneanet_rows(
        &self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.geneanet else {
            return Vec::new();
        };
        let rows = model.rows();
        range
            .filter_map(|index| rows.get(index).map(|row| (index, *row)))
            .map(|(index, row)| {
                let (GeneanetRow::Person(p)
                | GeneanetRow::Candidate(p, _)
                | GeneanetRow::Image(p, _)) = row;
                let person = &model.people[p];
                let seen = &model.recording.people[person.seen];
                let candidate = model.candidate(p);
                let line = div()
                    .id(SharedString::from(format!("geneanet-row-{index}")))
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.));
                let tick = |on: bool| {
                    checkbox(format!("geneanet-tick-{index}"), String::new(), on).on_click(
                        cx.listener(move |this, _, _, cx| {
                            if let Some(model) = &mut this.geneanet {
                                model.toggle(row);
                                cx.notify();
                            }
                        }),
                    )
                };
                // Where there is nothing to tick, the texts stay in line.
                let blank = || div().size(px(16.)).flex_none();
                match row {
                    GeneanetRow::Person(_) => {
                        let years = (
                            seen.birth.map_or(0, |(year, ..)| year),
                            seen.death.map_or(0, |(year, ..)| year),
                        );
                        let who = match candidate {
                            Some(c) if person.sure => format!("{} · {}", c.name, c.saga_id),
                            Some(_) => String::new(),
                            None if person.candidates.is_empty() => tr("Not in the tree"),
                            None => tr("Choose who it is"),
                        };
                        let open = candidate.is_some_and(|c| c.images.iter().any(|i| i.is_open()));
                        line.bg(rgb(0xfbfbf9))
                            .child(if open {
                                tick(model.person_ticked(p)).into_any_element()
                            } else {
                                blank().into_any_element()
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(with_years(seen.name(), years)),
                            )
                            .child(muted(who).flex_none())
                            .when_some(candidate, |line, c| {
                                let handle = c.person.clone();
                                line.child(
                                    small(format!("geneanet-open-{index}"), tr("Open"))
                                        .flex_none()
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            cx.emit(ToolsEvent::Open(
                                                ObjKey::Person,
                                                handle.clone(),
                                            ))
                                        })),
                                )
                            })
                    }
                    GeneanetRow::Candidate(_, c) => {
                        let candidate = &person.candidates[c];
                        let handle = candidate.person.clone();
                        line.pl(px(32.))
                            .child(tick(model.is_chosen(p, c)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(with_years(candidate.name.clone(), candidate.years)),
                            )
                            .child(muted(candidate.saga_id.clone()).flex_none())
                            .child(
                                small(format!("geneanet-open-{index}"), tr("Open"))
                                    .flex_none()
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        cx.emit(ToolsEvent::Open(ObjKey::Person, handle.clone()))
                                    })),
                            )
                    }
                    GeneanetRow::Image(_, i) => {
                        let Some(planned) = candidate.and_then(|c| c.images.get(i)) else {
                            return line.into_any_element();
                        };
                        let image = &seen.images[planned.image];
                        let title = match image.title.as_str() {
                            "" => tr("Image"),
                            title => title.to_owned(),
                        };
                        let place = match &planned.place {
                            Place::Person => tr("On the person"),
                            Place::Event { kind, .. } => tr("On the event: %s").replace("%s", kind),
                        };
                        let note = match planned.action {
                            Action::Nothing => tr("already there"),
                            Action::NoFile => tr("not downloaded by the extension"),
                            _ if planned.other_date => tr("another year on Geneanet: %s")
                                .replace("%s", &image.date.map_or(0, |(y, ..)| y).to_string()),
                            _ if planned.other_image => tr("has another image already"),
                            Action::Replace(_) => tr("replaces the image of the web"),
                            Action::Link(_) => tr("already in the tree, linked here"),
                            Action::Add => String::new(),
                        };
                        let mut held = vec![place, note];
                        held.retain(|text| !text.is_empty());
                        line.pl(px(32.))
                            .child(if planned.is_open() {
                                tick(model.ticked(p, i)).into_any_element()
                            } else {
                                blank().into_any_element()
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .when(!planned.is_open(), |d| d.opacity(0.6))
                                    .child(title),
                            )
                            .child(muted(held.join(" · ")).flex_none())
                    }
                }
                .into_any_element()
            })
            .collect()
    }
}
