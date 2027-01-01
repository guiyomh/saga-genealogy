//! The other names, in the head of the sheet; the associations and the notes, at its end.

use gpui::{AnyElement, FontWeight, Role, SharedString, Stateful, div, prelude::*, px, rgb};
use gpui_component::tooltip::Tooltip;
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
use crate::person::sheet::components::actions::{NamesFrame, SheetEdit};
use crate::person::sheet::components::layout::{edit_button, part};
use crate::person::sheet::components::people::person_link;
use crate::person::sheet::model::{NameLine, PersonSheet};
use crate::ui::click::Navigate;
use crate::ui::selectable::selectable;
use crate::ui::text::{linked_text, small_text, text_action};
use crate::ui::{colors, theme};

/// How many other names the sheet shows before the rest waits behind a link.
const SHOWN: usize = 3;

/// "+ Other name", after the tags; not while a name is edited.
pub(crate) fn add_name(edit: Option<&SheetEdit>, names: &NamesFrame) -> Option<AnyElement> {
    let edit = edit.filter(|_| names.form.is_none())?;
    Some(text_action("sheet-add-name", tr("+ Other name"), (edit.name)(None)).into_any_element())
}

/// The other names, a line each: the type, the name, then its date and where it appears, and its edit button. The name form takes the place of the name it edits, or comes last for a new one. `None` without any.
pub(crate) fn render_other_names(
    sheet: &PersonSheet,
    edit: Option<&SheetEdit>,
    names: NamesFrame,
) -> Option<impl IntoElement> {
    let NamesFrame { form, open, toggle } = names;
    let (form_at, mut form) = match form {
        Some((at, element)) => (Some(at), Some(element)),
        None => (None, None),
    };
    let listed: Vec<(usize, &NameLine)> = sheet
        .names
        .iter()
        .enumerate()
        .filter(|(_, name)| name.listed)
        .collect();
    if listed.is_empty() && form.is_none() {
        return None;
    }
    let hidden = listed.len().saturating_sub(SHOWN);
    let shown = if open { listed.len() } else { SHOWN };
    let mut lines = div()
        .id("sheet-other-names")
        .debug_selector(|| "sheet-other-names".to_owned())
        .role(Role::Group)
        .aria_label(tr("Other names"))
        .flex()
        .flex_col()
        .pb_1();
    for &(i, name) in listed.iter().take(shown) {
        if form_at == Some(Some(i))
            && let Some(form) = form.take()
        {
            lines = lines.child(form);
            continue;
        }
        let edit = edit.filter(|_| form_at.is_none()).map(|edit| {
            edit_button(
                SharedString::from(format!("sheet-edit-name-{i}")),
                tr("Edit the name"),
                (edit.name)(Some(i)),
            )
        });
        lines = lines.child(name_line(i, name, edit));
    }
    if hidden > 0 {
        let text = match (open, hidden) {
            (true, _) => tr("Show fewer names"),
            (false, 1) => tr("See the other name"),
            (false, _) => tr("See the %s other names").replace("%s", &hidden.to_string()),
        };
        lines = lines.child(
            div()
                .flex()
                .child(text_action("sheet-more-names", text, toggle)),
        );
    }
    Some(lines.children(form))
}

/// The line of a name; `edit` is its button. Without room beside the type, the name goes under it; the date and the source keep to one line, whole in their tooltip.
fn name_line(index: usize, name: &NameLine, edit: Option<impl IntoElement>) -> impl IntoElement {
    let detail = [name.date.as_str(), name.source.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let detail = (!detail.is_empty()).then(|| {
        let whole = SharedString::from(detail.clone());
        div()
            .id(SharedString::from(format!("sheet-name-detail-{index}")))
            .min_w_0()
            .max_w_full()
            .truncate()
            .text_color(rgb(colors::MUTED_2))
            .tooltip(move |window, cx| Tooltip::new(whole.clone()).build(window, cx))
            .child(format!("· {detail}"))
    });
    div()
        .debug_selector(move || format!("sheet-other-name-{index}"))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_2()
        .min_h(px(26.))
        .child(
            div()
                .w(px(88.))
                .flex_none()
                .child(small_text(name.type_name.clone())),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(140.))
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .gap_x_1()
                        .text_size(px(15.))
                        .line_height(px(22.))
                        .child(
                            div()
                                .min_w_0()
                                .max_w_full()
                                .text_color(rgb(theme::INK))
                                .font_weight(FontWeight::MEDIUM)
                                .child(selectable(format!("name-{index}"), name.name.clone())),
                        )
                        .children(detail),
                )
                .children(edit),
        )
}

/// The associations; with `edit`, each has its edit button and "+ Association" adds one. `form` is the open association form (`crate::person::association_form`), with the index of the association it edits (`None` for a new one): it takes the place of that association, or comes last.
pub(crate) fn render_associations(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
    form: Option<(Option<usize>, AnyElement)>,
) -> Option<Stateful<gpui::Div>> {
    if sheet.associations.is_empty() && edit.is_none() {
        return None;
    }
    let (form_at, mut form) = match form {
        Some((at, element)) => (Some(at), Some(element)),
        None => (None, None),
    };
    let add = edit.filter(|_| form_at.is_none()).map(|edit| {
        text_action(
            "sheet-add-association",
            tr("+ Association"),
            (edit.association)(None),
        )
        .into_any_element()
    });
    let mut associations = part(
        "sheet-associations",
        tr("Associations"),
        add.into_iter().collect(),
    );
    for (i, association) in sheet.associations.iter().enumerate() {
        if form_at == Some(Some(association.index))
            && let Some(form) = form.take()
        {
            associations = associations.child(form);
            continue;
        }
        let index = association.index;
        associations = associations.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_2()
                .rounded(px(10.))
                .bg(rgb(colors::SUBTLE))
                .text_size(px(14.))
                .child(
                    div()
                        .text_color(rgb(colors::MUTED_2))
                        .child(association.relation.clone()),
                )
                .child(person_link(
                    SharedString::from(format!("assoc{i}")),
                    &association.person,
                    nav,
                ))
                .child(div().flex_1())
                .children(edit.filter(|_| form_at.is_none()).map(|edit| {
                    edit_button(
                        SharedString::from(format!("sheet-edit-association-{i}")),
                        tr("Edit the association"),
                        (edit.association)(Some(index)),
                    )
                })),
        );
    }
    if let Some(form) = form {
        associations = associations.child(form);
    }
    Some(associations)
}

pub(crate) fn render_notes(
    sheet: &PersonSheet,
    edit: Option<&SheetEdit>,
) -> Option<impl IntoElement> {
    if sheet.notes.is_empty() && edit.is_none() {
        return None;
    }
    let mut notes = part(
        "sheet-notes",
        gramps("Notes"),
        edit.map(|edit| {
            text_action("sheet-add-note-link", tr("+ Note"), (edit.person)()).into_any_element()
        })
        .into_iter()
        .collect(),
    );
    if sheet.notes.is_empty() {
        notes = notes.child(small_text(tr("No note yet.")));
    }
    for (i, note) in sheet.notes.iter().enumerate() {
        notes = notes.child(
            div()
                .text_size(px(14.))
                .line_height(px(21.))
                .text_color(rgb(colors::TEXT_2))
                .child(linked_text(
                    SharedString::from(format!("sheet-note-{i}")),
                    note.clone(),
                )),
        );
    }
    Some(notes)
}
