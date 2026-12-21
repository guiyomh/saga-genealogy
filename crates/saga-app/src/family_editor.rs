//! The family editor: what Gramps' `EditFamily` (gramps/gui/editors/editfamily.py) edits on its main page — the father, the mother, the relationship type, the Gramps ID — with the children (`ChildEmbedList`: add a new or an existing child, remove, move up and down) and the events, opened in the D7 editor.
//!
//! A parent or child is chosen among the tree's people, or made new: the new person goes through the person editor, with the name Gramps guesses (`EditFamily.add_father_clicked`, `add_mother_clicked`, `ChildEmbedList.add_button_clicked`), and comes back here when saved.

use gpui::{Context, Entity, EventEmitter, Role, Window, div, prelude::*, px, rgb};
use gpui_component::input::{Input, InputState};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::eventbase::EventBase;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::grampstype::GrampsType;
use saga_model::primaryobj::BasicPrimaryObject;

use crate::editor::{
    EditorEvent, chip, error_banner, frame, label, link, matches, text_input, value,
};
use crate::i18n::{gramps, tr};
use crate::reorder::move_child;
use crate::theme;

/// A slot of the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Father,
    Mother,
    Child,
}

/// What the family editor asks besides saving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FamilyRequest {
    /// Make a new person for the slot, in the person editor.
    NewPerson(Slot),
    /// A father or mother was chosen: check for an existing family with the same parents (`check_for_existing_family`).
    ParentChosen,
    /// Open the D7 editor on one of the family's events, or on a new one.
    Event(Option<Handle>),
}

/// The family editor.
pub struct FamilyEditor {
    base: Family,
    /// The family is new (`added`): not in the tree yet.
    added: bool,
    /// The tree's people, "Surname, Given (ID)", for the pickers.
    people: Vec<(Handle, String)>,
    pub father: Option<(Handle, String)>,
    pub mother: Option<(Handle, String)>,
    pub relationship: i32,
    /// The children in order: their reference and label.
    pub children: Vec<(ChildRef, String)>,
    father_query: Entity<InputState>,
    mother_query: Entity<InputState>,
    child_query: Entity<InputState>,
    gramps_id: Entity<InputState>,
    events: Vec<(Handle, String)>,
    title: String,
    error: Option<(String, String)>,
}

impl EventEmitter<EditorEvent> for FamilyEditor {}
impl EventEmitter<FamilyRequest> for FamilyEditor {}

/// The relationship types offered, in `FamilyRelType`'s order.
pub const RELATIONSHIPS: [i32; 4] = [
    FamilyRelType::MARRIED,
    FamilyRelType::UNMARRIED,
    FamilyRelType::CIVIL_UNION,
    FamilyRelType::UNKNOWN,
];

/// A person's label in the pickers: "Surname, Given (ID)".
pub fn person_label(db: &DbGeneric, handle: &str) -> String {
    db.get_person_from_handle(handle)
        .ok()
        .map(|p| {
            let name = saga_calc::display_name::displayer()
                .display(&p)
                .unwrap_or_default();
            match p.get_gramps_id() {
                Some(id) => format!("{name} ({id})"),
                None => name,
            }
        })
        .unwrap_or_default()
}

impl FamilyEditor {
    /// An editor of `family`, of the tree or new; `people` are the tree's, labelled.
    pub fn new(
        db: &DbGeneric,
        mut family: Family,
        people: Vec<(Handle, String)>,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // `_local_init`: a new family gets its handle now.
        let added = family.handle.is_none();
        if added {
            family.handle = Some(saga_db::id::create_id());
        }
        let slot = |h: Option<&Handle>| h.map(|h| (h.clone(), person_label(db, h)));
        let children = family
            .get_child_ref_list()
            .iter()
            .filter_map(|r| Some((r.clone(), person_label(db, r.r#ref.as_ref()?))))
            .collect();
        let mut editor = FamilyEditor {
            father: slot(family.get_father_handle()),
            mother: slot(family.get_mother_handle()),
            relationship: family.get_relationship().value(),
            children,
            father_query: text_input(window, cx, "", tr("Search a person")),
            mother_query: text_input(window, cx, "", tr("Search a person")),
            child_query: text_input(window, cx, "", tr("Search a person")),
            gramps_id: text_input(
                window,
                cx,
                family
                    .get_gramps_id()
                    .map(String::as_str)
                    .unwrap_or_default(),
                gramps("ID"),
            ),
            events: Vec::new(),
            people,
            title,
            error: None,
            base: family,
            added,
        };
        editor.refresh_events(db);
        editor
    }

    /// Reload the family's events from the tree, after the D7 editor saved one.
    pub fn refresh_events(&mut self, db: &DbGeneric) {
        if let Some(handle) = &self.base.handle
            && !self.added
            && let Ok(family) = db.get_family_from_handle(handle)
        {
            self.base
                .set_event_ref_list(family.get_event_ref_list().clone());
        }
        self.events = self
            .base
            .get_event_ref_list()
            .iter()
            .filter_map(|r| {
                let handle = r.r#ref.clone()?;
                let event = db.get_event_from_handle(&handle).ok()?;
                let date = saga_date::datehandler::display(
                    saga_model::datebase::DateBase::get_date_object(&event),
                );
                Some((
                    handle,
                    format!("{} {date}", event.get_type()).trim().to_owned(),
                ))
            })
            .collect();
    }

    /// The family's handle, once in the tree.
    pub fn handle(&self) -> Option<Handle> {
        if self.added {
            None
        } else {
            self.base.handle.clone()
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

    /// Put a person in a slot: father, mother, or a new last child.
    pub fn set_person(
        &mut self,
        slot: Slot,
        person: Option<(Handle, String)>,
        cx: &mut Context<Self>,
    ) {
        match slot {
            Slot::Father => self.father = person,
            Slot::Mother => self.mother = person,
            Slot::Child => {
                if let Some((handle, label)) = person
                    && !self
                        .children
                        .iter()
                        .any(|(r, _)| r.r#ref.as_ref() == Some(&handle))
                {
                    let mut child_ref = ChildRef::new();
                    child_ref.r#ref = Some(handle);
                    self.children.push((child_ref, label));
                }
            }
        }
        if slot != Slot::Child {
            cx.emit(FamilyRequest::ParentChosen);
        }
        cx.notify();
    }

    /// Remove the child at `index`.
    pub fn remove_child(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.children.len() {
            self.children.remove(index);
            cx.notify();
        }
    }

    /// Move the child at `from` to `to` (`move_child`).
    pub fn move_child(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        if from >= self.children.len() || to >= self.children.len() {
            return;
        }
        let refs: Vec<ChildRef> = self.children.iter().map(|(r, _)| r.clone()).collect();
        let moved = move_child(&refs, from, to);
        let mut labels: Vec<(ChildRef, String)> = std::mem::take(&mut self.children);
        self.children = moved
            .into_iter()
            .map(|r| {
                let i = labels
                    .iter()
                    .position(|(c, _)| c.r#ref == r.r#ref)
                    .unwrap_or(0);
                let (_, label) = labels.remove(i);
                (r, label)
            })
            .collect();
        cx.notify();
    }

    /// Choose the relationship type.
    pub fn set_relationship(&mut self, value: i32, cx: &mut Context<Self>) {
        self.relationship = value;
        cx.notify();
    }

    /// The family as the editor shows it.
    pub fn family(&self, cx: &gpui::App) -> Family {
        let mut family = self.base.clone();
        family.set_father_handle(self.father.as_ref().map(|(h, _)| h.clone()));
        family.set_mother_handle(self.mother.as_ref().map(|(h, _)| h.clone()));
        family.set_relationship(FamilyRelType::from_value(self.relationship));
        family.set_child_ref_list(self.children.iter().map(|(r, _)| r.clone()).collect());
        let gid = value(&self.gramps_id, cx);
        family.set_gramps_id((!gid.trim().is_empty()).then(|| gid.trim().to_owned()));
        family
    }

    /// The people a picker leaves out: those already in the family.
    fn in_family(&self) -> Vec<&Handle> {
        self.father
            .iter()
            .chain(self.mother.iter())
            .map(|(h, _)| h)
            .chain(self.children.iter().filter_map(|(r, _)| r.r#ref.as_ref()))
            .collect()
    }

    fn render_picker(&self, slot: Slot, cx: &mut Context<Self>) -> impl IntoElement {
        let (name, query, key) = match slot {
            Slot::Father => ("father", &self.father_query, gramps("Father")),
            Slot::Mother => ("mother", &self.mother_query, gramps("Mother")),
            Slot::Child => ("child", &self.child_query, gramps("Child")),
        };
        let current = match slot {
            Slot::Father => self.father.clone(),
            Slot::Mother => self.mother.clone(),
            Slot::Child => None,
        };
        let skip = self.in_family();
        let found: Vec<(Handle, String)> = matches(&self.people, &value(query, cx), 12)
            .into_iter()
            .filter(|(h, _)| !skip.contains(&h))
            .take(6)
            .cloned()
            .collect();
        let mut list = div().flex().flex_col();
        for (i, (handle, text)) in found.into_iter().enumerate() {
            let choice = (handle, text.clone());
            let query = query.clone();
            list = list.child(
                div()
                    .id(gpui::ElementId::Name(format!("{name}-match-{i}").into()))
                    .role(Role::ListBoxOption)
                    .aria_label(text.clone())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_person(slot, Some(choice.clone()), cx);
                        query.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                    }))
                    .child(text),
            );
        }
        div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_2()
            .child(label(key))
            .when(slot != Slot::Child, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .text_color(rgb(if current.is_some() {
                                    theme::INK
                                } else {
                                    theme::MUTED
                                }))
                                .child(
                                    current
                                        .as_ref()
                                        .map_or_else(|| tr("Nobody"), |(_, l)| l.clone()),
                                ),
                        )
                        .when(current.is_some(), |d| {
                            d.child(link(format!("{name}-clear"), tr("Remove")).on_click(
                                cx.listener(move |this, _, _, cx| this.set_person(slot, None, cx)),
                            ))
                        }),
                )
            })
            .child(Input::new(query))
            .child(list)
            .child(
                link(format!("{name}-new"), tr("New person…")).on_click(
                    cx.listener(move |_, _, _, cx| cx.emit(FamilyRequest::NewPerson(slot))),
                ),
            )
    }
}

impl Render for FamilyEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut relationships = div().flex().flex_wrap().gap_2();
        for value in RELATIONSHIPS {
            relationships = relationships.child(
                chip(
                    format!("relationship-{value}"),
                    FamilyRelType::from_value(value).to_string(),
                    self.relationship == value,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.set_relationship(value, cx))),
            );
        }
        let count = self.children.len();
        let mut children = div()
            .id("family-children")
            .role(Role::List)
            .flex()
            .flex_col()
            .gap_1();
        for (i, (_, text)) in self.children.iter().enumerate() {
            children = children.child(
                div()
                    .id(("family-child", i))
                    .role(Role::ListItem)
                    .aria_label(text.clone())
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(theme::BG))
                    .child(div().flex_1().text_sm().child(format!("{}. {text}", i + 1)))
                    .when(i > 0, |d| {
                        d.child(link(format!("child-up-{i}"), "↑".into()).on_click(
                            cx.listener(move |this, _, _, cx| this.move_child(i, i - 1, cx)),
                        ))
                    })
                    .when(i + 1 < count, |d| {
                        d.child(link(format!("child-down-{i}"), "↓".into()).on_click(
                            cx.listener(move |this, _, _, cx| this.move_child(i, i + 1, cx)),
                        ))
                    })
                    .child(
                        link(format!("child-remove-{i}"), tr("Remove"))
                            .on_click(cx.listener(move |this, _, _, cx| this.remove_child(i, cx))),
                    ),
            );
        }
        let mut events = div().flex().flex_col().gap_1();
        if !self.added {
            for (i, (handle, line)) in self.events.iter().enumerate() {
                let handle = handle.clone();
                events = events.child(link(format!("family-event-{i}"), line.clone()).on_click(
                    cx.listener(move |_, _, _, cx| {
                        cx.emit(FamilyRequest::Event(Some(handle.clone())))
                    }),
                ));
            }
            events = events.child(
                link("family-event-new", tr("Add an event…"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(FamilyRequest::Event(None)))),
            );
        } else {
            events = events.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::MUTED))
                    .child(tr("Save the family to add its events.")),
            );
        }
        let header = div()
            .w(px(110.))
            .child(Input::new(&self.gramps_id))
            .into_any_element();
        let body = div()
            .flex()
            .flex_col()
            .gap_4()
            .children(error_banner(&self.error))
            .child(
                div()
                    .flex()
                    .gap_6()
                    .child(self.render_picker(Slot::Father, cx))
                    .child(self.render_picker(Slot::Mother, cx)),
            )
            .child(label(tr("Relationship type")))
            .child(relationships)
            .child(label(gramps("Children")))
            .child(children)
            .child(self.render_picker(Slot::Child, cx))
            .child(label(gramps("Events")))
            .child(events)
            .into_any_element();
        frame(self.title.clone(), header, body, self.added, cx)
    }
}
