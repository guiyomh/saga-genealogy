//! The block of an event on a page of fields: its date, its place, its sources, its people, its note.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Context, DispatchPhase, InteractiveElement, IntoElement, MouseDownEvent,
    MouseUpEvent, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window,
    canvas, div, px, rgb,
};
use gpui_component::input::{Input, Textarea};
use saga_model::baseobj::Handle;
use saga_model::person::Person;
use saga_usecases::event_form::{Who, split_name};
use saga_usecases::person_form::BAPTISM_TYPES;

use crate::i18n::{gramps, tr};
use crate::records::editor::choices::matches;
use crate::records::event_block::{
    DeathState, EventBlock, EventPage, Light, NewSource, OpenEvent, OpenNote, Presence, is_link,
};
use crate::records::form_page::parts::{
    action, column, field, folded_title, hint, open_link, presence, row, source_card, suggestion,
    suggestion_list, will_be_created, wrap,
};
use crate::records::note_rows::NoteRow;
use crate::ui::form::{button, chip, value};
use crate::ui::{colors, theme};

/// The most suggestions under a field.
pub(crate) const SUGGESTIONS: usize = 6;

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
pub(crate) fn region(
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
        let open = citation
            .link
            .as_ref()
            .map(|url| open_link(format!("{key}-open-{i}"), url).into_any_element());
        let off = action(
            format!("{key}-source-off-{i}"),
            tr("Take off"),
            cx,
            move |this, _, cx| {
                this.blocks_mut()[index]
                    .citations
                    .retain(|c| c.handle != handle);
                cx.notify();
            },
        );
        let actions = open
            .into_iter()
            .chain(edit.map(IntoElement::into_any_element))
            .chain([off.into_any_element()])
            .collect();
        list = list.child(source_card(
            citation.title.clone(),
            citation.page.clone(),
            actions,
        ));
        let id = format!("{key}-source-{i}");
        list = list.children(render_media(&id, index, Some(&citation.handle), block, cx));
    }
    list = list.children(render_media(&key, index, None, block, cx));
    for (i, new) in block.new_sources.iter().enumerate() {
        let (title, under, first) = match &new.source {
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
                let open = open_link(format!("{key}-new-open-{i}"), url).into_any_element();
                (shown.site.clone(), under, open)
            }
            NewSource::Tree { title, .. } => {
                let page = field(&new.page, 200.).into_any_element();
                (title.clone(), String::new(), page)
            }
            NewSource::Title(title) => {
                let page = field(&new.page, 200.).into_any_element();
                (title.clone(), tr("New source"), page)
            }
        };
        let off = action(
            format!("{key}-new-source-off-{i}"),
            tr("Take off"),
            cx,
            move |this, _, cx| {
                this.blocks_mut()[index].new_sources.remove(i);
                cx.notify();
            },
        );
        list = list.child(source_card(
            title,
            under,
            vec![first, off.into_any_element()],
        ));
    }
    for (i, image) in block.images.iter().enumerate() {
        let name = image
            .path()
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let off = action(
            format!("{key}-image-off-{i}"),
            tr("Take off"),
            cx,
            move |this, _, cx| {
                this.blocks_mut()[index].images.remove(i);
                cx.notify();
            },
        );
        list = list.child(source_card(
            name,
            tr("Image of the record"),
            vec![off.into_any_element()],
        ));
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
                    .child(Input::new(&block.source))
                    .child(follow_mouse(block.key.clone(), cx)),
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

/// Nothing to see: it tells the block `key` when the mouse is pressed and released, wherever it is, before the button under it hears of it.
fn follow_mouse<P: EventPage>(key: SharedString, cx: &mut Context<P>) -> impl IntoElement {
    let page = cx.entity().downgrade();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let (pressed, pressed_key) = (page.clone(), key.clone());
            window.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    let _ = pressed.update(cx, |this, _| this.mouse_pressed(&pressed_key));
                }
            });
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    let _ = page.update(cx, |this, cx| this.mouse_released(&key, window, cx));
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// The media of a source of the event, under it, or those of the event itself: "Take off" leaves the source and the media in the tree.
fn render_media<P: EventPage>(
    id: &str,
    index: usize,
    citation: Option<&Handle>,
    block: &EventBlock,
    cx: &mut Context<P>,
) -> Vec<gpui::Div> {
    let rows = match citation {
        Some(citation) => block
            .citations
            .iter()
            .find(|row| row.handle == *citation)
            .map_or(&[][..], |row| &row.media),
        None => &block.media,
    };
    rows.iter()
        .enumerate()
        .filter(|(_, row)| !block.media_off.has(citation, &row.handle))
        .map(|(i, row)| {
            let (citation, media) = (citation.cloned(), row.handle.clone());
            let under_source = citation.is_some();
            let off = action(
                format!("{id}-media-off-{i}"),
                tr("Take off"),
                cx,
                move |this: &mut P, _, cx| {
                    this.blocks_mut()[index]
                        .media_off
                        .take_off(citation.as_ref(), &media);
                    cx.notify();
                },
            );
            source_card(row.title.clone(), row.kind(), vec![off.into_any_element()])
                .when(under_source, |d| d.ml(px(28.)))
        })
        .collect()
}

pub(crate) fn render_people<P: EventPage>(
    page: &P,
    index: usize,
    block: &EventBlock,
    cx: &mut Context<P>,
) -> gpui::Div {
    let key = block.key.clone();
    let mut list = column();
    for (i, person) in block.present().enumerate() {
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
    let offered = Presence::ALL
        .into_iter()
        .filter(|role| *role != Presence::Concerned || page.can_concern_others());
    let roles = offered.enumerate().map(|(i, role)| {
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
        .when(block.presence == Presence::Concerned, |d| {
            d.child(hint(tr(
                "The event will be on their sheet too. It stays one event: what you change in it changes for everyone.",
            )))
        })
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
