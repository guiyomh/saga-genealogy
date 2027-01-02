//! The editor of a citation: its record, its links and its images.

use gpui::prelude::*;
use gpui::{Context, Entity, Role, div, px, rgb};
use gpui_component::input::{Input, Textarea};
use saga_calc::records::{Act, act_of, is_record};
use saga_calc::tool::duplicaterecords::subjects;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::get_date;
use saga_model::event::Event;
use saga_model::eventtype::EventType;
use saga_model::sagatype::SagaType;
use saga_usecases::comparetrees::of_name;
use saga_usecases::labels::{event_of, people_names};

use crate::i18n::{gramps, tr};
use crate::media::record_picture::RecordPicture;
use crate::records::editor::choices::{confidence_labels, matches};
use crate::records::record_editor::{AddImages, DownloadImage, Record, RecordEditor};
use crate::ui::checkbox::checkbox;
use crate::ui::form::{button, chip, label, value};
use crate::ui::theme;

/// The images of a citation's record, on the citation's own, when it has some.
pub(super) fn picture_of(
    db: &DbGeneric,
    record: &Record,
    cx: &mut Context<RecordEditor>,
) -> Option<Entity<RecordPicture>> {
    let Record::Citation(citation) = record else {
        return None;
    };
    let (pages, at) = crate::media::record_image::pages(db, citation);
    let files: Vec<_> = pages.into_iter().map(|(file, _)| file).collect();
    (!files.is_empty()).then(|| {
        cx.new(|cx| {
            let mut picture = RecordPicture::new(files, cx);
            picture.show(at, cx);
            picture
        })
    })
}

/// An event of the citation, and whether the citation is its record.
pub(super) struct EventOf {
    event: Handle,
    /// The box that says that it is not.
    label: String,
    /// When the editor opened.
    was: bool,
    is: bool,
}

/// The events of a citation whose record Saga looks for: the births, the marriages, then the deaths, the latest first: a record is most often the one of the latest event it tells.
pub(super) fn events_of(db: &DbGeneric, record: &Record) -> Vec<EventOf> {
    let Record::Citation(citation) = record else {
        return Vec::new();
    };
    let Some(handle) = &citation.handle else {
        return Vec::new();
    };
    let mut handles = db.find_backlink_handles(handle, Some(&["Event"]));
    handles.sort();
    handles.dedup();
    let mut events: Vec<(Act, Event)> = handles
        .into_iter()
        .filter_map(|(_, event)| db.get_event_from_handle(&event).ok())
        .filter(|event| event.citation_list.contains(handle))
        .filter_map(|event| Some((act_of(&event.r#type)?, event)))
        .collect();
    events.sort_by_key(|(act, event)| (*act, std::cmp::Reverse(event.date.get_sort_value())));
    let subjects = subjects(db, handle);
    let people = |event: &Event| {
        let subject = subjects
            .iter()
            .find(|s| Some(&s.handle) == event.handle.as_ref());
        subject.map(|s| people_names(&s.people)).unwrap_or_default()
    };
    let alone = |act: Act| events.iter().filter(|(a, _)| *a == act).count() == 1;
    events
        .iter()
        .map(|(act, event)| {
            let is = is_record(db, event, citation, *act);
            EventOf {
                event: event.handle.clone().unwrap_or_default(),
                label: if alone(*act) {
                    not_record_label(*act)
                } else {
                    not_record_of(event, &people(event))
                },
                was: is,
                is,
            }
        })
        .collect()
}

/// The box that says that a source is not the record.
fn not_record_label(act: Act) -> String {
    match act {
        Act::Birth => tr("This is not the birth or baptism record"),
        Act::Marriage => tr("This is not the marriage record"),
        Act::Death => tr("This is not the death or burial record"),
    }
}

/// The same box when the citation has several events of that kind: whose it is, and when.
fn not_record_of(event: &Event, people: &str) -> String {
    let text = match event.r#type.value() {
        EventType::BIRTH => tr("This is not the birth record of %s"),
        EventType::BAPTISM => tr("This is not the baptism record of %s"),
        EventType::MARRIAGE => tr("This is not the marriage record of %s"),
        EventType::DEATH => tr("This is not the death record of %s"),
        EventType::BURIAL => tr("This is not the burial record of %s"),
        _ => String::new(),
    };
    let label = if text.is_empty() || people.is_empty() {
        let what = if people.is_empty() {
            event.r#type.to_string()
        } else {
            event_of(&event.r#type.to_string(), people)
        };
        format!("{} · {what}", tr("This is not the record"))
    } else {
        of_name(&text, people)
    };
    match get_date(event) {
        date if date.is_empty() => label,
        date => format!("{label} ({date})"),
    }
}

impl RecordEditor {
    /// What the user changed: the events, and whether the citation is now their record.
    pub fn changed_records(&self) -> Vec<(Handle, bool)> {
        let changed = self.events.iter().filter(|event| event.was != event.is);
        changed
            .map(|event| (event.event.clone(), event.is))
            .collect()
    }

    pub(super) fn render_citation(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut row = div().flex().flex_wrap().gap_1();
        for (level, text) in confidence_labels().into_iter().enumerate() {
            let level = level as i64;
            row = row.child(
                chip(
                    format!("record-confidence-{level}"),
                    text,
                    self.confidence == level,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.confidence = level;
                    cx.notify();
                })),
            );
        }
        let mut list = div().flex().flex_col();
        for (i, (handle, text)) in matches(&self.choices, &value(&self.link_query, cx), 6)
            .into_iter()
            .enumerate()
        {
            let choice = (handle.clone(), text.clone());
            let query = self.link_query.clone();
            list = list.child(
                div()
                    .id(("record-match", i))
                    .role(Role::ListBoxOption)
                    .aria_label(text.clone())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_link(Some(choice.clone()), window, cx);
                        query.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                    }))
                    .child(text.clone()),
            );
        }
        let fields = self
            .render_fields(cx)
            .children(self.render_links(cx))
            .when(self.picture.is_none(), |d| {
                d.child(div().flex().children(self.render_add_image(cx)))
            })
            .children(self.events.iter().enumerate().map(|(i, event)| {
                checkbox(format!("record-not-act{i}"), event.label.clone(), !event.is).on_click(
                    cx.listener(move |this, _, _, cx| {
                        let is = &mut this.events[i].is;
                        *is = !*is;
                        cx.notify();
                    }),
                )
            }))
            .child(label(gramps("Confidence")))
            .child(row)
            .child(label(gramps("Source")))
            .child(
                div().text_sm().child(
                    self.link
                        .as_ref()
                        .map_or_else(|| tr("No source"), |(_, t)| t.clone()),
                ),
            )
            .child(Input::new(&self.link_query))
            .child(list)
            .child(label(tr("Add a note")))
            .child(Textarea::new(&self.text));
        let Some(picture) = &self.picture else {
            return fields.into_any_element();
        };
        div()
            .flex()
            .gap_6()
            .items_start()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(picture.clone())
                    .child(div().flex().children(self.render_add_image(cx))),
            )
            .child(div().w(px(420.)).flex_none().child(fields))
            .into_any_element()
    }

    /// "See at the archives", and "Download the record's image" when the archive allows it: what the editor offers when the citation has no image.
    pub(super) fn render_links(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let url = self.links.first()?.clone();
        let mut row = div().flex().flex_wrap().gap_2().child(
            button(
                "record-open",
                format!("{} ↗", tr("See at the archives")),
                false,
            )
            .on_click(move |_, _, cx| cx.open_url(&url)),
        );
        if self.picture.is_none()
            && self.citation().is_some()
            && let Some(link) = crate::media::record_image::download_link(&self.links)
        {
            let busy = self.downloading;
            let text = if busy {
                tr("Downloading…")
            } else {
                tr("Download the record's image")
            };
            row = row.child(button("record-download", text, false).when(!busy, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| {
                    this.downloading = true;
                    cx.emit(DownloadImage(link.clone()));
                    cx.notify();
                }))
            }));
        }
        Some(row)
    }

    /// "+ Add an image": the files of the other pages of the record, or of its first one. A citation is added to the tree before its images.
    fn render_add_image(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        self.citation()?;
        Some(
            button(
                "record-add-image",
                format!("+ {}", tr("Add an image")),
                false,
            )
            .debug_selector(|| "record-add-image".to_owned())
            .on_click(cx.listener(|_, _, _, cx| {
                let paths = cx.prompt_for_paths(gpui::PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: true,
                    prompt: Some(tr("Add").into()),
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(Ok(Some(files))) = paths.await {
                        let _ = this.update(cx, |_, cx| cx.emit(AddImages(files)));
                    }
                })
                .detach();
            })),
        )
    }

    /// The web address typed for the record, to add to the links of the citation.
    pub fn record_address(&self, cx: &gpui::App) -> String {
        self.field("address", cx).trim().to_owned()
    }

    /// The page of the citation, from the place and the number typed.
    pub fn record_page(&self, cx: &gpui::App) -> String {
        let Record::Citation(citation) = &self.base else {
            return String::new();
        };
        saga_usecases::labels::record_page(
            citation.get_page(),
            &self.field("page", cx),
            &self.field("number", cx),
        )
    }
}
