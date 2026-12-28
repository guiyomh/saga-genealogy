//! The list of the reports, by category.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Role, SharedString, div, px, rgb};

use crate::i18n::tr;
use crate::reports::components::form::{card, muted};
use crate::reports::model as reports;
use crate::reports::view::ReportsView;
use crate::ui::{assets, fonts, theme};

impl ReportsView {
    /// Back to the list of reports.
    pub fn overview(&mut self, cx: &mut Context<Self>) {
        self.close_form();
        self.close_book();
        self.screen = None;
        cx.notify();
    }

    /// Back to the list of reports, no report open: the next one opens on the active person.
    pub fn show_overview(&mut self, cx: &mut Context<Self>) {
        self.close_form();
        self.close_book();
        self.books.stale = true;
        self.screen = None;
        self.exported = None;
        cx.notify();
    }

    pub(super) fn render_list(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let mut list = div()
            .id("reports-list")
            .role(Role::Navigation)
            .aria_label(tr("Reports"))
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
                    .id("reports-title")
                    .px_2()
                    .pb_3()
                    .font_family(fonts::TITLE)
                    .text_size(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| this.overview(cx)))
                    .child(tr("Reports")),
            );
        for shelf in reports::shelves() {
            list = list.child(
                div()
                    .px_2()
                    .pt_3()
                    .pb_1()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::MUTED))
                    .child(
                        gpui::svg()
                            .path(assets::icon(shelf.icon))
                            .size(px(14.))
                            .flex_none()
                            .text_color(rgb(theme::MUTED)),
                    )
                    .child(tr(shelf.label).to_uppercase()),
            );
            for entry in shelf.entries {
                let id = entry.first();
                let active = self.screen.is_some_and(|screen| entry.has(screen));
                let name = tr(entry.name);
                list = list.child(
                    div()
                        .id(SharedString::from(format!("report-{id}")))
                        .debug_selector(move || format!("report-{id}"))
                        .role(Role::Button)
                        .aria_label(name.clone())
                        .ml(px(22.))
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
                        .on_click(cx.listener(move |this, _, window, cx| this.open(id, window, cx)))
                        .child(name),
                );
            }
        }
        list.children(self.render_book_list(cx))
    }

    pub(super) fn render_overview(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut body = div().flex().flex_col().gap_4().max_w(px(820.));
        for shelf in reports::shelves() {
            let mut card = card(format!("overview-{}", shelf.key))
                .gap_2()
                .child(crate::ui::form::label(tr(shelf.label)));
            for entry in shelf.entries {
                let id = entry.first();
                let name = tr(entry.name);
                // What the entry makes: its choices, or what Gramps says of its report.
                let about = if entry.variants.len() > 1 {
                    entry
                        .variants
                        .iter()
                        .map(|(choice, _)| tr(choice))
                        .collect::<Vec<_>>()
                        .join(" · ")
                } else {
                    reports::report(id)
                        .map(|pdata| reports::wording(&pdata.description()))
                        .unwrap_or_default()
                };
                card = card.child(
                    div()
                        .id(SharedString::from(format!("overview-{id}")))
                        .debug_selector(move || format!("overview-{id}"))
                        .role(Role::Button)
                        .aria_label(name.clone())
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .p_2()
                        .rounded(px(8.))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(cx.listener(move |this, _, window, cx| this.open(id, window, cx)))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(name),
                        )
                        .child(muted(about)),
                );
            }
            body = body.child(card);
        }
        body.child(self.render_books_card(cx)).into_any_element()
    }
}
