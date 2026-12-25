//! The drawing of the page that edits a person (`crate::person_editor`): the bar with Cancel and Save, the parts of the form in one card that scrolls, and the list of the parts beside it. Over another editor, the form is drawn in the frame of the editors instead.

use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use gpui_component::input::Input;
use saga_model::person::Person;

use crate::editor::{chip, error_banner, frame};
use crate::form_page::{
    FormPage, action, column, field, folded_title, render_block, render_note, row, small_field,
    wrap,
};
use crate::i18n::{gramps, tr};
use crate::person_editor::{BIRTH, DEATH, PersonEditor};
use crate::sheet_view::title_of_size;

impl PersonEditor {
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
            .child(div().flex().child(action(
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
                .child(div().flex().child(action(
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
                div().flex().child(action(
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

    fn render_notes(&self, cx: &mut Context<Self>) -> AnyElement {
        let add = action(
            "person-note-new".into(),
            tr("+ Note"),
            cx,
            |this, window, cx| this.add_note(window, cx),
        )
        .into_any_element();
        column()
            .child(title_of_size(gramps("Notes"), 19., vec![add]))
            .children(
                self.notes
                    .iter()
                    .enumerate()
                    .map(|(i, note)| render_note(format!("person-note-{i}"), note, cx)),
            )
            .into_any_element()
    }

    fn render_attributes(&self, cx: &mut Context<Self>) -> AnyElement {
        let add = action(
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
                    .child(action(
                        format!("person-attribute-off-{i}"),
                        tr("Take off"),
                        cx,
                        move |this, _, cx| this.remove_attribute(i, cx),
                    ))
            }))
            .into_any_element()
    }

    /// The parts of the form, in the order of `crate::person_editor`'s section numbers.
    fn sections(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut parts = vec![self.render_civil_status(cx)];
        parts.extend((0..self.blocks.len()).map(|i| render_block(self, i, cx)));
        parts.push(self.render_notes(cx));
        parts.push(self.render_attributes(cx));
        parts.push(self.render_visibility(cx));
        parts
    }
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
        self.render_page(self.sections(cx), window, cx)
            .into_any_element()
    }
}
