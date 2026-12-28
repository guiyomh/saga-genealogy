//! "Departmental archives", in the preferences: the page of the registers of each French department, which the user can replace by their own address. A Saga addition, by decision of the user of 2026-12-28 (`port/notes.md`).

use std::io;
use std::path::Path;

use gpui::{AnyElement, Context, Entity, FontWeight, Role, Window, div, prelude::*, px, rgb};
use gpui_component::input::{Input, InputState};
use saga_calc::websearch::registers::{Registers, all};
use saga_calc::websearch::store::Store;
use saga_calc::websearch::{Query, Scope, check, takes};

use crate::failure::Failure;
use crate::i18n::tr;
use crate::preferences::components::form::{heading, hint};
use crate::search::web_search::failure;
use crate::search::web_search_sites::{received, refusal};
use crate::ui::form::{button, chip, label, link, text_input, value};
use crate::ui::theme;

/// What "Insert" puts in an address: the words of the button and the name of the key.
const KEYS: [(&str, &str); 4] = [
    ("Commune", "place"),
    ("From (year)", "year_from"),
    ("To (year)", "year_to"),
    ("Kind of record", "register_kind"),
];

/// The form of an address, open under its line.
struct AddressForm {
    /// The code of the department.
    code: String,
    url: Entity<InputState>,
    /// Why it is not saved.
    error: Option<Failure>,
}

/// The panel.
pub struct Archives {
    /// The choices of the user, or why they cannot be read.
    store: Result<Store, Failure>,
    /// The words that filter the list.
    filter: Entity<InputState>,
    form: Option<AddressForm>,
    /// Why something was not kept.
    error: Option<Failure>,
}

/// The invented search of the example: a birth at Laon.
fn sample() -> Query {
    Query {
        scope: Scope::Birth,
        place: "Laon".to_owned(),
        from: "1828".to_owned(),
        to: "1828".to_owned(),
        ..Query::default()
    }
}

impl Archives {
    pub fn new(dir: &Path, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = text_input(window, cx, "", tr("Department or number"));
        cx.observe(&filter, |_, _, cx| cx.notify()).detach();
        Archives {
            store: Store::open(dir).map_err(Failure::from),
            filter,
            form: None,
            error: None,
        }
    }

    /// The field that filters the list.
    pub fn filter(&self) -> &Entity<InputState> {
        &self.filter
    }

    /// The field of the open form.
    pub fn form_input(&self) -> Option<&Entity<InputState>> {
        self.form.as_ref().map(|form| &form.url)
    }

    /// Change what is kept, and say what could not be. It is read again first: the page of the sites writes the same file.
    fn change(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Store) -> io::Result<()>,
    ) -> bool {
        let Ok(store) = &mut self.store else {
            return false;
        };
        let done = store.reload().and_then(|()| change(store));
        self.error = done.err().map(|error| {
            tr("The address could not be kept: %s")
                .replace("%s", &error.to_string())
                .into()
        });
        cx.notify();
        self.error.is_none()
    }

    fn open_form(&mut self, code: &str, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let input = text_input(window, cx, "", "https://…".to_owned());
        // Unlike a first value, it leaves the caret at the end, where a key is then added.
        input.update(cx, |state, cx| state.set_value(url.to_owned(), window, cx));
        self.form = Some(AddressForm {
            code: code.to_owned(),
            url: input,
            error: None,
        });
        cx.notify();
    }

    fn save_form(&mut self, cx: &mut Context<Self>) {
        let Some(form) = &mut self.form else { return };
        let url = value(&form.url, cx).trim().to_owned();
        form.error = check(&url).err().map(|bad| refusal(&bad).into());
        if form.error.is_some() {
            cx.notify();
            return;
        }
        let code = form.code.clone();
        if self.change(cx, |store| store.set_address(&code, Some(&url))) {
            self.form = None;
        }
    }

    /// Back to the address Saga has, which its updates correct.
    fn reset(&mut self, code: &str, cx: &mut Context<Self>) {
        if self.change(cx, |store| store.set_address(code, None)) {
            self.form = None;
        }
    }

    fn render_row(&self, store: &Store, saga: &Registers, cx: &mut Context<Self>) -> AnyElement {
        let registers = store.registers_of(saga);
        let mine = registers.url != saga.url;
        let code = saga.code.clone();
        let id = format!("archives-edit-{code}");
        let cell = |width: f32| div().w(gpui::relative(width)).min_w_0().pr_2();
        let line = div()
            .flex()
            .items_center()
            .py_2()
            .text_size(px(14.))
            .child(cell(0.08).text_color(rgb(theme::MUTED)).child(code.clone()))
            .child(
                cell(0.32)
                    .font_weight(FontWeight::MEDIUM)
                    .child(saga.name.clone()),
            )
            .child(
                cell(0.34)
                    .text_color(rgb(theme::MUTED))
                    .child(received(&takes(&registers.url))),
            )
            .child(cell(0.14).child(if mine { tr("You") } else { "Saga".to_owned() }))
            .child(
                cell(0.12).child(
                    link(id.clone(), tr("Edit"))
                        .aria_label(format!("{} {}", tr("Edit"), saga.archives))
                        .debug_selector(move || id.clone())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_form(&registers.code, &registers.url, window, cx)
                        })),
                ),
            );
        let form = self
            .form
            .as_ref()
            .filter(|form| form.code == code)
            .map(|form| self.render_form(form, saga, mine, cx));
        div()
            .debug_selector(move || format!("archives-{code}"))
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .child(line)
            .children(form)
            .into_any_element()
    }

    fn render_form(
        &self,
        form: &AddressForm,
        saga: &Registers,
        mine: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let url = value(&form.url, cx);
        let example = match check(&url) {
            _ if url.trim().is_empty() => String::new(),
            Ok(()) => {
                let mut edited = saga.clone();
                edited.url = url;
                edited.link(&sample()).url
            }
            Err(bad) => refusal(&bad),
        };
        let keys = KEYS.map(|(text, name)| {
            let id = format!("archives-key-{name}");
            let state = form.url.clone();
            chip(id.clone(), tr(text), false)
                .role(Role::Button)
                .debug_selector(move || id.clone())
                .on_click(cx.listener(move |_, _, window, cx| {
                    // In place of the text selected, else at the caret.
                    let key = format!("%({name})s");
                    state.update(cx, |state, cx| state.replace(key, window, cx));
                    cx.notify();
                }))
        });
        let code = form.code.clone();
        div()
            .debug_selector(|| "archives-form".to_owned())
            .mb_3()
            .rounded(px(12.))
            .bg(rgb(theme::BG))
            .p_5()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(saga.archives.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(label(tr("Address of its registers")))
                    .child(Input::new(&form.url)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(div().text_size(px(13.)).child(tr("Insert:")))
                    .children(keys),
            )
            .child(hint(tr(
                "Paste the address of the page of the registers. If the site shows your search in its address, select in it each word you had typed and click what it is.",
            )))
            .child(
                div()
                    .rounded(px(9.))
                    .bg(rgb(theme::PANEL))
                    .px_3p5()
                    .py_3()
                    .child(label(tr("Example with a birth at Laon in 1828")))
                    .child(
                        // The address of a search can be very long: the buttons stay in sight.
                        div()
                            .id("archives-example")
                            .max_h(px(84.))
                            .overflow_y_scroll()
                            .text_size(px(14.))
                            .child(example),
                    ),
            )
            .children(
                form.error
                    .clone()
                    .map(|error| failure("archives-form-error", error.0)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .children(mine.then(|| {
                        button("archives-reset", tr("Go back to Saga's address"), false)
                            .on_click(cx.listener(move |this, _, _, cx| this.reset(&code, cx)))
                    }))
                    .child(div().flex_1())
                    .child(
                        button("archives-cancel", tr("Cancel"), false).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.form = None;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        button("archives-save", tr("Save"), true)
                            .on_click(cx.listener(|this, _, _, cx| this.save_form(cx))),
                    ),
            )
    }
}

impl Render for Archives {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(heading(tr("Departmental archives")))
            .child(hint(tr(
                "Where the registers of a place are, for “Search on other sites…”. An update of Saga may correct its own addresses; it never touches yours.",
            )));
        let store = match &self.store {
            Ok(store) => store,
            Err(error) => {
                return panel.child(failure(
                    "archives-error",
                    tr("The addresses cannot be read: %s").replace("%s", &error.to_string()),
                ));
            }
        };
        let on = store.registers;
        let words = value(&self.filter, cx);
        let rows: Vec<AnyElement> = all()
            .filter(|registers| registers.matches(&words))
            .map(|registers| self.render_row(store, registers, cx))
            .collect();
        let head = |width: f32, text: String| div().w(gpui::relative(width)).pr_2().child(text);
        let none = rows.is_empty();
        panel
            .child(
                crate::ui::checkbox::checkbox(
                    "archives-proposed",
                    tr("Propose the archives of the place"),
                    on,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change(cx, |store| store.set_registers(!on));
                })),
            )
            .children(
                self.error
                    .clone()
                    .map(|error| failure("archives-error", error.0)),
            )
            .child(div().mt_1().max_w(px(320.)).child(Input::new(&self.filter)))
            .child(
                div()
                    .flex()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .text_size(px(13.))
                    .text_color(rgb(theme::MUTED))
                    .child(head(0.40, tr("Department")))
                    .child(head(0.34, tr("Receives")))
                    .child(head(0.14, tr("Address from"))),
            )
            .children(rows)
            .when(none, |d| d.child(hint(tr("No department has this name."))))
    }
}
