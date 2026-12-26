//! The editors' frame and the event editor of the D7 mockup.
//!
//! An editor is a view over a copy of the object; it does not touch the database. Its buttons emit an [`EditorEvent`], and the workspace, which owns the tree, saves through `saga_usecases::edit` and shows the refusal in the editor ([`EditorEvent`], `set_error`). An editor closed without Cancel stays in the workspace as a draft, in memory only, and comes back when the same object is edited again (`port/plans/etape-7.md`).
//!
//! The event editor stands for Gramps' `EditEventRef` (gramps/gui/editors/editeventref.py): the event and the reference that ties it to a person or a family, with its role, and, as in the mockup, one citation of a source.

use gpui::{
    Context, Entity, EventEmitter, FontWeight, KeyDownEvent, Role, SharedString, Stateful, Window,
    div, prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputEvent, InputState};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::placebase::PlaceBase;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::sagatype::SagaType;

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
pub fn button(id: impl Into<SharedString>, text: String, primary: bool) -> Stateful<gpui::Div> {
    let id: SharedString = id.into();
    div()
        .id(id.clone())
        .debug_selector(move || id.to_string())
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
    let body = div()
        .id("editor-body")
        .flex_1()
        .overflow_y_scroll()
        .px_6()
        .py_4()
        .child(body)
        .into_any_element();
    let footer = footer(another, cx);
    dialog_frame(title, header_extra, body, Some(footer), false, cx)
}

/// The frame of an editor that takes most of the window, whose `body` fills the height between the header and the footer and scrolls by itself: the media editor, with its image. Without `actions`, the body has its own.
pub fn wide_frame<T: EventEmitter<EditorEvent>>(
    title: String,
    header_extra: gpui::AnyElement,
    body: gpui::AnyElement,
    actions: bool,
    cx: &mut Context<T>,
) -> impl IntoElement {
    let body = div().flex_1().min_h_0().child(body).into_any_element();
    let footer = actions.then(|| footer(false, cx));
    dialog_frame(title, header_extra, body, footer, true, cx)
}

/// Save, Cancel and, with `another`, "Save and add another".
fn footer<T: EventEmitter<EditorEvent>>(another: bool, cx: &mut Context<T>) -> gpui::AnyElement {
    div()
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
        )
        .into_any_element()
}

fn dialog_frame<T: EventEmitter<EditorEvent>>(
    title: String,
    header_extra: gpui::AnyElement,
    body: gpui::AnyElement,
    footer: Option<gpui::AnyElement>,
    wide: bool,
    cx: &mut Context<T>,
) -> impl IntoElement {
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
                .debug_selector(|| "editor".to_owned())
                .role(Role::Dialog)
                .aria_label(title.clone())
                // The editor follows the window: wider and taller as the window grows, within bounds.
                .min_w(px(720.))
                .map(|d| {
                    if wide {
                        d.w(gpui::relative(0.96))
                            .h(gpui::relative(0.95))
                            .overflow_hidden()
                    } else {
                        d.w(gpui::relative(0.9))
                            .max_w(px(1240.))
                            .max_h(gpui::relative(0.92))
                    }
                })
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
                .child(body)
                .children(footer),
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

/// The entries of `items` whose label holds every word of `query`, in any order, accents and case aside (`crate::search::fold`), at most `max`.
pub fn matches<'a>(
    items: &'a [(Handle, String)],
    query: &str,
    max: usize,
) -> Vec<&'a (Handle, String)> {
    let query = crate::search::fold(query.trim());
    if query.is_empty() {
        return Vec::new();
    }
    items
        .iter()
        .filter(|(_, label)| {
            let label = crate::search::fold(label);
            query.split_whitespace().all(|word| label.contains(word))
        })
        .take(max)
        .collect()
}

// ---- The event editor -------------------------------------------------

use saga_usecases::edit::EventTarget;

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
    pub date: Entity<crate::date_input::DateInput>,
    place_query: Entity<InputState>,
    places: Vec<(Handle, String)>,
    pub place: Option<(Handle, String)>,
    description: Entity<InputState>,
    saga_id: Entity<InputState>,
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
        let date = cx.new(|cx| {
            crate::date_input::DateInput::new(event.get_date_object(), "date", window, cx)
        });
        cx.observe(&date, |_, _, cx| cx.notify()).detach();
        let place_query = text_input(window, cx, "", tr("Search a place"));
        let description = text_input(window, cx, event.get_description(), gramps("Description"));
        let saga_id = text_input(
            window,
            cx,
            event.get_saga_id().map(String::as_str).unwrap_or_default(),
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
            saga_id,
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
    pub fn set_saga_id(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.saga_id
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
            .update(cx, |date, cx| date.set_text(text, window, cx));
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
        event.set_date_object(self.date.read(cx).date(cx));
        event.set_place_handle(
            self.place
                .as_ref()
                .map(|(h, _)| h.clone())
                .unwrap_or_default(),
        );
        event.set_description(value(&self.description, cx));
        let gid = value(&self.saga_id, cx);
        event.set_saga_id((!gid.trim().is_empty()).then(|| gid.trim().to_owned()));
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
            .child(self.date.clone())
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
            .child(label(tr("Role")))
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
            .child(div().w(px(110.)).child(Input::new(&self.saga_id)))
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

// ---- The parts of the editors D17 to D22 --------------------------------
//
// Gramps' editors keep their secondary data in the tabs of a notebook (the `EmbeddedList`s of gramps/gui/editors/displaytabs/); the D17 to D22 mockups make each tab a counted section of a right column, which opens to the list it holds. A [`RefList`] stands for a tab of references to primary objects (`CitationEmbedList`, `NoteTab`, `GalleryTab`, `EventEmbedList`), a [`FieldRows`] for a tab of secondary objects edited in place (`AttrEmbedList`, `AddrEmbedList`, `WebEmbedList`, `PlaceNameEmbedList`, `PlaceRefEmbedList`, `RepoEmbedList`, `LdsEmbedList`), and a back reference section for `BackRefList` (backreflist.py). The tags field is `MonitoredTagList` with `EditTagList` (gramps/gui/editors/edittaglist.py).

/// What an editor of D17 to D22 asks of the workspace for its sections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SectionRequest {
    /// Open an object of a section in its editor.
    Open(ObjKey, Handle),
    /// Make a new object for a section: a note of the given `NoteType`, or a citation.
    New(ObjKey, i32),
    /// Create a tag with this name and set it on the object (`EditTag._save`).
    NewTag(String),
}

/// The editors with sections: their reference lists and their tags.
pub trait Sections: EventEmitter<SectionRequest> + EventEmitter<EditorEvent> + 'static {
    /// The reference lists, in the order of the right column.
    fn ref_lists(&mut self) -> &mut Vec<RefList>;
    /// The tags field.
    fn tag_field(&mut self) -> &mut TagField;
}

/// The label of a primary object in a section or a back reference list: a person's name, a family's partners, "Type date" of an event, a place's title, a source's title, "Source, page" of a citation, a media's title, a note's first line, a repository's name.
pub fn object_label(db: &DbGeneric, class: &str, handle: &str) -> Option<String> {
    let date = |d: &saga_date::date::Date| {
        if d.is_empty() {
            String::new()
        } else {
            saga_date::datehandler::display(d)
        }
    };
    Some(match class {
        "Person" => {
            let p = db.get_person_from_handle(handle).ok()?;
            saga_calc::display_name::displayer()
                .display(&p)
                .unwrap_or_default()
        }
        "Family" => {
            let f = db.get_family_from_handle(handle).ok()?;
            saga_calc::utils_db::family_name(&f, db, None).unwrap_or_default()
        }
        "Event" => {
            let e = db.get_event_from_handle(handle).ok()?;
            format!("{} {}", e.get_type(), date(e.get_date_object()))
                .trim()
                .to_owned()
        }
        "Place" => {
            let p = db.get_place_from_handle(handle).ok()?;
            saga_calc::display_place::displayer()
                .display(db, Some(&p), None, 0)
                .unwrap_or_default()
        }
        "Source" => db.get_source_from_handle(handle).ok()?.get_title().clone(),
        "Citation" => citation_lines(db, &[handle.to_owned()]).pop()?.1,
        "Media" => {
            let m = db.get_media_from_handle(handle).ok()?;
            if m.get_description().is_empty() {
                m.get_path().clone()
            } else {
                m.get_description().clone()
            }
        }
        "Note" => first_line(&db.get_note_from_handle(handle).ok()?.get()),
        "Repository" => db
            .get_repository_from_handle(handle)
            .ok()?
            .get_name()
            .to_owned(),
        _ => return None,
    })
}

/// The first line of a text, cut at 80 characters.
pub fn first_line(text: &str) -> String {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let cut: String = line.trim().chars().take(80).collect();
    if cut.chars().count() < line.trim().chars().count() {
        format!("{cut}…")
    } else {
        cut
    }
}

/// The class name of a table.
pub fn class_of(key: ObjKey) -> &'static str {
    key.class_name()
}

/// The objects of a kind, labelled, for a picker.
pub fn object_choices(db: &DbGeneric, key: ObjKey) -> Vec<(Handle, String)> {
    let class = class_of(key);
    let handles: Vec<Handle> = match key {
        ObjKey::Citation => db
            .iter_citations()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        ObjKey::Note => db
            .iter_notes()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        ObjKey::Media => db
            .iter_media()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        ObjKey::Event => db
            .iter_events()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        ObjKey::Place => db
            .iter_places()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        ObjKey::Repository => db
            .iter_repositories()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        ObjKey::Source => db
            .iter_sources()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        _ => Vec::new(),
    };
    handles
        .into_iter()
        .filter_map(|h| {
            let label = object_label(db, class, &h)?;
            Some((h, label))
        })
        .collect()
}

/// `BackRefList`: the objects that refer to `handle`, as class, handle and label, in Gramps' class order.
pub fn back_references(db: &DbGeneric, handle: &str) -> Vec<(String, Handle, String)> {
    let mut found: Vec<(String, Handle, String)> = db
        .find_backlink_handles(handle, None)
        .into_iter()
        .map(|(class, h)| {
            let label = object_label(db, &class, &h).unwrap_or_default();
            (class, h, label)
        })
        .collect();
    const ORDER: [&str; 9] = [
        "Person",
        "Family",
        "Event",
        "Place",
        "Source",
        "Citation",
        "Media",
        "Repository",
        "Note",
    ];
    found.sort_by_key(|(class, _, _)| ORDER.iter().position(|c| c == class).unwrap_or(9));
    found
}

/// The class shown in a back reference line, as `BackRefModel` names it.
pub fn class_label(class: &str) -> String {
    gramps(class)
}

/// The "Private" toggle of the header (`PrivacyButton`).
pub fn private_chip(on: bool) -> Stateful<gpui::Div> {
    chip("editor-private", gramps("Private"), on).role(Role::CheckBox)
}

/// A search among the tree's objects, which offers the matches of its query.
pub struct Picker {
    pub choices: Vec<(Handle, String)>,
    pub query: Entity<InputState>,
}

impl Picker {
    pub fn new<T: 'static>(
        choices: Vec<(Handle, String)>,
        placeholder: String,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Self {
        Picker {
            choices,
            query: text_input(window, cx, "", placeholder),
        }
    }

    /// The query field and its matches, but those in `skip`; a click on a match calls `pick`.
    pub fn render<T: 'static>(
        &self,
        id: &str,
        skip: &[Handle],
        pick: impl Fn(&mut T, (Handle, String), &mut Window, &mut Context<T>) + Clone + 'static,
        cx: &mut Context<T>,
    ) -> gpui::Div {
        let found: Vec<(Handle, String)> = matches(&self.choices, &value(&self.query, cx), 12)
            .into_iter()
            .filter(|(h, _)| !skip.contains(h))
            .take(6)
            .cloned()
            .collect();
        let mut list = div().flex().flex_col();
        for (i, (handle, text)) in found.into_iter().enumerate() {
            let choice = (handle, text.clone());
            let query = self.query.clone();
            let pick = pick.clone();
            list = list.child(
                div()
                    .id(gpui::ElementId::Name(format!("{id}-match-{i}").into()))
                    .role(Role::ListBoxOption)
                    .aria_label(text.clone())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        query.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                        pick(this, choice.clone(), window, cx);
                        cx.notify();
                    }))
                    .child(text),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(Input::new(&self.query))
            .child(list)
    }
}

/// A section's tab of references to primary objects.
pub struct RefList {
    pub key: ObjKey,
    pub title: String,
    /// The `NoteType` of a new note of this list.
    pub note_type: i32,
    /// The references in order: handle and label.
    pub items: Vec<(Handle, String)>,
    pub picker: Picker,
    /// The section shows its list.
    pub open: bool,
}

impl RefList {
    /// The list of `handles`, labelled; the picker offers the tree's objects of the kind.
    pub fn new<T: 'static>(
        db: &DbGeneric,
        key: ObjKey,
        title: String,
        handles: &[Handle],
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Self {
        let class = class_of(key);
        let items = handles
            .iter()
            .map(|h| (h.clone(), object_label(db, class, h).unwrap_or_default()))
            .collect();
        RefList {
            key,
            title,
            note_type: 0,
            items,
            picker: Picker::new(object_choices(db, key), tr("Search"), window, cx),
            open: false,
        }
    }

    /// The handles in order.
    pub fn handles(&self) -> Vec<Handle> {
        self.items.iter().map(|(h, _)| h.clone()).collect()
    }

    /// Add a reference at the end, or give an existing one its new label.
    pub fn add(&mut self, handle: Handle, label: String) {
        match self.items.iter_mut().find(|(h, _)| *h == handle) {
            Some(item) => item.1 = label,
            None => {
                if !self.picker.choices.iter().any(|(h, _)| *h == handle) {
                    self.picker.choices.push((handle.clone(), label.clone()));
                }
                self.items.push((handle, label));
            }
        }
    }

    /// Remove the reference at `index`.
    pub fn remove(&mut self, index: usize) {
        if index < self.items.len() {
            self.items.remove(index);
        }
    }

    /// The first labels, for the closed section.
    pub fn summary(&self) -> String {
        summary(self.items.iter().map(|(_, l)| l.as_str()))
    }
}

/// The first three labels of a list, joined.
pub fn summary<'a>(labels: impl Iterator<Item = &'a str>) -> String {
    let labels: Vec<&str> = labels.filter(|l| !l.is_empty()).collect();
    let mut text = labels
        .iter()
        .take(3)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    if labels.len() > 3 {
        text.push('…');
    }
    text
}

/// A counted section of the right column: title, count, the first labels, and when open the list it holds.
#[allow(clippy::too_many_arguments)]
pub fn section_card<T: 'static>(
    id: &str,
    title: String,
    summary: String,
    count: usize,
    open: bool,
    toggle: impl Fn(&mut T) + 'static,
    body: Option<gpui::AnyElement>,
    cx: &mut Context<T>,
) -> gpui::AnyElement {
    div()
        .id(gpui::ElementId::Name(format!("section-{id}").into()))
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded(px(10.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::LINE))
        .child(
            div()
                .id(gpui::ElementId::Name(format!("section-{id}-header").into()))
                .debug_selector({
                    let id = id.to_owned();
                    move || format!("section-{id}")
                })
                .role(Role::Button)
                .aria_label(format!("{title} {count}"))
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    toggle(this);
                    cx.notify();
                }))
                .child(
                    div()
                        .flex_1()
                        // A long summary wraps in the card instead of running out of it.
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::INK))
                                .child(title),
                        )
                        .when(!summary.is_empty() && !open, |d| {
                            d.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(theme::MUTED))
                                    .child(summary),
                            )
                        }),
                )
                .child(
                    div()
                        .px_2()
                        .rounded_full()
                        .bg(rgb(if count > 0 {
                            theme::ACCENT_TINT
                        } else {
                            theme::BG
                        }))
                        .text_size(px(12.))
                        .text_color(rgb(if count > 0 {
                            theme::ACCENT
                        } else {
                            theme::MUTED
                        }))
                        .child(count.to_string()),
                )
                .child(
                    div()
                        .text_color(rgb(theme::ACCENT))
                        .child(if open { "−" } else { "+" }),
                ),
        )
        .when_some(body.filter(|_| open), |d, body| d.child(body))
        .into_any_element()
}

/// The section of the reference list at `index` of the editor's lists.
pub fn ref_section<T: Sections>(
    list: &RefList,
    index: usize,
    cx: &mut Context<T>,
) -> gpui::AnyElement {
    let key = list.key;
    let id = format!("refs-{index}");
    let mut rows = div().flex().flex_col().gap_1();
    for (i, (handle, text)) in list.items.iter().enumerate() {
        let open = handle.clone();
        rows =
            rows.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1().child(
                        link(format!("{id}-open-{i}"), text.clone()).on_click(cx.listener(
                            move |_, _, _, cx| cx.emit(SectionRequest::Open(key, open.clone())),
                        )),
                    ))
                    .child(
                        link(format!("{id}-remove-{i}"), tr("Remove")).on_click(cx.listener(
                            move |this: &mut T, _, _, cx| {
                                this.ref_lists()[index].remove(i);
                                cx.notify();
                            },
                        )),
                    ),
            );
    }
    let note_type = list.note_type;
    let body = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(rows)
        .child(list.picker.render(
            &id,
            &list.handles(),
            move |this: &mut T, (h, l), _, _| this.ref_lists()[index].add(h, l),
            cx,
        ))
        .when(matches!(key, ObjKey::Note | ObjKey::Citation), |d| {
            let text = match key {
                ObjKey::Note => tr("New note…"),
                _ => tr("New citation…"),
            };
            d.child(link(format!("{id}-new"), text).on_click(
                cx.listener(move |_, _, _, cx| cx.emit(SectionRequest::New(key, note_type))),
            ))
        })
        .into_any_element();
    section_card(
        &id,
        list.title.clone(),
        list.summary(),
        list.items.len(),
        list.open,
        move |this: &mut T| {
            let list = &mut this.ref_lists()[index];
            list.open = !list.open;
        },
        Some(body),
        cx,
    )
}

/// A read-only section: the objects that use this one (`BackRefList`).
pub fn backref_section<T: 'static>(
    id: &str,
    title: String,
    lines: &[(String, Handle, String)],
    open: bool,
    toggle: impl Fn(&mut T) + 'static,
    cx: &mut Context<T>,
) -> gpui::AnyElement {
    let mut rows = div().flex().flex_col().gap_1();
    for (class, _, text) in lines.iter().take(50) {
        rows = rows.child(
            div()
                .flex()
                .gap_2()
                .text_sm()
                .child(
                    div()
                        .w(px(80.))
                        .text_color(rgb(theme::MUTED))
                        .child(class_label(class)),
                )
                .child(div().flex_1().min_w_0().child(text.clone())),
        );
    }
    if lines.len() > 50 {
        rows = rows.child(
            div()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(tr("and %d more").replace("%d", &(lines.len() - 50).to_string())),
        );
    }
    section_card(
        id,
        title,
        summary(lines.iter().map(|(_, _, l)| l.as_str())),
        lines.len(),
        open,
        toggle,
        Some(rows.into_any_element()),
        cx,
    )
}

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

/// The tags of an object (`MonitoredTagList`): chosen among the tree's tags (`EditTagList`), or created (`EditTag`).
pub struct TagField {
    /// The tree's tags: handle and name, by name.
    pub all: Vec<(Handle, String)>,
    /// The object's tags, in order.
    pub chosen: Vec<Handle>,
    query: Entity<InputState>,
}

impl TagField {
    pub fn new<T: 'static>(
        db: &DbGeneric,
        chosen: &[Handle],
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Self {
        let mut all: Vec<(Handle, String)> = db
            .iter_tags()
            .filter_map(Result::ok)
            .filter_map(|t| Some((t.handle.clone()?, t.get_name().to_owned())))
            .collect();
        all.sort_by_key(|a| a.1.to_lowercase());
        TagField {
            all,
            chosen: chosen.to_vec(),
            query: text_input(window, cx, "", gramps("Tag")),
        }
    }

    /// Set a tag; a new one is added to the tree's.
    pub fn add(&mut self, handle: Handle, name: String) {
        if !self.all.iter().any(|(h, _)| *h == handle) {
            self.all.push((handle.clone(), name));
        }
        if !self.chosen.contains(&handle) {
            self.chosen.push(handle);
        }
    }

    /// Unset a tag.
    pub fn remove(&mut self, handle: &str) {
        self.chosen.retain(|h| h != handle);
    }

    /// The name of a tag.
    pub fn name(&self, handle: &str) -> String {
        self.all
            .iter()
            .find(|(h, _)| h == handle)
            .map(|(_, n)| n.clone())
            .unwrap_or_default()
    }

    /// The chosen tags as chips with a remove cross, the query, its matches, and "Create tag" when no tag has that name.
    pub fn render<T: Sections>(&self, cx: &mut Context<T>) -> gpui::AnyElement {
        let mut chips = div().flex().flex_wrap().gap_2();
        for (i, handle) in self.chosen.iter().enumerate() {
            let h = handle.clone();
            chips = chips.child(
                chip(format!("tag-{i}"), format!("{} ×", self.name(handle)), true)
                    .role(Role::Button)
                    .on_click(cx.listener(move |this: &mut T, _, _, cx| {
                        this.tag_field().remove(&h);
                        cx.notify();
                    })),
            );
        }
        let query = value(&self.query, cx);
        let mut list = div().flex().flex_col();
        for (i, (handle, name)) in matches(&self.all, &query, 12)
            .into_iter()
            .filter(|(h, _)| !self.chosen.contains(h))
            .take(6)
            .enumerate()
        {
            let choice = (handle.clone(), name.clone());
            let state = self.query.clone();
            list = list.child(
                div()
                    .id(("tag-match", i))
                    .role(Role::ListBoxOption)
                    .aria_label(name.clone())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this: &mut T, _, window, cx| {
                        state.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                        this.tag_field().add(choice.0.clone(), choice.1.clone());
                        cx.notify();
                    }))
                    .child(name.clone()),
            );
        }
        let name = query.trim().to_owned();
        let exists = self.all.iter().any(|(_, n)| n.eq_ignore_ascii_case(&name));
        let state = self.query.clone();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(label(gramps("Tags")))
            .child(chips)
            .child(Input::new(&self.query))
            .child(list)
            .when(!name.is_empty() && !exists, |d| {
                d.child(
                    link("tag-create", tr("Create the tag “%s”").replace("%s", &name)).on_click(
                        cx.listener(move |_, _, window, cx| {
                            state.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                            cx.emit(SectionRequest::NewTag(name.clone()));
                        }),
                    ),
                )
            })
            .into_any_element()
    }
}

/// The text of a date, empty for an empty date.
pub fn date_text(date: &saga_date::date::Date) -> String {
    if date.is_empty() {
        String::new()
    } else {
        saga_date::datehandler::display(date)
    }
}

/// The date a text gives, as the date fields parse it.
pub fn parse_date(text: &str) -> saga_date::date::Date {
    let mut date = saga_date::date::Date::default();
    if !text.trim().is_empty() {
        saga_date::datehandler::set_date(&mut date, text);
    }
    date
}

/// The two columns of the editors D17 to D22: the main fields on the left, the sections on the right.
pub fn two_columns(left: gpui::AnyElement, right: gpui::AnyElement) -> gpui::AnyElement {
    div()
        .flex()
        .gap_6()
        .items_start()
        // `min_w_0`: a wide left column (the family's children table) scrolls instead of pushing the right one out of the editor.
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(left),
        )
        .child(
            div()
                .w(px(330.))
                .flex_none()
                .flex()
                .flex_col()
                .gap_3()
                .p_3()
                .rounded(px(12.))
                .bg(rgb(theme::BG))
                .child(right),
        )
        .into_any_element()
}

/// The header of the editors D17 to D22: the Private toggle and the Gramps ID.
pub fn header<T: 'static>(
    private: bool,
    saga_id: &Entity<InputState>,
    toggle: impl Fn(&mut T) + 'static,
    cx: &mut Context<T>,
) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(
            private_chip(private).on_click(cx.listener(move |this, _, _, cx| {
                toggle(this);
                cx.notify();
            })),
        )
        .child(div().w(px(110.)).child(Input::new(saga_id)))
        .into_any_element()
}
