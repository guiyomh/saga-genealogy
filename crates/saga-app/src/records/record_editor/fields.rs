//! The fields of the editor, and the type of the record.

use gpui::prelude::*;
use gpui::{Context, Role, div, px, rgb};
use gpui_component::input::Input;
use saga_model::SagaType;
use saga_model::notetype::NoteType;
use saga_model::placetype::PlaceType;
use saga_model::repotype::RepositoryType;

use crate::i18n::{gramps, tr};
use crate::records::record_editor::{
    NOTE_TYPES, PLACE_TYPES, REPOSITORY_TYPES, Record, RecordEditor,
};
use crate::ui::form::{chip, label, value};
use crate::ui::theme;

impl RecordEditor {
    pub(super) fn render_fields(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut body = div().flex().flex_col().gap_3();
        for (index, (name, caption, state)) in self.fields.iter().enumerate() {
            // The page of a citation and the number of its record are on one line.
            if *name == "number" {
                continue;
            }
            if *name == "page"
                && let Some((_, number_caption, number)) = self.fields.get(index + 1)
            {
                body = body.child(
                    div()
                        .flex()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .flex_1()
                                .min_w_0()
                                .child(label(caption.clone()))
                                .child(Input::new(state)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .w(px(180.))
                                .flex_none()
                                .child(label(number_caption.clone()))
                                .child(Input::new(number)),
                        ),
                );
                // With a number, what Gramps shows as the page is not what is typed in the first field.
                if !value(number, cx).trim().is_empty() {
                    body = body.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .child(tr("Saved as: %s").replace("%s", &self.record_page(cx))),
                    );
                }
                continue;
            }
            body = body.child(label(caption.clone())).child(Input::new(state));
            if *name == "name" && matches!(self.base, Record::Place(_)) {
                body = body.child(self.render_suggest(cx));
            }
            let shown = value(state, cx);
            let note = match *name {
                "latitude" => saga_usecases::edit::latitude_error(shown.trim()),
                "longitude" => saga_usecases::edit::longitude_error(shown.trim()),
                _ => None,
            };
            body = body.when_some(note, |d, line| {
                d.child(
                    div()
                        .id(gpui::ElementId::Name(format!("record-{name}-note").into()))
                        .role(Role::Status)
                        .aria_label(line.clone())
                        .text_size(px(13.))
                        .text_color(rgb(0x8a1f1f))
                        .child(line),
                )
            });
        }
        if let Some(date) = &self.date {
            body = body.child(label(gramps("Date"))).child(date.clone());
        }
        let types = self.types();
        if !types.is_empty() {
            let mut row = div().flex().flex_wrap().gap_2();
            if matches!(self.base, Record::Place(_)) && !self.custom_kind.is_empty() {
                row = row.child(
                    chip(
                        "record-type-custom",
                        self.custom_kind.clone(),
                        self.kind == PlaceType::CUSTOM,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.kind = PlaceType::CUSTOM;
                        cx.notify();
                    })),
                );
            }
            for &value in types {
                row = row.child(
                    chip(
                        format!("record-type-{value}"),
                        self.type_name(value),
                        self.kind == value,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.kind = value;
                        cx.notify();
                    })),
                );
            }
            body = body.child(label(gramps("Type"))).child(row);
        }
        body
    }

    pub(super) fn field(&self, name: &str, cx: &gpui::App) -> String {
        self.fields
            .iter()
            .find(|(n, _, _)| *n == name)
            .map(|(_, _, s)| value(s, cx))
            .unwrap_or_default()
    }

    pub(super) fn types(&self) -> &'static [i32] {
        match self.base {
            Record::Place(_) => &PLACE_TYPES,
            Record::Repository(_) => &REPOSITORY_TYPES,
            Record::Note(_) => &NOTE_TYPES,
            _ => &[],
        }
    }

    pub(super) fn type_name(&self, value: i32) -> String {
        match self.base {
            Record::Place(_) => PlaceType::from_value(value).to_string(),
            Record::Repository(_) => RepositoryType::from_value(value).to_string(),
            _ => NoteType::from_value(value).to_string(),
        }
    }

    pub(super) fn toggle(&mut self, key: &'static str) {
        if !self.open.remove(key) {
            self.open.insert(key);
        }
    }
}
