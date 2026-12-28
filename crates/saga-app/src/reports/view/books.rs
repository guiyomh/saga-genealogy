//! The books of the Reports section: their list, and the screen that sets up one (gramps/gui/plug/report/_bookdialog.py, `BookSelector`, `BookItemDialog` and `BookDialog`; the model is `crate::reports::books`).
//!
//! Gramps' dialog has two lists, the available items and those of the book, with buttons that act on the line selected, and three more dialogs to open, set up and make a book. Saga shows the books in the list of the section; a book opens beside it: its name, its reports in their order, each with its subject and its own Move up, Move down, Set up and Remove, the pages that can be added, drawn small (`super::pages`), and the paper of the PDF. A report is set up on the screen of the reports, whose changes go into the book. Every change is saved at once; Delete asks first.

use crate::reports::view::{ReportsView, pages};
use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, Role, SharedString, Window, div, px, rgb,
};
use gpui_component::input::{Input, InputEvent, InputState};
use saga_model::baseobj::Handle;
use saga_reports::report::book::{Book, BookItem};
use saga_reports::themed::{BookLook, Records, Theme};

use crate::i18n::tr;
use crate::records::editor::picker::Picker;
use crate::reports::books::{Books, Row};
use crate::reports::components::form::{card, choice_line, muted};
use crate::reports::model::ReportForm;
use crate::reports::{books as model, model as reports};
use crate::ui::form::{button, chip, link};
use crate::ui::theme;

/// The books of the section and the one on screen.
#[derive(Default)]
pub struct BooksState {
    /// The file of the books, when it is not that of the user (`books.xml`).
    pub file: Option<String>,
    /// The books of the file, read when the section or a book opens.
    pub books: Option<Books>,
    /// The file is to be read again at the next drawing: the workspace, which has the tree, cannot be read while it opens the section.
    pub(super) stale: bool,
    /// The book on screen.
    name: Option<String>,
    /// The item of the book being set up.
    pub item: Option<usize>,
    /// The items of the book on screen, as they are shown.
    pub rows: Vec<Row>,
    /// The field of the book's name, and why the name typed is not taken.
    pub(super) name_field: Option<Entity<InputState>>,
    pub name_error: Option<String>,
    /// The other tree the book was made with.
    pub other_tree: Option<String>,
    /// Delete was asked for, not confirmed yet.
    pub deleting: bool,
    /// The pages to add are shown, in the place of the pages of the book.
    pub adding: bool,
    /// The search of the person an empty book is made about, when it is open.
    choosing: Option<Picker>,
    /// Why the books could not be saved.
    pub save_error: Option<String>,
}

impl BooksState {
    /// The name of the book on screen.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn book(&self) -> Option<&Book> {
        self.books.as_ref()?.list.get_book(self.name.as_deref()?)
    }

    fn book_mut(&mut self) -> Option<&mut Book> {
        self.books
            .as_mut()?
            .list
            .get_book_mut(self.name.as_deref()?)
    }

    fn names(&self) -> Vec<String> {
        self.books
            .as_ref()
            .map(|books| books.list.get_book_names())
            .unwrap_or_default()
    }
}

impl ReportsView {
    /// Read the books again; not over changes that could not be saved.
    pub fn read_books(&mut self, cx: &mut Context<Self>) {
        self.books.stale = false;
        if self.books.save_error.is_some() && self.books.books.is_some() {
            return;
        }
        let file = self.books.file.clone().unwrap_or_else(model::books_file);
        let copy = self.books.books.take().and_then(|books| books.copy);
        self.books.books = self.with_tree(cx, |db, _| Books::open(db, &file, &self.options_file));
        if let Some(books) = self.books.books.as_mut() {
            books.copy = copy;
        }
    }

    /// Leave the book on screen.
    pub(super) fn close_book(&mut self) {
        self.books.name = None;
        self.books.item = None;
        self.books.rows.clear();
        self.books.name_field = None;
        self.books.name_error = None;
        self.books.other_tree = None;
        self.books.deleting = false;
        self.books.adding = false;
        self.books.choosing = None;
    }

    /// `on_open_clicked`: the screen of a book.
    pub fn open_book(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close_form();
        self.close_book();
        self.screen = None;
        self.exported = None;
        self.read_books(cx);
        self.books.name = Some(name.to_owned());
        let Some(book) = self.books.book() else {
            self.books.name = None;
            cx.notify();
            return;
        };
        self.choice = Some(model::export_choice(book));
        self.books.other_tree = self
            .with_tree(cx, |db, _| model::of_another_tree(db, book))
            .unwrap_or_default()
            .then(|| book.get_dbname().to_owned());
        let field = cx.new(|cx| InputState::new(window, cx).default_value(name.to_owned()));
        cx.subscribe(&field, |this, field, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                let text = field.read(cx).value().to_string();
                this.rename_book(&text, cx);
            }
        })
        .detach();
        self.books.name_field = Some(field);
        self.refresh_rows(cx);
        cx.notify();
    }

    /// "New book": an empty book, opened.
    pub fn new_book(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.read_books(cx);
        let tree = self.with_tree(cx, |db, _| model::tree_name(db));
        let (Some(books), Some(tree)) = (self.books.books.as_mut(), tree) else {
            return;
        };
        let name = books.add_book();
        if let Some(book) = books.list.get_book_mut(&name) {
            book.set_dbname(&tree);
        }
        self.save_books(cx);
        self.open_book(&name, window, cx);
    }

    fn save_books(&mut self, cx: &mut Context<Self>) {
        if let Some(books) = self.books.books.as_mut() {
            self.books.save_error = books
                .save()
                .err()
                .map(|e| format!("{}: {e}", books.list.file));
        }
        cx.notify();
    }

    /// Change the book on screen, which becomes a book of this tree (`on_save_clicked`), and save.
    fn change_book(&mut self, change: impl FnOnce(&mut Book), cx: &mut Context<Self>) {
        let tree = self.with_tree(cx, |db, _| model::tree_name(db));
        if let (Some(book), Some(tree)) = (self.books.book_mut(), tree) {
            change(book);
            book.set_dbname(&tree);
            self.books.deleting = false;
            self.refresh_rows(cx);
            self.save_books(cx);
        }
    }

    fn refresh_rows(&mut self, cx: &mut Context<Self>) {
        self.books.rows = match self.books.book() {
            Some(book) => self
                .with_tree(cx, |db, _| {
                    book.get_item_list()
                        .iter()
                        .map(|item| model::row(db, item))
                        .collect()
                })
                .unwrap_or_default(),
            None => Vec::new(),
        };
    }

    /// Give the book on screen the name typed, if it can take it.
    pub fn rename_book(&mut self, text: &str, cx: &mut Context<Self>) {
        let (Some(name), Some(books)) = (self.books.name.clone(), self.books.books.as_mut()) else {
            return;
        };
        match books.rename(&name, text) {
            Ok(new) => {
                self.books.name_error = None;
                if new != name {
                    self.books.name = Some(new);
                    self.save_books(cx);
                }
            }
            Err(crate::failure::Failure(message)) => self.books.name_error = Some(message),
        }
        cx.notify();
    }

    /// Delete the book on screen, once confirmed.
    pub fn delete_book(&mut self, cx: &mut Context<Self>) {
        if let (Some(name), Some(books)) = (self.books.name.clone(), self.books.books.as_mut()) {
            books.list.delete_book(&name);
            self.save_books(cx);
            self.close_form();
            self.close_book();
            self.exported = None;
            cx.notify();
        }
    }

    /// `on_add_clicked`: a report at the end of the book.
    pub fn add_item(&mut self, id: &str, cx: &mut Context<Self>) {
        let options_file = self.options_file.clone();
        let item = self
            .with_tree(cx, |db, active| {
                model::new_item(db, id, active, &options_file)
            })
            .flatten();
        if let Some(item) = item {
            self.books.adding = false;
            self.change_book(|book| book.append_item(item), cx);
        }
    }

    /// The person an empty book is made about at first: the active one, else the home person.
    fn person_of_book(&self, cx: &App) -> Option<(Handle, String)> {
        self.with_tree(cx, |db, active| {
            let gid = reports::person_option_value(db, active, "")?;
            let label = reports::person_label(db, &gid)?;
            Some((gid, label))
        })
        .flatten()
    }

    /// Open the search of the person the book is made about.
    fn choose_person_of_book(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let choices = self.with_tree(cx, |db, _| reports::person_choices(db));
        let choices = choices.unwrap_or_default();
        self.books.choosing = Some(Picker::new(choices, tr("Search"), window, cx));
        cx.notify();
    }

    /// Fill the empty book on screen with the pages of a book about a person's family, which gives it its name unless it was given one.
    pub fn fill_book(&mut self, gid: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.books.choosing = None;
        if !self.books.rows.is_empty() {
            return;
        }
        let made = self.with_tree(cx, |db, _| model::family_book(db, gid));
        let Some((title, items)) = made.flatten() else {
            return;
        };
        self.change_book(
            |book| {
                for item in items {
                    book.append_item(item);
                }
            },
            cx,
        );
        let unnamed = |name: &str| {
            let rest = name.strip_prefix(tr("New Book").as_str());
            rest.is_some_and(|r| r.trim().chars().all(|c| c.is_ascii_digit()))
        };
        if let Some(books) = self
            .books
            .books
            .as_ref()
            .filter(|_| self.books.name().is_some_and(unnamed))
        {
            let name = books.free_name(&title);
            self.rename_book(&name, cx);
            if let Some(field) = self.books.name_field.clone() {
                field.update(cx, |field, cx| field.set_value(name, window, cx));
            }
        }
    }

    /// `on_remove_clicked`.
    pub fn remove_item(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.books.rows.len() {
            self.change_book(
                |book| {
                    book.pop_item(index);
                },
                cx,
            );
        }
    }

    /// `on_up_clicked` and `on_down_clicked`: the item at `from` takes the place `to`.
    pub fn move_item(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        let count = self.books.rows.len();
        if from < count && to < count {
            self.change_book(
                |book| {
                    let item = book.pop_item(from);
                    book.insert_item(to, item);
                },
                cx,
            );
        }
    }

    /// `on_setup_clicked`: the options of an item, on the screen of the reports.
    pub fn set_up_item(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.item(index) else {
            return;
        };
        let form = self
            .with_tree(cx, |db, _| ReportForm::of_item(db, item))
            .flatten();
        let Some(form) = form else {
            return;
        };
        self.close_form();
        self.form = Some(form);
        self.books.item = Some(index);
        self.books.deleting = false;
        self.make_fields(window, cx);
        cx.notify();
    }

    fn item(&self, index: usize) -> Option<&BookItem> {
        self.books.book()?.get_item_list().get(index)
    }

    /// The options on screen given to the item being set up, and saved with the book.
    pub(super) fn save_item(&mut self, cx: &mut Context<Self>) {
        let (Some(index), Some(mut form)) = (self.books.item, self.form.take()) else {
            return;
        };
        self.change_book(
            |book| {
                if let Some(item) = book.get_item_list_mut().get_mut(index) {
                    model::take_values(item, &mut form);
                }
            },
            cx,
        );
        self.form = Some(form);
    }

    /// From the options of an item back to its book.
    pub fn leave_item(&mut self, cx: &mut Context<Self>) {
        self.close_form();
        self.books.item = None;
        self.choice = self.books.book().map(model::export_choice);
        cx.notify();
    }

    /// The paper chosen for the book on screen is kept with it, as `BookDialog` keeps it.
    pub(super) fn keep_book_paper(&mut self, cx: &mut Context<Self>) {
        if self.books.name.is_none() {
            return;
        }
        if let Some(choice) = self.choice.clone() {
            self.change_book(
                |book| {
                    book.set_paper_name(&choice.paper);
                    book.set_orientation(choice.orientation);
                },
                cx,
            );
        }
    }

    /// The look of the book on screen; `None` is the simple one.
    pub fn book_look(&self) -> Option<BookLook> {
        self.books.book()?.look
    }

    /// Give the book on screen a look.
    pub fn set_book_look(&mut self, look: Option<BookLook>, cx: &mut Context<Self>) {
        self.change_book(|book| book.look = look, cx);
    }

    /// Whether the book on screen can be written: it has reports (`on_book_ok_clicked`), and no export runs.
    pub fn book_ready(&self) -> bool {
        !self.exporting && !self.books.rows.is_empty()
    }

    /// "Export…" of the book on screen.
    fn ask_book_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (true, Some(name)) = (self.book_ready(), self.books.name()) else {
            return;
        };
        let name = saga_model::path::file_name(name);
        let directory = crate::session::dirs_home();
        let path = cx.prompt_for_new_path(&directory, Some(&format!("{name}.pdf")));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = path.await {
                let _ = this.update(cx, |this, cx| {
                    this.printed = false;
                    this.write_book(path, true, cx)
                });
            }
        })
        .detach();
    }

    /// "Print…" of the book on screen, as for a report.
    fn print_book(&mut self, cx: &mut Context<Self>) {
        let (true, Some(name)) = (self.book_ready() && !self.printing, self.books.name.clone())
        else {
            return;
        };
        if let Some(path) = self.print_file(&name, cx) {
            self.write_book(path, true, cx);
        }
    }

    /// Write the book on screen to `path` in PDF, away from the window, then open it if `open`.
    pub fn write_book(&mut self, path: PathBuf, open: bool, cx: &mut Context<Self>) {
        let tree_path = self.tree_path(cx);
        let job = match (&self.books.name, &self.choice, self.books.books.as_mut()) {
            (Some(name), Some(choice), Some(books)) => books.job(name, choice, &self.options_file),
            _ => None,
        };
        let (Some(job), Some(tree_path)) = (job, tree_path) else {
            return;
        };
        self.exporting = true;
        self.exported = None;
        cx.notify();
        let filename = saga_model::path::text(&path);
        cx.spawn(async move |this, cx| {
            let file = filename.clone();
            let result = cx
                .background_spawn(async move { job.write(&tree_path, &file) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.exporting = false;
                if result.is_ok() && open {
                    this.hand_over(path, cx);
                }
                this.exported = Some(result.map(|()| filename));
                cx.notify();
            });
        })
        .detach();
    }

    // ---- Rendering ------------------------------------------------------

    /// The books in the list of the section.
    pub(super) fn render_book_list(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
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
    pub(super) fn render_books_card(&self, cx: &mut Context<Self>) -> AnyElement {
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
    fn book_warnings(&self) -> Vec<AnyElement> {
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
    pub(super) fn back_to_book(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        button("book-back", tr("Back to the book"), true)
            .on_click(cx.listener(|this, _, _, cx| this.leave_item(cx)))
    }

    pub(super) fn render_book(&self, cx: &mut Context<Self>) -> AnyElement {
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
    fn render_look(&self, cx: &mut Context<Self>) -> AnyElement {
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
    fn render_items(&self, cx: &mut Context<Self>) -> AnyElement {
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
    fn render_family_book(&self, cx: &mut Context<Self>) -> AnyElement {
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
    fn render_available(&self, cx: &mut Context<Self>) -> AnyElement {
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

/// A warning over the screen.
fn warning(text: String) -> AnyElement {
    div()
        .p_3()
        .rounded(px(12.))
        .text_size(px(13.))
        .bg(rgb(0xfbefdf))
        .child(text)
        .into_any_element()
}
