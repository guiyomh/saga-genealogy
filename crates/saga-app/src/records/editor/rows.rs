//! A table of texts edited in place.

use gpui::prelude::*;
use gpui::{Context, Entity, FontWeight, Role, Window, div, px, rgb};
use gpui_component::input::{Input, InputState};

use crate::i18n::tr;
use crate::records::editor::choices::summary;
use crate::ui::form::{link, text_input, value};
use crate::ui::theme;

/// A tab of secondary objects edited in place: one row of fields per object, with the label of the object it refers to, if any.
pub struct FieldRows<M> {
    /// The fields' captions.
    pub columns: Vec<String>,
    rows: Vec<(M, Option<String>, Vec<Entity<InputState>>)>,
    get: fn(&M) -> Vec<String>,
    set: fn(&mut M, &[String]),
    /// The section shows its list.
    pub open: bool,
}

impl<M: Clone + 'static> FieldRows<M> {
    /// The rows of `items`, with the labels of what they refer to when given.
    pub fn new<T: 'static>(
        columns: Vec<String>,
        items: &[M],
        labels: Option<Vec<String>>,
        get: fn(&M) -> Vec<String>,
        set: fn(&mut M, &[String]),
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Self {
        let mut rows = FieldRows {
            columns,
            rows: Vec::new(),
            get,
            set,
            open: false,
        };
        for (i, item) in items.iter().enumerate() {
            let label = labels.as_ref().and_then(|l| l.get(i).cloned());
            rows.push(item.clone(), label, window, cx);
        }
        rows
    }

    /// Add a row for `item`.
    pub fn push<T: 'static>(
        &mut self,
        item: M,
        label: Option<String>,
        window: &mut Window,
        cx: &mut Context<T>,
    ) {
        let values = (self.get)(&item);
        let inputs = self
            .columns
            .iter()
            .enumerate()
            .map(|(i, caption)| {
                text_input(
                    window,
                    cx,
                    values.get(i).map(String::as_str).unwrap_or(""),
                    caption.clone(),
                )
            })
            .collect();
        self.rows.push((item, label, inputs));
    }

    /// Remove the row at `index`.
    pub fn remove(&mut self, index: usize) {
        if index < self.rows.len() {
            self.rows.remove(index);
        }
    }

    /// The number of rows.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether there is no row.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The object of each row, as its fields show it.
    pub fn items(&self, cx: &gpui::App) -> Vec<M> {
        self.rows
            .iter()
            .map(|(item, _, inputs)| {
                let mut item = item.clone();
                let values: Vec<String> = inputs.iter().map(|s| value(s, cx)).collect();
                (self.set)(&mut item, &values);
                item
            })
            .collect()
    }

    /// Write a field, as typing would.
    pub fn set_cell(
        &self,
        row: usize,
        column: usize,
        text: &str,
        window: &mut Window,
        cx: &mut gpui::App,
    ) {
        if let Some(state) = self.rows.get(row).and_then(|r| r.2.get(column)) {
            state.update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        }
    }

    /// The first labels or values, for the closed section.
    pub fn summary(&self, cx: &gpui::App) -> String {
        let firsts: Vec<String> = self
            .rows
            .iter()
            .map(|(_, label, inputs)| match label {
                Some(l) => l.clone(),
                None => inputs
                    .iter()
                    .map(|s| value(s, cx))
                    .find(|v| !v.trim().is_empty())
                    .unwrap_or_default(),
            })
            .collect();
        summary(firsts.iter().map(String::as_str))
    }

    /// The rows, each with its label, its fields and Remove; `add`, when given, adds an empty row.
    pub fn render<T: 'static>(
        &self,
        id: &str,
        access: impl Fn(&mut T) -> &mut FieldRows<M> + Clone + 'static,
        add: Option<fn(&mut T, &mut Window, &mut Context<T>)>,
        cx: &mut Context<T>,
    ) -> gpui::AnyElement {
        let mut list = div().flex().flex_col().gap_2();
        for (i, (_, label, inputs)) in self.rows.iter().enumerate() {
            let access = access.clone();
            let mut fields = div().flex().flex_wrap().gap_2();
            for (c, state) in inputs.iter().enumerate() {
                fields = fields.child(
                    div()
                        .w(px(if inputs.len() == 1 { 220. } else { 150. }))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(theme::MUTED))
                                .child(self.columns[c].clone()),
                        )
                        .child(Input::new(state)),
                );
            }
            list = list.child(
                div()
                    .id(gpui::ElementId::Name(format!("{id}-row-{i}").into()))
                    .role(Role::ListItem)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_2()
                    .rounded_md()
                    .bg(rgb(theme::BG))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .children(label.clone()),
                            )
                            .child(link(format!("{id}-remove-{i}"), tr("Remove")).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    access(this).remove(i);
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(fields),
            );
        }
        if let Some(add) = add {
            list = list.child(
                link(format!("{id}-add"), format!("+ {}", tr("Add"))).on_click(cx.listener(
                    move |this, _, window, cx| {
                        add(this, window, cx);
                        cx.notify();
                    },
                )),
            );
        }
        list.into_any_element()
    }
}
