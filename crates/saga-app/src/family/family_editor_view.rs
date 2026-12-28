//! The drawing of the page that edits a union (`crate::family::family_editor`): the couple, the union and the other events (`crate::records::form_page`), the children, the notes and the visibility.

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render, Role,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px, rgb,
};
use gpui_component::input::Input;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::eventtype::EventType;
use saga_model::person::Gender;
use saga_model::sagatype::SagaType;
use saga_usecases::family_form::UnionKind;

use crate::family::family_editor::{
    CHILD_RELATIONS, FamilyEditor, FamilyRequest, Menu, Slot, UNION, event_types,
};
use crate::i18n::{gramps, tr};
use crate::records::editor::choices::matches;
use crate::records::form_page::FormPage;
use crate::records::form_page::blocks::{SUGGESTIONS, render_block, render_note, suggestions};
use crate::records::form_page::parts::{action, column, field, hint, row, wrap};
use crate::ui::form::{button, value};
use crate::ui::text::title_of_size;
use crate::ui::{colors, menu, theme};

/// What the list of the types says.
fn union_label(kind: UnionKind) -> String {
    match kind {
        UnionKind::Marriage => EventType::from_value(EventType::MARRIAGE).to_string(),
        UnionKind::Unmarried => tr("Free union"),
        UnionKind::CivilUnion => tr("PACS or civil union"),
        UnionKind::Engagement => EventType::from_value(EventType::ENGAGEMENT).to_string(),
        UnionKind::Unknown => gramps("Unknown"),
        UnionKind::Other => tr("Other…"),
    }
}

/// What the list of the types says of another event: one without a name is "Other…".
fn event_label(kind: &EventType) -> String {
    if kind.is_custom() && kind.custom_string().is_empty() {
        tr("Other…")
    } else {
        kind.to_string()
    }
}

/// Someone of the family: the edge of their colour, their name, and a line under it.
fn person_box(name: String, under: String, gender: Gender) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_3()
        .py_2()
        .rounded(px(9.))
        .bg(rgb(colors::SUBTLE))
        .border_l_3()
        .border_color(rgb(theme::gender_color(gender)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                )
                .when(!under.is_empty(), |d| d.child(hint(under))),
        )
}

impl FamilyEditor {
    /// The box of someone of the family, with their years, and the occupation of a parent.
    fn person(&self, handle: &str, label: &str, occupation: bool) -> gpui::Div {
        match self.member(handle) {
            Some(member) => {
                let under: Vec<&str> = [
                    Some(member.card.years.as_str()),
                    member.occupation.as_deref().filter(|_| occupation),
                ]
                .into_iter()
                .flatten()
                .filter(|s| !s.is_empty())
                .collect();
                let card = &member.card;
                person_box(card.name.clone(), under.join(" · "), card.gender)
            }
            None => person_box(label.to_owned(), String::new(), Gender::Unknown),
        }
    }

    /// The field that searches someone of the tree for a slot, and "New person…" under it.
    fn render_search(&self, slot: Slot, cx: &mut Context<Self>) -> gpui::Div {
        let name = slot_name(slot);
        let query = self.query(slot);
        let typed = value(query, cx);
        let inside = self.in_family();
        let found: Vec<(Handle, String)> =
            matches(&self.choices.people, &typed, SUGGESTIONS + inside.len())
                .into_iter()
                .filter(|(h, _)| !inside.contains(&h))
                .take(SUGGESTIONS)
                .cloned()
                .collect();
        let none = !typed.trim().is_empty() && found.is_empty();
        column()
            .child(Input::new(query))
            .children(suggestions(
                &format!("family-{name}"),
                found,
                cx,
                move |this, person, window, cx| this.choose_person(slot, person, window, cx),
            ))
            .when(none, |d| {
                d.child(hint(tr("Nobody of this name in the tree")))
            })
            .child(wrap().child(
                button(format!("family-{name}-new"), tr("New person…"), false).on_click(
                    cx.listener(move |_, _, _, cx| cx.emit(FamilyRequest::NewPerson(slot))),
                ),
            ))
    }

    fn render_parent(&self, slot: Slot, cx: &mut Context<Self>) -> gpui::Div {
        let name = slot_name(slot);
        let changing = self.changing.contains(&slot);
        let mut parent = column().flex_1().min_w(px(260.));
        if self.parents {
            parent = parent.child(hint(match slot {
                Slot::Father => gramps("Father"),
                _ => gramps("Mother"),
            }));
        }
        let Some((handle, label)) = self.parent(slot) else {
            return parent.child(self.render_search(slot, cx));
        };
        let change = action(
            format!("family-{name}-change"),
            if changing { tr("Cancel") } else { tr("Change") },
            cx,
            move |this: &mut Self, window, cx| {
                if changing {
                    this.search(slot, "", window, cx);
                    this.changing.retain(|s| *s != slot);
                } else {
                    this.changing.push(slot);
                }
                cx.notify();
            },
        );
        parent = parent.child(self.person(handle, label, true).child(change));
        if changing {
            let off = action(
                format!("family-{name}-off"),
                tr("Take off, without anyone in their place"),
                cx,
                move |this: &mut Self, _, cx| this.set_person(slot, None, cx),
            );
            parent = parent.child(self.render_search(slot, cx)).child(off);
        }
        parent
    }

    fn render_couple(&self, cx: &mut Context<Self>) -> AnyElement {
        let parents = [Slot::Father, Slot::Mother].map(|slot| self.render_parent(slot, cx));
        column()
            .child(title_of_size(self.couple_title(), 19., Vec::new()))
            .child(div().flex().flex_wrap().gap_4().children(parents))
            .into_any_element()
    }

    /// The button of a menu, with its list under it when it is open.
    fn drop_down(
        &self,
        id: String,
        text: String,
        which: Menu,
        width: f32,
        items: impl FnOnce(&mut Context<Self>) -> Vec<(bool, AnyElement)>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let open = self.menu == Some(which);
        let toggle = cx.listener(move |this: &mut Self, _, _, cx| {
            this.menu = (!open).then_some(which);
            cx.notify();
        });
        div()
            .relative()
            .w(px(width))
            .child(menu::button(id.clone(), text).on_click(toggle))
            .when(open, |d| {
                let list = menu::list(format!("{id}-menu"), items(cx));
                d.child(menu::under(list.on_mouse_down_out(cx.listener(
                    |this, _, _, cx| {
                        this.menu = None;
                        cx.notify();
                    },
                ))))
            })
    }

    /// The type of a block: that of the union, or that of another event.
    pub(crate) fn render_type(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let block = &self.blocks[index];
        let id = format!("{}-type", block.key);
        let own = if index == UNION {
            self.union_kind() == UnionKind::Other
        } else {
            block.kind.is_custom() && block.kind.custom_string() != tr("Separation")
        };
        let menu = if index == UNION {
            let chosen = self.union_kind();
            let of = id.clone();
            let items = move |cx: &mut Context<Self>| {
                UnionKind::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(i, kind)| {
                        let item = menu::item(format!("{of}-{i}"), union_label(kind))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.set_union_kind(kind, cx)),
                            )
                            .into_any_element();
                        (kind == chosen, item)
                    })
                    .collect()
            };
            self.drop_down(id, union_label(chosen), Menu::Type(index), 240., items, cx)
        } else {
            let chosen = block.kind.clone();
            let text = event_label(&chosen);
            let of = id.clone();
            let items = move |cx: &mut Context<Self>| {
                let mut types = event_types();
                // The type of an event of the tree stays in its list.
                if !types.contains(&chosen) {
                    types.insert(0, chosen.clone());
                }
                event_items(
                    &of,
                    types,
                    Some(&chosen),
                    cx,
                    move |this, kind, window, cx| this.set_event_kind(index, kind, window, cx),
                )
            };
            self.drop_down(id, text, Menu::Type(index), 240., items, cx)
        };
        let line = wrap()
            .child(menu)
            .when(own, |d| d.child(field(&block.custom, 240.)));
        row(gramps("Type"), line).into_any_element()
    }

    /// "+ Add an event": the list of the types, and the block of the one chosen.
    fn render_add(&self, cx: &mut Context<Self>) -> AnyElement {
        let id = "family-event-add".to_owned();
        let of = id.clone();
        let items = move |cx: &mut Context<Self>| {
            event_items(&of, event_types(), None, cx, |this, kind, window, cx| {
                this.add_event(kind, window, cx)
            })
        };
        wrap()
            .child(self.drop_down(id, tr("+ Add an event"), Menu::Add, 240., items, cx))
            .child(hint(tr("banns, marriage contract, separation, divorce…")))
            .into_any_element()
    }

    /// What a child is to the couple: "Child of the couple", or the two relationships.
    fn bond(child: &ChildRef) -> String {
        let (father, mother) = (child.get_father_relation(), child.get_mother_relation());
        if father != mother {
            return tr("father: %(father)s · mother: %(mother)s")
                .replace("%(father)s", &father.to_string())
                .replace("%(mother)s", &mother.to_string());
        }
        if father.value() == ChildRefType::BIRTH {
            tr("Child of the couple")
        } else {
            father.to_string()
        }
    }

    /// The relationship of a child to one of the couple.
    fn render_relation(
        &self,
        index: usize,
        child: &ChildRef,
        father: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let (slot, current) = if father {
            (Slot::Father, child.get_father_relation().clone())
        } else {
            (Slot::Mother, child.get_mother_relation().clone())
        };
        let name = self
            .parent(slot)
            .and_then(|(h, _)| self.member(h))
            .map(|m| m.given.clone())
            .filter(|given| !given.is_empty());
        let label = match (name, father) {
            (Some(name), _) => tr("Relationship to %s").replace("%s", &name),
            (None, true) => tr("Relationship to the father"),
            (None, false) => tr("Relationship to the mother"),
        };
        let id = format!("family-child-{index}-{}", slot_name(slot));
        let of = id.clone();
        let text = current.to_string();
        let items = move |cx: &mut Context<Self>| {
            let mut types = CHILD_RELATIONS.map(ChildRefType::from_value).to_vec();
            if !types.contains(&current) {
                types.insert(0, current.clone());
            }
            types
                .into_iter()
                .enumerate()
                .map(|(i, kind)| {
                    let on = kind == current;
                    let item = menu::item(format!("{of}-{i}"), kind.to_string())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.set_relation(index, father, kind.clone(), cx)
                        }))
                        .into_any_element();
                    (on, item)
                })
                .collect()
        };
        let which = Menu::Relation {
            child: index,
            father,
        };
        wrap()
            .child(hint(label))
            .child(self.drop_down(id, text, which, 170., items, cx))
    }

    fn render_child(&self, index: usize, cx: &mut Context<Self>) -> gpui::Div {
        let (child, label) = &self.children[index];
        let handle = child.r#ref.as_deref().unwrap_or_default();
        let open = self.open_child == Some(index);
        let bond = action(
            format!("family-child-{index}-bond"),
            Self::bond(child),
            cx,
            move |this: &mut Self, _, cx| {
                this.open_child = (!open).then_some(index);
                this.menu = None;
                cx.notify();
            },
        );
        let off = action(
            format!("family-child-{index}-off"),
            tr("Take off"),
            cx,
            move |this: &mut Self, _, cx| this.remove_child(index, cx),
        );
        let line = self.person(handle, label, false).child(bond).child(off);
        if !open {
            return line;
        }
        let up = (index > 0).then(|| {
            action(
                format!("family-child-{index}-up"),
                tr("Move up"),
                cx,
                move |this: &mut Self, _, cx| this.move_child(index, index - 1, cx),
            )
        });
        let down = (index + 1 < self.children.len()).then(|| {
            action(
                format!("family-child-{index}-down"),
                tr("Move down"),
                cx,
                move |this: &mut Self, _, cx| this.move_child(index, index + 1, cx),
            )
        });
        column().child(line).child(
            wrap()
                .gap_4()
                .pl_4()
                .pb_2()
                .child(self.render_relation(index, child, true, cx))
                .child(self.render_relation(index, child, false, cx))
                .children(up)
                .children(down),
        )
    }

    fn render_children(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut actions = Vec::new();
        if self.children.len() > 1 {
            actions.push(
                action(
                    "family-children-sort".into(),
                    tr("Sort by birth"),
                    cx,
                    |this: &mut Self, _, cx| this.sort_by_birth(cx),
                )
                .into_any_element(),
            );
        }
        let children: Vec<gpui::Div> = (0..self.children.len())
            .map(|i| self.render_child(i, cx))
            .collect();
        column()
            .id("family-children")
            .debug_selector(|| "family-children".to_owned())
            .role(Role::Region)
            .aria_label(gramps("Children"))
            .child(title_of_size(gramps("Children"), 19., actions))
            .children(children)
            .child(self.render_search(Slot::Child, cx))
            .into_any_element()
    }

    fn render_notes(&self, cx: &mut Context<Self>) -> AnyElement {
        let add = action(
            "family-note-new".into(),
            tr("+ Note"),
            cx,
            |this: &mut Self, window, cx| this.add_note(window, cx),
        )
        .into_any_element();
        let notes: Vec<AnyElement> = self
            .notes
            .iter()
            .enumerate()
            .filter(|(_, n)| !n.off)
            .map(|(i, note)| {
                render_note(
                    format!("family-note-{i}"),
                    note,
                    cx,
                    move |page: &mut Self| &mut page.notes[i],
                )
            })
            .collect();
        column()
            .child(title_of_size(gramps("Notes"), 19., vec![add]))
            .children(notes)
            .into_any_element()
    }
}

fn slot_name(slot: Slot) -> &'static str {
    match slot {
        Slot::Father => "father",
        Slot::Mother => "mother",
        Slot::Child => "child",
    }
}

/// The items of a list of types of event.
fn event_items(
    id: &str,
    types: Vec<EventType>,
    chosen: Option<&EventType>,
    cx: &mut Context<FamilyEditor>,
    act: impl Fn(&mut FamilyEditor, EventType, &mut Window, &mut Context<FamilyEditor>)
    + Clone
    + 'static,
) -> Vec<(bool, AnyElement)> {
    types
        .into_iter()
        .enumerate()
        .map(|(i, kind)| {
            let on = chosen == Some(&kind);
            let act = act.clone();
            let item = menu::item(format!("{id}-{i}"), event_label(&kind))
                .on_click(
                    cx.listener(move |this, _, window, cx| act(this, kind.clone(), window, cx)),
                )
                .into_any_element();
            (on, item)
        })
        .collect()
}

impl Render for FamilyEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for i in 0..self.blocks.len() {
            let note = self.date_note(i, cx);
            self.blocks[i].date.update(cx, |date, _| date.note = note);
        }
        // The parts, in the order of the section numbers of `FamilyEditor::entries`.
        let mut parts = vec![self.render_couple(cx)];
        parts.extend((0..self.blocks.len()).map(|i| render_block(self, i, cx)));
        parts.push(self.render_add(cx));
        parts.push(self.render_children(cx));
        parts.push(self.render_notes(cx));
        parts.push(self.render_visibility(cx));
        self.render_page(parts, window, cx).into_any_element()
    }
}
