//! The Tools section: "Correct the names".
//!
//! A part of [`ToolsView`], the Tools section (`tools/view.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::tools::components::parts::{banner, card, small};

impl ToolsView {
    /// Ask for the preview of "Correct the names" with the options shown.
    fn preview_names(&mut self, cx: &mut Context<Self>) {
        self.request(vec![ToolRequest::NamesPreview(self.names_options)], cx);
    }

    /// How to write a part of the names: the preview, when there is one, is made again.
    pub fn choose_case(&mut self, part: Part, case: Case, cx: &mut Context<Self>) {
        if self.running.is_some() {
            return;
        }
        match part {
            Part::Surname => self.names_options.surname = case,
            Part::Given => self.names_options.given = case,
        }
        if self.names.is_some() {
            self.preview_names(cx);
        }
        cx.notify();
    }

    /// "Correct the names": how to write each part, Preview, the writings that change with their tick boxes, Apply. A choice changed after the preview makes it again.
    pub(super) fn render_names(&self, info: &TreeInfo, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tool = ToolId::NormalizeNames;
        let running = self.running.as_ref().is_some_and(|r| r.tool == tool);
        let mut intro = card("names-intro")
            .py_3()
            .child(div().text_size(px(15.)).child(tool.description()));
        for (part, title) in [
            (Part::Surname, tr("Surnames")),
            (Part::Given, tr("Given names")),
        ] {
            let chosen = match part {
                Part::Surname => self.names_options.surname,
                Part::Given => self.names_options.given,
            };
            let mut choices = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(div().w(px(90.)).flex_none().text_size(px(14.)).child(title));
            for (case, text) in [
                (Case::Capital, tr("Capital + lowercase")),
                (Case::Upper, tr("UPPERCASE")),
                (Case::Lower, tr("lowercase")),
                (Case::Keep, tr("Do not change")),
            ] {
                choices = choices.child(
                    chip(format!("names-{part:?}-{case:?}"), text, chosen == case).on_click(
                        cx.listener(move |this, _, _, cx| this.choose_case(part, case, cx)),
                    ),
                );
            }
            intro = intro.child(choices);
        }
        intro = intro.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(div().flex_1().min_w_0().child(muted(tr(
                    "Nothing is written before you apply. Small words keep their lowercase: “de La Tour”, “d'Artagnan”.",
                ))))
                .child(
                    button("names-preview", tr("Preview"), self.names.is_none())
                        .flex_none()
                        .on_click(cx.listener(|this, _, _, cx| this.preview_names(cx))),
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
        let Some(model) = &self.names else {
            return column.into_any_element();
        };
        let shown = self.names_part;
        let mut tabs = div().flex().flex_wrap().items_center().gap_2();
        for (part, title) in [
            (Part::Surname, tr("Surnames")),
            (Part::Given, tr("Given names")),
        ] {
            tabs = tabs.child(
                chip(
                    format!("names-tab-{part:?}"),
                    format!("{title} · {}", model.rows(part).len()),
                    shown == part,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.names_part = part;
                    cx.notify();
                })),
            );
        }
        let all = |on: bool| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                if let Some(model) = &mut this.names {
                    model.tick_all(this.names_part, on);
                    cx.notify();
                }
            })
        };
        tabs = tabs
            .child(div().flex_1())
            .child(small("names-all", tr("Tick all")).on_click(all(true)))
            .child(small("names-none", tr("Untick all")).on_click(all(false)));
        let rows = model.rows(shown);
        let mut panel = card("names-results").flex_1().min_h(px(320.)).p_0().gap_0();
        panel = if rows.is_empty() {
            panel.child(
                div()
                    .flex_1()
                    .p_5()
                    .child(muted(tr("They are all written this way already."))),
            )
        } else {
            panel.child(
                uniform_list(
                    "names-rows",
                    rows.len(),
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.render_names_rows(&rows[range], cx)
                    }),
                )
                .track_scroll(&self.names_scroll)
                .flex_1(),
            )
        };
        let count = model.count();
        let enabled = count > 0 && !info.readonly;
        let apply = ToolRequest::NamesApply(model.options, model.excluded.clone());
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
                    tr("Names to rewrite: %d.").replace("%d", &count.to_string()),
                    tr("Applying is one change, which Undo takes back.")
                ))))
                .child(
                    button("names-apply", tr("Apply"), enabled)
                        .flex_none()
                        .when(!enabled, |d| d.opacity(0.45))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if enabled {
                                this.request(vec![apply.clone()], cx);
                            }
                        })),
                ),
        );
        column.child(tabs).child(panel).into_any_element()
    }

    fn render_names_rows(&self, rows: &[usize], cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let Some(model) = &self.names else {
            return Vec::new();
        };
        rows.iter()
            .filter_map(|&index| Some((index, model.changes.get(index)?)))
            .map(|(index, change)| {
                let ticked = model.ticked(index);
                div()
                    .id(SharedString::from(format!("names-row-{index}")))
                    .w_full()
                    .h(px(ROW))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .border_b_1()
                    .border_color(rgb(0xeef0ed))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(model) = &mut this.names {
                            model.toggle(index);
                            cx.notify();
                        }
                    }))
                    .child(checkbox(
                        format!("names-tick-{index}"),
                        String::new(),
                        ticked,
                    ))
                    .child(
                        div()
                            .w(gpui::relative(0.38))
                            .truncate()
                            .text_color(rgb(theme::MUTED))
                            .child(change.before.clone()),
                    )
                    .child(div().flex_none().text_color(rgb(theme::MUTED)).child("→"))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .when(ticked, |d| d.font_weight(FontWeight::MEDIUM))
                            .when(!ticked, |d| d.text_color(rgb(theme::MUTED)))
                            .child(change.after.clone()),
                    )
                    .child(
                        muted(if change.people == 1 {
                            tr("1 person")
                        } else {
                            tr("%d people").replace("%d", &change.people.to_string())
                        })
                        .flex_none(),
                    )
                    .into_any_element()
            })
            .collect()
    }
}
