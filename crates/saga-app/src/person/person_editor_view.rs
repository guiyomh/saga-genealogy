//! The drawing of the page that edits a person (`crate::person::person_editor`): the bar with Cancel and Save, the parts of the form in one card that scrolls, and the list of the parts beside it.

use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use gpui_component::input::Input;
use saga_model::person::Person;

use crate::i18n::{gramps, tr};
use crate::person::name_form::render_kinds;
use crate::person::person_editor::{BIRTH, DEATH, PersonEditor};
use crate::records::form_page::FormPage;
use crate::records::form_page::blocks::{render_block, render_note};
use crate::records::form_page::parts::{
    NARROW, action, column, field, folded_title, hint, row, small_field, wrap,
};
use crate::ui::click::Navigate;
use crate::ui::form::{chip, value};
use crate::ui::text::title_of_size;

impl PersonEditor {
    fn render_civil_status(&self, stacked: bool, cx: &mut Context<Self>) -> AnyElement {
        let genders = [
            (Person::MALE, tr("Man")),
            (Person::FEMALE, tr("Woman")),
            (Person::OTHER, tr("Other")),
            (Person::UNKNOWN, tr("Unknown")),
        ]
        .map(|(gender, text)| {
            let code = gender.code();
            chip(format!("gender-{code}"), text, self.gender == gender)
                .debug_selector(move || format!("gender-{code}"))
                .on_click(cx.listener(move |this, _, _, cx| this.set_gender(gender, cx)))
        });
        let occupations = column()
            .children((0..self.occupations.len()).map(|i| self.render_occupation(i, cx)))
            .child(div().flex().child(action(
                "person-occupation-new".into(),
                tr("+ Occupation"),
                cx,
                |this, window, cx| this.add_occupation(window, cx),
            )));
        let mut names = column();
        if self.more_names {
            let others = column()
                .children(self.names.iter().enumerate().map(|(i, n)| {
                    wrap()
                        .child(field(&n.given, 200.))
                        .child(field(&n.surname, 212.))
                        .child(action(
                            format!("person-name-off-{i}"),
                            tr("Take off"),
                            cx,
                            move |this: &mut Self, _, cx| this.remove_name(i, cx),
                        ))
                }))
                .child(div().flex().child(action(
                    "person-name-new".into(),
                    tr("+ Other name"),
                    cx,
                    |this, window, cx| this.add_name(window, cx),
                )));
            let choose = |kind: Option<i32>| -> Navigate {
                Box::new(cx.listener(move |this, _, _, cx| this.set_name_kind(kind, cx)))
            };
            let kinds = render_kinds(
                "person-name-kind",
                self.name_kind,
                &self.name_custom,
                &choose,
            );
            names = names
                .child(row(gramps("Nickname"), field(&self.nick, 420.)))
                .child(row(tr("Other names"), others))
                .child(row(
                    gramps("Title"),
                    wrap()
                        .child(field(&self.title_field, 130.))
                        .child(small_field(tr("particle"), &self.prefix, 90.))
                        .child(small_field(tr("suffix"), &self.suffix, 90.)),
                ))
                .child(row(tr("Type of name"), kinds))
                .child(row(tr("Date of the name"), self.name_date.clone()));
        }
        let more = if self.more_names {
            tr("Hide the other names")
        } else {
            tr("+ Nickname, other name, title, particle, date")
        };
        let fields = column()
            .flex_1()
            .min_w_0()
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
            ));
        let portrait = div().flex_none().child(self.portrait.clone());
        let body = div().flex().gap_x_8().gap_y_5();
        // In a narrow window, the portrait goes over the fields.
        let body = if stacked {
            body.flex_col().child(portrait).child(fields.flex_none())
        } else {
            body.items_start().child(fields).child(portrait)
        };
        column()
            .child(title_of_size(tr("Civil status"), 19., Vec::new()))
            .child(body)
            .into_any_element()
    }

    /// An occupation, with the button that takes it off, or what will become of it.
    fn render_occupation(&self, index: usize, cx: &mut Context<Self>) -> gpui::Div {
        let occupation = &self.occupations[index];
        if occupation.remove {
            let name = occupation.base.get_description();
            return wrap()
                .child(hint(format!(
                    "{name} · {}",
                    tr("will be deleted when you save")
                )))
                .child(action(
                    format!("person-occupation-keep-{index}"),
                    tr("Keep it"),
                    cx,
                    move |this: &mut Self, _, cx| this.keep_occupation(index, cx),
                ));
        }
        let alone = self.occupations.len() == 1 && value(&occupation.text, cx).is_empty();
        wrap()
            .child(field(&occupation.text, 420.))
            .children((!alone).then(|| {
                action(
                    format!("person-occupation-off-{index}"),
                    tr("Take off"),
                    cx,
                    move |this: &mut Self, _, cx| this.remove_occupation(index, cx),
                )
            }))
    }

    /// After the preview of a date: the day of the week, and the age of the person at their death or burial.
    fn date_note(&self, index: usize, cx: &App) -> String {
        let date = self.blocks[index].date.read(cx).date(cx);
        let mut parts = Vec::new();
        parts.extend(crate::ui::date_input::weekday(&date));
        if index >= DEATH {
            let birth = self.blocks[BIRTH].date.read(cx).date(cx);
            parts.extend(
                crate::person::life::age(&birth, &date)
                    .map(|age| tr("aged %s").replace("%s", &age)),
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
                    .filter(|(_, n)| !n.off)
                    .map(|(i, note)| {
                        render_note(
                            format!("person-note-{i}"),
                            note,
                            cx,
                            move |page: &mut Self| &mut page.notes[i],
                        )
                    }),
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

    /// The parts of the form, in the order of `crate::person::person_editor`'s section numbers.
    fn sections(&self, stacked: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut parts = vec![self.render_civil_status(stacked, cx)];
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
        let stacked = window.viewport_size().width < px(NARROW);
        self.portrait
            .update(cx, |portrait, _| portrait.on_the_left = stacked);
        let page = self.render_page(self.sections(stacked, cx), window, cx);
        div()
            .relative()
            .size_full()
            .child(page)
            .children(self.portrait.read(cx).crop.clone())
            .into_any_element()
    }
}
