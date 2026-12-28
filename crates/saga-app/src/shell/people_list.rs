//! The main window's list of people.

use super::*;

impl Workspace {
    /// Fold the people list into a strip, or unfold it.
    pub fn toggle_list(&mut self, cx: &mut Context<Self>) {
        self.list_collapsed = !self.list_collapsed;
        cx.notify();
    }

    pub fn list_collapsed(&self) -> bool {
        self.list_collapsed
    }

    pub(super) fn render_list(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.list_collapsed {
            return div()
                .id("people")
                .role(Role::List)
                .aria_label(gramps("People"))
                .w(px(LIST_FOLDED))
                .flex_none()
                .h_full()
                .pt_4()
                .flex()
                .flex_col()
                .items_center()
                .bg(rgb(0xfbfbf9))
                .border_r_1()
                .border_color(rgb(theme::LINE))
                .child(
                    fold_button("list-toggle", tr("Show the list"), "expand")
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_list(cx))),
                )
                .into_any_element();
        }
        div()
            .id("people")
            .role(Role::List)
            .aria_label(gramps("People"))
            .w(px(LIST_WIDTH))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(0xfbfbf9))
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .px_4()
                    .pt_4()
                    .pb_3()
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_baseline()
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::INK))
                                    .child(gramps("People")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .text_color(rgb(theme::MUTED))
                                            .child(self.filtered.len().to_string()),
                                    )
                                    .child(
                                        fold_button("list-toggle", tr("Fold the list"), "collapse")
                                            .on_click(
                                                cx.listener(|this, _, _, cx| this.toggle_list(cx)),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        Input::new(&self.filter)
                            .prefix(div().text_color(rgb(theme::MUTED)).child("⌕")),
                    )
                    .child(self.render_sourcing_filter(cx)),
            )
            .when(self.items.is_empty() && self.tree.is_some(), |d| {
                d.child(
                    div()
                        .id("people-no-result")
                        .debug_selector(|| "people-no-result".to_owned())
                        .px_4()
                        .pt_6()
                        .text_color(rgb(theme::MUTED))
                        .child(tr("No result")),
                )
            })
            .child(
                uniform_list(
                    "people-list",
                    self.items.len(),
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        this.render_rows(range, cx)
                    }),
                )
                .track_scroll(&self.list_scroll)
                .px_2()
                .flex_1(),
            )
            .into_any_element()
    }

    /// The caption "Civil status" over the one-line segmented filter of D1: Complete, Partial, Without source, each with its light. It is also the legend of the list's lights.
    fn render_sourcing_filter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.sourcing_filter;
        let segment = |sourcing: Sourcing, label: String, first: bool| {
            let on = current == Some(sourcing);
            div()
                .id(SharedString::from(format!("sourcing-{sourcing:?}")))
                .debug_selector(move || format!("sourcing-{sourcing:?}"))
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .gap_1()
                .py_1()
                .cursor_pointer()
                .when(!first, |d| d.border_l_1().border_color(rgb(theme::LINE)))
                .when(on, |d| {
                    d.bg(rgb(theme::ACCENT_TINT))
                        .text_color(rgb(theme::ACCENT))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let next = (this.sourcing_filter != Some(sourcing)).then_some(sourcing);
                    this.set_sourcing_filter(next, cx);
                }))
                .child(
                    div()
                        .size(px(8.))
                        .flex_none()
                        .rounded_full()
                        .bg(rgb(sourcing_color(sourcing))),
                )
                .child(label)
        };
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_size(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::MUTED))
                    .child(tr("Civil status").to_uppercase()),
            )
            .child(
                div()
                    .id("sourcing-filter")
                    .role(Role::RadioGroup)
                    .aria_label(tr("Civil status"))
                    .flex()
                    .rounded(px(9.))
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .bg(rgb(theme::PANEL))
                    .overflow_hidden()
                    .text_size(px(12.))
                    .text_color(rgb(theme::INK))
                    .child(segment(Sourcing::Complete, tr("Complete"), true))
                    .child(segment(Sourcing::Partial, tr("Partial"), false))
                    .child(segment(Sourcing::None, tr("Without source"), false)),
            )
    }

    /// The list rows in `range`; the years and sourcing of the people drawn are computed then, and kept.
    pub(super) fn render_rows(
        &mut self,
        range: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let locks = self.others_locks();
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        let mut rows = Vec::with_capacity(range.len());
        for ix in range {
            let row = match &self.items[ix] {
                ListItem::Group { surname, count } => {
                    let surname = if surname.is_empty() {
                        crate::settings::get_text("preferences.no-surname-text")
                    } else {
                        surname.clone()
                    };
                    div()
                        .id(ix)
                        .role(Role::Heading)
                        .aria_label(format!("{surname}, {count}"))
                        .h(px(ROW_HEIGHT))
                        .px_2p5()
                        .flex()
                        .items_end()
                        .pb_1()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::MUTED))
                        .child(format!("{} · {count}", surname.to_uppercase()))
                        .into_any_element()
                }
                ListItem::Person(i) => {
                    let row = &tree.people[*i];
                    let handle = row.row.handle.clone();
                    let (years, sourcing) = self
                        .extras
                        .entry(handle.clone())
                        .or_insert_with(|| sheet::list_extras(&tree.db, &handle))
                        .clone();
                    let is_selected = self.selected.as_deref() == Some(handle.as_str());
                    let lock = locks.iter().find(|lock| lock.handles.contains(&handle));
                    let mark = lock.map(|lock| self.lock_mark(lock, 18.));
                    let given = if row.row.given_name.is_empty() {
                        row.label.clone()
                    } else {
                        row.row.given_name.clone()
                    };
                    div()
                        .id(ix)
                        .role(Role::ListItem)
                        .aria_label(format!(
                            "{}, {years}, {}, {}",
                            row.label,
                            row.row.saga_id,
                            sourcing_label(sourcing)
                        ))
                        .h(px(ROW_HEIGHT))
                        .px_2p5()
                        .flex()
                        .items_center()
                        .gap_2()
                        .rounded(px(9.))
                        .text_size(px(14.))
                        .cursor_pointer()
                        .when(is_selected, |d| {
                            d.bg(rgb(theme::ACCENT_TINT))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0x0b4f49))
                        })
                        .when(!is_selected, |d| {
                            d.text_color(rgb(theme::INK))
                                .hover(|d| d.bg(rgb(theme::HOVER)))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| this.select(&handle, cx)))
                        .child(
                            div()
                                .size(px(8.))
                                .flex_none()
                                .rounded_full()
                                .bg(rgb(sourcing_color(sourcing))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .child(given),
                        )
                        .children(mark)
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(rgb(theme::MUTED))
                                .child(years),
                        )
                        .into_any_element()
                }
            };
            rows.push(row);
        }
        rows
    }
}
