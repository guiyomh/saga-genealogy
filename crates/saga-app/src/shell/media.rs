//! The media in the window: thumbnails, the document viewer and the reading of a record.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::media::{document_view, media_file};
use crate::records::lines::media_line;

/// The images of a citation, for the strip of the document view.
fn record_lines(
    db: &saga_db::generic::DbGeneric,
    citation: &saga_model::citation::Citation,
) -> Vec<crate::records::lines::MediaLine> {
    let images = crate::media::record_image::images(db, citation);
    let line = |(_, media)| {
        let mut media_ref = saga_model::mediaref::MediaRef::new();
        media_ref.r#ref = Some(media);
        media_line(db, &media_ref)
    };
    images.into_iter().filter_map(line).collect()
}

impl Workspace {
    /// The thumbnail cache in use.
    pub fn thumbnails(&self) -> &Thumbnails {
        &self.thumbs
    }

    /// Use another thumbnail cache; for the tests.
    pub fn set_thumbnail_dir(&mut self, dir: PathBuf) {
        self.thumbs = Thumbnails::new(dir);
    }

    /// Make the missing thumbnails of the sheet's and the family's media on a background thread, then draw them.
    pub(super) fn make_thumbnails(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let mut lines: Vec<crate::records::lines::MediaLine> = Vec::new();
        lines.extend(self.sheet.iter().flat_map(|s| s.all_media()));
        lines.extend(self.family.iter().flat_map(|f| f.media.iter().cloned()));
        // The pictures of the tree's boxes, with "Show images".
        if self.section == Section::Tree {
            let view = self.tree_view.read(cx);
            if view.settings().show_images
                && let Some(pedigree) = view.pedigree()
            {
                lines.extend(
                    pedigree
                        .boxes
                        .iter()
                        .flatten()
                        .filter_map(|b| b.photo.clone()),
                );
            }
        }
        let paths = MediaPaths::of(&tree.db);
        let thumbs = self.thumbs.clone();
        // The sheet's pictures again, at the size it draws them.
        let mut large: Vec<_> = self.sheet.iter().flat_map(|s| s.all_media()).collect();
        for (lines, size) in [
            (&mut lines, crate::media::thumbnails::SIZE_NORMAL),
            (&mut large, crate::media::thumbnails::SIZE_SHEET),
        ] {
            lines.retain(|line| {
                document::thumb_of_size(&paths, &thumbs, line, size).is_none()
                    && crate::records::lines::is_image(line)
            });
        }
        self.want_media(large.iter().chain(&lines).map(|line| line.path.as_str()));
        if lines.is_empty() && large.is_empty() {
            return;
        }
        self.thumb_generation += 1;
        let generation = self.thumb_generation;
        let task = cx.background_executor().spawn(async move {
            document::make_thumbs(
                &paths,
                &thumbs,
                &lines,
                crate::media::thumbnails::SIZE_NORMAL,
            ) + document::make_thumbs(
                &paths,
                &thumbs,
                &large,
                crate::media::thumbnails::SIZE_SHEET,
            )
        });
        cx.spawn(async move |this, cx| {
            let made = task.await;
            if made > 0 {
                let _ = this.update(cx, |this, cx| {
                    if this.thumb_generation == generation {
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// Media files of the tree visited have come: draw them where they are shown, and read the `lists` again.
    pub(crate) fn media_came(&mut self, came: &[String], lists: bool, cx: &mut Context<Self>) {
        let shown = self.document.as_ref().and_then(|view| {
            let view = view.read(cx);
            came.contains(&view.document.path).then_some(view.index)
        });
        if let Some(index) = shown {
            self.show_document(index, cx);
        }
        if let Some(OpenEditor::Media(editor)) = self.editor().cloned() {
            editor.update(cx, |editor, cx| editor.show_pages(cx));
        }
        if lists {
            for view in self.lists.values() {
                view.update(cx, |view, _| view.invalidate());
            }
            self.refresh_section(cx);
        } else if !came.is_empty() {
            self.make_thumbnails(cx);
        }
    }

    /// The document view, when it is open.
    pub fn document(&self) -> Option<&Entity<DocumentView>> {
        self.document.as_ref()
    }

    /// Open the document view (D5) on the media at `index` of `lines`, the media of a person (`person`) or a family.
    pub fn open_document(
        &mut self,
        lines: Vec<crate::records::lines::MediaLine>,
        index: usize,
        person: Option<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        let paths = MediaPaths::of(&tree.db);
        // The one shown, then those beside it.
        let first = lines.get(index).into_iter();
        let beside = document_view::strip_of(lines.len(), index);
        let beside = lines.get(beside).unwrap_or_default();
        self.want_media(first.chain(beside).map(|line| line.path.as_str()));
        let Some(document) = lines
            .get(index)
            .and_then(|line| Document::build(&tree.db, &paths, &line.handle))
        else {
            return;
        };
        let thumbs: Vec<_> = lines
            .iter()
            .map(|line| document::thumb(&paths, &self.thumbs, line))
            .collect();
        let mut portrait = None;
        let context = person.and_then(|h| {
            let p = tree.db.get_person_from_handle(&h).ok()?;
            portrait = crate::media::record_media::portrait(&tree.db, &p).map(|line| line.handle);
            Some((h, crate::person::card::card(&tree.db, &p).name))
        });
        let writable = !tree.readonly;
        let view =
            cx.new(|cx| DocumentView::new(document, lines, index, thumbs, context, writable, cx));
        let known = transcription::known(&tree.db, &view.read(cx).document.handle);
        view.update(cx, |view, _| {
            view.known = known;
            view.portrait = portrait;
        });
        cx.subscribe_in(
            &view,
            window,
            |this, _, event: &DocumentEvent, window, cx| this.document_event(event, window, cx),
        )
        .detach();
        cx.subscribe_in(
            &view,
            window,
            |this, _, event: &ReadingEvent, window, cx| this.reading_event(event, window, cx),
        )
        .detach();
        let focus = gpui::Focusable::focus_handle(view.read(cx), cx);
        window.focus(&focus, cx);
        self.document = Some(view);
        cx.notify();
    }

    /// What a citation cites: the images of its record in the viewer, on its own; without an image, its first web address in the browser; without either, its editor.
    pub(super) fn view_citation(
        &mut self,
        handle: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        let Ok(citation) = tree.db.get_citation_from_handle(handle) else {
            return;
        };
        let (pages, at) = crate::media::record_image::pages(&tree.db, &citation);
        let lines: Vec<_> = pages
            .into_iter()
            .filter_map(|(_, media)| {
                let mut media_ref = saga_model::mediaref::MediaRef::new();
                media_ref.r#ref = Some(media);
                media_line(&tree.db, &media_ref)
            })
            .collect();
        if !lines.is_empty() {
            return self.open_document(lines, at, None, window, cx);
        }
        let links = saga_calc::tool::duplicaterecords::addresses(&tree.db, &citation);
        match links.first() {
            Some(link) => cx.open_url(link),
            None => self.open_object(ObjKey::Citation, handle, window, cx),
        }
    }

    /// Close the document view.
    pub fn close_document(&mut self, cx: &mut Context<Self>) {
        self.document = None;
        cx.notify();
    }

    fn document_event(
        &mut self,
        event: &DocumentEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            DocumentEvent::Close => self.close_document(cx),
            DocumentEvent::Show(index) => self.show_document(*index, cx),
            DocumentEvent::OpenPerson(handle) => {
                self.close_document(cx);
                self.section = Section::Person;
                self.select(handle, cx);
            }
            DocumentEvent::Open(key, handle) => {
                // An editor opens over the document; a sheet takes its place.
                if *key == ObjKey::Person || self.tree.as_ref().is_some_and(|t| t.readonly) {
                    self.close_document(cx);
                }
                self.open_object(*key, handle, window, cx);
            }
            DocumentEvent::SaveRegion {
                person,
                ref_index,
                rect,
            } => {
                let Some(tree) = &mut self.tree else {
                    return;
                };
                if tree.readonly {
                    return;
                }
                let media = match &self.document {
                    Some(view) => view.read(cx).document.handle.clone(),
                    None => return,
                };
                let result = saga_usecases::media::save_region(
                    &mut tree.db,
                    person,
                    &media,
                    *ref_index,
                    Some(*rect),
                    None,
                );
                self.saved(result, window, cx);
            }
            DocumentEvent::FrameRecord {
                citation,
                part,
                rect,
            } => {
                if let Some(view) = &self.document {
                    let media = view.read(cx).document.handle.clone();
                    self.save_frame(&media, citation, *part, *rect, window, cx);
                }
            }
            DocumentEvent::GoesOn(citation, files) => {
                let (of, files) = (citation.clone(), files.clone());
                self.add_record_images(
                    citation.clone(),
                    files,
                    window,
                    cx,
                    move |this, window, cx| {
                        let Some(media) = this.last_image(&of) else {
                            return;
                        };
                        this.show_page(&of, &media, window, cx);
                        let Some(view) = this.document.clone() else {
                            return;
                        };
                        view.update(cx, |view, cx| {
                            if let Some(at) = view.cards.read(cx).opened() {
                                view.start_drawing(DrawTarget::Frame(at), cx);
                            }
                        });
                    },
                );
            }
            DocumentEvent::Page(citation, media) => self.show_page(citation, media, window, cx),
            DocumentEvent::SaveRecords(records) => {
                let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) else {
                    return;
                };
                let result = saga_usecases::edit::save_records(&mut tree.db, records);
                self.saved(result, window, cx);
            }
            DocumentEvent::AnotherRecord => {
                if let Some(view) = &self.document {
                    let media = view.read(cx).document.handle.clone();
                    self.another_record(&media, window, cx);
                }
            }
            DocumentEvent::TakeOff(citation) => {
                let media = self
                    .document
                    .as_ref()
                    .map(|v| v.read(cx).document.handle.clone());
                let tree = self.tree.as_mut().filter(|t| !t.readonly);
                if let (Some(media), Some(tree)) = (media, tree) {
                    let result =
                        saga_usecases::media::take_off_citation(&mut tree.db, citation, &media);
                    self.saved(result, window, cx);
                }
            }
            DocumentEvent::ChangePortrait => {
                let person = self
                    .document
                    .as_ref()
                    .and_then(|view| view.read(cx).context_person.clone());
                if let Some((person, _)) = person {
                    self.close_document(cx);
                    self.change_portrait(&person, window, cx);
                }
            }
            DocumentEvent::TidyTranscriptions => {
                self.close_document(cx);
                self.tidy_transcriptions(cx);
            }
            DocumentEvent::CorrectText {
                citation,
                note,
                original,
                translation,
            } => {
                let (Some(tree), Some(view)) =
                    (self.tree.as_mut().filter(|t| !t.readonly), &self.document)
                else {
                    return;
                };
                let holder = match citation {
                    Some(citation) => Holder::Citation(citation.clone()),
                    None => Holder::Media(view.read(cx).document.handle.clone()),
                };
                let result = transcription::correct(
                    &mut tree.db,
                    &holder,
                    Some(note),
                    original,
                    translation.as_deref(),
                );
                self.saved(result, window, cx);
            }
            DocumentEvent::EditNote(handle) => {
                let Some(tree) = &self.tree else {
                    return;
                };
                if let Ok(note) = tree.db.get_note_from_handle(handle) {
                    self.open_record(Record::Note(note), Return::None, window, cx);
                }
            }
        }
    }

    /// Save a frame of the record of a citation on an image: the one at `part` of its own, drawn again or taken away without a rectangle; one more without a part.
    pub(super) fn save_frame(
        &mut self,
        media: &str,
        citation: &str,
        part: Option<usize>,
        rect: Option<saga_model::mediaref::Rect>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use saga_usecases::media::{frame_rest, save_region};
        use saga_usecases::record_frame::frame_alone;
        let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) else {
            return;
        };
        let paths = MediaPaths::of(&tree.db);
        let Some(document) = Document::build(&tree.db, &paths, media) else {
            return;
        };
        let mut records = document.records();
        let Some((at, _, record)) = records.find(|(_, c, _)| c.handle == citation) else {
            return;
        };
        let place = part.and_then(|part| document.rest_place(at, part));
        let place = place.filter(|place| *place < record.rest.len());
        let result = if part.is_none() || place.is_some() {
            frame_rest(&mut tree.db, citation, media, place, rect)
        } else {
            // The first frame is also that of the person the record is about.
            match document.frame_target(at) {
                Some((person, index)) => {
                    save_region(&mut tree.db, &person, media, index, rect, Some(citation))
                }
                None => frame_alone(&mut tree.db, citation, media, rect),
            }
        };
        self.saved(result, window, cx);
    }

    /// The last image of a citation: the one just added.
    pub(super) fn last_image(&self, citation: &str) -> Option<Handle> {
        let db = &self.tree.as_ref()?.db;
        let citation = db.get_citation_from_handle(citation).ok()?;
        citation.media_list.last()?.r#ref.clone()
    }

    /// Show another image of the record of a citation in the document view: among those it goes through, else the images of that record.
    fn show_page(
        &mut self,
        citation: &str,
        media: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(before) = self.document.clone() else {
            return;
        };
        let before = before.read(cx);
        // The text of the record stays open from one of its images to the next.
        let reading = before.text.is_some() && before.text_of.as_deref() == Some(citation);
        if let Some(index) = before.strip.iter().position(|line| line.handle == media) {
            self.show_document(index, cx);
        } else {
            let person = before.context_person.as_ref().map(|(h, _)| h.clone());
            let back = before.back_label.clone();
            let Some(tree) = &self.tree else {
                return;
            };
            let Ok(record) = tree.db.get_citation_from_handle(citation) else {
                return;
            };
            let lines = record_lines(&tree.db, &record);
            let at = lines.iter().position(|line| line.handle == media);
            self.open_document(lines, at.unwrap_or_default(), person, window, cx);
            if let Some(view) = &self.document {
                view.update(cx, |view, _| view.back_label = back);
            }
        }
        if let Some(view) = self.document.clone() {
            view.update(cx, |view, cx| {
                view.open_record(citation, cx);
                if reading && view.text.is_none() {
                    view.open_text(Some(citation), window, cx);
                }
            });
        }
    }

    /// Open the document view on a media object, to read its handwriting: the record of `citation`, from its panel, when it is given.
    pub fn read_image(
        &mut self,
        media: &str,
        citation: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        let mut media_ref = saga_model::mediaref::MediaRef::new();
        media_ref.r#ref = Some(media.to_owned());
        let Some(line) = media_line(&tree.db, &media_ref) else {
            return;
        };
        self.open_document(vec![line], 0, None, window, cx);
        if let Some(view) = self.document.clone() {
            view.update(cx, |view, cx| view.open_reading(citation, window, cx));
        }
    }

    /// Open the image viewer on a media object of a list: the same view as from a sheet or a citation, which "Close" leaves.
    pub fn view_media(&mut self, media: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let mut media_ref = saga_model::mediaref::MediaRef::new();
        media_ref.r#ref = Some(media.to_owned());
        let Some(line) = media_line(&tree.db, &media_ref) else {
            return;
        };
        // The image of one record that has several: they are shown together.
        let mut lines = vec![line];
        if let [record] = transcription::records_on(&tree.db, media).as_slice()
            && let Ok(citation) = tree.db.get_citation_from_handle(record)
        {
            let pages = record_lines(&tree.db, &citation);
            if pages.iter().any(|page| page.handle == media) {
                lines = pages;
            }
        }
        let lines = self.with_list(media, lines, cx);
        let at = lines.iter().position(|line| line.handle == media);
        self.open_document(lines, at.unwrap_or_default(), None, window, cx);
        if let Some(view) = self.document.clone() {
            view.update(cx, |view, cx| {
                view.back_label = tr("Close");
                cx.notify();
            });
        }
    }

    /// The images the viewer goes through from the media screen: those the screen shows, in its order, with the pages of the record opened together in place of `media`. From elsewhere, those pages alone.
    fn with_list(
        &self,
        media: &str,
        pages: Vec<crate::records::lines::MediaLine>,
        cx: &Context<Self>,
    ) -> Vec<crate::records::lines::MediaLine> {
        let view = self
            .list(Section::Media)
            .filter(|_| self.section == Section::Media);
        let (Some(tree), Some(view)) = (&self.tree, view) else {
            return pages;
        };
        let shown = view.read(cx).state.pictures();
        if !shown.contains(&media) {
            return pages;
        }
        let mut lines = Vec::new();
        for handle in shown {
            if handle == media {
                lines.extend(pages.iter().cloned());
            } else if pages.iter().all(|page| page.handle != handle) {
                let mut media_ref = saga_model::mediaref::MediaRef::new();
                media_ref.r#ref = Some(handle.to_owned());
                lines.extend(media_line(&tree.db, &media_ref));
            }
        }
        lines
    }

    /// Show the files of these media in the file manager of the system: a folder with several of them is opened once.
    pub(super) fn show_media_files(&mut self, media: &[Handle], cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let paths = MediaPaths::of(&tree.db);
        let files = media.iter().filter_map(|handle| {
            let media = tree.db.get_media_from_handle(handle).ok()?;
            let file = PathBuf::from(paths.full_path(&media.path).ok()?);
            file.is_file().then_some(file)
        });
        for file in media_file::one_of_each_folder(files) {
            cx.reveal_path(&saga_model::path::to_system(&file));
        }
    }

    /// What the reading of the handwriting asks: keep the text as the transcription, or open the Preferences to install the model.
    fn reading_event(&mut self, event: &ReadingEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            ReadingEvent::Keep(texts) => {
                let (Some(tree), Some(view)) = (&mut self.tree, &self.document) else {
                    return;
                };
                if tree.readonly {
                    return;
                }
                let view = view.read(cx);
                let result = match &view.reading_of {
                    Some(citation) => transcription::keep_read(&mut tree.db, citation, texts),
                    None => {
                        let media = Holder::Media(view.document.handle.clone());
                        transcription::keep(&mut tree.db, &media, &texts.concat())
                    }
                };
                self.saved(result, window, cx);
            }
            ReadingEvent::Preferences => {
                self.close_document(cx);
                self.open_preferences(window, cx);
                if let Some(preferences) = &self.preferences {
                    preferences.update(cx, |p, cx| {
                        p.set_panel(crate::preferences::panels::Panel::Reading, cx)
                    });
                }
            }
            // The document view's own.
            ReadingEvent::Frame(_) | ReadingEvent::Close => {}
        }
    }

    /// Show the document at `index` of the view's strip, read again from the tree.
    pub(super) fn show_document(&mut self, index: usize, cx: &mut Context<Self>) {
        let (Some(tree), Some(view)) = (&self.tree, &self.document) else {
            return;
        };
        let paths = MediaPaths::of(&tree.db);
        let Some(line) = view.read(cx).strip.get(index).cloned() else {
            return;
        };
        self.want_media(std::iter::once(line.path.as_str()));
        let handle = line.handle;
        match Document::build(&tree.db, &paths, &handle) {
            Some(document) => {
                let known = transcription::known(&tree.db, &handle);
                view.update(cx, |v, cx| {
                    v.known = known;
                    v.set_document(document, index, cx);
                });
            }
            None => self.document = None,
        }
        cx.notify();
    }

    /// What a click on the media at an index of the sheet or the family does: open the document view on what `viewer` gives, the media it goes through and the place of the one clicked.
    pub(super) fn media_open<'a>(
        viewer: impl Fn(usize) -> (Vec<crate::records::lines::MediaLine>, usize) + 'a,
        person: Option<Handle>,
        cx: &Context<Self>,
    ) -> Box<dyn Fn(usize) -> Navigate + 'a> {
        let entity = cx.entity().downgrade();
        Box::new(move |index: usize| -> Navigate {
            let (lines, index) = viewer(index);
            let person = person.clone();
            let entity = entity.clone();
            Box::new(move |_, window, cx| {
                let _ = entity.update(cx, |this, cx| {
                    this.open_document(lines.clone(), index, person.clone(), window, cx)
                });
            })
        })
    }
}
