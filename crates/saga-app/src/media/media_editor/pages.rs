//! The media editor: the pages of the record beside the fields.

use std::path::{Path, PathBuf};

use gpui::prelude::*;
use gpui::{Context, PathPromptOptions, Role, SharedString, div, px, rgb};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_usecases::transcription::{Known, known, known_of_citation, of_citation, transcript};

use crate::i18n::tr;
use crate::media::document_view::{GROUND, GROUND_LINE, GROUND_MUTED, GROUND_TEXT};
use crate::media::media_editor::{MediaEditor, MediaRequest, Page};
use crate::media::record_image::{image_name, records_of};
use crate::media::thumbnails::{SIZE_NORMAL, Thumbnails};
use crate::ui::form::value;
use crate::ui::picture::thumbnail;
use crate::ui::theme;

impl MediaEditor {
    /// The records the media shows, with their transcriptions.
    pub(super) fn read_records(&mut self, db: &DbGeneric, cx: &mut Context<Self>) {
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
        self.record_texts = self
            .records
            .iter()
            .map(|r| {
                let note = of_citation(db, &r.citation)?;
                Some((note.handle.clone()?, note.get()))
            })
            .collect();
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
        self.read_cards(db, cx);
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
            self.follow_picture(cx);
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
        self.follow_picture(cx);
        cx.notify();
    }

    pub(super) fn files(&self) -> Vec<PathBuf> {
        self.pages.iter().map(|p| p.file.clone()).collect()
    }

    /// The thumbnails of the images, when there are several, made in the background.
    pub(super) fn make_thumbs(&mut self, cx: &mut Context<Self>) {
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
            let citation = self.records[self.record].citation.clone();
            self.cards
                .update(cx, |cards, cx| cards.pick(&citation, 0, cx));
            self.show_pages(cx);
        }
    }

    /// Whether the media is an image of something no card is about, such as the page of an online tree.
    fn has_other_records(&self, cx: &gpui::App) -> bool {
        let cards = self.cards.read(cx);
        let mut records = self.records.iter();
        self.records.len() > 1 && records.any(|r| cards.parts_of(&r.citation).is_empty())
    }

    /// The media objects of the images shown, in their order.
    pub fn page_handles(&self) -> Vec<Option<Handle>> {
        self.pages.iter().map(|p| p.media.clone()).collect()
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
    pub(super) fn render_pages(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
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
                // The cards of the records are the way to them, for those that have one.
                .when(!reading && self.has_other_records(cx), |d| {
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
}
