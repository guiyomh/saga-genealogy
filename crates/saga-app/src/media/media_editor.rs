//! The media editor (D21): port of gramps/gui/editors/editmedia.py (`EditMedia`): the title (description), the path relative to the media base path, "Choose another file…" (`select_file` with `AddMedia`, then `update_checksum`), the date, the MIME type (`determine_mime`), the tags, Private, the Gramps ID; the tabs citations, attributes (`MediaAttrEmbedList`), notes and references (`MediaBackRefList`). The save rules are `saga_usecases::edit::save_media`.
//!
//! The image fills the left of the editor (`crate::media::record_picture`), with the other images of the same record under it, when a citation has several: Gramps opens it in another program. "Read the handwriting" takes the place of the fields and reads every image of the record (`crate::media::reading`); the text of each is kept in a note of its own media object. Both are Saga's, at the user's request (`port/notes.md`, M9).
//!
//! The records of the image have the same cards as beside it in the document view (`crate::media::record_cards`), with their frames on the image; a Saga addition. What else refers to the media (`MediaBackRefList`) is listed when there is something.

mod pages;
mod reading;
mod records;

use std::path::{Path, PathBuf};

use gpui::{
    Context, Entity, EventEmitter, PathPromptOptions, Role, SharedString, Window, div, prelude::*,
    px, rgb,
};
use gpui_component::input::{Input, InputEvent, InputState};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::media::Media;
use saga_model::mediaref::Rect;
use saga_model::notetype::NoteType;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::sagatype::SagaType;
use saga_usecases::media::MediaPaths;
use saga_usecases::transcription::Known;

use crate::i18n::{gramps, tr};
use crate::media::media_file::file_info;
use crate::media::reading::Reading;
use crate::media::record_cards::RecordCards;
use crate::media::record_image::RecordImages;
use crate::media::record_picture::{PictureEvent, RecordPicture};
use crate::records::editor::choices::object_label;
use crate::records::editor::frame::{EditorEvent, header, wide_frame};
use crate::records::editor::rows::FieldRows;
use crate::records::editor::sections::{
    RefList, SectionRequest, Sections, TagField, backref_section, ref_section, section_card,
};
use crate::ui::form::{error_banner, label, link, text_input, value};
use crate::ui::theme;

/// The width of the fields, and of the reading in their place.
const FIELDS: f32 = 430.;
/// The lines of a transcription shown before "Show all".
const TRANSCRIPTION_LINES: usize = 5;

/// What the media editor asks of the workspace, beside what every editor does.
#[derive(Debug, Clone, PartialEq)]
pub enum MediaRequest {
    /// Keep the texts read on the images as the transcription of the record of this citation; of the media itself when it has no record.
    Keep(Option<Handle>, Vec<String>),
    /// Open the Preferences, to install the model that reads.
    Preferences,
    /// Add images to the record of this citation.
    AddImages(Handle, Vec<PathBuf>),
    /// The record of this citation goes on over these other images: the first one is then framed.
    GoesOn(Handle, Vec<PathBuf>),
    /// Save a frame of the record of a citation on an image: the one at `part` of its own, drawn again or taken away without a rectangle; one more without a part, for the rest of the record.
    FrameRecord {
        citation: Handle,
        media: Handle,
        part: Option<usize>,
        rect: Option<Rect>,
    },
    /// Take the image off a citation it was put on by mistake.
    TakeOff(Handle),
    /// Add another record of this image.
    AnotherRecord,
    /// Open whom a record is about, what it proves or its citation.
    Open(ObjKey, Handle),
    /// Take this file as the media's ([`MediaEditor::choose_file`]), once the computer that has the tree has it.
    ChooseFile(PathBuf),
    /// Delete the media, after a question.
    Delete(Handle),
}

/// What the frame being drawn on the images is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Framing {
    /// This part of what is read.
    Reading(usize),
    /// The record of this citation: its frame of this place, or one more.
    Record(Handle, Option<usize>),
}

/// An image shown: its file, its media object (`None` for a new one) and its name among them.
#[derive(Debug, Clone, PartialEq)]
struct Page {
    file: PathBuf,
    media: Option<Handle>,
    name: String,
    /// Its transcription: the note and its text.
    transcription: Option<(Handle, String)>,
}

fn attr_get(a: &Attribute) -> Vec<String> {
    vec![a.r#type.to_string(), a.value.clone()]
}
fn attr_set(a: &mut Attribute, v: &[String]) {
    a.r#type = AttributeType::from_string(v[0].trim());
    a.value = v[1].clone();
}
fn add_attribute(this: &mut MediaEditor, window: &mut Window, cx: &mut Context<MediaEditor>) {
    this.attributes.push(Attribute::new(), None, window, cx);
}

/// The D21 editor.
pub struct MediaEditor {
    /// The media as opened: its path is the one `determine_mime` compares with.
    base: Media,
    paths: MediaPaths,
    description: Entity<InputState>,
    path: Entity<InputState>,
    date: Entity<crate::ui::date_input::DateInput>,
    /// The checksum of a file chosen in the file dialog (`update_checksum`).
    checksum: Option<String>,
    pub private: bool,
    tags: TagField,
    refs: Vec<RefList>,
    pub attributes: FieldRows<Attribute>,
    /// The records of the image.
    pub cards: Entity<RecordCards>,
    framing: Option<Framing>,
    /// The page of each part being read.
    reading_pages: Vec<usize>,
    /// What refers to the media beside its records.
    backrefs: Vec<(String, Handle, String)>,
    attributes_open: bool,
    backrefs_open: bool,
    saga_id: Entity<InputState>,
    title: String,
    error: Option<(String, String)>,
    /// The images, one at a time.
    pub picture: Entity<RecordPicture>,
    /// The records the media shows, and the one whose images are shown.
    records: Vec<RecordImages>,
    record: usize,
    pages: Vec<Page>,
    thumbs: Vec<Option<PathBuf>>,
    /// The transcription of each record: its note and its text.
    record_texts: Vec<Option<(Handle, String)>>,
    /// The texts still with the images, by media object.
    transcriptions: Vec<(Handle, (Handle, String))>,
    /// What the tree knows of each record, then of the media alone.
    known: Vec<Known>,
    whole_text: bool,
    pub reading: Option<Entity<Reading>>,
}

impl EventEmitter<EditorEvent> for MediaEditor {}
impl EventEmitter<MediaRequest> for MediaEditor {}
impl EventEmitter<SectionRequest> for MediaEditor {}

impl Sections for MediaEditor {
    fn ref_lists(&mut self) -> &mut Vec<RefList> {
        &mut self.refs
    }
    fn tag_field(&mut self) -> &mut TagField {
        &mut self.tags
    }
}

impl MediaEditor {
    pub fn new(
        db: &DbGeneric,
        media: Media,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut citations = RefList::new(
            db,
            ObjKey::Citation,
            tr("Source of the image"),
            &media.citation_list,
            window,
            cx,
        );
        citations.note_type = 0;
        let mut notes = RefList::new(
            db,
            ObjKey::Note,
            gramps("Notes"),
            &media.note_list,
            window,
            cx,
        );
        notes.note_type = NoteType::MEDIA;
        let cards = cx.new(|_| RecordCards::new(true, true, None));
        cx.subscribe_in(&cards, window, Self::on_cards).detach();
        cx.observe(&cards, |_, _, cx| cx.notify()).detach();
        let picture = cx.new(|cx| RecordPicture::wide(Vec::new(), cx));
        cx.subscribe(&picture, |this, picture, event: &PictureEvent, cx| {
            match event {
                PictureEvent::Framed(index, rect) => this.on_framed(*index, *rect, cx),
                PictureEvent::Picked(mark) => this.on_picked(*mark, cx),
                PictureEvent::Expand => {
                    picture.update(cx, |p, cx| {
                        p.expanded = !p.expanded;
                        cx.notify();
                    });
                }
            }
            cx.notify();
        })
        .detach();
        cx.observe(&picture, |this, _, cx| {
            this.follow_picture(cx);
            cx.notify();
        })
        .detach();
        let path = text_input(window, cx, media.get_path(), gramps("Path"));
        cx.subscribe(&path, |this, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.show_pages(cx);
            }
        })
        .detach();
        let mut editor = MediaEditor {
            paths: MediaPaths::of(db),
            description: text_input(window, cx, media.get_description(), gramps("Title")),
            path,
            date: {
                let date = cx.new(|cx| {
                    crate::ui::date_input::DateInput::new(
                        media.get_date_object(),
                        "media-date",
                        window,
                        cx,
                    )
                });
                cx.observe(&date, |_, _, cx| cx.notify()).detach();
                date
            },
            checksum: None,
            private: media.private,
            tags: TagField::new(db, &media.tag_list, window, cx),
            refs: vec![citations, notes],
            attributes: FieldRows::new(
                vec![gramps("Attribute"), gramps("Value")],
                &media.attribute_list,
                None,
                attr_get,
                attr_set,
                window,
                cx,
            ),
            cards,
            framing: None,
            reading_pages: Vec::new(),
            backrefs: Vec::new(),
            attributes_open: false,
            backrefs_open: false,
            saga_id: text_input(
                window,
                cx,
                media.get_saga_id().map(String::as_str).unwrap_or(""),
                gramps("ID"),
            ),
            title,
            error: None,
            base: media,
            picture,
            records: Vec::new(),
            record: 0,
            pages: Vec::new(),
            thumbs: Vec::new(),
            record_texts: Vec::new(),
            transcriptions: Vec::new(),
            known: Vec::new(),
            whole_text: false,
            reading: None,
        };
        editor.read_records(db, cx);
        editor
    }

    /// The media object this editor changes, once it is in the tree.
    pub fn media_handle(&self) -> Option<&Handle> {
        self.base.handle.as_ref()
    }

    /// The tree changed under the editor: the images of the record and the transcriptions are read again. The notes the tree gave to the media, or took from it, since it was opened are given to the editor too: without it, saving would undo that. They are no change of the editor's.
    pub fn refresh(&mut self, db: &DbGeneric, cx: &mut Context<Self>) {
        if let Some(stored) = self
            .base
            .handle
            .as_deref()
            .and_then(|h| db.get_media_from_handle(h).ok())
        {
            let before = std::mem::replace(&mut self.base.note_list, stored.note_list);
            let now = &self.base.note_list;
            let notes = &mut self.refs[1];
            notes
                .items
                .retain(|(h, _)| now.contains(h) || !before.contains(h));
            for note in now.iter().filter(|h| !before.contains(h)) {
                let label = object_label(db, "Note", note).unwrap_or_default();
                notes.add(note.clone(), label);
            }
        }
        self.read_records(db, cx);
    }

    /// Escape, or a shortcut that closes or saves the editor, while something is over its fields: that is closed first, after a question when a text that was read is not kept. Whether there was something. An enlarged image leaves the buttons in reach, so it is in the way of Escape alone.
    pub fn step_back(&mut self, escape: bool, cx: &mut Context<Self>) -> bool {
        self.framing = None;
        if self.picture.update(cx, |p, cx| p.stop_framing(cx)) {
            return true;
        }
        if let Some(reading) = self.reading.clone() {
            if reading.read(cx).has_text(cx) {
                reading.update(cx, |r, cx| r.ask_to_leave(cx));
            } else {
                self.close_reading(cx);
            }
            return true;
        }
        let expanded = escape && self.picture.read(cx).expanded;
        if expanded {
            self.picture.update(cx, |p, _| p.expanded = false);
            cx.notify();
        }
        expanded
    }

    /// The refusal of the last save.
    pub fn set_error(&mut self, title: String, text: String, cx: &mut Context<Self>) {
        self.error = Some((title, text));
        cx.notify();
    }

    /// The refusal of the last save.
    pub fn error(&self) -> Option<&(String, String)> {
        self.error.as_ref()
    }

    /// Write the title, as typing would.
    pub fn set_description(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.description
            .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        cx.notify();
    }

    /// Write the path, as typing would.
    pub fn set_path(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.path
            .update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        self.show_pages(cx);
    }

    /// Write the date, as typing would.
    pub fn set_date(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.date.update(cx, |d, cx| d.set_text(text, window, cx));
        cx.notify();
    }

    /// A file chosen in the file dialog: its path relative to the media base path, and its checksum (`_update_addmedia`, `update_checksum`).
    pub fn choose_file(&mut self, chosen: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let full = saga_model::path::text(chosen);
        self.checksum = Some(saga_db::file::create_checksum(&saga_db::file::normpath(
            &full,
        )));
        let path = saga_usecases::edit::media_file_path(&self.paths, &full);
        self.set_path(&path, window, cx);
        if value(&self.description, cx).trim().is_empty() {
            // `AddMedia`: a new media is titled by its file name.
            let name = chosen
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.set_description(&name, window, cx);
        }
    }

    /// The text of the path field.
    pub fn path_text(&self, cx: &gpui::App) -> String {
        value(&self.path, cx)
    }

    /// The paths a media path is read against.
    pub fn paths(&self) -> &MediaPaths {
        &self.paths
    }

    /// The media as the editor shows it, with the path it was opened with: `save_media` takes the new path apart.
    pub fn media(&self, cx: &gpui::App) -> Media {
        let mut media = self.base.clone();
        media.set_description(value(&self.description, cx));
        media.set_date_object(self.date.read(cx).date(cx));
        if let Some(sum) = &self.checksum {
            media.set_checksum(sum.clone());
        }
        media.private = self.private;
        media.tag_list = self.tags.chosen.clone();
        media.attribute_list = self.attributes.items(cx);
        media.citation_list = self.refs[0].handles();
        media.note_list = self.refs[1].handles();
        let gid = value(&self.saga_id, cx);
        media.set_saga_id((!gid.trim().is_empty()).then(|| gid.trim().to_owned()));
        media
    }

    fn pick_file(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(tr("Choose another file…"))),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |_, cx| cx.emit(MediaRequest::ChooseFile(path)));
            }
        })
        .detach();
    }
}

impl Render for MediaEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let extending = matches!(self.framing, Some(Framing::Record(_, None)));
        self.cards
            .update(cx, |cards, _| cards.extending = extending);
        let cards = (!self.cards.read(cx).is_empty()).then(|| self.cards.clone());
        let path = value(&self.path, cx);
        let remote = crate::media::remote_media::is_remote(&path);
        let mut info = file_info(&self.paths, &path);
        // A Saga addition: a URL shows its downloaded copy, if the media list fetched it (`crate::media::remote_media`).
        let local = remote
            .then(|| {
                crate::media::remote_media::cached(
                    &crate::media::thumbnails::Thumbnails::from_config().thumb_dir,
                    &path,
                )
            })
            .flatten();
        if let Some(local) = &local {
            info = file_info(&self.paths, &saga_model::path::text(local));
        }
        let mime = if path.starts_with("http://") || path.starts_with("https://") {
            saga_xml::mime::REMOTE_MIME.to_owned()
        } else if path != *self.base.get_path() {
            saga_xml::mime::get_type(&saga_db::file::find_file(&info.full))
        } else {
            self.base.get_mime_type().clone()
        };
        let mut facts = Vec::new();
        if let Some((w, h)) = info.pixels {
            facts.push(
                tr("%1$d × %2$d pixels")
                    .replace("%1$d", &w.to_string())
                    .replace("%2$d", &h.to_string()),
            );
        }
        if let Some(bytes) = info.bytes {
            facts.push(tr("%s MB").replace("%s", &format!("{:.1}", bytes as f64 / 1_000_000.0)));
        }
        facts.push(if local.is_some() {
            tr("downloaded copy")
        } else if info.found {
            tr("file found")
        } else if self.paths.coming(&path) {
            tr("file on its way")
        } else {
            tr("file not found")
        });
        let full = PathBuf::from(&info.full);
        let fields = div()
            .flex()
            .flex_col()
            .gap_3()
            .children(error_banner(&self.error))
            .child(label(gramps("Title")))
            .child(Input::new(&self.description))
            .child(label(gramps("Date")))
            .child(self.date.clone())
            .child(self.tags.render(cx))
            .children(cards)
            .children(self.render_transcription(cx));
        let file =
            div()
                .flex()
                .flex_col()
                .gap_2()
                .pt_3()
                .border_t_1()
                .border_color(rgb(theme::LINE))
                .child(label(tr("File")))
                .child(Input::new(&self.path))
                .child(
                    div()
                        .id("media-type")
                        .role(Role::Status)
                        .aria_label(mime.clone())
                        .text_size(px(12.))
                        .text_color(rgb(theme::MUTED))
                        .child(format!(
                            "{} · {mime}",
                            tr("Path relative to the media folder")
                        )),
                )
                .child(
                    div()
                        .id("media-file")
                        .text_size(px(12.))
                        .text_color(rgb(if info.found { theme::MUTED } else { 0x8a1f1f }))
                        .child(facts.join(" · ")),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_x_4()
                        .gap_y_1()
                        .child(
                            link("media-choose", tr("Choose another file…"))
                                .on_click(cx.listener(|this, _, _, cx| this.pick_file(cx))),
                        )
                        .when(info.found, |d| {
                            let full = full.clone();
                            d.child(link("media-reveal", tr("Show in Finder")).on_click(
                                cx.listener(move |_, _, _, cx| {
                                    cx.reveal_path(&saga_model::path::to_system(&full))
                                }),
                            ))
                        }),
                );
        let attributes = self.attributes.render(
            "attributes",
            |this: &mut Self| &mut this.attributes,
            Some(add_attribute),
            cx,
        );
        let fields = fields
            .child(ref_section(&self.refs[1], 1, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(ref_section(&self.refs[0], 0, cx))
                    .child(
                        div()
                            .px_3()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .child(tr("Where the image itself comes from, such as the album of a photo. For a record, its citation is enough.")),
                    ),
            )
            .child(section_card(
                "attributes",
                gramps("Attributes"),
                self.attributes.summary(cx),
                self.attributes.len(),
                self.attributes_open,
                |this: &mut Self| this.attributes_open = !this.attributes_open,
                Some(attributes),
                cx,
            ))
            // Whom and what no card names: the person of a photo, a place.
            .when(!self.backrefs.is_empty(), |d| {
                d.child(backref_section(
                    "media-backrefs",
                    tr("Used by"),
                    &self.backrefs,
                    self.backrefs_open,
                    |this: &mut Self| this.backrefs_open = !this.backrefs_open,
                    cx,
                ))
            })
            .child(file);
        let head = header(
            self.private,
            &self.saga_id,
            |this: &mut Self| this.private = !this.private,
            cx,
        );
        // The reading keeps its text until it is left: no deletion under it.
        let deleted = self.base.handle.clone().filter(|_| self.reading.is_none());
        let head = div()
            .flex()
            .items_center()
            .gap_3()
            .when_some(deleted, |d, handle| {
                d.child(
                    link("media-delete", tr("Delete…"))
                        .debug_selector(|| "media-delete".to_owned())
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(MediaRequest::Delete(handle.clone()))
                        })),
                )
            })
            .child(head)
            .into_any_element();
        let expanded = self.picture.read(cx).expanded;
        let side = div()
            .w(px(FIELDS))
            .flex_none()
            .h_full()
            .border_l_1()
            .border_color(rgb(theme::LINE))
            .map(|d| match &self.reading {
                Some(reading) => d.child(reading.clone()),
                None => d.child(
                    div()
                        .id("media-fields")
                        .size_full()
                        .overflow_y_scroll()
                        .bg(rgb(theme::BG))
                        .px_5()
                        .py_4()
                        .child(fields),
                ),
            });
        let body = div()
            .size_full()
            .flex()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(div().flex_1().min_h_0().child(self.picture.clone()))
                    .children(self.render_pages(cx)),
            )
            .when(!expanded, |d| d.child(side));
        wide_frame(
            self.title.clone(),
            head,
            body.into_any_element(),
            self.reading.is_none(),
            cx,
        )
    }
}
