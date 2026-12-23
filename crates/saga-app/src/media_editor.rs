//! The media editor (D21): port of gramps/gui/editors/editmedia.py (`EditMedia`): the title (description), the path relative to the media base path, "Choose another file…" (`select_file` with `AddMedia`, then `update_checksum`), the date, the MIME type (`determine_mime`), the tags, Private, the Gramps ID; the tabs citations, attributes (`MediaAttrEmbedList`), notes and references (`MediaBackRefList`). The save rules are `saga_usecases::edit::save_media`.
//!
//! The people and objects framed in the media are the references that point to it with a region (`MediaRef.get_rectangle`, which `EditMediaRef` edits, gramps/gui/editors/editmediaref.py), listed with the region in percent of the image; the region is drawn in the document view (D5, `crate::document`).

use std::path::{Path, PathBuf};

use gpui::{
    Context, Entity, EventEmitter, PathPromptOptions, Role, SharedString, Window, div, img,
    prelude::*, px, rgb,
};
use gpui_component::input::{Input, InputState};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::grampstype::GrampsType;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::Rect;
use saga_model::notetype::NoteType;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_usecases::media::MediaPaths;

use crate::editor::{
    EditorEvent, FieldRows, RefList, SectionRequest, Sections, TagField, back_references,
    backref_section, class_label, error_banner, frame, header, label, link, ref_section,
    section_card, text_input, two_columns, value,
};
use crate::i18n::{gramps, tr};
use crate::theme;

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
        .then(|| crate::imageutil::image_size(file))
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
    date: Entity<crate::date_input::DateInput>,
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
    gramps_id: Entity<InputState>,
    title: String,
    error: Option<(String, String)>,
}

impl EventEmitter<EditorEvent> for MediaEditor {}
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
        MediaEditor {
            paths: MediaPaths::of(db),
            description: text_input(window, cx, media.get_description(), gramps("Title")),
            path: text_input(window, cx, media.get_path(), gramps("Path")),
            date: {
                let date = cx.new(|cx| {
                    crate::date_input::DateInput::new(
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
            gramps_id: text_input(
                window,
                cx,
                media.get_gramps_id().map(String::as_str).unwrap_or(""),
                gramps("ID"),
            ),
            title,
            error: None,
            base: media,
        }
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
        cx.notify();
    }

    /// Write the date, as typing would.
    pub fn set_date(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.date.update(cx, |d, cx| d.set_text(text, window, cx));
        cx.notify();
    }

    /// A file chosen in the file dialog: its path relative to the media base path, and its checksum (`_update_addmedia`, `update_checksum`).
    pub fn choose_file(&mut self, chosen: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let full = chosen.to_string_lossy().into_owned();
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
        let gid = value(&self.gramps_id, cx);
        media.set_gramps_id((!gid.trim().is_empty()).then(|| gid.trim().to_owned()));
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
        let remote = crate::remote_media::is_remote(&path);
        let mut info = file_info(&self.paths, &path);
        // A Saga addition: a URL shows its downloaded copy, if the media list fetched it (`crate::remote_media`).
        let local = remote
            .then(|| {
                crate::remote_media::cached(
                    &crate::thumbnails::Thumbnails::from_config().thumb_dir,
                    &path,
                )
            })
            .flatten();
        if let Some(local) = &local {
            info = file_info(&self.paths, &local.to_string_lossy());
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
        } else {
            tr("file not found")
        });
        let full = PathBuf::from(&info.full);
        let preview = (info.found && (local.is_some() || mime.starts_with("image/"))).then(|| {
            div()
                .w(px(200.))
                .h(px(200.))
                .rounded_md()
                .bg(rgb(theme::BG))
                .child(img(full.clone()).max_w(px(200.)).max_h(px(200.)))
        });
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
        let left = div()
            .flex()
            .flex_col()
            .gap_3()
            .children(error_banner(&self.error))
            .child(label(gramps("Title")))
            .child(Input::new(&self.description))
            .child(label(gramps("Path")))
            .child(Input::new(&self.path))
            .child(
                div()
                    .flex()
                    .gap_3()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::MUTED))
                            .child(tr("Relative to the base media folder")),
                    )
                    .child(
                        link("media-choose", tr("Choose another file…")).on_click(
                            cx.listener(|this, _, window, cx| this.pick_file(window, cx)),
                        ),
                    )
                    .when(info.found, |d| {
                        let full = full.clone();
                        d.child(
                            link("media-reveal", tr("Show in Finder"))
                                .on_click(cx.listener(move |_, _, _, cx| cx.reveal_path(&full))),
                        )
                    }),
            )
            .child(label(gramps("Date")))
            .child(self.date.clone())
            .child(label(gramps("Type")))
            .child(
                div()
                    .id("media-type")
                    .role(Role::Status)
                    .aria_label(mime.clone())
                    .text_sm()
                    .child(mime),
            )
            .child(
                div()
                    .id("media-file")
                    .text_size(px(12.))
                    .text_color(rgb(if info.found { theme::MUTED } else { 0x8a1f1f }))
                    .child(facts.join(" · ")),
            )
            .children(preview)
            .child(label(tr("People and objects framed")))
            .child(framed_rows)
            .child(self.tags.render(cx))
            .into_any_element();
        let attributes = self.attributes.render(
            "attributes",
            |this: &mut Self| &mut this.attributes,
            Some(add_attribute),
            cx,
        );
        let mut right = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(ref_section(&self.refs[0], 0, cx));
        right = right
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
            ));
        let head = header(
            self.private,
            &self.gramps_id,
            |this: &mut Self| this.private = !this.private,
            cx,
        );
        frame(
            self.title.clone(),
            head,
            two_columns(left, right.into_any_element()),
            false,
            cx,
        )
    }
}
