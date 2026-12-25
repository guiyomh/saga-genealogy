//! The drawing of the page that edits a person (`crate::person_editor`): the bar with Cancel and Save, the parts of the form in one card that scrolls, and the list of the parts beside it. Over another editor, the form is drawn in the frame of the editors instead.

use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Render, Role, SharedString, StatefulInteractiveElement, Styled,
    Window, div, prelude::FluentBuilder, px, rgb, svg,
};
use gpui_component::input::{Input, InputState, Textarea};
use saga_model::baseobj::Handle;
use saga_model::person::Person;
use saga_usecases::person_form::{BAPTISM_TYPES, Who, split_name};

use crate::editor::{EditorEvent, button, chip, error_banner, frame, matches, value};
use crate::event_block::{DeathState, EventBlock, Light, NewSource, NoteRow, Presence, is_link};
use crate::fonts;
use crate::i18n::{gramps, tr};
use crate::person_editor::{
    BIRTH, DEATH, OpenEvent, OpenNote, PersonEditor, SECTION_ATTRIBUTES, SECTION_NOTES, section_of,
};
use crate::sheet_view::{colors, text_action, title_of_size};
use crate::theme;

/// The width of the labels before the fields.
const LABEL_WIDTH: f32 = 104.;
/// The width under which the list of the parts leaves its place to the form.
const NARROW: f32 = 1000.;
/// The most suggestions under a field.
const SUGGESTIONS: usize = 6;
/// "Private", chosen: brown.
const PRIVATE: u32 = 0x8a3a12;
const PRIVATE_TINT: u32 = 0xf7e6dc;

fn icon(name: &str, size: f32, color: u32) -> impl IntoElement {
    svg()
        .path(crate::assets::icon(name))
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

/// A line of the form: its label, then its field.
fn row(label: String, field: impl IntoElement) -> gpui::Div {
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

fn hint(text: String) -> gpui::Div {
    div()
        .text_size(px(13.))
        .text_color(rgb(colors::MUTED_2))
        .child(text)
}

fn column() -> gpui::Div {
    div().flex().flex_col().gap_2()
}

fn wrap() -> gpui::Div {
    div().flex().flex_wrap().items_center().gap_2()
}

/// A field of a given width, which shrinks with the page.
fn field(state: &Entity<InputState>, width: f32) -> gpui::Div {
    div().w(px(width)).max_w_full().child(Input::new(state))
}

/// A small label, then its field: "usual [Henri]".
fn small_field(label: String, state: &Entity<InputState>, width: f32) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(hint(label))
        .child(field(state, width))
}

impl PersonEditor {
    /// A link-like button that changes the page.
    fn action(
        &self,
        id: String,
        text: String,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        text_action(
            id,
            text,
            Box::new(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx))),
        )
    }

    /// The entries of `items` that match a field, under it; a click on one runs `act`.
    fn suggestions(
        &self,
        id: &str,
        found: Vec<(Handle, String)>,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, (Handle, String), &mut Window, &mut Context<Self>) + Clone + 'static,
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

    fn render_civil_status(&self, cx: &mut Context<Self>) -> AnyElement {
        let genders = [
            (Person::MALE, tr("Man")),
            (Person::FEMALE, tr("Woman")),
            (Person::OTHER, tr("Other")),
            (Person::UNKNOWN, tr("Unknown")),
        ]
        .map(|(gender, text)| {
            chip(format!("gender-{gender}"), text, self.gender == gender)
                .debug_selector(move || format!("gender-{gender}"))
                .on_click(cx.listener(move |this, _, _, cx| this.set_gender(gender, cx)))
        });
        let occupations = column()
            .children(self.occupations.iter().map(|o| field(&o.text, 420.)))
            .child(div().flex().child(self.action(
                "person-occupation-new".into(),
                tr("+ Occupation"),
                cx,
                |this, window, cx| this.add_occupation(window, cx),
            )));
        let mut names = column();
        if self.more_names {
            let others = column()
                .children(self.names.iter().map(|n| {
                    wrap()
                        .child(field(&n.given, 200.))
                        .child(field(&n.surname, 212.))
                }))
                .child(div().flex().child(self.action(
                    "person-name-new".into(),
                    tr("+ Other name"),
                    cx,
                    |this, window, cx| this.add_name(window, cx),
                )));
            names = names
                .child(row(gramps("Nickname"), field(&self.nick, 420.)))
                .child(row(tr("Other names"), others))
                .child(row(
                    gramps("Title"),
                    wrap()
                        .child(field(&self.title_field, 130.))
                        .child(small_field(tr("particle"), &self.prefix, 90.))
                        .child(small_field(tr("suffix"), &self.suffix, 90.)),
                ));
        }
        let more = if self.more_names {
            tr("Hide the other names")
        } else {
            tr("+ Nickname, other name, title, particle")
        };
        column()
            .child(title_of_size(tr("Civil status"), 19., Vec::new()))
            .child(row(tr("Sex"), wrap().children(genders)))
            .child(row(gramps("Surname"), field(&self.surname, 420.)))
            .child(row(
                tr("Given names"),
                wrap().child(field(&self.given, 420.)).child(small_field(
                    tr("usual"),
                    &self.call,
                    130.,
                )),
            ))
            .child(row(tr("Occupations"), occupations))
            .child(names)
            .child(row(
                String::new(),
                div().flex().child(self.action(
                    "person-more-names".into(),
                    more,
                    cx,
                    |this, _, cx| {
                        this.more_names = !this.more_names;
                        cx.notify();
                    },
                )),
            ))
            .into_any_element()
    }

    fn render_block(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let block = &self.blocks[index];
        let key = block.key;
        let open = block.open;
        let light = block.light(cx);
        let action = if open {
            tr("Fold")
        } else if light == Light::Empty {
            tr("+ Add")
        } else {
            tr("Modify")
        };
        let toggle = self
            .action(
                format!("person-{key}-toggle"),
                action,
                cx,
                move |this, _, cx| this.set_open(index, !open, cx),
            )
            .into_any_element();
        let mut actions = Vec::new();
        if let (true, Some(event)) = (open, block.base.handle.clone()) {
            actions.push(
                self.action(
                    format!("person-{key}-all"),
                    tr("Edit everything…"),
                    cx,
                    move |_, _, cx| cx.emit(OpenEvent(Some(event.clone()))),
                )
                .into_any_element(),
            );
        }
        actions.push(toggle);
        let summary = (!open).then(|| block.summary(cx));
        div()
            .id(SharedString::from(format!("person-{key}")))
            .debug_selector(move || format!("person-{key}"))
            .role(Role::Region)
            .aria_label(block.title())
            .flex()
            .flex_col()
            .gap_2()
            .child(folded_title(
                block.title(),
                light != Light::Empty || open,
                summary,
                actions,
            ))
            .when(open, |d| d.children(self.render_fields(index, block, cx)))
            .into_any_element()
    }

    fn render_fields(
        &self,
        index: usize,
        block: &EventBlock,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let key = block.key;
        let mut rows = Vec::new();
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
                    .on_click(cx.listener(move |this, _, _, cx| this.set_death(choice, cx)))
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
        rows.push(row(gramps("Place"), self.render_place(index, block, cx)).into_any_element());
        rows.push(row(gramps("Source"), self.render_sources(index, block, cx)).into_any_element());
        if block.show_people || !block.participants.is_empty() || !block.added.is_empty() {
            let label = if block.types == BAPTISM_TYPES {
                tr("Present")
            } else {
                tr("Witnesses")
            };
            rows.push(row(label, self.render_people(index, block, cx)).into_any_element());
        }
        for (i, note) in block.notes.iter().enumerate() {
            rows.push(
                row(
                    gramps("Note"),
                    self.render_note(format!("person-{key}-note-{i}"), note, cx),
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
                        d.child(self.action(
                            format!("person-{key}-people"),
                            people,
                            cx,
                            move |this, _, cx| {
                                this.blocks[index].show_people = true;
                                cx.notify();
                            },
                        ))
                    })
                    .child(self.action(
                        format!("person-{key}-note"),
                        tr("+ Note"),
                        cx,
                        move |this, window, cx| this.add_note(Some(index), window, cx),
                    )),
            )
            .into_any_element(),
        );
        rows
    }

    /// After the preview of a date: the day of the week, and the age of the person at their death or burial.
    fn date_note(&self, index: usize, cx: &App) -> String {
        let date = self.blocks[index].date.read(cx).date(cx);
        let mut parts = Vec::new();
        parts.extend(crate::date_input::weekday(&date));
        if index >= DEATH {
            let birth = self.blocks[BIRTH].date.read(cx).date(cx);
            parts.extend(
                crate::life::age(&birth, &date).map(|age| tr("aged %s").replace("%s", &age)),
            );
        }
        parts.join(" · ")
    }

    fn render_place(&self, index: usize, block: &EventBlock, cx: &mut Context<Self>) -> gpui::Div {
        let (place, new) = block.place_choice(&self.choices, cx);
        let found = if place.is_none() {
            matches(&self.choices.places, &value(&block.place, cx), SUGGESTIONS)
                .into_iter()
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        column()
            .gap_1()
            .child(Input::new(&block.place))
            .children(self.suggestions(
                &format!("person-{}-place", block.key),
                found,
                cx,
                move |this, place, window, cx| this.choose_place(index, place, window, cx),
            ))
            .children(new.map(|name| hint(will_be_created(&name))))
    }

    fn render_sources(
        &self,
        index: usize,
        block: &EventBlock,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let key = block.key;
        let mut list = column();
        for (i, citation) in block.citations.iter().enumerate() {
            let handle = citation.handle.clone();
            list = list.child(
                source_card(citation.title.clone(), citation.page.clone())
                    .children(
                        citation
                            .link
                            .as_ref()
                            .map(|url| open_link(format!("person-{key}-open-{i}"), url)),
                    )
                    .child(self.action(
                        format!("person-{key}-source-off-{i}"),
                        tr("Take off"),
                        cx,
                        move |this, _, cx| {
                            this.blocks[index].citations.retain(|c| c.handle != handle);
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
                        .and_then(|r| self.choices.registers.get(r))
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
                        .child(open_link(format!("person-{key}-new-open-{i}"), url))
                }
                NewSource::Tree { title, .. } => {
                    source_card(title.clone(), String::new()).child(field(&new.page, 200.))
                }
                NewSource::Title(title) => {
                    source_card(title.clone(), tr("New source")).child(field(&new.page, 200.))
                }
            };
            list = list.child(card.child(self.action(
                format!("person-{key}-new-source-off-{i}"),
                tr("Take off"),
                cx,
                move |this, _, cx| {
                    this.blocks[index].new_sources.remove(i);
                    cx.notify();
                },
            )));
        }
        for (i, image) in block.images.iter().enumerate() {
            let name = image
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            list = list.child(
                source_card(name, tr("Image of the record")).child(self.action(
                    format!("person-{key}-image-off-{i}"),
                    tr("Take off"),
                    cx,
                    move |this, _, cx| {
                        this.blocks[index].images.remove(i);
                        cx.notify();
                    },
                )),
            );
        }
        let none = block.citations.is_empty() && block.new_sources.is_empty();
        let image = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            this.ask_images(index, window, cx)
        };
        if !none && !block.more_source {
            return list.child(
                wrap()
                    .child(self.action(
                        format!("person-{key}-source-more"),
                        tr("+ Other source"),
                        cx,
                        move |this, _, cx| {
                            this.blocks[index].more_source = true;
                            cx.notify();
                        },
                    ))
                    .child(self.action(format!("person-{key}-image"), tr("+ Image"), cx, image)),
            );
        }
        let typed = value(&block.source, cx);
        let known = crate::event_block::named(&self.choices.sources, &typed).cloned();
        let found: Vec<(Handle, String)> = if is_link(&typed) {
            Vec::new()
        } else {
            matches(&self.choices.sources, &typed, SUGGESTIONS)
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
                    button(format!("person-{key}-paste"), tr("Paste a link"), false).on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.paste_source(index, window, cx)
                        }),
                    ),
                )
                .child(
                    button(format!("person-{key}-image"), tr("+ Image"), false)
                        .on_click(cx.listener(move |this, _, window, cx| image(this, window, cx))),
                ),
        )
        .children(self.suggestions(
            &format!("person-{key}-source"),
            found,
            cx,
            move |this, (handle, title), window, cx| {
                this.add_source(index, NewSource::Tree { handle, title }, window, cx)
            },
        ))
        .children(new.then(|| hint(will_be_created(typed.trim()))))
    }

    fn render_people(&self, index: usize, block: &EventBlock, cx: &mut Context<Self>) -> gpui::Div {
        let key = block.key;
        let mut list = column();
        for (i, person) in block
            .participants
            .iter()
            .filter(|p| !block.removed.contains(&p.handle))
            .enumerate()
        {
            let handle = person.handle.clone();
            list = list.child(
                presence(person.name.clone(), person.role.to_string()).child(self.action(
                    format!("person-{key}-present-off-{i}"),
                    tr("Take off"),
                    cx,
                    move |this, _, cx| {
                        this.blocks[index].removed.push(handle.clone());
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
            list = list.child(presence(new.name.clone(), role).child(self.action(
                format!("person-{key}-added-off-{i}"),
                tr("Take off"),
                cx,
                move |this, _, cx| {
                    this.blocks[index].added.remove(i);
                    cx.notify();
                },
            )));
        }
        if !block.show_people {
            return list;
        }
        let roles = Presence::ALL.into_iter().enumerate().map(|(i, role)| {
            chip(
                format!("person-{key}-role-{i}"),
                role.label(),
                block.presence == role,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.blocks[index].presence = role;
                cx.notify();
            }))
        });
        let typed = value(&block.who, cx).trim().to_owned();
        let own = self.base.handle.as_deref();
        let found: Vec<(Handle, String)> = matches(&self.choices.people, &typed, SUGGESTIONS + 1)
            .into_iter()
            .filter(|(handle, _)| Some(handle.as_str()) != own)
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
                    format!("person-{key}-who-new"),
                    tr("+ New person: %s").replace("%s", &name),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.add_presence(index, who.clone(), name.clone(), window, cx)
                })),
            )
        });
        list.child(wrap().children(roles))
            .child(Input::new(&block.who))
            .children(self.suggestions(
                &format!("person-{key}-who"),
                found,
                cx,
                move |this, (handle, name), window, cx| {
                    this.add_presence(index, Who::Tree(handle), name, window, cx)
                },
            ))
            .children(new)
    }

    /// A note: written here, or opened in the note editor when it has links or styles.
    fn render_note(&self, id: String, note: &NoteRow, cx: &mut Context<Self>) -> AnyElement {
        match &note.handle {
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
                    .child(crate::editor::first_line(&note.original))
                    .into_any_element()
            }
            _ => Textarea::new(&note.text).into_any_element(),
        }
    }

    fn render_notes(&self, cx: &mut Context<Self>) -> AnyElement {
        let add = self
            .action(
                "person-note-new".into(),
                tr("+ Note"),
                cx,
                |this, window, cx| this.add_note(None, window, cx),
            )
            .into_any_element();
        column()
            .child(title_of_size(gramps("Notes"), 19., vec![add]))
            .children(
                self.notes
                    .iter()
                    .enumerate()
                    .map(|(i, note)| self.render_note(format!("person-note-{i}"), note, cx)),
            )
            .into_any_element()
    }

    fn render_attributes(&self, cx: &mut Context<Self>) -> AnyElement {
        let add = self
            .action(
                "person-attribute-new".into(),
                tr("+ Add"),
                cx,
                |this, window, cx| this.add_attribute(window, cx),
            )
            .into_any_element();
        let none = self.attributes.is_empty();
        column()
            .child(folded_title(
                gramps("Attributes"),
                !none,
                none.then(|| tr("nothing noted")),
                vec![add],
            ))
            .children(self.attributes.iter().enumerate().map(|(i, row)| {
                wrap()
                    .child(field(&row.kind, 220.))
                    .child(div().flex_1().min_w(px(200.)).child(Input::new(&row.value)))
                    .child(self.action(
                        format!("person-attribute-off-{i}"),
                        tr("Take off"),
                        cx,
                        move |this, _, cx| this.remove_attribute(i, cx),
                    ))
            }))
            .into_any_element()
    }

    /// "Public" or "Private": two sides, the chosen one lit, with its padlock.
    fn render_visibility(&self, cx: &mut Context<Self>) -> AnyElement {
        let sides = [
            (false, "lock-open", tr("Public"), theme::ACCENT),
            (true, "lock", tr("Private"), PRIVATE),
        ]
        .map(|(private, picture, text, color)| {
            let on = self.private == private;
            let ink = if on { theme::PANEL } else { colors::MUTED_2 };
            let id = if private {
                "person-private"
            } else {
                "person-public"
            };
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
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
        let sentence = if self.private {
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

    /// The parts of the form, in the order of `crate::person_editor`'s section numbers.
    fn sections(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut parts = vec![self.render_civil_status(cx)];
        parts.extend((0..self.blocks.len()).map(|i| self.render_block(i, cx)));
        parts.push(self.render_notes(cx));
        parts.push(self.render_attributes(cx));
        parts.push(self.render_visibility(cx));
        parts
    }

    fn private_badge(&self) -> Option<gpui::Div> {
        self.private.then(|| {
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

    /// The bar that stays above the form.
    fn render_bar(&self, cx: &mut Context<Self>) -> gpui::Div {
        let back = if self.from_sheet {
            tr("‹ Back to the sheet")
        } else {
            tr("‹ Back")
        };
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
            .child(self.action("person-back".into(), back, cx, |_, _, cx| {
                cx.emit(EditorEvent::Dismiss)
            }))
            .child(hint(status).flex_1().text_right())
            .child(
                button("editor-cancel", tr("Cancel"), false)
                    .bg(rgb(theme::PANEL))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(EditorEvent::Cancel))),
            )
            .when(self.is_new(), |d| {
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
        let mut entries = vec![(0, tr("Civil status"), None)];
        entries.extend(
            self.blocks
                .iter()
                .enumerate()
                .map(|(i, b)| (section_of(i), b.title(), Some(b.light(cx)))),
        );
        entries.push((SECTION_NOTES, gramps("Notes"), None));
        entries.push((SECTION_ATTRIBUTES, gramps("Attributes"), None));
        let entries = entries.into_iter().map(|(section, text, light)| {
            let (fill, ring, word) = match light {
                Some(Light::Sourced) => (theme::ACCENT, theme::ACCENT, tr("sourced")),
                Some(Light::Unsourced) => (colors::NONE, colors::NONE, tr("to be sourced")),
                Some(Light::Empty) => (theme::PANEL, colors::MUTED_2, tr("empty")),
                None => (theme::PANEL, theme::PANEL, String::new()),
            };
            div()
                .id(("person-contents", section))
                .debug_selector(move || format!("person-contents-{section}"))
                .role(Role::Link)
                .aria_label(text.clone())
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
                .child(div().flex_1().min_w_0().child(text))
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
}

fn will_be_created(name: &str) -> String {
    tr("“%s” is not in the tree: it will be created when you save.").replace("%s", name)
}

/// The title of a part that folds: grey while there is nothing in it, with what it holds on its line when it is folded.
fn folded_title(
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

fn suggestion_list() -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .p_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(theme::LINE))
}

fn suggestion(id: String, text: String) -> gpui::Stateful<gpui::Div> {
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
fn source_card(title: String, under: String) -> gpui::Div {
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

fn open_link(id: String, url: &str) -> impl IntoElement {
    let url = url.to_owned();
    text_action(
        id,
        tr("Open the record ↗"),
        Box::new(move |_, _, cx: &mut App| cx.open_url(&url)),
    )
}

fn presence(name: String, role: String) -> gpui::Div {
    wrap()
        .child(div().text_size(px(14.)).child(name))
        .child(hint(role).flex_1())
}

impl Render for PersonEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for i in 0..self.blocks.len() {
            let note = self.date_note(i, cx);
            self.blocks[i].date.update(cx, |date, _| date.note = note);
        }
        let error = error_banner(&self.error).map(IntoElement::into_any_element);
        if self.nested {
            let badge = div().children(self.private_badge()).into_any_element();
            let body = div()
                .flex()
                .flex_col()
                .gap(px(28.))
                .children(error)
                .children(self.sections(cx))
                .into_any_element();
            return frame(self.title.clone(), badge, body, self.is_new(), cx).into_any_element();
        }
        let narrow = window.viewport_size().width < px(NARROW);
        let title = wrap()
            .child(
                div()
                    .font_family(fonts::TITLE)
                    .text_size(px(26.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title.clone()),
            )
            .children(self.private_badge());
        let mut sections = self.sections(cx).into_iter();
        let first = sections.next();
        let form = div()
            .id("person-form")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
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
            .aria_label(self.title.clone())
            .track_focus(&self.focus)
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
