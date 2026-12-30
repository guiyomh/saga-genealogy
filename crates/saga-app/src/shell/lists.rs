//! The window's sections and their lists: what a click or a request of a list opens or creates.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use saga_usecases::delete::{self, DeleteQuestion};

use super::*;

impl Workspace {
    /// The section shown.
    pub fn section(&self) -> Section {
        self.section
    }

    /// Show a section of the rail: its view is built for the active person.
    pub fn set_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if self.section_enabled(section) && (self.tree.is_some() || section.without_tree()) {
            self.put_page_aside(cx);
            self.merges.dupes_shown = false;
            self.relationship = None;
            self.web_search = None;
            self.todo_dialog = None;
            self.alike_places = None;
            self.section = section;
            self.refresh_section(cx);
        }
    }

    /// Whether a rail entry can be chosen: a list once its batch has built it; the others, Tools included (batch 12), always.
    pub fn section_enabled(&self, section: Section) -> bool {
        if section.is_list() {
            self.lists.contains_key(&section)
        } else {
            true
        }
    }

    /// The list screen of a list section, once built.
    pub fn list(&self, section: Section) -> Option<&Entity<ListView>> {
        self.lists.get(&section)
    }

    pub(super) fn list_event(
        &mut self,
        event: &ListEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ListEvent::Selected(_, handle) => {
                let Some(tree) = &self.tree else {
                    return;
                };
                if let Some(view) = self.lists.get(&self.section) {
                    let detail = (!handle.is_empty())
                        .then(|| view.read(cx).model().detail(&tree.db, handle))
                        .flatten();
                    view.update(cx, |view, cx| view.set_detail(detail, cx));
                }
                if !handle.is_empty() {
                    // A tab change sends an empty handle: its rows are loaded now.
                    return;
                }
                self.refresh_section(cx);
            }
            ListEvent::Open(key, handle) => self.open_object(*key, handle, window, cx),
            ListEvent::View(handle) => self.view_media(handle, window, cx),
            ListEvent::New(key) => self.new_object(*key, window, cx),
            ListEvent::NewIn(key, parent) => self.new_object_in(*key, parent, window, cx),
            ListEvent::Import => self.import_dialog(window, cx),
            ListEvent::Reload => self.refresh_section(cx),
            ListEvent::Delete(..)
            | ListEvent::DeleteMedia(_)
            | ListEvent::TagMedia { .. }
            | ListEvent::AddFiles => self.list_request(event, window, cx),
            ListEvent::ReadImage(media, citation) => {
                self.read_image(media, Some(citation), window, cx)
            }
            ListEvent::SetRecordNumber(citation, number) => {
                if let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) {
                    let result = edit::save_record_number(&mut tree.db, citation, number);
                    self.saved(result, window, cx);
                }
            }
            ListEvent::DownloadImage(citation, link) => {
                self.download_record_image(citation.clone(), link.clone(), window, cx)
            }
            ListEvent::Checked => {
                if let (Some(tree), Some(view)) = (&self.tree, self.lists.get(&self.section)) {
                    view.update(cx, |view, _| view.count_checked(&tree.db));
                }
            }
            ListEvent::TidyPlaces => self.tidy_places(cx),
            ListEvent::AlikePlaces => self.open_alike_places(window, cx),
            ListEvent::Places(action) => self.open_places_dialog(*action, window, cx),
            ListEvent::DownloadImages => self.download_images(window, cx),
            ListEvent::DownloadWebImages => self.download_web_images(window, cx),
            ListEvent::DownloadWebImage(media) => self.fetch_web_images(Some(media), window, cx),
            ListEvent::ShowFiles(media) => self.show_media_files(media, cx),
            ListEvent::TagRecords => {
                if let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) {
                    let result = saga_usecases::record_image::tag_records(&mut tree.db);
                    self.saved(result, window, cx);
                    self.refresh_media_editors(cx);
                }
            }
            ListEvent::StopImages if self.section == Section::Media => {
                if let Some(batch) = &mut self.web_batch {
                    batch.stopping = true;
                }
                self.show_web_batch(cx);
            }
            ListEvent::CloseImages if self.section == Section::Media => {
                self.web_batch.take_if(|batch| batch.ended);
                self.show_web_batch(cx);
            }
            ListEvent::StopImages => {
                if let Some(batch) = &mut self.image_batch {
                    batch.stopping = true;
                }
                self.show_image_batch(cx);
            }
            ListEvent::CloseImages => {
                self.image_batch.take_if(|batch| batch.ended);
                self.show_image_batch(cx);
            }
        }
    }

    /// Delete an object from a list, after Gramps' questions (`saga_usecases::delete::delete_question`; an event through [`Self::delete_event`]), or add media files ("+ Add files", `saga_usecases::media::add_files`); each one transaction.
    fn list_request(&mut self, event: &ListEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        match event {
            ListEvent::Delete(ObjKey::Event, handle) => self.delete_event(handle, None, window, cx),
            ListEvent::Delete(key, handle) => self.ask_delete(*key, handle, window, cx),
            ListEvent::DeleteMedia(media) => self.ask_delete_media(media, window, cx),
            ListEvent::TagMedia { media, name, on } => {
                if let Some(tree) = &mut self.tree {
                    let result =
                        saga_usecases::tag_media::tag_media(&mut tree.db, media, name, *on);
                    self.saved(result, window, cx);
                    self.refresh_media_editors(cx);
                }
            }
            ListEvent::AddFiles => {
                let paths = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: true,
                    prompt: Some(SharedString::from(tr("Add"))),
                });
                cx.spawn_in(window, async move |this, cx| {
                    if let Ok(Ok(Some(paths))) = paths.await {
                        let _ = this.update_in(cx, |this, window, cx| {
                            this.add_media_files(paths, window, cx)
                        });
                    }
                })
                .detach();
            }
            _ => {}
        }
    }

    /// "+ Add files" of the media list, once they are chosen.
    pub fn add_media_files(
        &mut self,
        files: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.with_files(files, None, window, cx, |this, files, window, cx| {
            if let Some(tree) = &mut this.tree {
                let files: Vec<PathBuf> = files.into_iter().map(RecordFile::into_path).collect();
                let known = known_files(&tree.db, files.iter().map(PathBuf::as_path));
                let result = saga_usecases::media::add_files(&mut tree.db, &files);
                this.saved(result, window, cx);
                this.say_reused(known, cx);
            }
        });
    }

    /// Delete a record that is not a person, a family or an event, after the question of `saga_usecases::delete::delete_question`: from its list, or from the media editor.
    pub(super) fn ask_delete(
        &mut self,
        key: ObjKey,
        handle: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        let question = delete::delete_question(&tree.db, key, handle);
        let handle = handle.to_owned();
        self.ask(question, window, cx, move |this, window, cx| {
            let Some(tree) = &mut this.tree else {
                return;
            };
            let result = delete::delete_object(&mut tree.db, key, &handle);
            if result.is_ok() && key == ObjKey::Media {
                this.media_deleted(&handle, window, cx);
            }
            this.saved(result, window, cx);
        });
    }

    /// Delete the media ticked, after one question.
    fn ask_delete_media(&mut self, media: &[Handle], window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let question = delete::delete_media_question(&tree.db, media);
        let media = media.to_vec();
        self.ask(question, window, cx, move |this, window, cx| {
            let Some(tree) = &mut this.tree else {
                return;
            };
            let result = delete::delete_media(&mut tree.db, &media);
            if result.is_ok() {
                for handle in &media {
                    this.media_deleted(handle, window, cx);
                }
            }
            this.saved(result, window, cx);
        });
    }

    /// Ask the question of a deletion, and delete when the answer is yes.
    fn ask(
        &mut self,
        question: Option<DeleteQuestion>,
        window: &mut Window,
        cx: &mut Context<Self>,
        delete: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (title, text, button) = match question {
            None => return,
            Some(DeleteQuestion::Refused { title, text }) => {
                drop(window.prompt(
                    PromptLevel::Critical,
                    &title,
                    Some(&text),
                    &[tr("Close").as_str()],
                    cx,
                ));
                return;
            }
            Some(DeleteQuestion::Ask {
                title,
                text,
                button,
            }) => (title, text, button),
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&text),
            &[button.as_str(), tr("Cancel").as_str()],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update_in(cx, delete);
            }
        })
        .detach();
    }

    /// Open an object from a list: its editor when the tree can be written, else its view.
    pub fn open_object(
        &mut self,
        key: ObjKey,
        handle: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        let writable = !tree.readonly;
        let db = &tree.db;
        let record = match key {
            ObjKey::Person => return self.open_result(Kind::Person, handle, window, cx),
            // `FamilyView.edit`: the family editor (D17), when the tree can be written.
            ObjKey::Family if writable => {
                return self.edit_family(Some(handle.to_owned()), window, cx);
            }
            ObjKey::Family => return self.open_result(Kind::Family, handle, window, cx),
            ObjKey::Event => return self.open_result(Kind::Event, handle, window, cx),
            ObjKey::Place => db.get_place_from_handle(handle).ok().map(Record::Place),
            ObjKey::Source => db.get_source_from_handle(handle).ok().map(Record::Source),
            ObjKey::Citation => db
                .get_citation_from_handle(handle)
                .ok()
                .map(Record::Citation),
            ObjKey::Repository => db
                .get_repository_from_handle(handle)
                .ok()
                .map(Record::Repository),
            ObjKey::Note => db.get_note_from_handle(handle).ok().map(Record::Note),
            ObjKey::Media => {
                if let Some(media) = db.get_media_from_handle(handle).ok().filter(|_| writable) {
                    self.open_media(media, Return::None, window, cx);
                }
                return;
            }
            ObjKey::Tag => None,
        };
        if let Some(record) = record.filter(|_| writable) {
            self.open_record(record, Return::None, window, cx);
        }
    }

    /// Add an object of a list's kind, in its editor.
    pub fn new_object(&mut self, key: ObjKey, window: &mut Window, cx: &mut Context<Self>) {
        if self.tree.as_ref().is_none_or(|t| t.readonly) {
            return;
        }
        let record = match key {
            ObjKey::Person => return self.edit_person(None, window, cx),
            ObjKey::Family => return self.edit_family(None, window, cx),
            ObjKey::Place => Record::Place(saga_model::place::Place::new()),
            ObjKey::Source => Record::Source(saga_model::src::Source::new()),
            ObjKey::Citation => Record::Citation(saga_model::citation::Citation::new()),
            ObjKey::Repository => Record::Repository(saga_model::repo::Repository::new()),
            ObjKey::Note => Record::Note(saga_model::note::Note::new("")),
            ObjKey::Media => {
                return self.open_media(saga_model::media::Media::new(), Return::None, window, cx);
            }
            // An event without a person or family comes with batch 10.
            ObjKey::Event | ObjKey::Tag => return,
        };
        self.open_record(record, Return::None, window, cx);
    }

    /// Add an object in another one, in its editor: a citation in its source (`CitationTreeView.share`), a source with a reference to its repository (a Saga addition, the sources' hierarchy).
    pub fn new_object_in(
        &mut self,
        key: ObjKey,
        parent: &(ObjKey, Handle),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree.as_ref().is_none_or(|t| t.readonly) {
            return;
        }
        let record = match (key, parent.0) {
            (ObjKey::Citation, ObjKey::Source) => {
                let mut citation = saga_model::citation::Citation::new();
                citation.source_handle = Some(parent.1.clone());
                Record::Citation(citation)
            }
            (ObjKey::Source, ObjKey::Repository) => {
                let mut source = saga_model::src::Source::new();
                let mut reporef = saga_model::reporef::RepoRef::new();
                reporef.r#ref = Some(parent.1.clone());
                source.reporef_list.push(reporef);
                Record::Source(source)
            }
            _ => return self.new_object(key, window, cx),
        };
        self.open_record(record, Return::None, window, cx);
    }
}
