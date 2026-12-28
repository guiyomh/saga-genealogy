//! The sections that the editors share: the lists of objects referred to, the tags, what refers to the object.

use gpui::prelude::*;
use gpui::{Context, Entity, EventEmitter, FontWeight, Role, Stateful, Window, div, px, rgb};
use gpui_component::input::{Input, InputState};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
use crate::records::editor::choices::{
    class_label, class_of, matches, object_choices, object_label, summary,
};
use crate::records::editor::frame::EditorEvent;
use crate::records::editor::picker::Picker;
use crate::ui::form::{chip, label, link, text_input, value};
use crate::ui::theme;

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

/// The "Private" toggle of the header (`PrivacyButton`).
pub fn private_chip(on: bool) -> Stateful<gpui::Div> {
    chip("editor-private", gramps("Private"), on).role(Role::CheckBox)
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
