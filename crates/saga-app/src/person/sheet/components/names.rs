//! The names, the associations and the notes, at the end of the sheet.

use gpui::{AnyElement, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb};
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
use crate::person::sheet::components::actions::SheetEdit;
use crate::person::sheet::components::layout::{edit_button, part};
use crate::person::sheet::components::people::person_link;
use crate::person::sheet::model::PersonSheet;
use crate::ui::click::Navigate;
use crate::ui::selectable::selectable;
use crate::ui::text::{caption, linked_text, small_text, text_action};
use crate::ui::{colors, theme};

/// The names, : the type, the name, then its date and where it appears; each has its edit button, and "+ Name" adds one. `form` is the open name form (`crate::person::name_form`), with the index of the name it edits (`None` for a new one): it takes the place of that name.
pub(crate) fn render_names(
    sheet: &PersonSheet,
    edit: Option<&SheetEdit>,
    form: Option<(Option<usize>, AnyElement)>,
) -> impl IntoElement {
    let (form_at, mut form) = match form {
        Some((at, element)) => (Some(at), Some(element)),
        None => (None, None),
    };
    let add = edit.filter(|_| form_at.is_none()).map(|edit| {
        text_action("sheet-add-name", tr("+ Name"), (edit.name)(None)).into_any_element()
    });
    let mut names = part("sheet-names", tr("Names"), add.into_iter().collect());
    for (i, name) in sheet.names.iter().enumerate() {
        if form_at == Some(Some(i))
            && let Some(form) = form.take()
        {
            names = names.child(form);
            continue;
        }
        let detail = [name.source.clone(), name.date.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        names = names.child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .py_1p5()
                .border_b_1()
                .border_color(rgb(0xeceeec))
                .child(
                    div()
                        .w(px(150.))
                        .flex_none()
                        .child(caption(name.type_name.clone())),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .gap_x_1()
                        .text_size(px(14.))
                        .child(
                            div()
                                .text_color(rgb(theme::INK))
                                .when(name.primary, |d| d.font_weight(FontWeight::SEMIBOLD))
                                .child(selectable(format!("name-{i}"), name.name.clone())),
                        )
                        .when(!detail.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_color(rgb(colors::TEXT_2))
                                    .child(format!("· {detail}")),
                            )
                        }),
                )
                .children(edit.filter(|_| form_at.is_none()).map(|edit| {
                    edit_button(
                        SharedString::from(format!("sheet-edit-name-{i}")),
                        tr("Edit the name"),
                        (edit.name)(Some(i)),
                    )
                })),
        );
    }
    if let Some(form) = form {
        names = names.child(form);
    }
    names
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
