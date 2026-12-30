//! The cards of the records of an image, drawn.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, Role, SharedString, Stateful, Window, div, px,
    rgb,
};
use gpui_component::input::{Input, InputState};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::mediaref::Rect;

use crate::i18n::tr;
use crate::media::document::{DocCitation, DocRecord, Document, RecordPart};
use crate::media::record_cards::{CardsEvent, RecordCards};
use crate::ui::form::{button, label, link, small_button};
use crate::ui::picture::icon;
use crate::ui::theme;

/// The width of an action of a record, four on a line of the card: in the document view, and in the media editor.
const TILE: f32 = 68.;
const TILE_IN_EDITOR: f32 = 84.;
/// What is missing: amber.
const MISSING: u32 = 0x7a4d00;

/// An action of a record: its icon and its name under it.
fn tile(id: SharedString, image: &str, text: String, color: u32) -> Stateful<gpui::Div> {
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(text.clone())
        .flex_none()
        .px_1()
        .py_2()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .rounded(px(9.))
        .border_1()
        .border_color(rgb(theme::LINE))
        .text_size(px(12.))
        .line_height(px(15.))
        .text_center()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(color))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .child(icon(image, 19., color))
        .child(div().w_full().child(text))
}

/// A line of the way from the person to the image: its dot, its name, and what is there.
fn step(name: String, last: bool, what: Vec<AnyElement>) -> impl IntoElement {
    div()
        .relative()
        .flex()
        .gap_3()
        .pl(px(20.))
        .when(!last, |d| {
            d.child(
                div()
                    .absolute()
                    .left(px(4.))
                    .top(px(14.))
                    .bottom(px(-12.))
                    .w(px(2.))
                    .bg(rgb(0xcfe0dc)),
            )
        })
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(5.))
                .size(px(10.))
                .rounded_full()
                .border_2()
                .border_color(rgb(theme::ACCENT))
                .bg(rgb(if last { theme::ACCENT } else { theme::PANEL })),
        )
        .child(
            div()
                .w(px(74.))
                .flex_none()
                .text_size(px(12.))
                .line_height(px(20.))
                .text_color(rgb(theme::MUTED))
                .child(name),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(3.))
                .text_size(px(13.))
                .line_height(px(20.))
                .children(what),
        )
}

/// "Vue 3" of "vue 3".
fn capital(name: &str) -> String {
    let mut letters = name.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// The names of the parts of a record, and which each one is: "Frame 1", "left page" on one image; "View 3", "start of the record" over several.
fn part_names(parts: &[RecordPart]) -> Vec<(String, String)> {
    let one_image = parts.iter().all(|p| p.media == parts[0].media);
    let left = |rect: &Rect| rect[0] + rect[2] < 100;
    let sides: Vec<bool> = parts
        .iter()
        .filter_map(|p| p.area.as_ref())
        .map(left)
        .collect();
    let both = one_image && sides.contains(&true) && sides.contains(&false);
    let of = |(i, part): (usize, &RecordPart)| {
        let name = if one_image {
            tr("Frame %d").replace("%d", &(i + 1).to_string())
        } else {
            capital(&part.name)
        };
        let what = match &part.area {
            Some(rect) if both && left(rect) => tr("left page"),
            Some(_) if both => tr("right page"),
            _ if i == 0 => tr("start of the record"),
            _ => tr("continued"),
        };
        (name, what)
    };
    parts.iter().enumerate().map(of).collect()
}

/// What is said of a record under its title, and whether its number is missing: "page 3 · no. 6".
fn subtitle(record: &DocRecord, parts: &[RecordPart]) -> (String, bool) {
    let mut said = Vec::new();
    if !record.page.place.is_empty() {
        said.push(record.page.place.clone());
    }
    said.push(match &record.page.number {
        Some(number) => tr("no. %s").replace("%s", number),
        None => tr("the number is missing"),
    });
    let mut count = |text: String, n: usize| {
        if n > 1 {
            said.push(text.replace("%d", &n.to_string()));
        }
    };
    count(tr("used for %d events"), record.events.len());
    if record.pages.len() > 1 {
        count(tr("over %d images"), record.pages.len());
    } else {
        count(tr("%d frames"), parts.len());
    }
    (said.join(" · "), record.page.number.is_none())
}

impl RecordCards {
    /// What opens an object; plain text for a citation in a tree that cannot be written, which only has an editor.
    fn object(
        &self,
        id: String,
        text: String,
        key: ObjKey,
        handle: &Handle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.writable && key == ObjKey::Citation {
            return div().child(text).into_any_element();
        }
        let handle = handle.clone();
        link(id, text)
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.emit(CardsEvent::Open(key, handle.clone()));
            }))
            .into_any_element()
    }

    /// The way from the person to the image: person, event, citation, image.
    fn render_chain(
        &self,
        i: usize,
        citation: &DocCitation,
        record: &DocRecord,
        document: &Document,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let people = record.people.iter().zip(&record.names).enumerate();
        let people: Vec<_> = people
            .map(|(j, (person, name))| {
                let id = format!("document-subject-{i}-{j}");
                self.object(id, name.clone(), ObjKey::Person, person, cx)
            })
            .collect();
        let events = record.events.iter().enumerate();
        let events: Vec<_> = events
            .map(|(j, (event, text))| {
                let id = format!("document-event-{i}-{j}");
                self.object(id, text.clone(), ObjKey::Event, event, cx)
            })
            .collect();
        let named = |one: String, several: String, n: usize| if n > 1 { several } else { one };
        let cited = self.object(
            format!("document-citation-{i}"),
            citation.line.text.clone(),
            ObjKey::Citation,
            &citation.handle,
            cx,
        );
        let parts = document.parts_of(i);
        let images = if parts.len() > 1 {
            self.render_parts(i, citation, document, &parts, cx)
        } else {
            let text = tr("%s, this image").replace("%s", &document.saga_id);
            vec![div().child(text).into_any_element()]
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .when(!people.is_empty(), |d| {
                let name = named(tr("The person"), tr("People"), people.len());
                d.child(step(name, false, people))
            })
            .when(!events.is_empty(), |d| {
                let name = named(tr("Event"), tr("Events"), events.len());
                d.child(step(name, false, events))
            })
            .child(step(tr("Citation"), false, vec![cited]))
            .child(step(
                named(tr("Image"), tr("Images"), images.len()),
                true,
                images,
            ))
    }

    /// The parts of a record that has several, each shown by a click; the frames added can be taken away.
    fn render_parts(
        &self,
        i: usize,
        citation: &DocCitation,
        document: &Document,
        parts: &[RecordPart],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut drawn = Vec::new();
        for (j, (part, (name, what))) in parts.iter().zip(part_names(parts)).enumerate() {
            // Its place among the frames of its image.
            let place = parts[..j].iter().filter(|p| p.media == part.media).count();
            let here = part.media == self.shown;
            let id = SharedString::from(format!("document-part-{i}-{j}"));
            let selector = id.to_string();
            let (cited, media) = (citation.handle.clone(), part.media.clone());
            let added = part.media == document.handle && place > 0;
            drawn.push(
                div()
                    .w_full()
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .child(
                        div()
                            .id(id)
                            .debug_selector(move || selector.clone())
                            .role(Role::Button)
                            .aria_label(name.clone())
                            .flex()
                            .items_baseline()
                            .gap(px(6.))
                            .whitespace_nowrap()
                            .cursor_pointer()
                            .hover(|d| d.underline())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.pick(&cited, place, cx);
                                if media != this.shown {
                                    // The editor shows it itself; the document view, another document.
                                    if this.in_editor {
                                        this.shown.clone_from(&media);
                                    }
                                    cx.emit(CardsEvent::Page(cited.clone(), media.clone()));
                                }
                            }))
                            .child(
                                div()
                                    .text_color(rgb(theme::ACCENT))
                                    .when(here && place == self.part, |d| {
                                        d.font_weight(FontWeight::SEMIBOLD)
                                    })
                                    .child(name),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(theme::MUTED))
                                    .child(what),
                            ),
                    )
                    .justify_between()
                    .when(added && self.writable, |d| {
                        d.child(
                            link(format!("document-unframe-{i}-{place}"), tr("Remove"))
                                .text_size(px(12.))
                                .text_color(rgb(theme::DANGER))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(CardsEvent::Unframe(i, place));
                                })),
                        )
                    })
                    .into_any_element(),
            );
        }
        drawn
    }

    /// The actions of a record: open it at the archives, or give it its link, frame it, read it, take the image off it.
    fn render_actions(
        &self,
        i: usize,
        citation: &DocCitation,
        record: &DocRecord,
        document: &Document,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = |name: &str| SharedString::from(format!("document-record-{name}-{i}"));
        let can_read = self.writable && document.image_path().is_some();
        let framed = self.frames_shown() > 0;
        let width = px(if self.in_editor { TILE_IN_EDITOR } else { TILE });
        let links = citation.line.links.iter().enumerate().map(|(j, url)| {
            let url = url.clone();
            let id = SharedString::from(format!("document-open-record-{i}-{j}"));
            tile(id, "open-outside", tr("Open record"), theme::ACCENT)
                .w(width)
                .bg(rgb(theme::ACCENT_TINT))
                .border_color(rgb(theme::ACCENT_TINT))
                .on_click(move |_, _, cx: &mut App| cx.open_url(&url))
        });
        let handle = citation.handle.clone();
        let actions = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .children(links)
            .when(self.writable && citation.line.links.is_empty(), |d| {
                let handle = handle.clone();
                d.child(
                    tile(id("link"), "link", tr("Add the link"), theme::INK)
                        .w(width)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let mut fields = this.fields.iter_mut();
                            if let Some(field) = fields.find(|f| f.citation == handle) {
                                field.adding = true;
                                if let Some(address) = &field.address {
                                    address.update(cx, |state, cx| state.focus(window, cx));
                                }
                            }
                            cx.notify();
                        })),
                )
            })
            .when(can_read && !record.people.is_empty(), |d| {
                let text = if framed {
                    tr("Redraw the frame")
                } else {
                    tr("Frame the record")
                };
                d.child(
                    tile(id("frame"), "frame", text, theme::INK)
                        .w(width)
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(CardsEvent::Frame(i)))),
                )
            })
            .when(can_read, |d| {
                let handle = handle.clone();
                let text = tr("Read the writing");
                d.child(
                    tile(id("read"), "handwriting", text, theme::INK)
                        .w(width)
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(CardsEvent::Read(handle.clone()))
                        })),
                )
            })
            .when(self.writable && citation.has_image, |d| {
                let handle = handle.clone();
                let id = SharedString::from(format!("document-take-off-{i}"));
                d.child(
                    tile(id, "take-off", tr("Take off the image"), theme::DANGER)
                        .w(width)
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(CardsEvent::TakeOff(handle.clone()))
                        })),
                )
            });
        let wide = |name: &str, text: String| small_button(id(name), text).py_2().text_center();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(actions)
            .when(can_read && self.extending, |d| {
                d.child(
                    wide("extend", tr("Cancel the second frame"))
                        .border_color(rgb(theme::ACCENT))
                        .text_color(rgb(theme::ACCENT))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(CardsEvent::StopExtending))),
                )
                // The document view has it over the image.
                .when(self.in_editor, |d| {
                    d.child(
                        link(id("other-image"), tr("It is on another image…"))
                            .text_size(px(13.))
                            .on_click(cx.listener(|this, _, _, cx| this.choose_other_images(cx))),
                    )
                })
            })
            .when(can_read && framed && !self.extending, |d| {
                d.child(
                    wide("extend", tr("Extend the frame to another page"))
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(CardsEvent::Extend(i)))),
                )
            })
    }

    /// The page, the number and the link of a record.
    fn render_fields(&self, citation: &str) -> Option<impl IntoElement> {
        let fields = self.fields.iter().find(|f| f.citation == citation)?;
        let field = |text: String, input: &Entity<InputState>| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(label(text))
                .child(Input::new(input).disabled(!self.writable))
        };
        let address = fields.address.as_ref().filter(|_| fields.adding);
        Some(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(field(tr("Page or view"), &fields.place))
                        .child(field(tr("Record number"), &fields.number)),
                )
                .children(address.map(|a| div().flex().child(field(tr("Link of the record"), a)))),
        )
    }

    fn render_card(
        &self,
        i: usize,
        citation: &DocCitation,
        record: &DocRecord,
        document: &Document,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = |name: &str| SharedString::from(format!("document-record-{name}-{i}"));
        let open = self.open.as_ref() == Some(&citation.handle);
        let (said, missing) = subtitle(record, &document.parts_of(i));
        let handle = citation.handle.clone();
        let head = id("head");
        let selector = head.to_string();
        let head = div()
            .id(head)
            .debug_selector(move || selector.clone())
            .role(Role::Button)
            .aria_label(record.title.clone())
            .aria_expanded(open)
            .flex()
            .items_center()
            .gap_2()
            .px(px(14.))
            .py_3()
            .rounded(px(12.))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(&handle, cx)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(19.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(record.title.clone()),
                    )
                    .child(
                        div()
                            .pt_0p5()
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(rgb(if missing { MISSING } else { theme::MUTED }))
                            .child(said),
                    ),
            )
            .child(icon(
                if open { "chevron-up" } else { "chevron-down" },
                16.,
                theme::MUTED,
            ));
        div()
            .id(id("card"))
            .role(Role::Group)
            .aria_label(record.title.clone())
            .flex()
            .flex_col()
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(if open { theme::ACCENT } else { theme::LINE }))
            .bg(rgb(theme::PANEL))
            .child(head)
            .when(open, |d| {
                d.child(
                    div()
                        .px(px(14.))
                        .pt_0p5()
                        .pb(px(14.))
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(self.render_chain(i, citation, record, document, cx))
                        .child(self.render_actions(i, citation, record, document, cx))
                        .children(self.render_fields(&citation.handle))
                        .children(record.transcription.clone().map(|(note, text)| {
                            div()
                                .flex()
                                .flex_col()
                                .items_start()
                                .gap_2()
                                .child(text_box(text).w_full())
                                .when(self.writable, |d| {
                                    let text = tr("Edit the transcription");
                                    d.child(link(id("edit"), text).on_click(cx.listener(
                                        move |_, _, _, cx| {
                                            cx.emit(CardsEvent::EditNote(note.clone()))
                                        },
                                    )))
                                })
                        })),
                )
            })
            .into_any_element()
    }

    /// Asked before a page, a number or a link typed is lost.
    fn render_question(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let text = tr("What you typed about the records is not saved.");
        div()
            .id("document-unsaved")
            .role(Role::Alert)
            .aria_label(text.clone())
            .p_3()
            .rounded_md()
            .bg(rgb(theme::ACCENT_TINT))
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .child(text)
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        button("document-save-records", tr("Save"), true)
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    )
                    .child(
                        button("document-discard-records", tr("Discard"), false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.discard(cx);
                                cx.emit(CardsEvent::Discard);
                            }),
                        ),
                    ),
            )
    }
}

/// The text of a transcription.
pub(crate) fn text_box(text: String) -> gpui::Div {
    div()
        .text_size(px(13.))
        .line_height(px(21.))
        .text_color(rgb(0x3d474f))
        .bg(rgb(theme::PANEL))
        .rounded(px(10.))
        .px_3()
        .py_3()
        .border_1()
        .border_color(rgb(theme::LINE))
        .child(text)
}

impl Render for RecordCards {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_fields(window, cx);
        let Some(document) = &self.document else {
            return div().into_any_element();
        };
        let cards: Vec<_> = document
            .records()
            .map(|(i, citation, record)| self.render_card(i, citation, record, document, cx))
            .collect();
        if cards.is_empty() {
            return div().into_any_element();
        }
        let count = match cards.len() {
            1 => tr("1 record"),
            n => tr("%d records").replace("%d", &n.to_string()),
        };
        let changed = !self.in_editor && !self.changes(cx).is_empty();
        let asking = changed && self.asking;
        let another = self.writable && document.image_path().is_some();
        div()
            .id("document-records")
            .role(Role::Group)
            .aria_label(tr("Records on this image"))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .text_color(rgb(theme::MUTED))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("Records on this image").to_uppercase()),
                    )
                    .child(div().text_size(px(12.)).child(count)),
            )
            .when(asking, |d| d.child(self.render_question(cx)))
            .children(cards)
            .when(changed && !asking, |d| {
                d.child(
                    div().flex().child(
                        button("document-save-records", tr("Save"), true)
                            .debug_selector(|| "document-save-records".to_owned())
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    ),
                )
            })
            .when(another, |d| {
                d.child(
                    small_button(
                        "document-another-record",
                        format!("+ {}", tr("Another record on this view")),
                    )
                    .py_2()
                    .text_center()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(CardsEvent::Another))),
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(media: &str, name: &str, area: Option<Rect>) -> RecordPart {
        RecordPart {
            media: media.into(),
            file: "a.jpg".into(),
            name: name.into(),
            area,
        }
    }

    /// The two pages of one image, one above the other on a page, and two images.
    #[test]
    fn the_parts_of_a_record_have_names() {
        let names = |parts: &[RecordPart]| {
            let names = part_names(parts).into_iter();
            names.map(|(a, b)| format!("{a}, {b}")).collect::<Vec<_>>()
        };
        let (left, right) = (Some([0, 60, 50, 100]), Some([50, 0, 100, 30]));
        assert_eq!(
            names(&[
                part("m", "view 3 · 1/2", left),
                part("m", "view 3 · 2/2", right)
            ]),
            ["Frame 1, left page", "Frame 2, right page"]
        );
        assert_eq!(
            names(&[
                part("m", "view 3 · 1/2", left),
                part("m", "view 3 · 2/2", left)
            ]),
            ["Frame 1, start of the record", "Frame 2, continued"]
        );
        assert_eq!(
            names(&[part("m", "view 3", right), part("n", "view 4", None)]),
            ["View 3, start of the record", "View 4, continued"]
        );
    }
}
