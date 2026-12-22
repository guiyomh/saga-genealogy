//! The editors' frame and the event editor of the D7 mockup.
//!
//! An editor is a view over a copy of the object; it does not touch the database. Its buttons emit an [`EditorEvent`], and the workspace, which owns the tree, saves through `crate::edit` and shows the refusal in the editor ([`EditorEvent`], `set_error`). An editor closed without Cancel stays in the workspace as a draft, in memory only, and comes back when the same object is edited again (`port/plans/etape-7.md`).
//!
//! The event editor stands for Gramps' `EditEventRef` (gramps/gui/editors/editeventref.py): the event and the reference that ties it to a person or a family, with its role, and, as in the mockup, one citation of a source.

use gpui::{
    Context, Entity, EventEmitter, FontWeight, KeyDownEvent, Role, SharedString, Stateful, Window,
    div, prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputEvent, InputState};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::grampstype::GrampsType;
use saga_model::placebase::PlaceBase;
use saga_model::primaryobj::BasicPrimaryObject;

use crate::datefield::{self, QUALIFIERS};
use crate::i18n::{gramps, tr};
use crate::theme;

/// What an editor asks of the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorEvent {
    /// Save; with `another`, open a new editor of the same kind after.
    Save { another: bool },
    /// Close and forget the changes.
    Cancel,
    /// Close and keep the changes as a draft.
    Dismiss,
}

// ---- The frame --------------------------------------------------------

/// A chip of a row of choices.
pub fn chip(id: impl Into<SharedString>, label: String, on: bool) -> Stateful<gpui::Div> {
    div()
        .id(gpui::ElementId::Name(id.into()))
        .role(Role::RadioButton)
        .aria_label(label.clone())
        .px_3()
        .py_1()
        .rounded_full()
        .border_1()
        .text_size(px(13.))
        .cursor_pointer()
        .when(on, |d| {
            d.bg(rgb(theme::ACCENT_TINT))
                .border_color(rgb(theme::ACCENT))
                .text_color(rgb(theme::ACCENT))
                .font_weight(FontWeight::SEMIBOLD)
        })
        .when(!on, |d| {
            d.border_color(rgb(theme::LINE))
                .text_color(rgb(theme::INK))
                .hover(|d| d.bg(rgb(theme::HOVER)))
        })
        .child(label)
}

/// A field's label.
pub fn label(text: String) -> impl IntoElement {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::MUTED))
        .child(text.to_uppercase())
}

/// A button of the footer or a list.
pub fn button(id: &'static str, text: String, primary: bool) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(|| id.to_owned())
        .role(Role::Button)
        .aria_label(text.clone())
        .px_4()
        .py_2()
        .rounded_md()
        .text_sm()
        .cursor_pointer()
        .when(primary, |d| {
            d.bg(rgb(theme::ACCENT)).text_color(rgb(theme::PANEL))
        })
        .when(!primary, |d| {
            d.border_1()
                .border_color(rgb(theme::LINE))
                .text_color(rgb(theme::INK))
                .hover(|d| d.bg(rgb(theme::HOVER)))
        })
        .child(text)
}

/// A small link-like button.
pub fn link(id: impl Into<SharedString>, text: String) -> Stateful<gpui::Div> {
    div()
        .id(gpui::ElementId::Name(id.into()))
        .role(Role::Button)
        .aria_label(text.clone())
        .text_size(px(13.))
        .text_color(rgb(theme::ACCENT))
        .cursor_pointer()
        .hover(|d| d.underline())
        .child(text)
}

/// The refusal of the last save, as Gramps' `ErrorDialog`, at the top of the editor.
pub fn error_banner(error: &Option<(String, String)>) -> Option<impl IntoElement> {
    error.as_ref().map(|(title, text)| {
        div()
            .id("editor-error")
            .role(Role::Alert)
            .aria_label(format!("{title}. {text}"))
            .p_3()
            .rounded_md()
            .bg(rgb(0xfbeaea))
            .text_color(rgb(0x8a1f1f))
            .text_sm()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title.clone()))
            .child(text.clone())
    })
}

/// The dialog around an editor: title line, body, footer with Cancel, Save and add another (when given) and Save. Escape keeps the draft and closes; ⌘↵ (Ctrl+Enter) saves.
pub fn frame<T: EventEmitter<EditorEvent>>(
    title: String,
    header_extra: gpui::AnyElement,
    body: gpui::AnyElement,
    another: bool,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let footer = div()
        .flex()
        .items_center()
        .gap_2()
        .px_6()
        .py_3()
        .border_t_1()
        .border_color(rgb(theme::LINE))
        .child(
            div()
                .flex_1()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(format!("{} · ⌘↵", tr("Draft kept in memory"))),
        )
        .child(
            button("editor-cancel", tr("Cancel"), false)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Cancel))),
        )
        .when(another, |d| {
            d.child(
                button("editor-save-another", tr("Save and add another"), false).on_click(
                    cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Save { another: true })),
                ),
            )
        })
        .child(
            button("editor-save", tr("Save"), true)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Save { another: false }))),
        );
    div()
        .id("editor-scrim")
        .absolute()
        .inset_0()
        // The editor is modal: a click on it, or beside it, must not reach the view under it.
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::rgba(0x1d252166))
        .child(
            div()
                .id("editor")
                .role(Role::Dialog)
                .aria_label(title.clone())
                .w(px(920.))
                .max_h(px(760.))
                .flex()
                .flex_col()
                .rounded(px(14.))
                .bg(rgb(theme::PANEL))
                .shadow_lg()
                .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                    let keys = &event.keystroke;
                    if keys.key == "escape" {
                        cx.emit(EditorEvent::Dismiss);
                    } else if keys.key == "enter"
                        && (keys.modifiers.platform || keys.modifiers.control)
                    {
                        cx.emit(EditorEvent::Save { another: false });
                    }
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_6()
                        .py_4()
                        .border_b_1()
                        .border_color(rgb(theme::LINE))
                        .child(
                            div()
                                .flex_1()
                                .font_family(crate::fonts::TITLE)
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::INK))
                                .child(title),
                        )
                        .child(header_extra),
                )
                .child(
                    div()
                        .id("editor-body")
                        .flex_1()
                        .overflow_y_scroll()
                        .px_6()
                        .py_4()
                        .child(body),
                )
                .child(footer),
        )
}

/// A text field, notifying its editor of each change.
pub fn text_input<T: 'static>(
    window: &mut Window,
    cx: &mut Context<T>,
    value: &str,
    placeholder: String,
) -> Entity<InputState> {
    let state = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(value.to_owned())
    });
    cx.subscribe(&state, |_, _, event: &InputEvent, cx| {
        if let InputEvent::Change = event {
            cx.notify();
        }
    })
    .detach();
    state
}

/// The text of a field.
pub fn value(state: &Entity<InputState>, cx: &gpui::App) -> String {
    state.read(cx).value().to_string()
}

/// The entries of `items` whose label contains `query` (case ignored), at most `max`.
pub fn matches<'a>(
    items: &'a [(Handle, String)],
    query: &str,
    max: usize,
) -> Vec<&'a (Handle, String)> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    items
        .iter()
        .filter(|(_, label)| label.to_lowercase().contains(&query))
        .take(max)
        .collect()
}

// ---- The event editor -------------------------------------------------

pub use crate::edit::EventTarget;

/// The types offered as chips, as in the D7 mockup; others go through "Other type…".
pub fn type_choices(target: &EventTarget) -> Vec<i32> {
    match target {
        EventTarget::Person(_) => vec![
            EventType::BIRTH,
            EventType::BAPTISM,
            EventType::DEATH,
            EventType::BURIAL,
            EventType::OCCUPATION,
            EventType::CENSUS,
            EventType::RESIDENCE,
            EventType::DEGREE,
        ],
        EventTarget::Family(_) => vec![
            EventType::MARRIAGE,
            EventType::ENGAGEMENT,
            EventType::MARR_BANNS,
            EventType::MARR_CONTR,
            EventType::DIVORCE,
            EventType::RESIDENCE,
            EventType::CENSUS,
        ],
    }
}

/// The roles offered as chips.
pub fn role_choices(target: &EventTarget) -> Vec<i32> {
    match target {
        EventTarget::Person(_) => vec![
            EventRoleType::PRIMARY,
            EventRoleType::WITNESS,
            EventRoleType::INFORMANT,
            EventRoleType::CLERGY,
            EventRoleType::CELEBRANT,
            EventRoleType::AIDE,
        ],
        EventTarget::Family(_) => vec![EventRoleType::FAMILY],
    }
}

/// The citation confidence levels (`conf_strings` of gramps/gen/utils/string.py).
pub fn confidence_labels() -> [String; 5] {
    [
        gramps("Very Low"),
        gramps("Low"),
        gramps("Normal"),
        gramps("High"),
        gramps("Very High"),
    ]
}

/// What the event editor asks besides saving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventRequest {
    /// A new place, in the place editor.
    NewPlace,
    /// A new source, in the source editor.
    NewSource,
    /// One of the event's citations, in the citation editor.
    Citation(Handle),
    /// Delete the event, after Gramps' questions.
    Delete(Handle),
}

/// The D7 editor.
pub struct EventEditor {
    pub target: EventTarget,
    /// The event as it was opened: a new one has no handle.
    base: Event,
    pub role: EventRoleType,
    pub event_type: EventType,
    /// "Other type…" is chosen: the type is the text of `custom_type`.
    custom: bool,
    custom_type: Entity<InputState>,
    pub date: Entity<InputState>,
    place_query: Entity<InputState>,
    places: Vec<(Handle, String)>,
    pub place: Option<(Handle, String)>,
    description: Entity<InputState>,
    gramps_id: Entity<InputState>,
    source_query: Entity<InputState>,
    sources: Vec<(Handle, String)>,
    pub source: Option<(Handle, String)>,
    page: Entity<InputState>,
    pub confidence: i64,
    /// The event's citations: handle and "Source, page".
    citations: Vec<(Handle, String)>,
    title: String,
    error: Option<(String, String)>,
}

impl EventEmitter<EditorEvent> for EventEditor {}
impl EventEmitter<EventRequest> for EventEditor {}

impl EventEditor {
    /// An editor of `event` (a new `Event::default()` or one of the tree) for `target`, with the role of its reference. `places` and `sources` are the tree's, with their titles.
    pub fn new(
        db: &DbGeneric,
        target: EventTarget,
        event: Event,
        role: EventRoleType,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let places: Vec<(Handle, String)> = db
            .iter_places()
            .filter_map(Result::ok)
            .filter_map(|p| {
                let title = saga_calc::display_place::displayer()
                    .display(db, Some(&p), None, 0)
                    .unwrap_or_default();
                Some((p.handle.clone()?, title))
            })
            .collect();
        let sources: Vec<(Handle, String)> = db
            .iter_sources()
            .filter_map(Result::ok)
            .filter_map(|s| Some((s.handle.clone()?, s.get_title().clone())))
            .collect();
        let place = places
            .iter()
            .find(|(h, _)| h == event.get_place_handle())
            .cloned();
        let event_type = event.get_type().clone();
        let custom = event.handle.is_some() && !type_choices(&target).contains(&event_type.value());
        let date_text = if event.get_date_object().is_empty() {
            String::new()
        } else {
            saga_date::datehandler::display(event.get_date_object())
        };
        let custom_type = text_input(
            window,
            cx,
            &if custom {
                event_type.to_string()
            } else {
                String::new()
            },
            tr("Other type…"),
        );
        let date = text_input(
            window,
            cx,
            &date_text,
            tr("For example: 3 March 1850, about 1850, between 1850 and 1855"),
        );
        let place_query = text_input(window, cx, "", tr("Search a place"));
        let description = text_input(window, cx, event.get_description(), gramps("Description"));
        let gramps_id = text_input(
            window,
            cx,
            event
                .get_gramps_id()
                .map(String::as_str)
                .unwrap_or_default(),
            gramps("ID"),
        );
        let source_query = text_input(window, cx, "", tr("Search a source"));
        let page = text_input(window, cx, "", gramps("Volume/Page"));
        let citations = citation_lines(db, event.get_citation_list());
        EventEditor {
            citations,
            target,
            base: event,
            role,
            event_type,
            custom,
            custom_type,
            date,
            place_query,
            places,
            place,
            description,
            gramps_id,
            source_query,
            sources,
            source: None,
            page,
            confidence: Citation::CONF_NORMAL,
            title,
            error: None,
        }
    }

    /// The refusal of the last save.
    pub fn set_error(&mut self, title: String, text: String, cx: &mut Context<Self>) {
        self.error = Some((title, text));
        cx.notify();
    }

    /// The refusal of the last save.
    pub fn error(&self) -> Option<&(String, String)> {
        self.error.as_ref()
    }

    /// Write the Gramps ID.
    pub fn set_gramps_id(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.gramps_id
            .update(cx, |state, cx| state.set_value(id.to_owned(), window, cx));
        cx.notify();
    }

    /// Whether the editor holds an event of the tree.
    pub fn is_new(&self) -> bool {
        self.base.handle.is_none()
    }

    /// Choose the type.
    pub fn set_type(&mut self, value: i32, cx: &mut Context<Self>) {
        self.custom = false;
        self.event_type = EventType::from_value(value);
        cx.notify();
    }

    /// Write the date's text, as typing it would.
    pub fn set_date_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.date
            .update(cx, |state, cx| state.set_value(text.to_owned(), window, cx));
        cx.notify();
    }

    /// Choose a place of the tree.
    pub fn set_place(&mut self, place: Option<(Handle, String)>, cx: &mut Context<Self>) {
        self.place = place;
        cx.notify();
    }

    /// A place made in the place editor: offered and chosen.
    pub fn add_place(&mut self, place: (Handle, String), cx: &mut Context<Self>) {
        if !self.places.contains(&place) {
            self.places.push(place.clone());
        }
        self.set_place(Some(place), cx);
    }

    /// A source made in the source editor: offered and chosen.
    pub fn add_source(&mut self, source: (Handle, String), cx: &mut Context<Self>) {
        if !self.sources.contains(&source) {
            self.sources.push(source.clone());
        }
        self.set_source(Some(source), cx);
    }

    /// Reload the citations' lines, after the citation editor saved one.
    pub fn refresh_citations(&mut self, db: &DbGeneric, cx: &mut Context<Self>) {
        self.citations = citation_lines(db, self.base.get_citation_list());
        cx.notify();
    }

    /// Choose the source of the citation.
    pub fn set_source(&mut self, source: Option<(Handle, String)>, cx: &mut Context<Self>) {
        self.source = source;
        cx.notify();
    }

    /// The event as the editor shows it.
    pub fn event(&self, cx: &gpui::App) -> Event {
        let mut event = self.base.clone();
        if self.custom {
            event.set_type(EventType::from_string(&value(&self.custom_type, cx)));
        } else {
            event.set_type(self.event_type.clone());
        }
        let mut date = saga_date::date::Date::default();
        let text = value(&self.date, cx);
        if !text.trim().is_empty() {
            saga_date::datehandler::set_date(&mut date, &text);
        }
        event.set_date_object(date);
        event.set_place_handle(
            self.place
                .as_ref()
                .map(|(h, _)| h.clone())
                .unwrap_or_default(),
        );
        event.set_description(value(&self.description, cx));
        let gid = value(&self.gramps_id, cx);
        event.set_gramps_id((!gid.trim().is_empty()).then(|| gid.trim().to_owned()));
        event
    }

    /// The new citation of the chosen source, if any, with a handle of its own so that the event can cite it in the same transaction.
    pub fn citation(&self, cx: &gpui::App) -> Option<Citation> {
        let (source, _) = self.source.as_ref()?;
        let mut citation = Citation::new();
        citation.handle = Some(saga_db::id::create_id());
        citation.set_reference_handle(Some(source.clone()));
        citation.set_page(value(&self.page, cx));
        citation.set_confidence_level(self.confidence);
        Some(citation)
    }

    /// The event with the new citation, if any, cited.
    pub fn event_and_citation(&self, cx: &gpui::App) -> (Event, Option<Citation>) {
        let mut event = self.event(cx);
        let citation = self.citation(cx);
        if let Some(handle) = citation.as_ref().and_then(|c| c.handle.clone()) {
            event.add_citation(handle);
        }
        (event, citation)
    }

    fn render_left(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut types = div().flex().flex_wrap().gap_2();
        for value in type_choices(&self.target) {
            let on = !self.custom && self.event_type.value() == value;
            types = types.child(
                chip(
                    format!("type-{value}"),
                    EventType::from_value(value).to_string(),
                    on,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.set_type(value, cx))),
            );
        }
        types = types.child(chip("type-other", tr("Other type…"), self.custom).on_click(
            cx.listener(|this, _, _, cx| {
                this.custom = true;
                cx.notify();
            }),
        ));
        let date_text = value(&self.date, cx);
        let mut qualifiers = div().flex().flex_wrap().gap_1();
        for (i, qualifier) in QUALIFIERS.into_iter().enumerate() {
            let on = datefield::is_on(&date_text, qualifier);
            qualifiers = qualifiers.child(
                chip(
                    format!("qualifier-{i}"),
                    datefield::qualifier_label(qualifier),
                    on,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    let text = datefield::apply(&value(&this.date, cx), qualifier);
                    this.set_date_text(&text, window, cx);
                })),
            );
        }
        let understood = datefield::understood(&date_text);
        let place_query = value(&self.place_query, cx);
        let mut place_list = div().flex().flex_col();
        for (i, (handle, title)) in matches(&self.places, &place_query, 6)
            .into_iter()
            .enumerate()
        {
            let choice = (handle.clone(), title.clone());
            place_list = place_list.child(
                div()
                    .id(("place-match", i))
                    .role(Role::ListBoxOption)
                    .aria_label(title.clone())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_place(Some(choice.clone()), cx);
                        this.place_query
                            .update(cx, |s, cx| s.set_value(String::new(), window, cx));
                    }))
                    .child(title.clone()),
            );
        }
        let mut roles = div().flex().flex_wrap().gap_2();
        for value in role_choices(&self.target) {
            let on = self.role.value() == value;
            roles = roles.child(
                chip(
                    format!("role-{value}"),
                    EventRoleType::from_value(value).to_string(),
                    on,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.role = EventRoleType::from_value(value);
                    cx.notify();
                })),
            );
        }
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_3()
            .child(label(gramps("Type")))
            .child(types)
            .when(self.custom, |d| d.child(Input::new(&self.custom_type)))
            .child(label(gramps("Date")))
            .child(Input::new(&self.date))
            .child(qualifiers)
            .when_some(understood, |d, line| {
                d.child(
                    div()
                        .id("date-understood")
                        .role(Role::Status)
                        .aria_label(line.clone())
                        .text_size(px(13.))
                        .text_color(rgb(theme::ACCENT))
                        .child(line),
                )
            })
            .child(label(gramps("Place")))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(if self.place.is_some() {
                        theme::INK
                    } else {
                        theme::MUTED
                    }))
                    .child(
                        self.place
                            .as_ref()
                            .map_or_else(|| tr("No place"), |(_, title)| title.clone()),
                    ),
            )
            .child(Input::new(&self.place_query))
            .child(place_list)
            .child(
                link("event-new-place", tr("New place…"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(EventRequest::NewPlace))),
            )
            .child(label(gramps("Description")))
            .child(Input::new(&self.description))
            .child(label(gramps("Role")))
            .child(roles)
    }

    fn render_right(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let source_query = value(&self.source_query, cx);
        let mut source_list = div().flex().flex_col();
        for (i, (handle, title)) in matches(&self.sources, &source_query, 6)
            .into_iter()
            .enumerate()
        {
            let choice = (handle.clone(), title.clone());
            source_list = source_list.child(
                div()
                    .id(("source-match", i))
                    .role(Role::ListBoxOption)
                    .aria_label(title.clone())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_source(Some(choice.clone()), cx);
                        this.source_query
                            .update(cx, |s, cx| s.set_value(String::new(), window, cx));
                    }))
                    .child(title.clone()),
            );
        }
        let mut confidence = div().flex().flex_wrap().gap_1();
        for (level, text) in confidence_labels().into_iter().enumerate() {
            let level = level as i64;
            confidence = confidence.child(
                chip(
                    format!("confidence-{level}"),
                    text,
                    self.confidence == level,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.confidence = level;
                    cx.notify();
                })),
            );
        }
        let mut cited = div().flex().flex_col().gap_1();
        for (i, (handle, line)) in self.citations.iter().enumerate() {
            let handle = handle.clone();
            cited = cited.child(link(format!("event-citation-{i}"), line.clone()).on_click(
                cx.listener(move |_, _, _, cx| cx.emit(EventRequest::Citation(handle.clone()))),
            ));
        }
        div()
            .w(px(330.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded(px(12.))
            .bg(rgb(theme::BG))
            .when(!self.citations.is_empty(), |d| {
                d.child(label(tr("Source Citations"))).child(cited)
            })
            .child(label(gramps("Source")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .text_color(rgb(if self.source.is_some() {
                                theme::INK
                            } else {
                                theme::MUTED
                            }))
                            .child(
                                self.source
                                    .as_ref()
                                    .map_or_else(|| tr("No source"), |(_, title)| title.clone()),
                            ),
                    )
                    .when(self.source.is_some(), |d| {
                        d.child(
                            link("source-clear", tr("Remove"))
                                .on_click(cx.listener(|this, _, _, cx| this.set_source(None, cx))),
                        )
                    }),
            )
            .child(Input::new(&self.source_query))
            .child(source_list)
            .child(
                link("event-new-source", tr("New source…"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(EventRequest::NewSource))),
            )
            .when(self.source.is_some(), |d| {
                d.child(label(gramps("Volume/Page")))
                    .child(Input::new(&self.page))
                    .child(label(gramps("Confidence")))
                    .child(confidence)
            })
    }
}

/// The lines of citations: "Source title, page".
pub fn citation_lines(db: &DbGeneric, handles: &[Handle]) -> Vec<(Handle, String)> {
    handles
        .iter()
        .filter_map(|h| {
            let citation = db.get_citation_from_handle(h).ok()?;
            let source = citation
                .get_reference_handle()
                .and_then(|s| db.get_source_from_handle(s).ok())
                .map(|s| s.get_title().clone())
                .unwrap_or_default();
            let page = citation.get_page();
            let line = if page.is_empty() {
                source
            } else {
                format!("{source}, {page}")
            };
            Some((h.clone(), line))
        })
        .collect()
}

impl Render for EventEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .text_color(rgb(theme::MUTED))
            .when(self.is_new(), |d| d.child(tr("New event")))
            .when_some(self.base.handle.clone(), |d, handle| {
                d.child(link("event-delete", tr("Delete…")).on_click(
                    cx.listener(move |_, _, _, cx| cx.emit(EventRequest::Delete(handle.clone()))),
                ))
            })
            .child(div().w(px(110.)).child(Input::new(&self.gramps_id)))
            .into_any_element();
        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            .children(error_banner(&self.error))
            .child(
                div()
                    .flex()
                    .gap_6()
                    .items_start()
                    .child(self.render_left(cx))
                    .child(self.render_right(cx)),
            )
            .into_any_element();
        frame(self.title.clone(), header, body, self.is_new(), cx)
    }
}
