//! The editors' frame and the event editor of the D7 mockup.
//!
//! An editor is a view over a copy of the object; it does not touch the database. Its buttons emit an [`EditorEvent`], and the workspace, which owns the tree, saves through `saga_usecases::edit` and shows the refusal in the editor ([`EditorEvent`], `set_error`). An editor closed without Cancel stays in the workspace as a draft, in memory only, and comes back when the same object is edited again (`port/plans/etape-7.md`).
//!
//! The event editor stands for Gramps' `EditEventRef` (gramps/gui/editors/editeventref.py): the event and the reference that ties it to a person or a family, with its role, and, as in the mockup, one citation of a source.

use gpui::prelude::*;
use gpui::{App, Context, Entity, EventEmitter, Role, Window, div, px, rgb};
use gpui_component::input::{Input, InputState};
use saga_db::generic::DbGeneric;
use saga_model::SagaType;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::placebase::PlaceBase;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_usecases::edit::EventTarget;
use saga_usecases::person_form::{BAPTISM_TYPES, BIRTH_TYPES, BURIAL_TYPES, DEATH_TYPES};

use crate::i18n::{gramps, tr};
use crate::records::editor::choices::{matches, role_choices, type_choices};
use crate::records::editor::frame::{EditorEvent, frame};
use crate::records::event_block::{
    AddBlockImages, Choices, EventBlock, EventPage, OpenEvent, OpenNote, Presence,
};
use crate::records::event_sources::forget_media;
use crate::records::form_page::{blocks, parts};
use crate::records::note_rows::refresh_notes;
use crate::ui::form::{chip, error_banner, label, link, text_input, value};
use crate::ui::{date_input, theme};

// ---- The event editor -------------------------------------------------

/// What the event editor asks besides saving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventRequest {
    /// A new place, in the place editor.
    NewPlace,
    /// One of the event's citations, in the citation editor.
    Citation(Handle),
    /// Delete the event, or take it off the sheet of the person the window is of, after the question.
    Delete(Handle),
}

/// Whose event the editor opens: the person or the family, the role of their reference and the title of the window.
pub struct EventOwner {
    pub target: EventTarget,
    pub role: EventRoleType,
    pub title: String,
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
    pub date: Entity<date_input::DateInput>,
    place_query: Entity<InputState>,
    places: Vec<(Handle, String)>,
    pub place: Option<(Handle, String)>,
    description: Entity<InputState>,
    saga_id: Entity<InputState>,
    /// The sources, the images, the people present and the notes: the block of the pages that edit a person or a union (`crate::records::event_block`), so that an event is given the same things wherever it is edited. Its own date and place are not shown: the window has them.
    pub blocks: Vec<EventBlock>,
    choices: Choices,
    title: String,
    error: Option<(String, String)>,
}

impl EventEmitter<EditorEvent> for EventEditor {}
impl EventEmitter<EventRequest> for EventEditor {}
impl EventEmitter<OpenEvent> for EventEditor {}
impl EventEmitter<AddBlockImages> for EventEditor {}
impl EventEmitter<OpenNote> for EventEditor {}

impl EventPage for EventEditor {
    fn blocks(&self) -> &[EventBlock] {
        &self.blocks
    }
    fn blocks_mut(&mut self) -> &mut [EventBlock] {
        &mut self.blocks
    }
    fn choices(&self) -> &Choices {
        &self.choices
    }
    fn type_of(&self, _block: &EventBlock, cx: &App) -> EventType {
        if self.custom {
            EventType::from_string(&value(&self.custom_type, cx))
        } else {
            self.event_type.clone()
        }
    }
    fn has_event(&self, person: &Handle) -> bool {
        matches!(&self.target, EventTarget::Person(owner) if owner == person)
    }
    fn can_concern_others(&self) -> bool {
        // Each person has a birth, a baptism, a death and a burial of their own.
        let own = [BIRTH_TYPES, BAPTISM_TYPES, DEATH_TYPES, BURIAL_TYPES];
        matches!(self.target, EventTarget::Person(_))
            && (self.custom || !own.concat().contains(&self.event_type.value()))
    }
    fn can_open_citation(&self) -> bool {
        true
    }
    fn open_citation(&mut self, citation: Handle, cx: &mut Context<Self>) {
        cx.emit(EventRequest::Citation(citation));
    }
}

impl EventEditor {
    /// An editor of `event` (a new `Event::default()` or one of the tree) for `target`, with the role of its reference. `places` and `sources` are the tree's, with their titles.
    pub fn new(
        db: &DbGeneric,
        owner: EventOwner,
        event: Event,
        people: Vec<(Handle, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let EventOwner {
            target,
            role,
            title,
        } = owner;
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
        let date =
            cx.new(|cx| date_input::DateInput::new(event.get_date_object(), "date", window, cx));
        cx.observe(&date, |_, _, cx| cx.notify()).detach();
        let place_query = text_input(window, cx, "", tr("Search a place"));
        let description = text_input(window, cx, event.get_description(), gramps("Description"));
        let saga_id = text_input(
            window,
            cx,
            event.get_saga_id().map(String::as_str).unwrap_or_default(),
            gramps("ID"),
        );
        let owner = match &target {
            EventTarget::Person(owner) => Some(owner.clone()),
            EventTarget::Family(_) => None,
        };
        let mut block = EventBlock::new(
            db,
            event.clone(),
            owner.as_ref(),
            "event".to_owned(),
            &[],
            window,
            cx,
        );
        block.open = true;
        EventEditor {
            blocks: vec![block],
            choices: Choices::new(db, people),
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
        if self.blocks[0].presence == Presence::Concerned && !self.can_concern_others() {
            self.blocks[0].presence = Presence::Witness;
        }
        cx.notify();
    }

    /// Show the field that adds someone to the event, with a role chosen.
    pub fn ask_people(&mut self, presence: Presence, cx: &mut Context<Self>) {
        self.blocks[0].presence = presence;
        self.blocks[0].show_people = true;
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
    /// Show the citations and the notes of the event as the tree has them now, after an editor opened from the window saved one.
    pub fn refresh_lists(&mut self, db: &DbGeneric, window: &mut Window, cx: &mut Context<Self>) {
        let found = self
            .base
            .handle
            .as_deref()
            .and_then(|h| db.get_event_from_handle(h).ok());
        if let Some(found) = found {
            self.blocks[0].refresh(db, Some(found), window, cx);
            self.blocks[0].load_lists(db);
            refresh_notes(self.blocks[0].notes.iter_mut(), db, window, cx);
            cx.notify();
        }
    }

    /// A media object was deleted from the tree: saving must not refer to it again.
    pub(crate) fn forget_media(&mut self, media: &str) {
        forget_media(&mut self.base.media_list, media);
        self.blocks[0].forget_media(media);
    }

    /// The event as the editor shows it.
    pub fn event(&self, cx: &gpui::App) -> Event {
        let mut event = self.base.clone();
        event.set_type(self.type_of(&self.blocks[0], cx));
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

    /// What the window saves: the event of its fields, with the sources, the images, the notes and the people of its block.
    pub fn form(&self, cx: &gpui::App) -> saga_usecases::event_form::EventForm {
        self.blocks[0].form_of(self.event(cx), None, &self.choices, cx)
    }

    /// What the window would save, as text to compare.
    pub fn state(&self, cx: &gpui::App) -> String {
        format!("{:?} {:?}", self.form(cx), self.role)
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

    /// The sources of the event, with the field that takes the link of a record: the block of the pages.
    fn render_right(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let block = &self.blocks[0];
        div()
            .id("event-sources")
            .debug_selector(|| "event-sources".to_owned())
            .w(px(330.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded(px(12.))
            .bg(rgb(theme::BG))
            .child(label(gramps("Source")))
            .child(blocks::render_sources(self, 0, block, cx))
    }

    /// The people present and the notes of the event, under its fields: the block of the pages.
    fn render_more(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let block = &self.blocks[0];
        let key = block.key.clone();
        let ask = |id: &str, text: String, presence: Presence, cx: &mut Context<Self>| {
            parts::action(
                format!("{key}-{id}"),
                text,
                cx,
                move |this: &mut Self, _, cx| {
                    this.ask_people(presence, cx);
                },
            )
        };
        let mut more = div()
            .id("event-more")
            .debug_selector(|| "event-more".to_owned())
            .flex()
            .flex_col()
            .gap_3();
        if block.show_people || !block.participants.is_empty() || !block.added.is_empty() {
            more = more
                .child(label(tr("Other people")))
                .child(blocks::render_people(self, 0, block, cx));
        }
        for (i, note) in block.notes.iter().enumerate().filter(|(_, n)| !n.off) {
            more = more.child(label(gramps("Note"))).child(blocks::render_note(
                format!("{key}-note-{i}"),
                note,
                cx,
                move |page: &mut Self| &mut page.blocks[0].notes[i],
            ));
        }
        more.child(
            div()
                .flex()
                .gap_4()
                .when(!block.show_people && self.can_concern_others(), |d| {
                    let text = tr("+ Person concerned");
                    d.child(ask("concerned", text, Presence::Concerned, cx))
                })
                .when(!block.show_people, |d| {
                    d.child(ask("people", tr("+ Witness"), Presence::Witness, cx))
                })
                .child(parts::action(
                    format!("{key}-note"),
                    tr("+ Note"),
                    cx,
                    |this: &mut Self, window, cx| this.add_block_note(0, window, cx),
                )),
        )
    }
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
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(self.render_left(cx))
                            .child(self.render_more(cx)),
                    )
                    .child(self.render_right(cx)),
            )
            .into_any_element();
        frame(self.title.clone(), header, body, self.is_new(), cx)
    }
}

// ---- The parts of the editors D17 to D22 --------------------------------
//
// Gramps' editors keep their secondary data in the tabs of a notebook (the `EmbeddedList`s of gramps/gui/editors/displaytabs/); the D17 to D22 mockups make each tab a counted section of a right column, which opens to the list it holds. A [`RefList`] stands for a tab of references to primary objects (`CitationEmbedList`, `NoteTab`, `GalleryTab`, `EventEmbedList`), a [`FieldRows`] for a tab of secondary objects edited in place (`AttrEmbedList`, `AddrEmbedList`, `WebEmbedList`, `PlaceNameEmbedList`, `PlaceRefEmbedList`, `RepoEmbedList`, `LdsEmbedList`), and a back reference section for `BackRefList` (backreflist.py). The tags field is `MonitoredTagList` with `EditTagList` (gramps/gui/editors/edittaglist.py).
