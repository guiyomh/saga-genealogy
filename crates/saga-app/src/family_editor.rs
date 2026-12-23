//! The family editor (D17): port of gramps/gui/editors/editfamily.py (`EditFamily`): the father, the mother, the relationship type, Private, the tags and the Gramps ID; the children (`ChildEmbedList`: add a new or an existing child, remove, move up and down) with each child's relationship to the father and to the mother (`EditChildRef`, editchildref.py) and the columns of `ChildModel`; the tabs events, citations, attributes (`FamilyAttrEmbedList`), notes, media (`GalleryTab`) and LDS ordinances (`FamilyLdsEmbedList`) as counted sections. The events open in the D7 editor.
//!
//! A parent or child is chosen among the tree's people, or made new: the new person goes through the person editor, with the name Gramps guesses (`EditFamily.add_father_clicked`, `add_mother_clicked`, `ChildEmbedList.add_button_clicked`), and comes back here when saved. "Sort by birth" of the mockup orders the children by `ChildModel.column_birth_sort` (`saga_usecases::edit::children_by_birth`).

use std::collections::{HashMap, HashSet};

use gpui::{Context, Entity, EventEmitter, FontWeight, Role, Window, div, prelude::*, px, rgb};
use gpui_component::input::{Input, InputState};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::grampstype::GrampsType;
use saga_model::ldsord::LdsOrd;
use saga_model::mediaref::MediaRef;
use saga_model::notetype::NoteType;
use saga_model::primaryobj::BasicPrimaryObject;

use crate::editor::{
    EditorEvent, FieldRows, RefList, SectionRequest, Sections, TagField, chip, date_text,
    error_banner, frame, header, label, link, matches, parse_date, ref_section, section_card,
    summary, text_input, two_columns, value,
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
    /// A child was added: the workspace reads its columns (`refresh_children`).
    ChildAdded,
}

/// The columns of a child in `ChildModel`: name, gender, birth and death dates, Gramps ID, and the birth sort key.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChildRow {
    pub gender: String,
    pub birth: String,
    pub death: String,
    pub gramps_id: String,
    pub birth_sort: i64,
}

/// The columns of a child.
pub fn child_row(db: &DbGeneric, handle: &str) -> ChildRow {
    let Ok(person) = db.get_person_from_handle(handle) else {
        return ChildRow::default();
    };
    let date = |found: Option<saga_calc::utils_db::FallbackEvent>| {
        found
            .map(|f| date_text(saga_model::datebase::DateBase::get_date_object(&f.event)))
            .unwrap_or_default()
    };
    ChildRow {
        gender: saga_usecases::labels::gender_name(person.get_gender()),
        birth: date(
            saga_calc::utils_db::get_birth_or_fallback(db, &person, None)
                .ok()
                .flatten(),
        ),
        death: date(
            saga_calc::utils_db::get_death_or_fallback(db, &person, None)
                .ok()
                .flatten(),
        ),
        gramps_id: person.get_gramps_id().cloned().unwrap_or_default(),
        birth_sort: saga_usecases::edit::birth_sort_value(db, &person),
    }
}

/// The relationships of a child to a parent, in the order a click goes through them (`ChildRefType`).
pub const CHILD_RELATIONS: [i32; 7] = [
    ChildRefType::BIRTH,
    ChildRefType::ADOPTED,
    ChildRefType::STEPCHILD,
    ChildRefType::SPONSORED,
    ChildRefType::FOSTER,
    ChildRefType::UNKNOWN,
    ChildRefType::NONE,
];

/// The relationship after `current` in [`CHILD_RELATIONS`]; a custom one goes to Birth.
pub fn next_relation(current: &ChildRefType) -> ChildRefType {
    let next = CHILD_RELATIONS
        .iter()
        .position(|v| *v == current.value() && !current.is_custom())
        .map_or(ChildRefType::BIRTH, |i| {
            CHILD_RELATIONS[(i + 1) % CHILD_RELATIONS.len()]
        });
    ChildRefType::from_value(next)
}

fn attr_get(a: &Attribute) -> Vec<String> {
    vec![a.r#type.to_string(), a.value.clone()]
}
fn attr_set(a: &mut Attribute, v: &[String]) {
    a.r#type = AttributeType::from_string(v[0].trim());
    a.value = v[1].clone();
}
fn lds_get(o: &LdsOrd) -> Vec<String> {
    vec![date_text(&o.date), o.get_temple().to_owned()]
}
fn lds_set(o: &mut LdsOrd, v: &[String]) {
    o.date = parse_date(&v[0]);
    o.set_temple(v[1].trim());
}
fn add_attribute(this: &mut FamilyEditor, window: &mut Window, cx: &mut Context<FamilyEditor>) {
    this.attributes.push(Attribute::new(), None, window, cx);
}
fn add_lds(this: &mut FamilyEditor, window: &mut Window, cx: &mut Context<FamilyEditor>) {
    // `EditFamilyLdsOrd`: a family has only the sealing to a spouse.
    let mut ord = LdsOrd::new();
    ord.set_type(LdsOrd::SEAL_TO_SPOUSE);
    let label = ord.type2str();
    this.lds.push(ord, Some(label), window, cx);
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
    pub private: bool,
    /// The children in order: their reference and label.
    pub children: Vec<(ChildRef, String)>,
    rows: HashMap<Handle, ChildRow>,
    father_query: Entity<InputState>,
    mother_query: Entity<InputState>,
    child_query: Entity<InputState>,
    gramps_id: Entity<InputState>,
    events: Vec<(Handle, String)>,
    /// The events removed in the editor, kept out when the events are read again.
    removed_events: HashSet<Handle>,
    tags: TagField,
    /// Citations, notes and media.
    refs: Vec<RefList>,
    pub attributes: FieldRows<Attribute>,
    pub lds: FieldRows<LdsOrd>,
    open: HashSet<&'static str>,
    title: String,
    error: Option<(String, String)>,
}

impl EventEmitter<EditorEvent> for FamilyEditor {}
impl EventEmitter<FamilyRequest> for FamilyEditor {}
impl EventEmitter<SectionRequest> for FamilyEditor {}

impl Sections for FamilyEditor {
    fn ref_lists(&mut self) -> &mut Vec<RefList> {
        &mut self.refs
    }
    fn tag_field(&mut self) -> &mut TagField {
        &mut self.tags
    }
}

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
        let mut citations = RefList::new(
            db,
            ObjKey::Citation,
            tr("Source Citations"),
            &family.citation_list,
            window,
            cx,
        );
        citations.note_type = 0;
        let mut notes = RefList::new(
            db,
            ObjKey::Note,
            gramps("Notes"),
            &family.note_list,
            window,
            cx,
        );
        notes.note_type = NoteType::FAMILY;
        let media: Vec<Handle> = family
            .media_list
            .iter()
            .filter_map(|r| r.r#ref.clone())
            .collect();
        let gallery = RefList::new(db, ObjKey::Media, tr("Gallery"), &media, window, cx);
        let lds_labels = family.lds_ord_list.iter().map(LdsOrd::type2str).collect();
        let mut editor = FamilyEditor {
            father: slot(family.get_father_handle()),
            mother: slot(family.get_mother_handle()),
            relationship: family.get_relationship().value(),
            private: family.private,
            children,
            rows: HashMap::new(),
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
            removed_events: HashSet::new(),
            tags: TagField::new(db, &family.tag_list, window, cx),
            refs: vec![citations, notes, gallery],
            attributes: FieldRows::new(
                vec![gramps("Attribute"), gramps("Value")],
                &family.attribute_list,
                None,
                attr_get,
                attr_set,
                window,
                cx,
            ),
            lds: FieldRows::new(
                vec![gramps("Date"), gramps("Temple")],
                &family.lds_ord_list,
                Some(lds_labels),
                lds_get,
                lds_set,
                window,
                cx,
            ),
            open: HashSet::new(),
            people,
            title,
            error: None,
            base: family,
            added,
        };
        editor.refresh_events(db);
        editor.refresh_children(db);
        editor
    }

    /// Reload the family's events from the tree, after the D7 editor saved one; the events removed here stay out.
    pub fn refresh_events(&mut self, db: &DbGeneric) {
        if let Some(handle) = &self.base.handle
            && !self.added
            && let Ok(family) = db.get_family_from_handle(handle)
        {
            let refs: Vec<EventRef> = family
                .get_event_ref_list()
                .iter()
                .filter(|r| {
                    r.r#ref
                        .as_ref()
                        .is_none_or(|h| !self.removed_events.contains(h))
                })
                .cloned()
                .collect();
            self.base.set_event_ref_list(refs);
        }
        self.events = self
            .base
            .get_event_ref_list()
            .iter()
            .filter_map(|r| {
                let handle = r.r#ref.clone()?;
                let event = db.get_event_from_handle(&handle).ok()?;
                let date = date_text(saga_model::datebase::DateBase::get_date_object(&event));
                Some((
                    handle,
                    format!("{} {date}", event.get_type()).trim().to_owned(),
                ))
            })
            .collect();
    }

    /// Read the columns of the children (`ChildModel`).
    pub fn refresh_children(&mut self, db: &DbGeneric) {
        for (r, _) in &self.children {
            if let Some(h) = &r.r#ref
                && !self.rows.contains_key(h)
            {
                self.rows.insert(h.clone(), child_row(db, h));
            }
        }
    }

    /// The columns of a child, once read.
    pub fn child_row(&self, handle: &str) -> Option<&ChildRow> {
        self.rows.get(handle)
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
                    cx.emit(FamilyRequest::ChildAdded);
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

    /// "Sort by birth": the children by the birth sort key of `ChildModel`, stable.
    pub fn sort_by_birth(&mut self, cx: &mut Context<Self>) {
        let rows = &self.rows;
        self.children.sort_by_key(|(r, _)| {
            r.r#ref
                .as_ref()
                .and_then(|h| rows.get(h))
                .map_or(0, |row| row.birth_sort)
        });
        cx.notify();
    }

    /// The next relationship of the child at `index` to its father (`father`) or mother (`EditChildRef`).
    pub fn cycle_relation(&mut self, index: usize, father: bool, cx: &mut Context<Self>) {
        if let Some((r, _)) = self.children.get_mut(index) {
            if father {
                r.set_father_relation(next_relation(r.get_father_relation()));
            } else {
                r.set_mother_relation(next_relation(r.get_mother_relation()));
            }
            cx.notify();
        }
    }

    /// Set the relationships of the child at `index` (`EditChildRef`).
    pub fn set_relations(
        &mut self,
        index: usize,
        father: ChildRefType,
        mother: ChildRefType,
        cx: &mut Context<Self>,
    ) {
        if let Some((r, _)) = self.children.get_mut(index) {
            r.set_father_relation(father);
            r.set_mother_relation(mother);
            cx.notify();
        }
    }

    /// Choose the relationship type.
    pub fn set_relationship(&mut self, value: i32, cx: &mut Context<Self>) {
        self.relationship = value;
        cx.notify();
    }

    /// Remove one of the family's events (`EventEmbedList.del_button_clicked`).
    pub fn remove_event(&mut self, handle: &Handle, cx: &mut Context<Self>) {
        self.removed_events.insert(handle.clone());
        self.events.retain(|(h, _)| h != handle);
        let refs: Vec<EventRef> = self
            .base
            .get_event_ref_list()
            .iter()
            .filter(|r| r.r#ref.as_ref() != Some(handle))
            .cloned()
            .collect();
        self.base.set_event_ref_list(refs);
        cx.notify();
    }

    /// The family as the editor shows it.
    pub fn family(&self, cx: &gpui::App) -> Family {
        let mut family = self.base.clone();
        family.set_father_handle(self.father.as_ref().map(|(h, _)| h.clone()));
        family.set_mother_handle(self.mother.as_ref().map(|(h, _)| h.clone()));
        family.set_relationship(FamilyRelType::from_value(self.relationship));
        family.set_child_ref_list(self.children.iter().map(|(r, _)| r.clone()).collect());
        family.private = self.private;
        family.tag_list = self.tags.chosen.clone();
        family.citation_list = self.refs[0].handles();
        family.note_list = self.refs[1].handles();
        let old = std::mem::take(&mut family.media_list);
        family.media_list = self.refs[2]
            .handles()
            .into_iter()
            .map(|h| {
                old.iter()
                    .find(|r| r.r#ref.as_ref() == Some(&h))
                    .cloned()
                    .unwrap_or_else(|| MediaRef {
                        r#ref: Some(h),
                        ..Default::default()
                    })
            })
            .collect();
        family.attribute_list = self.attributes.items(cx);
        family.lds_ord_list = self.lds.items(cx);
        let gid = value(&self.gramps_id, cx);
        family.set_gramps_id((!gid.trim().is_empty()).then(|| gid.trim().to_owned()));
        family
    }

    fn toggle(&mut self, key: &'static str) {
        if !self.open.remove(key) {
            self.open.insert(key);
        }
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
            Slot::Father => ("father", &self.father_query, tr("Father/partner1")),
            Slot::Mother => ("mother", &self.mother_query, tr("Mother/partner2")),
            Slot::Child => ("child", &self.child_query, tr("Existing child…")),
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
                link(
                    format!("{name}-new"),
                    if slot == Slot::Child {
                        tr("New child…")
                    } else {
                        tr("New person…")
                    },
                )
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(FamilyRequest::NewPerson(slot)))),
            )
    }

    fn render_children(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.children.len();
        // Fixed columns that do not shrink: a narrow editor scrolls the table sideways.
        let cell = |text: String, w: f32| div().w(px(w)).flex_none().text_sm().child(text);
        let head = |text: String, w: f32| {
            div()
                .w(px(w))
                .flex_none()
                .text_size(px(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::MUTED))
                .child(text)
        };
        let mut table = div()
            .id("family-children")
            .role(Role::List)
            .overflow_x_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .px_2()
                    .child(head("#".into(), 18.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(120.))
                            .child(head(gramps("Name"), 120.)),
                    )
                    .child(head(gramps("Gender"), 50.))
                    .child(head(tr("Paternal"), 70.))
                    .child(head(tr("Maternal"), 70.))
                    .child(head(tr("Birth Date"), 80.))
                    .child(head(tr("Death Date"), 80.))
                    .child(head(gramps("ID"), 80.))
                    .child(div().w(px(90.))),
            );
        for (i, (child_ref, text)) in self.children.iter().enumerate() {
            let row = child_ref
                .r#ref
                .as_ref()
                .and_then(|h| self.rows.get(h))
                .cloned()
                .unwrap_or_default();
            table =
                table.child(
                    div()
                        .id(("family-child", i))
                        .role(Role::ListItem)
                        .aria_label(text.clone())
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .bg(rgb(theme::BG))
                        .child(cell(format!("{}", i + 1), 18.))
                        .child(div().flex_1().min_w(px(120.)).text_sm().child(text.clone()))
                        .child(cell(row.gender, 50.))
                        .child(
                            div().w(px(70.)).child(
                                link(
                                    format!("child-frel-{i}"),
                                    child_ref.get_father_relation().to_string(),
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| this.cycle_relation(i, true, cx),
                                )),
                            ),
                        )
                        .child(
                            div().w(px(70.)).child(
                                link(
                                    format!("child-mrel-{i}"),
                                    child_ref.get_mother_relation().to_string(),
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| this.cycle_relation(i, false, cx),
                                )),
                            ),
                        )
                        .child(cell(row.birth, 80.))
                        .child(cell(row.death, 80.))
                        .child(cell(row.gramps_id, 80.))
                        .child(
                            div()
                                .w(px(90.))
                                .flex()
                                .gap_2()
                                .when(i > 0, |d| {
                                    d.child(link(format!("child-up-{i}"), "↑".into()).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.move_child(i, i - 1, cx)
                                        }),
                                    ))
                                })
                                .when(i + 1 < count, |d| {
                                    d.child(link(format!("child-down-{i}"), "↓".into()).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.move_child(i, i + 1, cx)
                                        }),
                                    ))
                                })
                                .child(link(format!("child-remove-{i}"), tr("Remove")).on_click(
                                    cx.listener(move |this, _, _, cx| this.remove_child(i, cx)),
                                )),
                        ),
                );
        }
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(label(format!("{} · {count}", gramps("Children"))))
                    .child(div().flex_1())
                    .child(
                        link("children-sort", tr("Sort by birth"))
                            .on_click(cx.listener(|this, _, _, cx| this.sort_by_birth(cx))),
                    ),
            )
            .child(table)
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr(
                        "Click a relationship to the father or mother to change it: Birth, Adopted, Stepchild, Sponsored, Foster, Unknown…",
                    )),
            )
    }

    fn render_right(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut events = div().flex().flex_col().gap_1();
        if !self.added {
            for (i, (handle, line)) in self.events.iter().enumerate() {
                let open = handle.clone();
                let gone = handle.clone();
                events = events.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(div().flex_1().child(
                            link(format!("family-event-{i}"), line.clone()).on_click(cx.listener(
                                move |_, _, _, cx| {
                                    cx.emit(FamilyRequest::Event(Some(open.clone())))
                                },
                            )),
                        ))
                        .child(
                            link(format!("family-event-remove-{i}"), tr("Remove")).on_click(
                                cx.listener(move |this, _, _, cx| this.remove_event(&gone, cx)),
                            ),
                        ),
                );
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
        let attributes = self.attributes.render(
            "attributes",
            |this: &mut Self| &mut this.attributes,
            Some(add_attribute),
            cx,
        );
        let lds = self
            .lds
            .render("lds", |this: &mut Self| &mut this.lds, Some(add_lds), cx);
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(label(tr("Attached to the family")))
            .child(section_card(
                "events",
                gramps("Events"),
                summary(self.events.iter().map(|(_, l)| l.as_str())),
                self.events.len(),
                self.open.contains("events"),
                |this: &mut Self| this.toggle("events"),
                Some(events.into_any_element()),
                cx,
            ))
            .child(ref_section(&self.refs[0], 0, cx))
            .child(section_card(
                "attributes",
                gramps("Attributes"),
                self.attributes.summary(cx),
                self.attributes.len(),
                self.open.contains("attributes"),
                |this: &mut Self| this.toggle("attributes"),
                Some(attributes),
                cx,
            ))
            .child(ref_section(&self.refs[1], 1, cx))
            .child(ref_section(&self.refs[2], 2, cx))
            .child(section_card(
                "lds",
                tr("LDS"),
                self.lds.summary(cx),
                self.lds.len(),
                self.open.contains("lds"),
                |this: &mut Self| this.toggle("lds"),
                Some(lds),
                cx,
            ))
            .into_any_element()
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
        let left = div()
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
            .child(self.render_children(cx))
            .child(self.render_picker(Slot::Child, cx))
            .child(self.tags.render(cx))
            .into_any_element();
        let right = self.render_right(cx);
        let head = header(
            self.private,
            &self.gramps_id,
            |this: &mut Self| this.private = !this.private,
            cx,
        );
        frame(
            self.title.clone(),
            head,
            two_columns(left, right),
            self.added,
            cx,
        )
    }
}
