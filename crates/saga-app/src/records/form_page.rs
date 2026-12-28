//! What the pages that edit a record share: the lines of a form, the parts that fold, the events (`crate::records::event_block`) and the visibility.

use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, EventEmitter, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px, rgb, svg,
};
use gpui_component::input::{Input, InputState, Textarea};
use saga_model::baseobj::Handle;
use saga_model::person::Person;
use saga_usecases::event_form::{Who, split_name};
use saga_usecases::person_form::BAPTISM_TYPES;

use crate::i18n::{gramps, tr};
use crate::records::editor::choices::matches;
use crate::records::editor::frame::EditorEvent;
use crate::records::event_block::{
    DeathState, EventBlock, EventPage, Light, NewSource, NoteRow, OpenEvent, OpenNote, Presence,
    is_link,
};
use crate::ui::form::{button, chip, error_banner, value};
use crate::ui::text::text_action;
use crate::ui::{colors, fonts, theme};

/// The width of the labels before the fields.
pub(crate) const LABEL_WIDTH: f32 = 104.;
/// The width under which the list of the parts leaves its place to the form.
pub(crate) const NARROW: f32 = 1000.;
/// The most suggestions under a field.
pub(crate) const SUGGESTIONS: usize = 6;
/// "Private", chosen: brown.
pub(crate) const PRIVATE: u32 = 0x8a3a12;
pub(crate) const PRIVATE_TINT: u32 = 0xf7e6dc;

pub(crate) fn icon(name: &str, size: f32, color: u32) -> impl IntoElement {
    svg()
        .path(crate::ui::assets::icon(name))
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

/// A line of the form: its label, then its field.
pub(crate) fn row(label: String, field: impl IntoElement) -> gpui::Div {
    div()
        .flex()
        .items_start()
        .gap(px(14.))
        .child(
            div()
                .w(px(LABEL_WIDTH))
                .flex_none()
                .pt(px(7.))
                .text_size(px(13.))
                .text_right()
                .text_color(rgb(colors::MUTED_2))
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(field))
}

pub(crate) fn hint(text: String) -> gpui::Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(colors::MUTED_2))
        .child(text)
}

pub(crate) fn column() -> gpui::Div {
    div().flex().flex_col().gap_2()
}

pub(crate) fn wrap() -> gpui::Div {
    div().flex().flex_wrap().items_center().gap_2()
}

/// A field of a given width, which shrinks with the page.
pub(crate) fn field(state: &Entity<InputState>, width: f32) -> gpui::Div {
    div().w(px(width)).max_w_full().child(Input::new(state))
}

/// A small label, then its field: "usual [Henri]".
pub(crate) fn small_field(label: String, state: &Entity<InputState>, width: f32) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(hint(label))
        .child(field(state, width))
}

/// A link-like button that changes the page.
pub(crate) fn action<P: 'static>(
    id: String,
    text: String,
    cx: &mut Context<P>,
    act: impl Fn(&mut P, &mut Window, &mut Context<P>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    text_action(
        id,
        text,
        Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx))),
    )
}

/// The entries of `items` that match a field, under it; a click on one runs `act`.
pub(crate) fn suggestions<P: 'static>(
    id: &str,
    found: Vec<(Handle, String)>,
    cx: &mut Context<P>,
    act: impl Fn(&mut P, (Handle, String), &mut Window, &mut Context<P>) + Clone + 'static,
) -> Option<gpui::Div> {
    (!found.is_empty()).then(|| {
        suggestion_list().children(found.into_iter().enumerate().map(|(i, item)| {
            let act = act.clone();
            let label = item.1.clone();
            suggestion(format!("{id}-{i}"), label).on_click(
                cx.listener(move |this, _, window, cx| act(this, item.clone(), window, cx)),
            )
        }))
    })
}

pub(crate) fn render_block<P: EventPage>(
    page: &P,
    index: usize,
    cx: &mut Context<P>,
) -> AnyElement {
    let block = &page.blocks()[index];
    let key = block.key.clone();
    let open = block.open;
    let light = block.light(cx);
    let label = if open {
        tr("Fold")
    } else if light == Light::Empty {
        tr("+ Add")
    } else {
        tr("Modify")
    };
    let toggle = action(
        format!("{key}-toggle"),
        label,
        cx,
        move |this: &mut P, _, cx| this.set_open(index, !open, cx),
    )
    .into_any_element();
    let mut actions = Vec::new();
    if block.remove {
        let keep = action(
            format!("{key}-keep"),
            tr("Keep it"),
            cx,
            move |this: &mut P, _, cx| {
                this.blocks_mut()[index].remove = false;
                cx.notify();
            },
        );
        return region(block, vec![keep.into_any_element()], false, Vec::new(), cx);
    }
    if page.can_delete(index) {
        actions.push(
            action(
                format!("{key}-delete"),
                tr("Delete"),
                cx,
                move |this: &mut P, _, cx| this.delete_block(index, cx),
            )
            .into_any_element(),
        );
    }
    if let (true, Some(event)) = (open, block.base.handle.clone()) {
        actions.push(
            action(
                format!("{key}-all"),
                tr("Edit everything…"),
                cx,
                move |_, _, cx| cx.emit(OpenEvent(Some(event.clone()))),
            )
            .into_any_element(),
        );
    }
    actions.push(toggle);
    let fields = if open {
        render_fields(page, index, block, cx)
    } else {
        Vec::new()
    };
    region(block, actions, light != Light::Empty || open, fields, cx)
}

/// The part of an event: its title, with what it holds when it is folded, and its fields.
fn region(
    block: &EventBlock,
    actions: Vec<AnyElement>,
    lit: bool,
    fields: Vec<AnyElement>,
    cx: &App,
) -> AnyElement {
    let key = block.key.clone();
    let summary = fields.is_empty().then(|| block.summary(cx));
    div()
        .id(key.clone())
        .debug_selector(move || key.to_string())
        .role(Role::Region)
        .aria_label(block.title())
        .flex()
        .flex_col()
        .gap_2()
        .child(folded_title(block.title(), lit, summary, actions))
        .children(fields)
        .into_any_element()
}

pub(crate) fn render_fields<P: EventPage>(
    page: &P,
    index: usize,
    block: &EventBlock,
    cx: &mut Context<P>,
) -> Vec<AnyElement> {
    let key = block.key.clone();
    let mut rows = Vec::new();
    rows.extend(page.type_line(index, cx));
    if let Some(state) = block.death {
        let choices = [
            (DeathState::Dead, tr("Deceased")),
            (DeathState::Undated, tr("Deceased, date unknown")),
            (DeathState::NotKnown, tr("No known death")),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (choice, text))| {
            chip(format!("death-state-{i}"), text, state == choice)
                .debug_selector(move || format!("death-state-{i}"))
                .on_click(cx.listener(move |this: &mut P, _, _, cx| {
                    this.blocks_mut()[index].death = Some(choice);
                    cx.notify();
                }))
        });
        rows.push(row(tr("Status"), wrap().children(choices)).into_any_element());
        if state == DeathState::NotKnown {
            if block.is_known() {
                rows.push(
                    row(
                        String::new(),
                        hint(tr(
                            "The death noted in the tree will be deleted when you save.",
                        ))
                        .text_color(rgb(colors::NONE_TEXT)),
                    )
                    .into_any_element(),
                );
            }
            return rows;
        }
    }
    if block.death != Some(DeathState::Undated) {
        rows.push(row(gramps("Date"), block.date.clone()).into_any_element());
    }
    rows.push(row(gramps("Place"), render_place(page, index, block, cx)).into_any_element());
    rows.push(row(gramps("Source"), render_sources(page, index, block, cx)).into_any_element());
    if block.show_people || !block.participants.is_empty() || !block.added.is_empty() {
        let label = if block.types == BAPTISM_TYPES {
            tr("Present")
        } else {
            tr("Witnesses")
        };
        rows.push(row(label, render_people(page, index, block, cx)).into_any_element());
    }
    for (i, note) in block.notes.iter().enumerate().filter(|(_, n)| !n.off) {
        rows.push(
            row(
                gramps("Note"),
                render_note(format!("{key}-note-{i}"), note, cx, move |page: &mut P| {
                    &mut page.blocks_mut()[index].notes[i]
                }),
            )
            .into_any_element(),
        );
    }
    let people = if block.types == BAPTISM_TYPES {
        tr("+ Godfather, godmother")
    } else {
        tr("+ Witness")
    };
    rows.push(
        row(
            String::new(),
            wrap()
                .when(!block.show_people, |d| {
                    d.child(action(
                        format!("{key}-people"),
                        people,
                        cx,
                        move |this, _, cx| {
                            this.blocks_mut()[index].show_people = true;
                            cx.notify();
                        },
                    ))
                })
                .child(action(
                    format!("{key}-note"),
                    tr("+ Note"),
                    cx,
                    move |this, window, cx| this.add_block_note(index, window, cx),
                )),
        )
        .into_any_element(),
    );
    rows
}

pub(crate) fn render_place<P: EventPage>(
    page: &P,
    index: usize,
    block: &EventBlock,
    cx: &mut Context<P>,
) -> gpui::Div {
    let (place, new) = block.place_choice(page.choices(), cx);
    let found = if place.is_none() {
        matches(
            &page.choices().places,
            &value(&block.place, cx),
            SUGGESTIONS,
        )
        .into_iter()
        .cloned()
        .collect()
    } else {
        Vec::new()
    };
    column()
        .gap_1()
        .child(Input::new(&block.place))
        .children(suggestions(
            &format!("{}-place", block.key),
            found,
            cx,
            move |this, place, window, cx| this.choose_place(index, place, window, cx),
        ))
        .children(new.map(|name| hint(will_be_created(&name))))
}

pub(crate) fn render_sources<P: EventPage>(
    page: &P,
    index: usize,
    block: &EventBlock,
    cx: &mut Context<P>,
) -> gpui::Div {
    let key = block.key.clone();
    let mut list = column();
    for (i, citation) in block.citations.iter().enumerate() {
        let handle = citation.handle.clone();
        let edited = citation.handle.clone();
        let edit = page.can_open_citation().then(|| {
            action(
                format!("{key}-source-edit-{i}"),
                tr("Edit"),
                cx,
                move |this, _, cx| this.open_citation(edited.clone(), cx),
            )
        });
        list = list.child(
            source_card(citation.title.clone(), citation.page.clone())
                .children(
                    citation
                        .link
                        .as_ref()
                        .map(|url| open_link(format!("{key}-open-{i}"), url)),
                )
                .children(edit)
                .child(action(
                    format!("{key}-source-off-{i}"),
                    tr("Take off"),
                    cx,
                    move |this, _, cx| {
                        this.blocks_mut()[index]
                            .citations
                            .retain(|c| c.handle != handle);
                        cx.notify();
                    },
                )),
        );
    }
    for (i, new) in block.new_sources.iter().enumerate() {
        let card = match &new.source {
            NewSource::Link { url, shown } => {
                // The register the tree already has is named as it is there.
                let register = shown
                    .register
                    .as_ref()
                    .and_then(|r| page.choices().registers.get(r))
                    .filter(|title| **title != shown.site);
                let under: Vec<&str> = [
                    register.map(String::as_str).unwrap_or_default(),
                    shown.page.as_str(),
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect();
                let under = if under.is_empty() {
                    url.clone()
                } else {
                    under.join(" · ")
                };
                source_card(shown.site.clone(), under)
                    .child(open_link(format!("{key}-new-open-{i}"), url))
            }
            NewSource::Tree { title, .. } => {
                source_card(title.clone(), String::new()).child(field(&new.page, 200.))
            }
            NewSource::Title(title) => {
                source_card(title.clone(), tr("New source")).child(field(&new.page, 200.))
            }
        };
        list = list.child(card.child(action(
            format!("{key}-new-source-off-{i}"),
            tr("Take off"),
            cx,
            move |this, _, cx| {
                this.blocks_mut()[index].new_sources.remove(i);
                cx.notify();
            },
        )));
    }
    for (i, image) in block.images.iter().enumerate() {
        let name = image
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        list = list.child(source_card(name, tr("Image of the record")).child(action(
            format!("{key}-image-off-{i}"),
            tr("Take off"),
            cx,
            move |this, _, cx| {
                this.blocks_mut()[index].images.remove(i);
                cx.notify();
            },
        )));
    }
    let none = block.citations.is_empty() && block.new_sources.is_empty();
    let image = move |this: &mut P, window: &mut Window, cx: &mut Context<P>| {
        this.ask_images(index, window, cx)
    };
    if !none && !block.more_source {
        return list.child(
            wrap()
                .child(action(
                    format!("{key}-source-more"),
                    tr("+ Other source"),
                    cx,
                    move |this, _, cx| {
                        this.blocks_mut()[index].more_source = true;
                        cx.notify();
                    },
                ))
                .child(action(format!("{key}-image"), tr("+ Image"), cx, image)),
        );
    }
    let typed = value(&block.source, cx);
    let known = crate::records::event_block::named(&page.choices().sources, &typed).cloned();
    let found: Vec<(Handle, String)> = if is_link(&typed) {
        Vec::new()
    } else {
        matches(&page.choices().sources, &typed, SUGGESTIONS)
            .into_iter()
            .cloned()
            .collect()
    };
    let new = !typed.trim().is_empty() && !is_link(&typed) && known.is_none();
    list.child(
        wrap()
            .child(
                div()
                    .flex_1()
                    .min_w(px(260.))
                    .child(Input::new(&block.source)),
            )
            .child(
                button(format!("{key}-paste"), tr("Paste a link"), false).on_click(
                    cx.listener(move |this, _, window, cx| this.paste_source(index, window, cx)),
                ),
            )
            .child(
                button(format!("{key}-image"), tr("+ Image"), false)
                    .on_click(cx.listener(move |this, _, window, cx| image(this, window, cx))),
            ),
    )
    .children(suggestions(
        &format!("{key}-source"),
        found,
        cx,
        move |this, (handle, title), window, cx| {
            this.add_source(index, NewSource::Tree { handle, title }, window, cx)
        },
    ))
    .children(new.then(|| hint(will_be_created(typed.trim()))))
}

pub(crate) fn render_people<P: EventPage>(
    page: &P,
    index: usize,
    block: &EventBlock,
    cx: &mut Context<P>,
) -> gpui::Div {
    let key = block.key.clone();
    let mut list = column();
    for (i, person) in block
        .participants
        .iter()
        .filter(|p| !block.removed.contains(&p.handle))
        .enumerate()
    {
        let handle = person.handle.clone();
        list = list.child(
            presence(person.name.clone(), person.role.to_string()).child(action(
                format!("{key}-present-off-{i}"),
                tr("Take off"),
                cx,
                move |this, _, cx| {
                    this.blocks_mut()[index].removed.push(handle.clone());
                    cx.notify();
                },
            )),
        );
    }
    for (i, new) in block.added.iter().enumerate() {
        let role = match new.participant.who {
            Who::Tree(_) => new.role_label.clone(),
            Who::New { .. } => format!("{} · {}", new.role_label, tr("new in the tree")),
        };
        list = list.child(presence(new.name.clone(), role).child(action(
            format!("{key}-added-off-{i}"),
            tr("Take off"),
            cx,
            move |this, _, cx| {
                this.blocks_mut()[index].added.remove(i);
                cx.notify();
            },
        )));
    }
    if !block.show_people {
        return list;
    }
    let roles = Presence::ALL.into_iter().enumerate().map(|(i, role)| {
        chip(
            format!("{key}-role-{i}"),
            role.label(),
            block.presence == role,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.blocks_mut()[index].presence = role;
            cx.notify();
        }))
    });
    let typed = value(&block.who, cx).trim().to_owned();
    let found: Vec<(Handle, String)> = matches(&page.choices().people, &typed, SUGGESTIONS + 1)
        .into_iter()
        .filter(|(handle, _)| !page.has_event(handle))
        .take(SUGGESTIONS)
        .cloned()
        .collect();
    let new = (!typed.is_empty()).then(|| {
        let (given, surname) = split_name(&typed);
        let name = [given.as_str(), surname.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let who = Who::New {
            given,
            surname,
            gender: Person::UNKNOWN,
        };
        suggestion_list().child(
            suggestion(
                format!("{key}-who-new"),
                tr("+ New person: %s").replace("%s", &name),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                this.add_presence(index, who.clone(), name.clone(), window, cx)
            })),
        )
    });
    list.child(wrap().children(roles))
        .child(Input::new(&block.who))
        .children(suggestions(
            &format!("{key}-who"),
            found,
            cx,
            move |this, (handle, name), window, cx| {
                this.add_presence(index, Who::Tree(handle), name, window, cx)
            },
        ))
        .children(new)
}

/// A note: written here, or opened in the note editor when it has links or styles.
pub(crate) fn render_note<P: EventPage>(
    id: String,
    note: &NoteRow,
    cx: &mut Context<P>,
    find: impl Fn(&mut P) -> &mut NoteRow + 'static,
) -> AnyElement {
    let filled = note.handle.is_some() || !note.value(cx).trim().is_empty();
    let off = filled.then(|| {
        action(
            format!("{id}-off"),
            tr("Take off"),
            cx,
            move |page: &mut P, _, cx| {
                find(page).off = true;
                cx.notify();
            },
        )
    });
    let text = match &note.handle {
        Some(handle) if !note.plain => {
            let handle = handle.clone();
            div()
                .id(SharedString::from(id))
                .role(Role::Button)
                .aria_label(tr("Open the note"))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenNote(handle.clone()))))
                .p_2()
                .rounded_md()
                .bg(rgb(colors::SUBTLE))
                .text_sm()
                .child(crate::records::editor::choices::first_line(&note.original))
                .into_any_element()
        }
        _ => Textarea::new(&note.text).into_any_element(),
    };
    div()
        .flex()
        .items_start()
        .gap_2()
        .child(div().flex_1().min_w_0().child(text))
        .children(off)
        .into_any_element()
}

pub(crate) fn will_be_created(name: &str) -> String {
    tr("“%s” is not in the tree: it will be created when you save.").replace("%s", name)
}

/// The title of a part that folds: grey while there is nothing in it, with what it holds on its line when it is folded.
pub(crate) fn folded_title(
    title: String,
    lit: bool,
    summary: Option<String>,
    actions: Vec<AnyElement>,
) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(14.))
        .min_h(px(32.))
        .child(
            div()
                .flex_none()
                .font_family(fonts::TITLE)
                .text_size(px(19.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(if lit { theme::ACCENT } else { colors::MUTED_2 }))
                .child(title),
        )
        .children(summary.map(|text| hint(text).min_w_0().truncate()))
        .child(div().flex_1().min_w(px(12.)).h(px(1.)).bg(rgb(theme::LINE)))
        .children(actions)
}

pub(crate) fn suggestion_list() -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .p_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(theme::LINE))
}

pub(crate) fn suggestion(id: String, text: String) -> gpui::Stateful<gpui::Div> {
    let selector = id.clone();
    div()
        .id(SharedString::from(id))
        .debug_selector(move || selector.clone())
        .role(Role::ListItem)
        .aria_label(text.clone())
        .px_2()
        .py_1()
        .rounded_md()
        .text_size(px(13.))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(text)
}

/// A source of the event: its title, and under it the place in the source.
pub(crate) fn source_card(title: String, under: String) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .rounded(px(8.))
        .bg(rgb(0xeaf3f1))
        .child(icon("source", 18., theme::ACCENT))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(14.))
                .child(div().font_weight(FontWeight::MEDIUM).child(title))
                .when(!under.is_empty(), |d| d.child(hint(under))),
        )
}

pub(crate) fn open_link(id: String, url: &str) -> impl IntoElement {
    let url = url.to_owned();
    text_action(
        id,
        tr("Open the record ↗"),
        Box::new(move |_, _, cx: &mut App| cx.open_url(&url)),
    )
}

pub(crate) fn presence(name: String, role: String) -> gpui::Div {
    wrap()
        .child(div().text_size(px(14.)).child(name))
        .child(hint(role).flex_1())
}

/// A part of a page, in the list beside it.
pub struct Entry {
    pub section: usize,
    pub title: String,
    /// For an event.
    pub light: Option<Light>,
}

impl Entry {
    pub fn new(section: usize, title: String) -> Self {
        Entry {
            section,
            title,
            light: None,
        }
    }
}

/// A page that edits a record in place of what shows it: a bar with Cancel and Save, the parts of the form in one card that scrolls, and the list of the parts beside it.
pub trait FormPage: EventPage + EventEmitter<EditorEvent> {
    /// What its elements are named after.
    const ID: &'static str;

    fn title(&self) -> String;
    fn error(&self) -> Option<&(String, String)>;
    fn is_private(&self) -> bool;
    fn set_private(&mut self, private: bool, cx: &mut Context<Self>);
    /// What the link before the bar says.
    fn back_label(&self) -> String;
    /// Whether the page holds something the tree does not.
    fn is_changed(&self, cx: &App) -> bool;
    /// Whether "Save and add another" is offered.
    fn adds_another(&self) -> bool;
    fn focus(&self) -> &FocusHandle;
    fn scroll(&self) -> &ScrollHandle;
    /// Show a part of the page.
    fn go_to(&mut self, section: usize, cx: &mut Context<Self>);
    /// The parts of the page.
    fn entries(&self, cx: &App) -> Vec<Entry>;

    fn private_badge(&self) -> Option<gpui::Div> {
        self.is_private().then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_1p5()
                .px_2p5()
                .py_1()
                .rounded_full()
                .bg(rgb(PRIVATE_TINT))
                .text_size(px(13.))
                .text_color(rgb(PRIVATE))
                .child(icon("lock", 14., PRIVATE))
                .child(tr("Private"))
        })
    }

    /// "Public" or "Private": two sides, the chosen one lit, with its padlock.
    fn render_visibility(&self, cx: &mut Context<Self>) -> AnyElement {
        let sides = [
            (false, "lock-open", tr("Public"), theme::ACCENT),
            (true, "lock", tr("Private"), PRIVATE),
        ]
        .map(|(private, picture, text, color)| {
            let on = self.is_private() == private;
            let ink = if on { theme::PANEL } else { colors::MUTED_2 };
            let side = if private { "private" } else { "public" };
            let id = format!("{}-{side}", Self::ID);
            let selector = id.clone();
            div()
                .id(SharedString::from(id))
                .debug_selector(move || selector.clone())
                .role(Role::RadioButton)
                .aria_label(text.clone())
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .w(px(128.))
                .h(px(38.))
                .rounded(px(8.))
                .cursor_pointer()
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(ink))
                .when(on, |d| d.bg(rgb(color)))
                .on_click(cx.listener(move |this, _, _, cx| this.set_private(private, cx)))
                .child(icon(picture, 17., ink))
                .child(text)
        });
        let sentence = if self.is_private() {
            tr("This record is left out of an export without private data.")
        } else {
            tr("This record is present in the exports without private data.")
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_4()
            .pt_5()
            .border_t_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap_1()
                    .p_1()
                    .rounded(px(11.))
                    .bg(rgb(0xe6eae5))
                    .children(sides),
            )
            .child(hint(sentence).flex_1().min_w(px(220.)))
            .into_any_element()
    }

    /// The bar that stays above the form.
    fn render_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let status = if self.is_changed(cx) {
            tr("Changes not saved")
        } else {
            tr("No changes")
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .py_3()
            .child(action(
                format!("{}-back", Self::ID),
                self.back_label(),
                cx,
                |_, _, cx| cx.emit(EditorEvent::Dismiss),
            ))
            .child(hint(status).flex_1().text_right())
            .child(
                button("editor-cancel", tr("Cancel"), false)
                    .bg(rgb(theme::PANEL))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Cancel))),
            )
            .when(self.adds_another(), |d| {
                d.child(
                    button("editor-save-another", tr("Save and add another"), false)
                        .bg(rgb(theme::PANEL))
                        .on_click(
                            cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Save { another: true })),
                        ),
                )
            })
            .child(
                button("editor-save", tr("Save"), true).on_click(
                    cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Save { another: false })),
                ),
            )
    }

    /// "On this page": the parts, each with a click to it, and the light of the events.
    fn render_contents(&self, cx: &mut Context<Self>) -> gpui::Div {
        let entries = self.entries(cx).into_iter().map(|entry| {
            let Entry {
                section,
                title,
                light,
            } = entry;
            let (fill, ring, word) = match light {
                Some(Light::Sourced) => (theme::ACCENT, theme::ACCENT, tr("sourced")),
                Some(Light::Unsourced) => (colors::NONE, colors::NONE, tr("to be sourced")),
                Some(Light::Empty) => (theme::PANEL, colors::MUTED_2, tr("empty")),
                None => (theme::PANEL, theme::PANEL, String::new()),
            };
            div()
                .id(("page-contents", section))
                .debug_selector(move || format!("{}-contents-{section}", Self::ID))
                .role(Role::Link)
                .aria_label(title.clone())
                .flex()
                .items_center()
                .gap_2p5()
                .p_2()
                .rounded(px(7.))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |this, _, _, cx| this.go_to(section, cx)))
                .child(
                    div()
                        .size(px(9.))
                        .flex_none()
                        .rounded_full()
                        .border_1()
                        .bg(rgb(fill))
                        .border_color(rgb(ring)),
                )
                .child(div().flex_1().min_w_0().child(title))
                .child(hint(word).text_size(px(12.)))
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(236.))
            .gap_0p5()
            .px_3()
            .py_4()
            .rounded(px(14.))
            .bg(rgb(theme::PANEL))
            .text_size(px(14.))
            .child(hint(tr("On this page")).px_2().pb_2())
            .children(entries)
    }

    /// The page with the parts of its form.
    fn render_page(
        &self,
        sections: Vec<AnyElement>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let error = error_banner(&self.error().cloned()).map(IntoElement::into_any_element);
        let narrow = window.viewport_size().width < px(NARROW);
        let title = wrap()
            .child(
                div()
                    .max_w_full()
                    .font_family(fonts::TITLE)
                    .text_size(px(26.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title()),
            )
            .children(self.private_badge());
        let mut sections = sections.into_iter();
        let first = sections.next();
        let form = div()
            .id("page-form")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(self.scroll())
            .flex()
            .flex_col()
            .gap(px(28.))
            .px_8()
            .py_6()
            .rounded(px(14.))
            .bg(rgb(theme::PANEL))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap_4()
                    .child(title)
                    .children(first),
            )
            .children(sections.map(|s| div().flex_none().child(s)));
        div()
            .id("editor")
            .debug_selector(|| "editor".to_owned())
            .role(Role::Form)
            .aria_label(self.title())
            .track_focus(self.focus())
            .flex()
            .flex_col()
            .size_full()
            .px_7()
            .pb_5()
            .bg(rgb(theme::BG))
            .text_color(rgb(theme::INK))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                let keys = &event.keystroke;
                if keys.key == "escape" {
                    cx.emit(EditorEvent::Dismiss);
                } else if keys.key == "enter" && (keys.modifiers.platform || keys.modifiers.control)
                {
                    cx.emit(EditorEvent::Save { another: false });
                }
            }))
            .child(self.render_bar(cx))
            .children(error.map(|e| div().flex_none().pb_3().child(e)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .gap_6()
                    .child(form)
                    .when(!narrow, |d| d.child(self.render_contents(cx))),
            )
            .into_any_element()
    }
}
