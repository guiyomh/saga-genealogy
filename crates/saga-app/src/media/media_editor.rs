//! The media editor (D21): port of gramps/gui/editors/editmedia.py (`EditMedia`): the title (description), the path relative to the media base path, "Choose another file…" (`select_file` with `AddMedia`, then `update_checksum`), the date, the MIME type (`determine_mime`), the tags, Private, the Gramps ID; the tabs citations, attributes (`MediaAttrEmbedList`), notes and references (`MediaBackRefList`). The save rules are `saga_usecases::edit::save_media`.
//!
//! The image fills the left of the editor (`crate::media::record_picture`), with the other images of the same record under it, when a citation has several: Gramps opens it in another program. "Read the handwriting" takes the place of the fields and reads every image of the record (`crate::media::reading`); the text of each is kept in a note of its own media object. Both are Saga's, at the user's request (`port/notes.md`, M9).
//!
//! The people and objects framed in the media are the references that point to it with a region (`MediaRef.get_rectangle`, which `EditMediaRef` edits, gramps/gui/editors/editmediaref.py), listed with the region in percent of the image; the region is drawn in the document view (D5, `crate::media::document`).

use std::path::{Path, PathBuf};

use gpui::{
    Context, Entity, EventEmitter, FontWeight, PathPromptOptions, Role, SharedString, Window, div,
    prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputEvent, InputState};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::Rect;
use saga_model::notetype::NoteType;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::sagatype::SagaType;
use saga_usecases::media::MediaPaths;
use saga_usecases::transcription::{Known, known, known_of_citation, transcript};

use crate::i18n::{gramps, tr};
use crate::media::document_view::{GROUND, GROUND_LINE, GROUND_MUTED, GROUND_TEXT};
use crate::media::reading::{Reading, ReadingEvent};
use crate::media::record_image::{RecordImages, image_name, records_of};
use crate::media::record_picture::{PictureEvent, RecordPicture};
use crate::media::thumbnails::{SIZE_NORMAL, Thumbnails};
use crate::records::editor::choices::{back_references, class_label, object_label};
use crate::records::editor::frame::{EditorEvent, header, wide_frame};
use crate::records::editor::rows::FieldRows;
use crate::records::editor::sections::{
    RefList, SectionRequest, Sections, TagField, backref_section, ref_section, section_card,
};
use crate::ui::form::{button, error_banner, label, link, text_input, value};
use crate::ui::picture::thumbnail;
use crate::ui::theme;

/// The width of the fields, and of the reading in their place.
const FIELDS: f32 = 430.;
/// The lines of a transcription shown before "Show all".
const TRANSCRIPTION_LINES: usize = 5;

/// What the media editor asks of the workspace, beside what every editor does.
#[derive(Debug, Clone, PartialEq)]
pub enum MediaRequest {
    /// Keep the transcription of each media object.
    Keep(Vec<(Handle, String)>),
    /// Open the Preferences, to install the model that reads.
    Preferences,
    /// Add images to the record of this citation.
    AddImages(Handle, Vec<PathBuf>),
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

/// A reference that frames a region of the media: the referring object's class, handle and label, and the region.
#[derive(Debug, Clone, PartialEq)]
pub struct Framed {
    pub class: String,
    pub handle: Handle,
    pub label: String,
    pub rect: Rect,
}

/// The references to `media` that frame a region of it, in the order of the back references.
pub fn framed(db: &DbGeneric, media: &str) -> Vec<Framed> {
    let mut out = Vec::new();
    for (class, handle, label) in back_references(db, media) {
        let list = match class.as_str() {
            "Person" => db
                .get_person_from_handle(&handle)
                .ok()
                .map(|o| o.get_media_list().clone()),
            "Family" => db
                .get_family_from_handle(&handle)
                .ok()
                .map(|o| o.get_media_list().clone()),
            "Event" => db
                .get_event_from_handle(&handle)
                .ok()
                .map(|o| o.get_media_list().clone()),
            "Place" => db
                .get_place_from_handle(&handle)
                .ok()
                .map(|o| o.get_media_list().clone()),
            "Source" => db
                .get_source_from_handle(&handle)
                .ok()
                .map(|o| o.get_media_list().clone()),
            "Citation" => db
                .get_citation_from_handle(&handle)
                .ok()
                .map(|o| o.get_media_list().clone()),
            _ => None,
        };
        for media_ref in list.unwrap_or_default() {
            if media_ref.r#ref.as_deref() == Some(media)
                && let Some(rect) = media_ref.get_rectangle()
                && rect != [0, 0, 100, 100]
            {
                out.push(Framed {
                    class: class.clone(),
                    handle: handle.clone(),
                    label: label.clone(),
                    rect,
                });
            }
        }
    }
    out
}

/// A region in percent: "x1 %, y1 % → x2 %, y2 %".
pub fn region_text(rect: Rect) -> String {
    format!(
        "{} %, {} % → {} %, {} %",
        rect[0], rect[1], rect[2], rect[3]
    )
}

/// What the editor knows of the file: its full path, whether it is found, its size in pixels and bytes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FileInfo {
    pub full: String,
    pub found: bool,
    pub pixels: Option<(u32, u32)>,
    pub bytes: Option<u64>,
}

/// The file of a media path.
pub fn file_info(paths: &MediaPaths, path: &str) -> FileInfo {
    let full = paths.full_path(path).unwrap_or_default();
    let file = Path::new(&full);
    let found = file.is_file();
    let bytes = found
        .then(|| std::fs::metadata(file).map(|m| m.len()).ok())
        .flatten();
    let pixels = found
        .then(|| crate::media::imageutil::image_size(file))
        .filter(|(w, h)| *w > 0 && *h > 0);
    FileInfo {
        full,
        found,
        pixels,
        bytes,
    }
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
    framed: Vec<Framed>,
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
    /// The texts of the transcriptions, by media object.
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
            tr("Source Citations"),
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
        let (framed, backrefs) = match &media.handle {
            Some(h) => (framed(db, h), back_references(db, h)),
            None => (Vec::new(), Vec::new()),
        };
        let picture = cx.new(|cx| RecordPicture::wide(Vec::new(), cx));
        cx.subscribe(&picture, |this, picture, event: &PictureEvent, cx| {
            match event {
                PictureEvent::Framed(index, rect) => {
                    if let Some(reading) = &this.reading {
                        reading.update(cx, |r, cx| r.set_area(*index, Some(*rect), cx));
                    }
                }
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
        cx.observe(&picture, |_, _, cx| cx.notify()).detach();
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
            framed,
            backrefs,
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

    /// The records the media shows, with their transcriptions.
    fn read_records(&mut self, db: &DbGeneric, cx: &mut Context<Self>) {
        let shown = self.records.get(self.record).map(|r| r.citation.clone());
        self.records = match &self.base.handle {
            Some(handle) => records_of(db, handle),
            None => Vec::new(),
        };
        self.record = self
            .records
            .iter()
            .position(|r| Some(&r.citation) == shown.as_ref())
            .unwrap_or(0);
        self.known = self
            .records
            .iter()
            .map(|r| known_of_citation(db, &r.citation))
            .collect();
        self.known.push(match &self.base.handle {
            Some(handle) => known(db, handle),
            None => Known::default(),
        });
        self.transcriptions = self
            .records
            .iter()
            .flat_map(|r| r.images.iter().map(|(_, media, _)| media))
            .chain(&self.base.handle)
            .filter_map(|media| {
                let note = transcript(db, media)?;
                Some((media.clone(), (note.handle.clone()?, note.get())))
            })
            .collect();
        self.show_pages(cx);
    }

    /// The file of the media as the path field has it, when it is an image that can be shown.
    fn own_file(&self, cx: &gpui::App) -> Option<PathBuf> {
        let path = value(&self.path, cx);
        if crate::media::remote_media::is_remote(&path) {
            let thumbs = Thumbnails::from_config().thumb_dir;
            return crate::media::remote_media::cached(&thumbs, &path);
        }
        let full = PathBuf::from(self.paths.full_path(&path).ok()?);
        let mime = if path == *self.base.get_path() {
            self.base.get_mime_type().clone()
        } else {
            saga_xml::mime::get_type(&saga_db::file::find_file(&saga_model::path::text(&full)))
        };
        (mime.starts_with("image/") && full.is_file()).then_some(full)
    }

    /// Show the images of the record chosen, or the media's alone.
    pub(crate) fn show_pages(&mut self, cx: &mut Context<Self>) {
        let own = self.own_file(cx);
        let handle = self.base.handle.clone();
        let transcription = |media: &Handle| {
            self.transcriptions
                .iter()
                .find(|(h, _)| h == media)
                .map(|(_, t)| t.clone())
        };
        let mut pages: Vec<Page> = self
            .records
            .get(self.record)
            .into_iter()
            .flat_map(|record| &record.images)
            .filter_map(|(file, media, name)| {
                // The file of this media is the one of the path field.
                let file = if Some(media) == handle.as_ref() {
                    own.clone()?
                } else {
                    file.clone()
                };
                Some(Page {
                    file,
                    media: Some(media.clone()),
                    name: name.clone(),
                    transcription: transcription(media),
                })
            })
            .collect();
        if !pages.iter().any(|p| p.media == handle)
            && let Some(file) = own
        {
            pages.insert(
                0,
                Page {
                    file,
                    name: image_name(self.base.get_description(), 0),
                    transcription: handle.as_ref().and_then(transcription),
                    media: handle.clone(),
                },
            );
        }
        if pages == self.pages && !self.thumbs.is_empty() {
            return cx.notify();
        }
        let same_files = pages
            .iter()
            .map(|p| &p.file)
            .eq(self.pages.iter().map(|p| &p.file));
        // The image shown stays, else the media's own comes first.
        let current = self.picture.read(cx).index();
        let shown = self.pages.get(current).and_then(|p| p.media.clone());
        let index = pages
            .iter()
            .position(|p| shown.is_some() && p.media == shown)
            .or_else(|| pages.iter().position(|p| p.media == handle))
            .unwrap_or(0);
        self.pages = pages;
        if !same_files {
            // The parts framed, and the texts, were those of the images before.
            if self
                .reading
                .as_ref()
                .is_some_and(|r| !r.read(cx).has_text(cx))
            {
                self.reading = None;
            }
            self.make_thumbs(cx);
        }
        let files = self.files();
        self.picture.update(cx, |p, cx| {
            if p.files() != files {
                p.set_files(files, index, cx);
            }
            if p.files().is_empty() {
                p.missing = tr("No image to show for this file.");
                p.expanded = false;
            }
        });
        cx.notify();
    }

    fn files(&self) -> Vec<PathBuf> {
        self.pages.iter().map(|p| p.file.clone()).collect()
    }

    /// The thumbnails of the images, when there are several, made in the background.
    fn make_thumbs(&mut self, cx: &mut Context<Self>) {
        self.thumbs = vec![None; self.pages.len()];
        if self.pages.len() < 2 {
            return;
        }
        let files = self.files();
        let of = files.clone();
        let task = cx.background_executor().spawn(async move {
            let thumbs = Thumbnails::from_config();
            of.iter()
                .map(|file| {
                    thumbs
                        .get_thumbnail_path(&saga_model::path::text(file), None, None, SIZE_NORMAL)
                        .file()
                        .map(Path::to_owned)
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let made = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.files() == files {
                    this.thumbs = made;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Show the images of the next record the media belongs to.
    pub fn next_record(&mut self, cx: &mut Context<Self>) {
        if self.records.len() > 1 && self.reading.is_none() {
            self.record = (self.record + 1) % self.records.len();
            self.show_pages(cx);
        }
    }

    /// The media objects of the images shown, in their order.
    pub fn page_handles(&self) -> Vec<Option<Handle>> {
        self.pages.iter().map(|p| p.media.clone()).collect()
    }

    /// Read the handwriting of the images shown, in place of the fields.
    pub fn open_reading(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A media object that is not in the tree yet has nowhere to keep its transcription.
        if self.reading.is_some()
            || self.pages.is_empty()
            || self.pages.iter().any(|p| p.media.is_none())
        {
            return;
        }
        let files = self
            .pages
            .iter()
            .map(|p| (p.file.clone(), p.name.clone()))
            .collect();
        let known = self.known.get(self.record).cloned().unwrap_or_default();
        let media = self.page_handles();
        let reading = cx.new(|cx| Reading::new(files, &known, window, cx));
        cx.subscribe(&reading, move |this, _, event: &ReadingEvent, cx| {
            match event {
                ReadingEvent::Frame(index) => {
                    this.picture.update(cx, |p, cx| p.start_framing(*index, cx));
                }
                ReadingEvent::Close => this.close_reading(cx),
                ReadingEvent::Keep(texts) => {
                    let texts = media
                        .iter()
                        .zip(texts)
                        .filter_map(|(media, text)| Some((media.clone()?, text.clone())))
                        .collect();
                    cx.emit(MediaRequest::Keep(texts));
                }
                ReadingEvent::Preferences => cx.emit(MediaRequest::Preferences),
            }
            cx.notify();
        })
        .detach();
        cx.observe(&reading, |this, reading, cx| {
            let areas = reading.read(cx).areas();
            this.picture.update(cx, |p, cx| p.set_areas(areas, cx));
            cx.notify();
        })
        .detach();
        self.reading = Some(reading);
        self.picture.update(cx, |p, _| p.expanded = false);
        cx.notify();
    }

    /// The fields again.
    pub fn close_reading(&mut self, cx: &mut Context<Self>) {
        self.reading = None;
        self.picture.update(cx, |p, cx| {
            p.stop_framing(cx);
            p.set_areas(Vec::new(), cx);
        });
        cx.notify();
    }

    /// Escape, or a shortcut that closes or saves the editor, while something is over its fields: that is closed first, after a question when a text that was read is not kept. Whether there was something. An enlarged image leaves the buttons in reach, so it is in the way of Escape alone.
    pub fn step_back(&mut self, escape: bool, cx: &mut Context<Self>) -> bool {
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

    /// Choose the other images of the record in the file dialog.
    fn pick_images(&mut self, citation: Handle, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(SharedString::from(tr("Add an image"))),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(files))) = paths.await {
                let _ = this.update(cx, |_, cx| {
                    cx.emit(MediaRequest::AddImages(citation.clone(), files))
                });
            }
        })
        .detach();
    }

    /// The images of the record under the one shown, and "Add an image"; none for a media no citation refers to.
    fn render_pages(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let record = self.records.get(self.record)?;
        let citation = record.citation.clone();
        let index = self.picture.read(cx).index();
        let reading = self.reading.is_some();
        let several = self.pages.len() > 1;
        let tool = |id: &'static str, text: String| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(text.clone())
                .flex_none()
                .px_3()
                .py_1p5()
                .rounded(px(8.))
                .bg(rgb(GROUND_LINE))
                .hover(|d| d.bg(rgb(0x33403d)))
                .text_size(px(13.))
                .text_color(rgb(GROUND_TEXT))
                .cursor_pointer()
                .child(text)
        };
        let images = several.then(|| {
            div()
                .id("media-pages")
                .flex_1()
                .min_w_0()
                .overflow_x_scroll()
                .flex()
                .gap_2()
                .children(self.pages.iter().enumerate().map(|(i, page)| {
                    let id = format!("media-page-{i}");
                    div()
                        .id(SharedString::from(id.clone()))
                        .debug_selector(move || id)
                        .role(Role::Button)
                        .aria_label(page.name.clone())
                        .flex_none()
                        .p_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .rounded(px(9.))
                        .when(i == index, |d| d.bg(rgb(theme::ACCENT)))
                        .cursor_pointer()
                        .text_size(px(12.))
                        .text_color(rgb(GROUND_TEXT))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.picture.update(cx, |p, cx| p.show(i, cx));
                        }))
                        .child(thumbnail(self.thumbs.get(i).cloned().flatten(), 78., 52.))
                        .child(page.name.clone())
                }))
        });
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_3()
                .px_4()
                .py_2()
                .bg(rgb(GROUND))
                .border_t_1()
                .border_color(rgb(GROUND_LINE))
                .child(
                    div()
                        .when(several, |d| d.w(px(210.)).flex_none())
                        .when(!several, |d| d.flex_1().min_w_0())
                        .text_size(px(12.))
                        .text_color(rgb(GROUND_MUTED))
                        .line_clamp(3)
                        .text_ellipsis()
                        .child(record.label.clone()),
                )
                .children(images)
                .when(!reading && self.records.len() > 1, |d| {
                    d.child(
                        tool("media-next-record", tr("Other record"))
                            .on_click(cx.listener(|this, _, _, cx| this.next_record(cx))),
                    )
                })
                .when(!reading, |d| {
                    d.child(
                        tool("media-add-image", format!("+ {}", tr("Add an image"))).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.pick_images(citation.clone(), cx)
                            }),
                        ),
                    )
                })
                .into_any_element(),
        )
    }

    /// The transcription, image after image, and "Read the handwriting"; none without an image.
    fn render_transcription(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if self.pages.is_empty() {
            return None;
        }
        let several = self.pages.len() > 1;
        let own = self
            .pages
            .iter()
            .find(|p| p.media == self.base.handle)
            .and_then(|p| p.transcription.as_ref())
            .map(|(note, _)| note.clone());
        let texts: Vec<(&str, &str)> = self
            .pages
            .iter()
            .filter_map(|p| Some((p.name.as_str(), p.transcription.as_ref()?.1.as_str())))
            .collect();
        let lines: usize = texts.iter().map(|(_, t)| t.lines().count()).sum();
        let long = lines > TRANSCRIPTION_LINES || texts.len() > 1;
        let mut body = div().flex().flex_col().gap_2().text_size(px(14.));
        let mut left = if self.whole_text {
            usize::MAX
        } else {
            TRANSCRIPTION_LINES
        };
        for (name, text) in &texts {
            if left == 0 {
                break;
            }
            let shown: Vec<&str> = text.lines().take(left).collect();
            left -= shown.len();
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .when(several, |d| {
                        d.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(theme::MUTED))
                                .child((*name).to_owned()),
                        )
                    })
                    .children(shown.into_iter().map(|line| div().child(line.to_owned()))),
            );
        }
        let new = self.base.handle.is_none();
        Some(
            div()
                .id("media-transcription")
                .role(Role::Group)
                .aria_label(tr("Transcription"))
                .p_3()
                .flex()
                .flex_col()
                .gap_3()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(theme::ACCENT_TINT))
                .bg(rgb(theme::PANEL))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(tr("Transcription")),
                        )
                        .children(own.map(|note| {
                            link("media-transcription-edit", tr("Correct")).on_click(cx.listener(
                                move |_, _, _, cx| {
                                    cx.emit(SectionRequest::Open(ObjKey::Note, note.clone()))
                                },
                            ))
                        })),
                )
                .child(if texts.is_empty() {
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(if new {
                            tr("Save the media first: its transcription is kept with it.")
                        } else {
                            tr("No transcription.")
                        })
                } else {
                    body
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_4()
                        .when(!new, |d| {
                            d.child(
                                button("media-read", tr("Read the handwriting"), true).on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.open_reading(window, cx)
                                    }),
                                ),
                            )
                        })
                        .when(long, |d| {
                            let text = if self.whole_text {
                                tr("Show less")
                            } else {
                                tr("Show all")
                            };
                            d.child(link("media-transcription-all", text).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.whole_text = !this.whole_text;
                                    cx.notify();
                                },
                            )))
                        }),
                )
                .into_any_element(),
        )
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

    /// The references that frame a region of the media.
    pub fn framed(&self) -> &[Framed] {
        &self.framed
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

    fn pick_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(tr("Choose another file…"))),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| this.choose_file(&path, window, cx));
            }
        })
        .detach();
    }
}

impl Render for MediaEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
        let mut framed_rows = div().flex().flex_col().gap_1();
        for f in &self.framed {
            framed_rows = framed_rows.child(
                div()
                    .flex()
                    .gap_3()
                    .text_sm()
                    .child(div().flex_1().child(f.label.clone()))
                    .child(
                        div()
                            .text_color(rgb(theme::MUTED))
                            .child(class_label(&f.class)),
                    )
                    .child(div().child(region_text(f.rect))),
            );
        }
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
                        .child(link("media-choose", tr("Choose another file…")).on_click(
                            cx.listener(|this, _, window, cx| this.pick_file(window, cx)),
                        ))
                        .when(info.found, |d| {
                            let full = full.clone();
                            d.child(link("media-reveal", tr("Show in Finder")).on_click(
                                cx.listener(move |_, _, _, cx| {
                                    cx.reveal_path(&saga_model::path::to_system(&full))
                                }),
                            ))
                        }),
                );
        let framed = (!self.framed.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(label(tr("People and objects framed")))
                .child(framed_rows)
        });
        let attributes = self.attributes.render(
            "attributes",
            |this: &mut Self| &mut this.attributes,
            Some(add_attribute),
            cx,
        );
        let fields = fields
            .children(framed)
            .child(ref_section(&self.refs[0], 0, cx))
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
            .child(ref_section(&self.refs[1], 1, cx))
            .child(backref_section(
                "media-backrefs",
                tr("Used by"),
                &self.backrefs,
                self.backrefs_open,
                |this: &mut Self| this.backrefs_open = !this.backrefs_open,
                cx,
            ))
            .child(file);
        let head = header(
            self.private,
            &self.saga_id,
            |this: &mut Self| this.private = !this.private,
            cx,
        );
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
