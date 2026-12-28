//! The fields of a report's form, and what a change in them does.

use gpui::prelude::*;
use gpui::{Context, Window};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use saga_calc::pyvalue::PyValue;
use saga_reports::menu::OptionKind;

use crate::reports::model as reports;
use crate::reports::view::ReportsView;
use crate::reports::view::values::{number_text, parse_number};

impl ReportsView {
    /// The fields of the options typed in.
    pub(super) fn make_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.form else {
            return;
        };
        let mut fields = Vec::new();
        let mut texts = Vec::new();
        let mut surnames = Vec::new();
        for (_, names) in form.categories() {
            for name in names {
                let Some(option) = form.option(&name) else {
                    continue;
                };
                match option.kind {
                    OptionKind::String | OptionKind::Number { .. } | OptionKind::Color => {
                        fields.push((name, number_text(option.get_value())));
                    }
                    OptionKind::Text => texts.push((name, reports::text_lines(option.get_value()))),
                    OptionKind::SurnameColor => {
                        for (surname, color) in reports::surname_colors(option.get_value()) {
                            surnames.push((name.clone(), surname, color));
                        }
                    }
                    _ => {}
                }
            }
        }
        for (name, text) in fields {
            let state = cx.new(|cx| InputState::new(window, cx).default_value(text));
            let key = name.clone();
            cx.subscribe(&state, move |this, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    this.field_changed(&key, cx);
                }
            })
            .detach();
            self.fields.insert(name, state);
        }
        for (name, text) in texts {
            let state = cx.new(|cx| TextareaState::new(window, cx).rows(4).default_value(text));
            let key = name.clone();
            cx.subscribe(&state, move |this, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    let text = state.read(cx).value().to_string();
                    this.apply(&key, reports::text_value(&text), cx);
                }
            })
            .detach();
            self.texts.insert(name, state);
        }
        for (name, surname, color) in surnames {
            self.add_surname_field(&name, &surname, &color, window, cx);
        }
    }

    pub(super) fn add_surname_field(
        &mut self,
        name: &str,
        surname: &str,
        color: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = cx.new(|cx| InputState::new(window, cx).default_value(color.to_owned()));
        let key = (name.to_owned(), surname.to_owned());
        let event_key = key.clone();
        cx.subscribe(&state, move |this, state, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                let text = state.read(cx).value().to_string();
                if crate::preferences::settings::parse_hex(&text).is_some() {
                    this.set_surname_color(&event_key.0, &event_key.1, &text, cx);
                }
            }
        })
        .detach();
        self.surname_fields.insert(key, state);
    }

    /// A field changed: its value, if the option takes it.
    fn field_changed(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(state) = self.fields.get(name) else {
            return;
        };
        let text = state.read(cx).value().to_string();
        let Some(option) = self.form.as_ref().and_then(|f| f.option(name)) else {
            return;
        };
        let value = match &option.kind {
            OptionKind::String => Some(PyValue::Str(text)),
            OptionKind::Color => crate::preferences::settings::parse_hex(&text)
                .map(|v| PyValue::Str(format!("#{v:06x}"))),
            OptionKind::Number { min, max, .. } => {
                parse_number(&text, option.get_value(), min, max)
            }
            _ => None,
        };
        if let Some(value) = value {
            self.apply(name, value, cx);
        }
    }

    fn set_surname_color(
        &mut self,
        name: &str,
        surname: &str,
        color: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(option) = self.form.as_ref().and_then(|f| f.option(name)) else {
            return;
        };
        let mut pairs = reports::surname_colors(option.get_value());
        for pair in pairs.iter_mut().filter(|(s, _)| s == surname) {
            pair.1 = color.to_owned();
        }
        self.apply(name, reports::surname_colors_value(&pairs), cx);
    }

    /// Give an option a value, then save.
    pub fn apply(&mut self, name: &str, value: PyValue, cx: &mut Context<Self>) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        if form
            .option(name)
            .is_some_and(|o| o.get_value().py_eq(&value))
        {
            return;
        }
        form.set_value(name, value);
        self.save(cx);
        cx.notify();
    }

    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        if self.books.item.is_some() {
            self.save_item(cx);
            return;
        }
        if let Some(form) = self.form.as_mut() {
            self.save_error = form
                .save()
                .err()
                .map(|e| format!("{}: {e}", self.options_file));
        }
        self.refresh_layout(cx);
    }

    /// "Reset": the defaults again, then saved.
    pub fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut form) = self.form.take() else {
            return;
        };
        self.with_tree(cx, |db, active| form.reset(db, active));
        self.form = Some(form);
        self.fields.clear();
        self.surname_fields.clear();
        self.texts.clear();
        self.make_fields(window, cx);
        self.save(cx);
        cx.notify();
    }
}
