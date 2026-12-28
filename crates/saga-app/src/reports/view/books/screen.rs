//! The Reports section: the screens of the books.

use gpui::prelude::*;
use gpui::{AnyElement, Context, FontWeight, Role, SharedString, div, px, rgb};
use gpui_component::input::Input;
use saga_reports::themed::{BookLook, Records, Theme};

use crate::i18n::tr;
use crate::reports::components::form::{card, choice_line, muted};
use crate::reports::model as reports;
use crate::reports::view::books::warning;
use crate::reports::view::{ReportsView, pages};
use crate::ui::form::{button, chip, link};
use crate::ui::theme;

impl ReportsView {
    /// The books in the list of the section.
    pub(in crate::reports::view) fn render_book_list(
        &self,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut lines = vec![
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
                        .path(crate::ui::assets::icon("report-book"))
                        .size(px(14.))
                        .flex_none()
                        .text_color(rgb(theme::MUTED)),
                )
                .child(tr("Books").to_uppercase())
                .into_any_element(),
        ];
        for (i, name) in self.books.names().into_iter().enumerate() {
            let active = self.books.name() == Some(name.as_str());
            let key = name.clone();
            lines.push(
                div()
                    .id(SharedString::from(format!("book-{i}")))
                    .debug_selector(move || format!("book-{i}"))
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
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.open_book(&key, window, cx)),
                    )
                    .child(name)
                    .into_any_element(),
            );
        }
        lines.push(
            link("book-new", tr("+ New book"))
                .debug_selector(|| "book-new".to_owned())
                .ml(px(22.))
                .px_2()
                .py_1()
                .on_click(cx.listener(|this, _, window, cx| this.new_book(window, cx)))
                .into_any_element(),
        );
        lines
    }

    /// The books in the overview.
    pub(in crate::reports::view) fn render_books_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut card = card("overview-books")
            .gap_2()
            .child(crate::ui::form::label(tr("Books")))
            .child(muted(tr(
                "A book puts several reports one after the other in one PDF.",
            )));
        for (i, name) in self.books.names().into_iter().enumerate() {
            let key = name.clone();
            card = card.child(
                div()
                    .id(SharedString::from(format!("overview-book-{i}")))
                    .role(Role::Button)
                    .aria_label(name.clone())
                    .p_2()
                    .rounded(px(8.))
                    .text_size(px(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.open_book(&key, window, cx)),
                    )
                    .child(name),
            );
        }
        card.children(self.book_warnings())
            .child(
                div().flex().child(
                    button("overview-new-book", tr("+ New book"), false)
                        .on_click(cx.listener(|this, _, window, cx| this.new_book(window, cx))),
                ),
            )
            .into_any_element()
    }

    /// What is wrong with the books or their file.
    pub(in crate::reports::view) fn book_warnings(&self) -> Vec<AnyElement> {
        let mut messages = Vec::new();
        if let Some(books) = &self.books.books {
            if books.damaged() {
                messages.push(tr("Some books could not be read in %s. Saga will keep a copy of this file before it changes it.").replacen("%s", &books.list.file, 1));
            }
            if let Some(copy) = &books.copy {
                messages.push(
                    tr("Some books could not be read. The file that has them was copied to %s.")
                        .replacen("%s", &copy.to_string_lossy(), 1),
                );
            }
        }
        if let Some(tree) = &self.books.other_tree {
            messages.push(tr("This book was made with another tree (%s): check the people of its reports, whose IDs may be those of others here.").replacen("%s", tree, 1));
        }
        messages.extend(self.books.save_error.clone());
        messages.into_iter().map(warning).collect()
    }

    /// The buttons of an item being set up.
    pub(in crate::reports::view) fn back_to_book(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        button("book-back", tr("Back to the book"), true)
            .on_click(cx.listener(|this, _, _, cx| this.leave_item(cx)))
    }

    pub(in crate::reports::view) fn render_book(&self, cx: &mut Context<Self>) -> AnyElement {
        let ready = self.book_ready();
        let mut body =
            div().flex().flex_col().gap_4().max_w(px(820.)).child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(240.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(muted(format!("{} › {}", tr("Reports"), tr("Books"))))
                            .child(
                                div()
                                    .id("book-name")
                                    .debug_selector(|| "book-name".to_owned())
                                    .aria_label(tr("Name of the book"))
                                    .children(self.books.name_field.as_ref().map(Input::new)),
                            )
                            .children(self.books.name_error.clone().map(|message| {
                                div()
                                    .id("book-name-error")
                                    .role(Role::Alert)
                                    .text_size(px(13.))
                                    .text_color(rgb(0x8a1f1f))
                                    .child(message)
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .gap_2()
                            .child(button("book-delete", tr("Delete"), false).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.books.deleting = true;
                                    cx.notify();
                                }),
                            ))
                            .child(
                                button("book-print", tr("Print…"), false)
                                    .when(!ready, |d| d.opacity(0.45).cursor_default())
                                    .on_click(cx.listener(|this, _, _, cx| this.print_book(cx))),
                            )
                            .child(
                                button("book-export", tr("Export…"), true)
                                    .when(!ready, |d| d.opacity(0.45).cursor_default())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.ask_book_export(window, cx)
                                    })),
                            ),
                    ),
            );
        if self.books.deleting {
            body =
                body.child(
                    div()
                        .id("book-deleting")
                        .role(Role::Alert)
                        .p_3()
                        .rounded(px(12.))
                        .bg(rgb(0xfbe3df))
                        .text_size(px(14.))
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .child(tr("Delete this book? Its settings cannot be recovered.")),
                        )
                        .child(button("book-delete-cancel", tr("Cancel"), false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.books.deleting = false;
                                cx.notify();
                            }),
                        ))
                        .child(
                            button("book-delete-confirm", tr("Delete"), true)
                                .on_click(cx.listener(|this, _, _, cx| this.delete_book(cx))),
                        ),
                );
        }
        body = body
            .children(self.render_exported())
            .children(self.book_warnings())
            .child(self.render_look(cx))
            .child(if self.books.adding {
                self.render_available(cx)
            } else {
                self.render_items(cx)
            });
        if let Some(choice) = &self.choice {
            let mut papers = reports::PAPERS.to_vec();
            if !papers.contains(&choice.paper.as_str()) {
                papers.push(&choice.paper);
            }
            body = body.child(
                card("book-export-card")
                    .child(crate::ui::form::label(tr("Print and export")))
                    .child(self.paper_line(&papers, choice, cx))
                    .child(self.orientation_line(choice, cx)),
            );
        }
        body.into_any_element()
    }

    /// The theme of the book, and what it adds to the sheets of people.
    pub(in crate::reports::view) fn render_look(&self, cx: &mut Context<Self>) -> AnyElement {
        let look = self.book_look();
        let themes = [
            (Some(Theme::Album), tr("Album"), tr("Photographs first")),
            (Some(Theme::Recit), tr("Story"), tr("A book to read")),
            (
                Some(Theme::Lignees),
                tr("Lineages"),
                tr("The family as diagrams"),
            ),
            (None, tr("Simple"), tr("Without a theme")),
        ];
        let tiles = themes.into_iter().map(|(theme, name, detail)| {
            let on = look.map(|l| l.theme) == theme;
            let id = format!("book-theme-{}", theme.map_or("simple", Theme::id));
            let selector = id.clone();
            div()
                .id(SharedString::from(id))
                .debug_selector(move || selector.clone())
                .role(Role::Button)
                .aria_label(format!("{name}: {detail}"))
                .flex_1()
                .min_w(px(140.))
                .p_2()
                .flex()
                .items_center()
                .gap_3()
                .rounded(px(10.))
                .border_2()
                .border_color(rgb(if on { theme::ACCENT } else { theme::LINE }))
                .cursor_pointer()
                .when(on, |d| d.bg(rgb(theme::ACCENT_TINT)))
                .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let kept = this.book_look().unwrap_or_default();
                    this.set_book_look(theme.map(|theme| BookLook { theme, ..kept }), cx)
                }))
                .child(pages::drawn_page("simple_book_title", theme, 44.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(name),
                        )
                        .child(muted(detail)),
                )
        });
        let mut card = card("book-look")
            .child(crate::ui::form::label(tr("Theme of the book")))
            .child(div().flex().flex_wrap().gap_2().children(tiles));
        if let Some(look) = look {
            let option =
                |id: &str, text: String, on: bool, new: BookLook, cx: &mut Context<Self>| {
                    let selector = id.to_owned();
                    chip(id.to_owned(), text, on)
                        .debug_selector(move || selector.clone())
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.set_book_look(Some(new), cx)),
                        )
                        .into_any_element()
                };
            let map = |on: bool| BookLook { map: on, ..look };
            let maps = vec![
                option("book-map-off", tr("Without"), !look.map, map(false), cx),
                option(
                    "book-map-on",
                    tr("With the places of their life"),
                    look.map,
                    map(true),
                    cx,
                ),
            ];
            let kinds = Records::ALL.into_iter().map(|records| {
                let text = match records {
                    Records::None => tr("Without"),
                    Records::Together => tr("Several on a page"),
                    Records::PagePerRecord => tr("One on each page"),
                };
                let id = format!("book-records-{}", records.id());
                let new = BookLook { records, ..look };
                option(&id, text, look.records == records, new, cx)
            });
            let kinds = kinds.collect();
            card = card
                .child(muted(tr("In the complete individual reports:")))
                .child(choice_line(tr("Map"), maps))
                .child(choice_line(tr("Images of the records"), kinds));
            if look.map {
                card = card.child(muted(tr(
                    "The background of the maps comes from OpenStreetMap: the first export of a book needs the Internet.",
                )));
            }
        }
        card.into_any_element()
    }

    /// The reports of the book, in their order.
    pub(in crate::reports::view) fn render_items(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut card = card("book-items").child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(crate::ui::form::label(tr("Pages of the book")))
                .child(
                    button("book-add", tr("+ Add a page"), true).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.books.adding = true;
                            cx.notify();
                        },
                    )),
                ),
        );
        let theme = self.book_look().map(|l| l.theme);
        let count = self.books.rows.len();
        if count == 0 {
            card = card
                .child(muted(tr(
                    "This book is empty. Add its pages one by one, or let Saga make the book of a person's family: you can then add, remove and move its pages.",
                )))
                .child(self.render_family_book(cx));
        }
        for (i, row) in self.books.rows.iter().enumerate() {
            let action = |id: String, text: String, label: String, on: bool| {
                let selector = id.clone();
                link(id, text)
                    .debug_selector(move || selector.clone())
                    .aria_label(format!("{label}: {}", row.name))
                    .flex_none()
                    .when(!on, |d| d.opacity(0.3).cursor_default())
            };
            card = card.child(
                div()
                    .id(SharedString::from(format!("book-item-{i}")))
                    .flex()
                    .items_center()
                    .gap_3()
                    .py(px(6.))
                    .border_t_1()
                    .border_color(rgb(0xeef0ed))
                    .child(
                        div()
                            .w(px(22.))
                            .flex_none()
                            .text_size(px(13.))
                            .text_color(rgb(theme::MUTED))
                            .child((i + 1).to_string()),
                    )
                    .child(pages::drawn_page(&row.id, theme, 34.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(reports::wording(&row.name)),
                            )
                            .when(!row.subject.is_empty(), |d| {
                                d.child(muted(row.subject.clone()))
                            })
                            .children(row.warning.clone().map(|text| {
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(0x8a1f1f))
                                    .child(text)
                            })),
                    )
                    .child(
                        action(
                            format!("book-item-up-{i}"),
                            "↑".into(),
                            tr("Move up"),
                            i > 0,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if i > 0 {
                                this.move_item(i, i - 1, cx)
                            }
                        })),
                    )
                    .child(
                        action(
                            format!("book-item-down-{i}"),
                            "↓".into(),
                            tr("Move down"),
                            i + 1 < count,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.move_item(i, i + 1, cx))),
                    )
                    .child(
                        action(
                            format!("book-item-setup-{i}"),
                            tr("Set up"),
                            tr("Set up"),
                            true,
                        )
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.set_up_item(i, window, cx)),
                        ),
                    )
                    .child(
                        action(
                            format!("book-item-remove-{i}"),
                            tr("Remove"),
                            tr("Remove"),
                            true,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.remove_item(i, cx))),
                    ),
            );
        }
        card.into_any_element()
    }

    /// The offer to make the book of a person's family, on an empty book.
    pub(in crate::reports::view) fn render_family_book(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut panel = div()
            .p_4()
            .rounded(px(12.))
            .bg(rgb(theme::ACCENT_TINT))
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Make the book from a person")),
            )
            .child(muted(tr(
                "Their life, their couple and their children, their parents and grandparents, their ancestors, their descendants, the birthdays of the family and the index.",
            )));
        if let Some(picker) = &self.books.choosing {
            return panel
                .child(div().w(px(360.)).child(picker.render(
                    "book-person-pick",
                    &[],
                    |this: &mut ReportsView, (gid, _), window, cx| this.fill_book(&gid, window, cx),
                    cx,
                )))
                .child(
                    link("book-person-cancel", tr("Cancel")).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.books.choosing = None;
                            cx.notify();
                        },
                    )),
                )
                .into_any_element();
        }
        let mut line = div().flex().flex_wrap().items_center().gap_2();
        if let Some((gid, label)) = self.person_of_book(cx) {
            let text = tr("Make the book of %s").replacen("%s", &label, 1);
            line = line.child(button("book-fill", text, true).on_click(
                cx.listener(move |this, _, window, cx| this.fill_book(&gid, window, cx)),
            ));
        }
        panel = panel.child(
            line.child(
                button("book-fill-other", tr("Choose another person…"), false)
                    .bg(rgb(theme::PANEL))
                    .on_click(
                        cx.listener(|this, _, window, cx| this.choose_person_of_book(window, cx)),
                    ),
            ),
        );
        panel.into_any_element()
    }

    /// `avail_tree`: the pages to add, drawn small, by kind; a click adds one at the end of the book.
    pub(in crate::reports::view) fn render_available(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut card = card("book-available").child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Choose a page to add")),
                )
                .child(
                    button("book-add-cancel", tr("Cancel"), false).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.books.adding = false;
                            cx.notify();
                        },
                    )),
                ),
        );
        let theme = self.book_look().map(|l| l.theme);
        for (kind, reports) in pages::kinds() {
            let tiles = reports.into_iter().map(|pdata| {
                let id = pdata.id;
                let name = reports::wording(&pdata.name());
                div()
                    .id(SharedString::from(format!("book-add-{id}")))
                    .debug_selector(move || format!("book-add-{id}"))
                    .role(Role::Button)
                    .aria_label(name.clone())
                    .w(px(148.))
                    .p_2()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_2()
                    .rounded(px(10.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::ACCENT_TINT)))
                    .on_click(cx.listener(move |this, _, _, cx| this.add_item(id, cx)))
                    .child(pages::drawn_page(id, theme, 120.))
                    .child(
                        div()
                            .w_full()
                            .text_center()
                            .text_size(px(13.))
                            .line_height(px(17.))
                            .child(name),
                    )
            });
            card = card
                .child(crate::ui::form::label(kind))
                .child(div().flex().flex_wrap().gap_2().children(tiles));
        }
        card.into_any_element()
    }
}
