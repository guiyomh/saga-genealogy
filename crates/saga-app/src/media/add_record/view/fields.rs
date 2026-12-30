//! "Add a record", the second step: the image to frame, and the fields of the record beside it.

use gpui::prelude::*;
use gpui::{AnyElement, Context, ExternalPaths, FontWeight, Role, div, px, rgb};
use gpui_component::input::{Input, Textarea};
use saga_usecases::labels::record_page;

use crate::i18n::{gramps, tr};
use crate::media::add_record::view::{AddRecord, AddRecordEvent, Proposed};
use crate::media::document_view::GROUND;
use crate::records::editor::choices::{confidence_labels, matches};
use crate::records::event_block::named;
use crate::records::form_page::parts::{suggestion, suggestion_list};
use crate::ui::form::{button, chip, error_banner, label, link, value};
use crate::ui::text::muted;
use crate::ui::{fonts, theme};

/// The width of the fields beside the image.
const PANEL: f32 = 430.;
/// The most names proposed under a field.
const MOST: usize = 6;
/// What is missing: brown.
const MISSING: u32 = 0x9a3412;

fn column() -> gpui::Div {
    div().flex().flex_col().gap_1()
}

impl AddRecord {
    pub(super) fn render_fields(&self, cx: &mut Context<Self>) -> AnyElement {
        let has_image = !self.picture.read(cx).files().is_empty();
        let expanded = has_image && self.picture.read(cx).expanded;
        div()
            .size_full()
            .flex()
            .bg(rgb(if has_image { GROUND } else { theme::BG }))
            .when(has_image, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(self.picture.clone()),
                )
            })
            .when(!expanded, |d| {
                d.child(
                    div()
                        .h_full()
                        .flex()
                        .flex_col()
                        .bg(rgb(theme::PANEL))
                        .when(has_image, |d| d.w(px(PANEL)).flex_none())
                        .when(!has_image, |d| {
                            d.w_full()
                                .max_w(px(620.))
                                .mx_auto()
                                .border_x_1()
                                .border_color(rgb(theme::LINE))
                        })
                        .child(self.render_form(has_image, cx))
                        .child(self.render_actions(has_image, cx)),
                )
            })
            .into_any_element()
    }

    fn render_form(&self, has_image: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, who) = self.heading();
        div()
            .id("add-record-fields")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_6()
            .py_5()
            .flex()
            .flex_col()
            .gap_4()
            // An image dropped here takes the place of the one before.
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.choose_files(paths.paths().to_vec(), window, cx)
            }))
            .child(
                div()
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .when(!self.ask_person, |d| d.child(muted(who))),
            )
            .children(error_banner(&self.error))
            .when(self.reused && !self.ask_person, |d| {
                let text = tr(
                    "This image is in the tree already. Saga uses it again: it will not be added a second time.",
                );
                d.child(
                    div()
                        .id("add-record-reused")
                        .debug_selector(|| "add-record-reused".to_owned())
                        .role(Role::Status)
                        .aria_label(text.clone())
                        .p_3()
                        .rounded(px(10.))
                        .bg(rgb(theme::ACCENT_TINT))
                        .child(text),
                )
            })
            .children(self.notice.clone().map(|text| {
                div()
                    .id("add-record-notice")
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .p_3()
                    .rounded(px(10.))
                    .bg(rgb(0xfbefdf))
                    .child(text)
            }))
            .when(self.ask_person, |d| d.child(self.render_person(cx)))
            .when(self.ask_event && self.person.is_some(), |d| {
                d.child(self.render_events(cx))
            })
            .child(self.render_source(cx))
            .child(self.render_page(cx))
            .child(self.render_frame(has_image, cx))
            .child(self.render_more(cx))
    }

    /// "Who is it for?"
    fn render_person(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let column = column().child(label(tr("Who is it for?")));
        if let Some((_, name)) = &self.person {
            return column.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::MEDIUM)
                            .child(name.clone()),
                    )
                    .child(
                        link("add-record-other-person", tr("Change")).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.person = None;
                                this.event = None;
                                this.events.clear();
                                cx.notify();
                            },
                        )),
                    ),
            );
        }
        let found = matches(&self.people, &value(&self.who, cx), MOST);
        let some = !found.is_empty();
        let list = found.into_iter().enumerate().map(|(i, (handle, name))| {
            let (handle, name) = (handle.clone(), name.clone());
            suggestion(format!("add-record-person-{i}"), name.clone()).on_click(cx.listener(
                move |this, _, _, cx| this.choose_person(handle.clone(), name.clone(), cx),
            ))
        });
        column
            .child(Input::new(&self.who))
            .when(some, |d| d.child(suggestion_list().children(list)))
    }

    fn render_events(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let chips = self.events.iter().enumerate().map(|(i, choice)| {
            chip(
                format!("add-record-event-{i}"),
                choice.label.clone(),
                self.event == Some(i),
            )
            .debug_selector(move || format!("add-record-event-{i}"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.event = Some(i);
                cx.notify();
            }))
        });
        column()
            .child(label(gramps("Event")))
            .child(div().flex().flex_wrap().gap_2().children(chips))
    }

    fn render_source(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let typed = value(&self.source, cx).trim().to_owned();
        let proposed = self.proposed.as_ref().filter(|(title, _)| *title == typed);
        let known = named(&self.sources, &typed).is_some();
        let note = match proposed {
            Some((_, Proposed::Last)) => tr("The last source used."),
            Some((_, Proposed::Link)) => tr("Recognised from the link."),
            Some((_, Proposed::Image)) => tr("The one of this image."),
            Some((_, Proposed::Before)) => tr("The one of the record before."),
            None if typed.is_empty() => tr("The register the record is in."),
            None if known => tr("In the tree already."),
            None => tr("“%s” is not in the tree: it will be created when you save.")
                .replace("%s", &typed),
        };
        let found = if proposed.is_some() || known {
            Vec::new()
        } else {
            matches(&self.sources, &typed, MOST)
        };
        let some = !found.is_empty();
        let list = found.into_iter().enumerate().map(|(i, (_, title))| {
            let title = title.clone();
            suggestion(format!("add-record-source-{i}"), title.clone()).on_click(cx.listener(
                move |this, _, window, cx| {
                    this.source
                        .update(cx, |s, cx| s.set_value(title.clone(), window, cx));
                    cx.notify();
                },
            ))
        });
        column()
            .child(label(gramps("Source")))
            .child(Input::new(&self.source))
            .when(some, |d| d.child(suggestion_list().children(list)))
            .child(muted(note))
    }

    fn render_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (_, place, number) = self.fields(cx);
        let field = |text: String, state| {
            column()
                .flex_1()
                .min_w_0()
                .child(label(text))
                .child(Input::new(state))
        };
        let note = if number.is_empty() {
            muted(tr(
                "Without its number, the record will have to be completed later.",
            ))
            .text_color(rgb(MISSING))
        } else {
            let page = record_page("", &place, &number);
            muted(tr("Saved as: %s").replace("%s", &page))
        };
        column()
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(field(tr("Page or view"), &self.place))
                    .child(field(tr("Record number"), &self.number)),
            )
            .child(note)
    }

    /// Whether the record is framed; without an image, how to add one.
    fn render_frame(&self, has_image: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let line = div()
            .flex()
            .items_center()
            .gap_3()
            .pt_3()
            .border_t_1()
            .border_color(rgb(theme::LINE));
        if !has_image {
            return line
                .child(div().flex_1().child(muted(tr("No image"))))
                .child(
                    link("add-record-add-image", format!("+ {}", tr("Add an image")))
                        .on_click(cx.listener(|this, _, window, cx| this.pick_files(window, cx))),
                );
        }
        let picture = self.picture.read(cx);
        let (count, shown) = (picture.files().len(), picture.index());
        let here = self.frames.contains_key(&shown);
        let text = if here {
            tr("The record is framed")
        } else {
            tr("The record is not framed yet")
        };
        let views = (0..count).filter(|_| count > 1).map(|i| {
            chip(
                format!("add-record-view-{i}"),
                (i + 1).to_string(),
                i == shown,
            )
            .debug_selector(move || format!("add-record-view-{i}"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.picture.update(cx, |p, cx| p.show(i, cx));
                cx.notify();
            }))
        });
        let framing = picture.is_framing();
        line.flex_wrap()
            .child(div().flex_1().child(text))
            .children(views)
            .when(!framing, |d| {
                let text = if here {
                    tr("Frame again")
                } else {
                    tr("Frame the record")
                };
                d.child(
                    link("add-record-frame", text)
                        .debug_selector(|| "add-record-frame".to_owned())
                        .on_click(cx.listener(|this, _, _, cx| this.frame_shown(cx))),
                )
            })
    }

    /// The confidence and a note, folded: they are seldom needed.
    fn render_more(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = if self.more {
            tr("Fewer details")
        } else {
            tr("More details")
        };
        let levels = confidence_labels();
        let levels = levels.into_iter().zip(0_i64..).map(|(text, level)| {
            chip(
                format!("add-record-confidence-{level}"),
                text,
                self.confidence == level,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.confidence = level;
                cx.notify();
            }))
        });
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .child(link("add-record-more", text).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.more = !this.more;
                            cx.notify();
                        },
                    ))),
            )
            .when(self.more, |d| {
                d.child(
                    column()
                        .child(label(gramps("Confidence")))
                        .child(div().flex().flex_wrap().gap_2().children(levels)),
                )
                .child(
                    column()
                        .child(label(gramps("Note")))
                        .child(Textarea::new(&self.note)),
                )
            })
    }

    fn render_actions(&self, has_image: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let saving = self.saving;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .px_6()
            .py_4()
            .border_t_1()
            .border_color(rgb(theme::LINE))
            .when(has_image, |d| {
                d.child(
                    button(
                        "add-record-save-again",
                        tr("Save, then another record of this view"),
                        false,
                    )
                    .debug_selector(|| "add-record-save-again".to_owned())
                    .text_center()
                    .when(saving, |d| d.opacity(0.45))
                    .on_click(cx.listener(|this, _, _, cx| this.save(true, cx))),
                )
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button("add-record-cancel", tr("Cancel"), false)
                            .flex_1()
                            .text_center()
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(AddRecordEvent::Close))),
                    )
                    .child(
                        button("add-record-save", tr("Save"), true)
                            .debug_selector(|| "add-record-save".to_owned())
                            .flex_1()
                            .text_center()
                            .when(saving, |d| d.opacity(0.45))
                            .on_click(cx.listener(|this, _, _, cx| this.save(false, cx))),
                    ),
            )
    }
}
