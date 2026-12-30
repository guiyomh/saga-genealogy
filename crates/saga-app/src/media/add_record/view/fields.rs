//! "Add a record", the second step: the image to frame, and beside it the record, on the card it will have there once it is saved.

use gpui::prelude::*;
use gpui::{AnyElement, Context, ExternalPaths, FontWeight, Role, div, px, rgb};
use gpui_component::input::{Input, Textarea};
use saga_usecases::labels::{event_of, record_page};

use crate::i18n::{gramps, tr};
use crate::media::add_record::model::frames::Part;
use crate::media::add_record::view::{AddRecord, AddRecordEvent, Proposed};
use crate::media::document_view::{GROUND, GROUND_TEXT};
use crate::media::record_card::{
    MISSING, WIDE_TILE, body, cancel_button, field, frame_tile, heading, open_tile,
    part as part_line, shell, step, step_of_field, tile, wide_button,
};
use crate::records::editor::choices::{confidence_labels, matches};
use crate::records::event_block::named;
use crate::records::form_page::parts::{suggestion, suggestion_list};
use crate::ui::form::{button, chip, error_banner, label, link, value};
use crate::ui::picture::thumbnail;
use crate::ui::text::muted;
use crate::ui::{fonts, theme};

/// The width of the fields beside the image.
const PANEL: f32 = 430.;
/// The most names proposed under a field.
const MOST: usize = 6;

/// What is known, in the way from the person to the images.
fn strong(text: String) -> AnyElement {
    let text = div().font_weight(FontWeight::MEDIUM).child(text);
    text.into_any_element()
}

/// What is said under a field; in amber when something is missing.
fn hint(text: String, missing: bool) -> AnyElement {
    muted(text)
        .text_size(px(12.))
        .when(missing, |d| d.text_color(rgb(MISSING)))
        .into_any_element()
}

fn column() -> gpui::Div {
    div().flex().flex_col().gap_1()
}

impl AddRecord {
    pub(super) fn render_fields(&self, cx: &mut Context<Self>) -> AnyElement {
        let has_image = self.has_image();
        let several = self.picture.read(cx).files().len() > 1;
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
                        .flex()
                        .flex_col()
                        .child(div().flex_1().min_h_0().child(self.picture.clone()))
                        .when(several, |d| d.child(self.render_strip(cx))),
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
                        .child(self.render_form(cx))
                        .child(self.render_actions(has_image, cx)),
                )
            })
            .into_any_element()
    }

    fn render_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, _) = self.heading();
        div()
            .id("add-record-fields")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_5()
            .py_5()
            .flex()
            .flex_col()
            .gap(px(14.))
            // An image dropped here is one more of the record.
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.choose_files(paths.paths().to_vec(), window, cx)
            }))
            .child(
                div()
                    .font_family(fonts::TITLE)
                    .text_size(px(21.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .children(error_banner(&self.error))
            .when(self.reused(), |d| {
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
            .child(self.render_card(cx))
            .child(self.render_more(cx))
    }

    /// The record, on the same card as those beside an image (`crate::media::record_cards`).
    fn render_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let event = self.event.and_then(|i| self.events.get(i));
        let title = match (&self.name, event) {
            (Some(name), Some(event)) => event_of(&event.name, name),
            (Some(name), None) => name.clone(),
            _ => tr("New record"),
        };
        let (_, place, number) = self.fields(cx);
        let mut said = Vec::new();
        if !place.is_empty() {
            said.push(place);
        }
        if !number.is_empty() {
            said.push(tr("no. %s").replace("%s", &number));
        }
        said.push(self.frames.said());
        let address = self
            .adding_link
            .then(|| field(tr("Link of the record"), Input::new(&self.link_input)));
        shell("add-record-card".into(), title.clone(), true)
            .child(
                div()
                    .px(px(14.))
                    .py_3()
                    .child(heading(title, said.join(" · "), false)),
            )
            .child(
                body()
                    .child(self.render_chain(cx))
                    .child(self.render_tiles(cx))
                    .children(address.map(|a| div().flex().child(a)))
                    .child(self.render_page(cx)),
            )
    }

    /// The way from the person to the images: what is not known yet is asked in its place.
    fn render_chain(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let person = tr("The person");
        let known = self.person.is_some();
        let event = self.event.and_then(|i| self.events.get(i));
        let parts = self.render_parts(cx);
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(if self.ask_person {
                step_of_field(person, false, self.render_person(cx)).into_any_element()
            } else {
                let name = self.name.clone().unwrap_or_default();
                step(person, false, vec![strong(name)]).into_any_element()
            })
            .when(known, |d| {
                if self.ask_event {
                    d.child(step_of_field(
                        tr("Event"),
                        false,
                        vec![self.render_events(cx)],
                    ))
                } else {
                    let label = event.map(|e| e.label.clone()).unwrap_or_default();
                    d.child(step(tr("Event"), false, vec![strong(label)]))
                }
            })
            .child(step_of_field(tr("Citation"), false, self.render_source(cx)))
            .child(step(
                if parts.len() > 1 {
                    tr("Images")
                } else {
                    tr("Image")
                },
                true,
                parts,
            ))
    }

    /// Whom the record is for.
    fn render_person(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.person.is_some() {
            let name = self.name.clone().unwrap_or_default();
            return vec![
                div()
                    .w_full()
                    .min_h(px(36.))
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().min_w_0().child(strong(name)))
                    .child(
                        link("add-record-other-person", tr("Change"))
                            .on_click(cx.listener(|this, _, _, cx| this.forget_person(cx))),
                    )
                    .into_any_element(),
            ];
        }
        let found = matches(&self.people, &value(&self.who, cx), MOST);
        let some = !found.is_empty();
        let list = found.into_iter().enumerate().map(|(i, (handle, name))| {
            let (handle, name) = (handle.clone(), name.clone());
            suggestion(format!("add-record-person-{i}"), name.clone()).on_click(cx.listener(
                move |this, _, _, cx| this.choose_person(handle.clone(), name.clone(), cx),
            ))
        });
        let mut asked = vec![Input::new(&self.who).into_any_element()];
        if some {
            asked.push(suggestion_list().w_full().children(list).into_any_element());
        }
        asked
    }

    fn render_events(&self, cx: &mut Context<Self>) -> AnyElement {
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
        div()
            .pt_0p5()
            .flex()
            .flex_wrap()
            .gap_2()
            .children(chips)
            .into_any_element()
    }

    fn render_source(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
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
        let mut source = vec![Input::new(&self.source).into_any_element()];
        if some {
            source.push(suggestion_list().w_full().children(list).into_any_element());
        }
        source.push(hint(note, false));
        source
    }

    /// The images of the record: which are framed, and which are still to be. A click shows one.
    fn render_parts(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let parts = self.frames.parts(&self.image_names());
        if parts.is_empty() {
            return vec![muted(tr("No image")).into_any_element()];
        }
        let several = parts.len() > 1;
        let shown = self.picture.read(cx).index();
        let line = |(i, part): (usize, Part)| {
            let (image, place) = (part.image, part.place);
            let current = several && image == shown && place == self.part;
            let id = format!("add-record-part-{i}").into();
            let shows = part_line(id, part.name, current, part.what, !part.framed)
                .on_click(cx.listener(move |this, _, _, cx| this.go_to_part(image, place, cx)));
            div()
                .w_full()
                .flex()
                .items_baseline()
                .justify_between()
                .gap_2()
                .child(shows)
                .when(place > 0, |d| {
                    d.child(
                        link(format!("add-record-unframe-{i}"), tr("Remove"))
                            .text_size(px(12.))
                            .text_color(rgb(theme::DANGER))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.unframe(image, place, cx)),
                            ),
                    )
                })
                .into_any_element()
        };
        parts.into_iter().enumerate().map(line).collect()
    }

    /// The actions: open the record at the archives, or give it its link; frame it; add an image, or take off the one shown.
    fn render_tiles(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let picture = self.picture.read(cx);
        let (shown, framing) = (picture.index(), picture.is_framing());
        let has_image = self.has_image();
        let here = !self.frames.of(shown).is_empty();
        let framed = !self.frames.all().is_empty();
        let tiles = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .child(match &self.link {
                Some(link) => open_tile("add-record-open".into(), link.clone()).w(px(WIDE_TILE)),
                None => tile(
                    "add-record-add-link".into(),
                    "link",
                    tr("Add the link"),
                    theme::INK,
                )
                .w(px(WIDE_TILE))
                .on_click(cx.listener(|this, _, window, cx| this.ask_link(window, cx))),
            })
            .when(has_image, |d| {
                d.child(
                    frame_tile("add-record-frame".into(), here)
                        .w(px(WIDE_TILE))
                        .when(framing, |d| {
                            d.border_color(rgb(theme::ACCENT))
                                .bg(rgb(theme::ACCENT_TINT))
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.frame_shown(cx))),
                )
            })
            .child(
                tile(
                    "add-record-add-image".into(),
                    "add-image",
                    tr("Add an image"),
                    theme::INK,
                )
                .w(px(WIDE_TILE))
                .on_click(cx.listener(|this, _, window, cx| this.pick_files(window, cx))),
            )
            .when(!self.images.is_empty(), |d| {
                d.child(
                    tile(
                        "add-record-take-off".into(),
                        "take-off",
                        tr("Take off the image"),
                        theme::DANGER,
                    )
                    .w(px(WIDE_TILE))
                    .on_click(cx.listener(|this, _, _, cx| this.take_off(cx))),
                )
            });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(tiles)
            .when(framing, |d| {
                d.child(
                    cancel_button("add-record-stop".into(), tr("Cancel the frame")).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.stop_framing(cx);
                        }),
                    ),
                )
            })
            .when(framed && !framing, |d| {
                d.child(
                    wide_button(
                        "add-record-extend".into(),
                        tr("Extend the frame to another page"),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.extend(cx))),
                )
            })
    }

    fn render_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (_, place, number) = self.fields(cx);
        let note = if number.is_empty() {
            let text = tr("Without its number, the record will have to be completed later.");
            hint(text, true)
        } else {
            let page = record_page("", &place, &number);
            hint(tr("Saved as: %s").replace("%s", &page), false)
        };
        column()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(field(tr("Page or view"), Input::new(&self.place)))
                    .child(field(tr("Record number"), Input::new(&self.number))),
            )
            .child(note)
    }

    /// The images of the record under the one shown, when it has several.
    fn render_strip(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.picture.read(cx).index();
        let files = self.picture.read(cx).files().iter();
        let names = self.image_names();
        let images = files.zip(names).enumerate().map(|(i, (file, name))| {
            div()
                .id(("add-record-view", i))
                .debug_selector(move || format!("add-record-view-{i}"))
                .role(Role::Button)
                .aria_label(name.clone())
                .flex_none()
                .p_1()
                .rounded(px(8.))
                .when(i == shown, |d| d.bg(rgb(theme::ACCENT)))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.go_to_part(i, 0, cx)))
                .child(thumbnail(self.strip.get(file).cloned(), 84., 59.))
                .child(
                    div()
                        .pt_1()
                        .text_size(px(12.))
                        .text_center()
                        .text_color(rgb(GROUND_TEXT))
                        .child(name),
                )
        });
        div()
            .id("add-record-strip")
            .role(Role::Group)
            .aria_label(tr("Images"))
            .flex_none()
            .w_full()
            .overflow_x_scroll()
            .py_3()
            .child(
                div()
                    .min_w_full()
                    .flex()
                    .justify_center()
                    .gap_2()
                    .px_3()
                    .children(images),
            )
    }

    /// The confidence and a note, folded: they are seldom needed.
    fn render_more(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = if self.more {
            tr("Fewer details")
        } else {
            tr("More details: confidence, note")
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
