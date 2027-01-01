//! "Search on other sites…": the panel that opens the searches of `saga_calc::websearch` in the browser, from the sheet of a person or from an event without a source. A Saga addition, from the user's mock-up of 2026-12-27 (`port/notes.md`).
//!
//! The panel shows what the sites receive, in fields the user can change; nothing leaves before "Open". Saga hands the address to the browser and reads no answer.

use std::path::PathBuf;

use gpui::{
    AnyElement, ClipboardItem, Context, Entity, EventEmitter, FontWeight, Role, Window, div,
    prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputState};
use saga_calc::websearch::store::Store;
use saga_calc::websearch::{Field, Link, Query, Site, Subject};
use saga_model::baseobj::Handle;
use saga_model::eventtype::EventType;
use saga_model::sagatype::SagaType;

use crate::failure::Failure;
use crate::i18n::tr;
use crate::preferences::components::form::hint;
use crate::search::web_search_reminder::Reminder;
use crate::ui::date_input::written_day;
use crate::ui::form::{button, chip, label, link, text_input, value};
use crate::ui::{fonts, theme};

/// What the panel asks of the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebSearchEvent {
    Close,
    /// "Choose the sites…": the page of the preferences.
    ChooseSites,
}

/// The panel.
pub struct WebSearch {
    person: Handle,
    /// Their name and years: "Élise Moreau, 1828–1899".
    who: String,
    /// What can be searched, and what the tree knows of it.
    subjects: Vec<(Subject, Reminder)>,
    /// The subject chosen, in `subjects`.
    chosen: usize,
    surname: Entity<InputState>,
    given: Entity<InputState>,
    place: Entity<InputState>,
    from: Entity<InputState>,
    to: Entity<InputState>,
    /// The list of sites, or why it cannot be read.
    store: Result<Store, Failure>,
    /// Why the day of the last opening could not be kept.
    error: Option<Failure>,
    /// The text the last "Copy" put in the clipboard, while its button says so.
    copied: Option<String>,
}

impl EventEmitter<WebSearchEvent> for WebSearch {}

/// The name of a site: Saga's are translated, the user's are theirs.
pub fn site_name(site: &Site) -> String {
    if site.mine {
        site.name.clone()
    } else {
        tr(&site.name)
    }
}

/// The years of a search: "1899", "1828 to 1899", or nothing.
fn years(from: &str, to: &str) -> String {
    match (from, to) {
        (from, to) if from == to || to.is_empty() => from.to_owned(),
        ("", to) => to.to_owned(),
        (from, to) => tr("%(from)s to %(to)s")
            .replace("%(from)s", from)
            .replace("%(to)s", to),
    }
}

/// What a link sends, as the user reads it: "Receives: Moreau, Élise, 1828 to 1899".
fn receives(link: &Link, query: &Query) -> String {
    let sent = |field| {
        if link.sent.contains(&field) {
            query.field(field).into_owned()
        } else {
            String::new()
        }
    };
    let mut parts = vec![
        sent(Field::Surname),
        sent(Field::Given),
        sent(Field::FirstGiven),
        sent(Field::Place),
        sent(Field::Department),
        match link.kinds.is_empty() {
            true => sent(Field::RegisterKind),
            false => link.kinds.join(", "),
        },
        years(&sent(Field::From), &sent(Field::To)),
        years(&sent(Field::AroundFrom), &sent(Field::AroundTo)),
        sent(Field::FamilySearch),
    ];
    parts.retain(|part| !part.is_empty());
    match parts.is_empty() {
        true => tr("Receives nothing."),
        false => tr("Receives: %s.").replace("%s", &parts.join(", ")),
    }
}

/// "Already opened on…", for the day the store keeps.
fn opened_on(day: &str) -> Option<String> {
    Some(tr("Already opened on %s").replace("%s", &written_day(day)?))
}

impl WebSearch {
    /// The panel about `person`, on their whole life or on `event`; `dir` is where the sites are kept.
    pub fn new(
        person: Handle,
        who: String,
        subjects: Vec<(Subject, Reminder)>,
        event: Option<&str>,
        dir: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let chosen = event
            .and_then(|event| {
                subjects
                    .iter()
                    .position(|(s, _)| s.event.as_deref() == Some(event))
            })
            .unwrap_or_default();
        let query = subjects
            .get(chosen)
            .map(|(s, _)| s.query.clone())
            .unwrap_or_default();
        let mut field = |text: &str| {
            let state = text_input(window, cx, text, String::new());
            // "Copied" is about the commune that was there.
            cx.observe(&state, |this: &mut Self, _, _| this.copied = None)
                .detach();
            state
        };
        WebSearch {
            surname: field(&query.surname),
            given: field(&query.given),
            place: field(&query.place),
            from: field(&query.from),
            to: field(&query.to),
            person,
            who,
            subjects,
            chosen,
            store: Store::open(&dir).map_err(Failure::from),
            error: None,
            copied: None,
        }
    }

    /// The field of a part of the search.
    pub fn input(&self, field: Field) -> Option<&Entity<InputState>> {
        match field {
            Field::Surname => Some(&self.surname),
            Field::Given => Some(&self.given),
            Field::Place => Some(&self.place),
            Field::From => Some(&self.from),
            Field::To => Some(&self.to),
            Field::FamilySearch
            | Field::RegisterKind
            | Field::FirstGiven
            | Field::Department
            | Field::AroundFrom
            | Field::AroundTo => None,
        }
    }

    fn subject(&self) -> Option<&Subject> {
        self.subjects.get(self.chosen).map(|(subject, _)| subject)
    }

    /// What the tree knows of the subject chosen; the sites do not receive it.
    fn reminder(&self) -> Option<&Reminder> {
        self.subjects.get(self.chosen).map(|(_, known)| known)
    }

    /// The event searched; `None` for the whole life.
    pub fn event(&self) -> Option<&str> {
        self.subject()?.event.as_deref()
    }

    /// The search as the fields have it: what the sites receive.
    pub fn query(&self, cx: &gpui::App) -> Query {
        let text = |state| value(state, cx).trim().to_owned();
        let known = self.subject().map(|s| s.query.clone()).unwrap_or_default();
        known.edited(
            text(&self.surname),
            text(&self.given),
            text(&self.place),
            text(&self.from),
            text(&self.to),
        )
    }

    /// Search another event: its place and years, with the names as they were typed.
    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen = index;
        self.copied = None;
        if let Some(query) = self.subject().map(|s| s.query.clone()) {
            for (state, text) in [
                (&self.place, query.place),
                (&self.from, query.from),
                (&self.to, query.to),
            ] {
                state.update(cx, |state, cx| state.set_value(text, window, cx));
            }
        }
        cx.notify();
    }

    /// Open an address in the browser, and remember the day under `site`.
    fn open(&mut self, url: &str, site: &str, cx: &mut Context<Self>) {
        cx.open_url(url);
        if let Ok(store) = &mut self.store {
            self.error = store
                .set_opened(&self.person, site, &saga_calc::alive::today_text())
                .err()
                .map(Failure::from);
        }
        cx.notify();
    }

    fn title(&self) -> String {
        let Some(kind) = self.subject().and_then(|s| s.kind.as_ref()) else {
            return tr("Search on other sites");
        };
        match kind.value() {
            EventType::BIRTH => tr("Search for the birth record"),
            EventType::MARRIAGE => tr("Search for the marriage record"),
            EventType::DEATH => tr("Search for the death record"),
            _ => tr("Search for a record: %s").replace("%s", &kind.to_string()),
        }
    }

    /// The choice between the whole life and its events.
    fn render_scopes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let chips = self
            .subjects
            .iter()
            .enumerate()
            .map(|(i, (subject, known))| {
                let text = match &subject.kind {
                    None => tr("Whole life"),
                    Some(kind) => format!("{kind} {}", known.year).trim().to_owned(),
                };
                let id = format!("web-search-scope{i}");
                chip(id.clone(), text, i == self.chosen)
                    .debug_selector(move || id.clone())
                    .on_click(cx.listener(move |this, _, window, cx| this.choose(i, window, cx)))
            });
        div()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(chips.collect::<Vec<_>>())
    }

    /// What the tree knows of the record, to recognise it on a site; apart from the fields, as it is not sent.
    fn render_reminder(&self) -> Option<impl IntoElement> {
        let known = self.reminder().filter(|known| !known.lines.is_empty())?;
        let lines = known.lines.iter().map(|line| div().child(line.clone()));
        Some(
            div()
                .debug_selector(|| "web-search-reminder".to_owned())
                .flex()
                .flex_col()
                .gap_1()
                .text_size(px(14.))
                .child(label(tr("To recognise the record (not sent)")))
                .children(lines),
        )
    }

    /// "What the sites receive": the fields.
    fn render_fields(&self) -> impl IntoElement {
        let field = |id: &'static str, text: String, width: f32, state: &Entity<InputState>| {
            div()
                .debug_selector(move || id.to_owned())
                .flex_1()
                .min_w(px(width))
                .flex()
                .flex_col()
                .gap_1()
                .child(label(text))
                .child(Input::new(state))
        };
        div()
            .rounded(px(12.))
            .bg(rgb(theme::BG))
            .px_4()
            .py_3p5()
            .flex()
            .flex_col()
            .gap_2p5()
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(tr("What the sites will receive")),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(field(
                        "web-search-surname",
                        tr("Surname"),
                        130.,
                        &self.surname,
                    ))
                    .child(field(
                        "web-search-given",
                        tr("Given names"),
                        130.,
                        &self.given,
                    ))
                    .child(field("web-search-place", tr("Commune"), 130., &self.place))
                    .child(field("web-search-from", tr("From (year)"), 64., &self.from))
                    .child(field("web-search-to", tr("To (year)"), 64., &self.to)),
            )
            .child(hint(tr(
                "Nothing is sent before you open a site. A field left empty is not sent.",
            )))
    }

    /// A line of the panel: a name and what is said of it, then its buttons.
    fn line(
        id: String,
        name: String,
        opened: Option<String>,
        texts: Vec<String>,
        buttons: Vec<AnyElement>,
    ) -> AnyElement {
        div()
            .debug_selector(move || id.clone())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .py_2p5()
            .child(
                div()
                    .flex_1()
                    .min_w(px(260.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_x_2()
                            .text_size(px(15.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(name)
                            .children(opened.map(|text| {
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(rgb(theme::ACCENT))
                                    .child(text)
                            })),
                    )
                    .children(texts.into_iter().map(|text| {
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::MUTED))
                            .child(text)
                    })),
            )
            .children(buttons)
            .into_any_element()
    }

    /// Puts `text` in the clipboard, to paste on a site that takes no search from Saga, and says so.
    fn copy_button(
        &self,
        id: String,
        label: String,
        text: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = match &self.copied {
            Some(copied) if *copied == text => tr("Copied"),
            _ => label,
        };
        button(id, label, false)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                this.copied = Some(text.clone());
                cx.notify();
            }))
            .into_any_element()
    }

    /// The archives of the place, whose registers are read page by page: most receive nothing, and the commune is copied for them.
    fn render_registers(
        &self,
        store: &Store,
        query: &Query,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let subject = self.subject()?;
        let registers = store.registers_of(subject.registers.filter(|_| store.registers)?);
        let place = subject.query.place.clone();
        let (from, to) = (query.field(Field::From), query.field(Field::To));
        let heading = match (from.as_ref(), to.as_ref()) {
            ("", "") => tr("For %(place)s"),
            (from, to) if from == to || from.is_empty() || to.is_empty() => {
                tr("For %(place)s, in %(year)s")
                    .replace("%(year)s", if from.is_empty() { to } else { from })
            }
            (from, to) => tr("For %(place)s, from %(from)s to %(to)s")
                .replace("%(from)s", from)
                .replace("%(to)s", to),
        }
        .replace("%(place)s", &place);
        let Link { url, sent } = registers.link(query);
        let filled = !sent.is_empty();
        let text = if filled {
            receives(
                &Link {
                    url: url.clone(),
                    sent,
                },
                query,
            )
        } else {
            tr("The page of the registers. Nothing is sent: choose %s there.").replace("%s", &place)
        };
        let archives = registers.archives.clone();
        let mut buttons = Vec::new();
        if !filled {
            buttons.push(self.copy_button(
                "web-search-copy".to_owned(),
                tr("Copy the commune"),
                place,
                cx,
            ));
        }
        buttons.push(
            button(
                "web-search-open-registers",
                format!("{} ↗", tr("Open")),
                true,
            )
            .on_click(cx.listener(move |this, _, _, cx| this.open(&url, &archives, cx)))
            .into_any_element(),
        );
        let line = Self::line(
            "web-search-registers".to_owned(),
            registers.archives.clone(),
            store
                .opened(&self.person, &registers.archives)
                .and_then(opened_on),
            vec![text],
            buttons,
        );
        Some(
            div()
                .flex()
                .flex_col()
                .child(section(heading))
                .child(line)
                .into_any_element(),
        )
    }

    /// The sites searched by name.
    fn render_sites(&self, store: &Store, query: &Query, cx: &mut Context<Self>) -> AnyElement {
        let usable: Vec<(usize, &Site, Link)> = store
            .sites
            .iter()
            .enumerate()
            .filter(|(_, site)| site.enabled)
            .filter_map(|(i, site)| Some((i, site, site.link(query)?)))
            .collect();
        let mut lines = Vec::new();
        for (i, site, link) in &usable {
            let mut texts = vec![receives(link, query)];
            if !site.comment.is_empty() {
                texts.push(if site.mine {
                    site.comment.clone()
                } else {
                    tr(&site.comment)
                });
            }
            let (url, name) = (link.url.clone(), site.name.clone());
            let shown = site_name(site);
            let mut buttons = Vec::new();
            if link.sent.is_empty() && !query.full_name().is_empty() {
                buttons.push(self.copy_button(
                    format!("web-search-copy{i}"),
                    tr("Copy the name"),
                    query.full_name(),
                    cx,
                ));
            }
            buttons.push(
                button(
                    format!("web-search-open{i}"),
                    format!("{} ↗", tr("Open")),
                    false,
                )
                .aria_label(format!("{} {shown}", tr("Open")))
                .on_click(cx.listener(move |this, _, _, cx| this.open(&url, &name, cx)))
                .into_any_element(),
            );
            lines.push(Self::line(
                format!("web-search-site{i}"),
                shown.clone(),
                store.opened(&self.person, &site.name).and_then(opened_on),
                texts,
                buttons,
            ));
        }
        // The page of a person is not left out without a word.
        let unidentified = store.sites.iter().filter(|site| {
            site.enabled
                && query.field(Field::FamilySearch).is_empty()
                && site.takes() == [Field::FamilySearch]
        });
        let missing = unidentified.map(|site| {
            div()
                .debug_selector(|| "web-search-missing".to_owned())
                .py_1()
                .child(hint(
                    tr("%s: to open it, give the person the attribute _FSFTID, their FamilySearch identifier.")
                        .replace("%s", &site_name(site)),
                ))
        });
        let none = usable.is_empty();
        div()
            .flex()
            .flex_col()
            .child(section(tr("By name")))
            .when(none, |d| {
                d.child(hint(tr(
                    "No site can be searched with what the fields have. Give at least a surname.",
                )))
            })
            .children(lines)
            .children(missing)
            .child(
                div().mt_2().flex().justify_end().child(
                    link("web-search-choose", tr("Choose the sites…"))
                        .debug_selector(|| "web-search-choose".to_owned())
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(WebSearchEvent::ChooseSites))),
                ),
            )
            .into_any_element()
    }
}

/// The title of a part of the panel.
fn section(text: String) -> impl IntoElement {
    div()
        .pt_3()
        .border_t_1()
        .border_color(rgb(theme::LINE))
        .font_family(fonts::TITLE)
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::ACCENT))
        .child(text)
}

/// A failure, in the colour of the errors.
pub(crate) fn failure(id: &'static str, text: String) -> impl IntoElement {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Alert)
        .aria_label(text.clone())
        .text_size(px(13.))
        .text_color(rgb(theme::DANGER))
        .child(text)
}

impl Render for WebSearch {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.query(cx);
        let mut body = div()
            .id("web-search-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(28.))
            .pb(px(24.))
            .flex()
            .flex_col()
            .gap_3p5()
            .child(self.render_scopes(cx))
            .children(self.render_reminder())
            .child(self.render_fields());
        match &self.store {
            Ok(store) => {
                body = body
                    .children(self.render_registers(store, &query, cx))
                    .child(self.render_sites(store, &query, cx));
            }
            Err(error) => {
                body = body.child(failure(
                    "web-search-error",
                    tr("The list of sites cannot be read: %s").replace("%s", &error.to_string()),
                ));
            }
        }
        body = body.children(self.error.as_ref().map(|error| {
            failure(
                "web-search-error",
                tr("The day of this search could not be kept: %s")
                    .replace("%s", &error.to_string()),
            )
        }));
        div()
            .id("web-search-scrim")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(0x16201f52))
            .child(
                div()
                    .id("web-search")
                    .debug_selector(|| "web-search".to_owned())
                    .role(Role::Dialog)
                    .aria_label(self.title())
                    .occlude()
                    .w(gpui::relative(0.92))
                    .max_w(px(700.))
                    .max_h(gpui::relative(0.92))
                    .flex()
                    .flex_col()
                    .rounded(px(16.))
                    .bg(rgb(theme::PANEL))
                    .shadow_lg()
                    .overflow_hidden()
                    .font_family(fonts::TEXT)
                    .text_color(rgb(theme::INK))
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_start()
                            .gap_4()
                            .px(px(28.))
                            .pt(px(24.))
                            .pb_3p5()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .font_family(fonts::TITLE)
                                            .text_size(px(22.))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(self.title()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.))
                                            .text_color(rgb(theme::MUTED))
                                            .child(self.who.clone()),
                                    ),
                            )
                            .child(button("web-search-close", tr("Close"), false).on_click(
                                cx.listener(|_, _, _, cx| cx.emit(WebSearchEvent::Close)),
                            )),
                    )
                    .child(body),
            )
    }
}
