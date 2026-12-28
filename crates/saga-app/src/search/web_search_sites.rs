//! "Search sites", in the preferences: the sites the panel of `crate::search::web_search` proposes, and those the user adds. A Saga addition, from the user's mock-up of 2026-12-27 (`port/notes.md`).

use std::io;
use std::path::{Path, PathBuf};

use gpui::{
    AnyElement, Context, Entity, FontWeight, PathPromptOptions, Role, SharedString, Window, div,
    prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputState};
use saga_calc::websearch::store::Store;
use saga_calc::websearch::{BadAddress, Field, Query, Site, check, fill};

use crate::failure::Failure;
use crate::i18n::tr;
use crate::preferences::components::form::{heading, hint};
use crate::search::web_search::{failure, site_name};
use crate::ui::form::{button, chip, label, link, text_input, value};
use crate::ui::theme;

/// What "Insert" puts in an address: the words of the button and the name of the key.
const KEYS: [(&str, &str); 5] = [
    ("Surname", "surname"),
    ("Given names", "given"),
    ("Year of birth", "birth_year"),
    ("Year of death", "death_year"),
    ("Place of birth", "birth_place"),
];

/// The form of a site of the user.
struct SiteForm {
    /// The site it changes, or a new one.
    old: Option<String>,
    name: Entity<InputState>,
    url: Entity<InputState>,
    /// Why it is not saved.
    error: Option<Failure>,
}

/// The panel.
pub struct SearchSites {
    /// The list, or why it cannot be read.
    store: Result<Store, Failure>,
    form: Option<SiteForm>,
    /// What the last import did, or why something was not kept.
    report: Option<Result<String, Failure>>,
}

/// The invented person of the example.
fn sample() -> Query {
    Query {
        surname: "Moreau".to_owned(),
        given: "Jean Baptiste".to_owned(),
        place: "Laon".to_owned(),
        from: "1828".to_owned(),
        to: "1899".to_owned(),
        familysearch: "ABCD-123".to_owned(),
        language: "fr".to_owned(),
        ..Query::default()
    }
}

/// What a site receives: "surname, given names, years".
fn takes(site: &Site) -> String {
    let fields = site.takes();
    let mut words: Vec<String> = Vec::new();
    for (field, word) in [
        (Field::Surname, "surname"),
        (Field::Given, "given names"),
        (Field::Place, "place"),
    ] {
        if fields.contains(&field) {
            words.push(tr(word));
        }
    }
    if fields.contains(&Field::From) || fields.contains(&Field::To) {
        words.push(tr("years"));
    }
    if fields.contains(&Field::FamilySearch) {
        words.push(tr("FamilySearch identifier"));
    }
    if words.is_empty() {
        tr("nothing")
    } else {
        words.join(", ")
    }
}

/// Why an address cannot be kept.
fn refusal(bad: &BadAddress) -> String {
    match bad {
        BadAddress::NotWeb => {
            tr("The address must start with https:// or http:// and the name of the site.")
        }
        BadAddress::UnknownKey(key) => tr("Saga does not know %s.").replace("%s", key),
    }
}

impl SearchSites {
    pub fn new(dir: &Path) -> Self {
        SearchSites {
            store: Store::open(dir).map_err(Failure::from),
            form: None,
            report: None,
        }
    }

    /// The list, when it can be read.
    pub fn store(&self) -> Option<&Store> {
        self.store.as_ref().ok()
    }

    /// The fields of the open form: the name and the address.
    pub fn form_inputs(&self) -> Option<(&Entity<InputState>, &Entity<InputState>)> {
        self.form.as_ref().map(|form| (&form.name, &form.url))
    }

    /// Change the list, and say what could not be kept.
    fn change<T>(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Store) -> io::Result<T>,
    ) -> Option<T> {
        let store = self.store.as_mut().ok()?;
        let done = change(store);
        cx.notify();
        match done {
            Ok(done) => {
                self.report = None;
                Some(done)
            }
            Err(error) => {
                let text = tr("The list of sites could not be kept: %s");
                self.report = Some(Err(text.replace("%s", &error.to_string()).into()));
                None
            }
        }
    }

    /// "Add a site", or "Edit" on one of the user's.
    fn open_form(&mut self, site: Option<&Site>, window: &mut Window, cx: &mut Context<Self>) {
        let url = text_input(window, cx, "", "https://…".to_owned());
        if let Some(site) = site {
            // Unlike a first value, it leaves the caret at the end, where a key is then added.
            url.update(cx, |state, cx| {
                state.set_value(site.url.clone(), window, cx)
            });
        }
        self.form = Some(SiteForm {
            old: site.map(|site| site.name.clone()),
            name: text_input(
                window,
                cx,
                site.map_or("", |site| &site.name),
                tr("Genealogy society"),
            ),
            url,
            error: None,
        });
        cx.notify();
    }

    fn save_form(&mut self, cx: &mut Context<Self>) {
        let Some(form) = &mut self.form else { return };
        let name = value(&form.name, cx).trim().to_owned();
        let url = value(&form.url, cx).trim().to_owned();
        form.error = if name.is_empty() {
            Some(tr("Give the site a name.").into())
        } else {
            check(&url).err().map(|bad| refusal(&bad).into())
        };
        if form.error.is_some() {
            cx.notify();
            return;
        }
        let old = form.old.clone();
        let saved = self.change(cx, |store| store.save_site(old.as_deref(), &name, &url));
        if saved.is_some() {
            self.form = None;
        }
    }

    /// Add the sites of a file in the format of WebSearch.
    pub fn import(&mut self, path: &Path, cx: &mut Context<Self>) {
        let done = self.change(cx, |store| store.import(&std::fs::read_to_string(path)?));
        if let Some((added, left_out)) = done {
            let text = tr("Sites added: %(added)s. Lines left out: %(left)s.")
                .replace("%(added)s", &added.to_string())
                .replace("%(left)s", &left_out.to_string());
            self.report = Some(Ok(text));
        }
    }

    /// "Import a list…": the platform's file dialog, then [`Self::import`].
    fn choose_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(tr("Import"))),
        });
        cx.spawn_in(window, async move |this, cx| {
            let chosen: Option<PathBuf> = match paths.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                _ => None,
            };
            if let Some(path) = chosen {
                let _ = this.update(cx, |this, cx| this.import(&path, cx));
            }
        })
        .detach();
    }

    /// A line of the table: whether the site is proposed, its name, what it receives and who added it.
    fn row(
        id: String,
        cells: [String; 3],
        on: bool,
        edit: Option<AnyElement>,
        toggle: impl Fn(&mut Self, bool, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let [name, receives, by] = cells;
        let aria = tr("Propose %s").replace("%s", &name);
        let cell = |width: f32| div().w(gpui::relative(width)).min_w_0().pr_2();
        div()
            .flex()
            .items_center()
            .py_2()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .text_size(px(14.))
            .child(
                cell(0.12).child(
                    crate::ui::checkbox::checkbox(id, String::new(), on)
                        .aria_label(aria)
                        .on_click(cx.listener(move |this, _, _, cx| toggle(this, !on, cx))),
                ),
            )
            .child(cell(0.30).font_weight(FontWeight::MEDIUM).child(name))
            .child(cell(0.32).text_color(rgb(theme::MUTED)).child(receives))
            .child(cell(0.14).child(by))
            .child(cell(0.12).children(edit))
            .into_any_element()
    }

    fn render_table(&self, store: &Store, cx: &mut Context<Self>) -> impl IntoElement {
        let head = |width: f32, text: String| {
            div()
                .w(gpui::relative(width))
                .pr_2()
                .text_size(px(13.))
                .text_color(rgb(theme::MUTED))
                .child(text)
        };
        let mut table = div()
            .debug_selector(|| "search-sites".to_owned())
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .child(head(0.12, tr("Proposed")))
                    .child(head(0.30, tr("Site")))
                    .child(head(0.32, tr("Receives")))
                    .child(head(0.14, tr("Added by")))
                    .child(head(0.12, String::new())),
            )
            .child(Self::row(
                "search-site-registers".to_owned(),
                [
                    tr("Registers of the archives"),
                    tr("nothing: the page of the department"),
                    "Saga".to_owned(),
                ],
                store.registers,
                None,
                |this, on, cx| {
                    this.change(cx, |store| store.set_registers(on));
                },
                cx,
            ));
        for (i, site) in store.sites.iter().enumerate() {
            let edit = site.mine.then(|| {
                let id = format!("search-site-edit{i}");
                let site = site.clone();
                link(id.clone(), tr("Edit"))
                    .debug_selector(move || id.clone())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_form(Some(&site), window, cx)
                    }))
                    .into_any_element()
            });
            let by = if site.mine {
                tr("You")
            } else {
                "Saga".to_owned()
            };
            let name = site.name.clone();
            table = table.child(Self::row(
                format!("search-site{i}"),
                [site_name(site), takes(site), by],
                site.enabled,
                edit,
                move |this, on, cx| {
                    this.change(cx, |store| store.set_enabled(&name, on));
                },
                cx,
            ));
        }
        table
    }

    fn render_form(&self, form: &SiteForm, cx: &mut Context<Self>) -> impl IntoElement {
        let url = value(&form.url, cx);
        let example = match check(&url) {
            _ if url.trim().is_empty() => String::new(),
            Ok(()) => fill(&url, &sample()).map(|l| l.url).unwrap_or_default(),
            Err(bad) => refusal(&bad),
        };
        let field = |text: String, state: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(label(text))
                .child(Input::new(state))
        };
        let keys = KEYS.map(|(text, name)| {
            let id = format!("search-site-key-{name}");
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
        let old = form.old.clone();
        div()
            .id("search-site-form")
            .debug_selector(|| "search-site-form".to_owned())
            .mt_4()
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
                    .child(tr("Your site")),
            )
            .child(field(tr("Name of the site"), &form.name))
            .child(field(tr("Address of its search"), &form.url))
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
                "Search for someone on the site, copy the address of the page of results, then select in it each word you had typed and click what it is.",
            )))
            .child(
                div()
                    .rounded(px(9.))
                    .bg(rgb(theme::PANEL))
                    .px_3p5()
                    .py_3()
                    .child(label(tr("Example with Jean Baptiste Moreau")))
                    .child(div().text_size(px(14.)).child(example)),
            )
            .children(
                form.error
                    .clone()
                    .map(|error| failure("search-site-error", error.0)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .children(old.map(|name| {
                        button("search-site-remove", tr("Remove this site"), false).on_click(
                            cx.listener(move |this, _, _, cx| {
                                if this.change(cx, |store| store.remove(&name)).is_some() {
                                    this.form = None;
                                }
                            }),
                        )
                    }))
                    .child(div().flex_1())
                    .child(
                        button("search-site-cancel", tr("Cancel"), false).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.form = None;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        button("search-site-save", tr("Save"), true)
                            .on_click(cx.listener(|this, _, _, cx| this.save_form(cx))),
                    ),
            )
    }
}

impl Render for SearchSites {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(heading(tr("Search sites")))
            .child(hint(tr(
                "The sites proposed by “Search on other sites…” in the menu ••• of a person. An update of Saga may correct its own sites; it never touches yours.",
            )));
        let store = match &self.store {
            Ok(store) => store,
            Err(error) => {
                return panel.child(failure(
                    "search-sites-error",
                    tr("The list of sites cannot be read: %s").replace("%s", &error.to_string()),
                ));
            }
        };
        panel = panel
            .child(
                div()
                    .mt_1()
                    .flex()
                    .flex_wrap()
                    .gap_2p5()
                    .child(
                        button("search-sites-import", tr("Import a list…"), false).on_click(
                            cx.listener(|this, _, window, cx| this.choose_list(window, cx)),
                        ),
                    )
                    .child(button("search-sites-add", tr("Add a site"), true).on_click(
                        cx.listener(|this, _, window, cx| this.open_form(None, window, cx)),
                    )),
            )
            .children(self.report.clone().map(|report| match report {
                Ok(text) => hint(text).into_any_element(),
                Err(error) => failure("search-sites-error", error.0).into_any_element(),
            }));
        // The form stands above the table: a long list would leave it out of sight.
        panel
            .children(self.form.as_ref().map(|form| self.render_form(form, cx)))
            .child(self.render_table(store, cx))
    }
}
