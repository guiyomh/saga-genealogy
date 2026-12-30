//! The window's editors of sources, citations, places, repositories, notes and media, their sections, and the order of a person's unions.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use saga_usecases::event_sheets::{can_leave, leave};

use super::*;
use crate::shell::open_editor::{Saved, SectionOwner};

impl Workspace {
    /// Open the Reorder Relationships dialog for a person (`RelationshipView.reorder`).
    pub fn reorder(&mut self, person: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let key = EditorKey::Reorder(person.to_owned());
        if !self.hold_for(&key, window, cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        let Some(reorder) = crate::family::reorder::Reorder::new(&tree.db, person) else {
            return;
        };
        let title = format!(
            "{} · {}",
            tr("Reorder Relationships"),
            crate::person::card::card(&tree.db, &reorder.person).name
        );
        let entity = cx.new(|_| ReorderEditor::new(reorder, title));
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| match event {
                EditorEvent::Cancel | EditorEvent::Dismiss => this.close_editor(false, cx),
                EditorEvent::Save { .. } => {
                    this.start_save(&OpenEditor::Reorder(editor.clone()), cx);
                    let Some(tree) = &mut this.tree else {
                        return;
                    };
                    let mut person = editor.read(cx).reorder.result();
                    let result = edit::save_reorder(&mut tree.db, &mut person);
                    if this.saved(result, window, cx) {
                        this.close_editor(false, cx);
                    }
                }
            },
        )
        .detach();
        self.show_editor(key, OpenEditor::Reorder(entity), cx);
    }

    /// Delete a family, after Gramps' question (`FamilyView.remove`).
    pub fn delete_family(&mut self, handle: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let Ok(family) = tree.db.get_family_from_handle(handle) else {
            return;
        };
        if tree.readonly {
            return;
        }
        let (title, text, button) = edit::delete_family_question(&tree.db, &family);
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&text),
            &[button.as_str(), tr("Cancel").as_str()],
            cx,
        );
        let handle = handle.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update_in(cx, |this, window, cx| {
                    let Some(tree) = &mut this.tree else {
                        return;
                    };
                    let result = edit::delete_family(&mut tree.db, &handle);
                    if result.is_ok() && this.family_handle.as_deref() == Some(handle.as_str()) {
                        this.family_handle = None;
                    }
                    this.saved(result, window, cx);
                });
            }
        })
        .detach();
    }

    /// Delete an event, after the question of `saga_usecases::delete::delete_question`; the event editor showing it closes. From the event of a person that others have too, `from`, it can be taken off their sheet only.
    pub fn delete_event(
        &mut self,
        handle: &str,
        from: Option<&EventTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let Some(saga_usecases::delete::DeleteQuestion::Ask {
            title,
            text,
            button,
        }) = saga_usecases::delete::delete_question(&tree.db, ObjKey::Event, handle)
        else {
            return;
        };
        let leaving = match from {
            Some(EventTarget::Person(person)) if can_leave(&tree.db, handle, person) => {
                Some(person.clone())
            }
            _ => None,
        };
        // What deletes the least comes first.
        let mut buttons = vec![button, tr("Cancel")];
        if leaving.is_some() {
            buttons.insert(0, tr("Take off this sheet only"));
        }
        let buttons: Vec<&str> = buttons.iter().map(String::as_str).collect();
        let cancel = buttons.len() - 1;
        let answer = window.prompt(PromptLevel::Warning, &title, Some(&text), &buttons, cx);
        let handle = handle.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(chosen) = answer.await
                && chosen < cancel
            {
                let leaving = leaving.filter(|_| chosen == 0);
                let _ = this.update_in(cx, |this, window, cx| {
                    let Some(tree) = &mut this.tree else {
                        return;
                    };
                    let result = match &leaving {
                        Some(person) => leave(&mut tree.db, &handle, person),
                        None => edit::delete_event(&mut tree.db, &handle),
                    };
                    if result.is_ok() {
                        this.editors.retain(|(key, _, _)| !key.is_event(&handle));
                        this.drafts.retain(|key, _| !key.is_event(&handle));
                        let db = &tree.db;
                        for (_, editor, _) in &this.editors {
                            match editor {
                                OpenEditor::Person(e) => {
                                    e.update(cx, |e, cx| e.refresh_events(db, window, cx))
                                }
                                OpenEditor::Family(e) => {
                                    e.update(cx, |e, cx| e.refresh_events(db, window, cx))
                                }
                                _ => {}
                            }
                        }
                    }
                    this.saved(result, window, cx);
                });
            }
        })
        .detach();
    }

    /// Open a record editor over the editor shown.
    pub(super) fn open_record(
        &mut self,
        record: Record,
        back: Return,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Record::Note(note) = record {
            return self.open_note(note, back, window, cx);
        }
        if self.tree.is_none() {
            return;
        }
        let handle = match &record {
            Record::Source(o) => o.handle.clone(),
            Record::Citation(o) => o.handle.clone(),
            Record::Place(o) => o.handle.clone(),
            Record::Repository(o) => o.handle.clone(),
            Record::Note(o) => o.handle.clone(),
        };
        let new = match &record {
            Record::Source(o) => o.handle.is_none(),
            Record::Citation(o) => o.handle.is_none(),
            Record::Place(o) => o.handle.is_none(),
            Record::Repository(o) => o.handle.is_none(),
            Record::Note(o) => o.handle.is_none(),
        };
        let kind = match &record {
            Record::Source(_) => (ObjKey::Source, tr("New Source"), tr("Edit Source")),
            Record::Citation(_) => (ObjKey::Citation, tr("New Citation"), tr("Edit Citation")),
            Record::Place(_) => (ObjKey::Place, tr("New Place"), tr("Edit Place")),
            Record::Repository(_) => (
                ObjKey::Repository,
                tr("New Repository"),
                tr("Edit Repository"),
            ),
            Record::Note(_) => (ObjKey::Note, tr("New Note"), tr("Edit Note")),
        };
        let title = if new { kind.1 } else { kind.2 };
        let key = EditorKey::Record(kind.0, handle.clone());
        if !self.hold_for(&key, window, cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        if handle.is_some()
            && matches!(back, Return::None)
            && let Some(draft) = self.drafts.get(&key).cloned()
        {
            return self.show_editor(key, draft, cx);
        }
        let db = &tree.db;
        let entity = cx.new(|cx| RecordEditor::new(db, record, title, window, cx));
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| {
                this.record_editor_event(editor, *event, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &SectionRequest, window, cx| {
                let owner = SectionOwner::Record(editor.clone());
                this.section_request(owner, request.clone(), window, cx)
            },
        )
        .detach();
        cx.subscribe_in(&entity, window, |this, editor, _: &PlaceChanged, _, cx| {
            let Some(tree) = &this.tree else {
                return;
            };
            if let Record::Place(place) = editor.read(cx).result(cx) {
                let title = saga_calc::display_place::displayer()
                    .display(&tree.db, Some(&place), None, 0)
                    .unwrap_or_default();
                editor.update(cx, |e, cx| e.set_title_preview(title, cx));
            }
        })
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &DownloadImage, window, cx| {
                if let Some(citation) = editor.read(cx).citation().cloned() {
                    this.download_record_image(citation, request.0.clone(), window, cx);
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &AddImages, window, cx| {
                if let Some(citation) = editor.read(cx).citation().cloned() {
                    this.add_record_images(citation, request.0.clone(), window, cx, |_, _, _| {});
                }
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, _: &NewRepository, window, cx| {
                let back = Return::Repository(editor.clone());
                this.open_record(
                    Record::Repository(saga_model::repo::Repository::new()),
                    back,
                    window,
                    cx,
                );
            },
        )
        .detach();
        self.push_editor(key, OpenEditor::Record(entity), back, cx);
    }

    /// Open the note editor (D22) over the editor shown, or alone.
    fn open_note(
        &mut self,
        note: saga_model::note::Note,
        back: Return,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let key = EditorKey::Note(note.handle.clone());
        if !self.hold_for(&key, window, cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        if note.handle.is_some()
            && matches!(back, Return::None)
            && let Some(draft) = self.drafts.get(&key).cloned()
        {
            return self.show_editor(key, draft, cx);
        }
        let title = match note.saga_id.as_ref() {
            Some(id) if note.handle.is_some() => tr("Note: %s").replace("%s", id),
            _ => tr("New Note"),
        };
        let db = &tree.db;
        let entity = cx.new(|cx| NoteEditor::new(db, note, title, window, cx));
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| {
                this.note_editor_event(editor, *event, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &SectionRequest, window, cx| {
                let owner = SectionOwner::Note(editor.clone());
                this.section_request(owner, request.clone(), window, cx)
            },
        )
        .detach();
        self.push_editor(key, OpenEditor::Note(entity), back, cx);
    }

    fn note_editor_event(
        &mut self,
        editor: &Entity<NoteEditor>,
        event: EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            EditorEvent::Cancel | EditorEvent::Dismiss => {
                return self.leave_editor(event, window, cx);
            }
            EditorEvent::Save { .. } => {}
        }
        self.start_save(&OpenEditor::Note(editor.clone()), cx);
        let Some(tree) = &mut self.tree else {
            return;
        };
        let mut note = editor.read(cx).note(cx);
        let result = edit::save_note(&mut tree.db, &mut note);
        if let Err(error) = result {
            return self.refused(&OpenEditor::Note(editor.clone()), error, window, cx);
        }
        let Some(handle) = note.handle.clone() else {
            return;
        };
        let label = crate::records::editor::choices::first_line(&note.get());
        self.editor_saved(Saved::Record(handle, label), window, cx);
        self.saved(result, window, cx);
    }

    /// Open the media editor (D21) over the editor shown, or alone.
    pub(super) fn open_media(
        &mut self,
        media: saga_model::media::Media,
        back: Return,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &self.tree else {
            return;
        };
        if tree.readonly {
            return;
        }
        let key = EditorKey::Media(media.handle.clone());
        if !self.hold_for(&key, window, cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        if media.handle.is_some()
            && matches!(back, Return::None)
            && let Some(draft) = self.drafts.get(&key).cloned()
        {
            return self.show_editor(key, draft, cx);
        }
        let title = match media.saga_id.as_ref() {
            Some(id) if media.handle.is_some() => tr("Media: %s").replace("%s", id),
            _ => tr("New Media"),
        };
        let db = &tree.db;
        self.want_media(std::iter::once(media.path.as_str()));
        let entity = cx.new(|cx| MediaEditor::new(db, media, title, window, cx));
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| {
                this.media_editor_event(editor, *event, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &SectionRequest, window, cx| {
                let owner = SectionOwner::Media(editor.clone());
                this.section_request(owner, request.clone(), window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &MediaRequest, window, cx| {
                this.media_request(editor, request, window, cx)
            },
        )
        .detach();
        self.push_editor(key, OpenEditor::Media(entity), back, cx);
    }

    /// Add images to the record of a citation, once they are chosen, `then` go on when there are new ones.
    pub(super) fn add_record_images(
        &mut self,
        citation: Handle,
        files: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        let Ok(object) = tree.db.get_citation_from_handle(&citation) else {
            return;
        };
        let record = saga_usecases::record_image::record_link(&tree.db, &object);
        self.with_files(
            files,
            Some(record),
            window,
            cx,
            move |this, files, window, cx| {
                if this.attach_record_images(&citation, &files, window, cx) {
                    then(this, window, cx);
                }
            },
        );
    }

    /// Attach images to a citation; `false` when nothing was.
    pub(super) fn attach_record_images(
        &mut self,
        citation: &Handle,
        files: &[RecordFile],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(tree) = &mut self.tree else {
            return false;
        };
        let known = known_files(&tree.db, files.iter().map(RecordFile::path));
        let result = saga_usecases::media::add_citation_files(&mut tree.db, citation, files);
        let added = self.saved(result, window, cx);
        if added {
            self.refresh_citation_editors(citation, cx);
            self.say_reused(known, cx);
        }
        added
    }

    /// What the media editor asks: keep the transcriptions, add images to the record, or install the model that reads.
    fn media_request(
        &mut self,
        editor: &Entity<MediaEditor>,
        request: &MediaRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) else {
            return;
        };
        match request {
            MediaRequest::Delete(handle) => self.ask_delete(ObjKey::Media, handle, window, cx),
            MediaRequest::Keep(citation, texts) => {
                let result = match (citation, editor.read(cx).media_handle()) {
                    (Some(citation), _) => transcription::keep_read(&mut tree.db, citation, texts),
                    (None, Some(media)) => {
                        let media = Holder::Media(media.clone());
                        transcription::keep(&mut tree.db, &media, &texts.concat())
                    }
                    (None, None) => return,
                };
                if self.saved(result, window, cx) {
                    editor.update(cx, |e, cx| e.close_reading(cx));
                }
            }
            MediaRequest::AddImages(citation, files) => {
                self.add_record_images(citation.clone(), files.clone(), window, cx, |_, _, _| {})
            }
            MediaRequest::GoesOn(citation, files) => {
                let (editor, of) = (editor.clone(), citation.clone());
                let files = files.clone();
                self.add_record_images(citation.clone(), files, window, cx, move |_, _, cx| {
                    editor.update(cx, |editor, cx| editor.frame_last_page(&of, cx));
                });
            }
            MediaRequest::FrameRecord {
                citation,
                media,
                part,
                rect,
            } => self.save_frame(media, citation, *part, *rect, window, cx),
            MediaRequest::TakeOff(citation) => {
                if let Some(media) = editor.read(cx).media_handle() {
                    let db = &mut tree.db;
                    let result = saga_usecases::media::take_off_citation(db, citation, media);
                    self.saved(result, window, cx);
                }
            }
            MediaRequest::AnotherRecord => {
                if let Some(media) = editor.read(cx).media_handle().cloned() {
                    self.another_record(&media, window, cx);
                }
            }
            // The citation over the editor; a person or an event in its place, which stays as a draft.
            MediaRequest::Open(ObjKey::Citation, handle) => {
                if let Ok(citation) = tree.db.get_citation_from_handle(handle) {
                    self.open_record(Record::Citation(citation), Return::Under, window, cx);
                }
            }
            MediaRequest::Open(key, handle) => {
                self.leave_editor(EditorEvent::Dismiss, window, cx);
                if self.editors.is_empty() {
                    if *key == ObjKey::Person {
                        self.close_document(cx);
                    }
                    self.open_object(*key, handle, window, cx);
                }
            }
            MediaRequest::ChooseFile(file) => {
                let editor = editor.clone();
                let file = vec![file.clone()];
                self.with_files(file, None, window, cx, move |_, files, window, cx| {
                    if let Some(file) = files.first() {
                        editor.update(cx, |e, cx| e.choose_file(file.path(), window, cx));
                    }
                });
            }
            // Over the editor, which stays as it is.
            MediaRequest::Preferences => {
                self.open_preferences(window, cx);
                if let Some(preferences) = &self.preferences {
                    preferences.update(cx, |p, cx| {
                        p.set_panel(crate::preferences::panels::Panel::Reading, cx)
                    });
                }
            }
        }
    }

    /// The media editors, shown or kept as drafts, take what the tree has now of their record and their notes ([`MediaEditor::refresh`]).
    pub(super) fn refresh_media_editors(&mut self, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let editors: Vec<OpenEditor> = self
            .editors
            .iter()
            .map(|(_, editor, _)| editor)
            .chain(self.drafts.values())
            .filter(|editor| matches!(editor, OpenEditor::Media(_)))
            .cloned()
            .collect();
        for editor in editors {
            let OpenEditor::Media(media) = &editor else {
                continue;
            };
            let changed = self.data_has_changed(&editor, cx);
            media.update(cx, |e, cx| e.refresh(&tree.db, cx));
            if !changed {
                self.opened.insert(editor.id(), editor.state(cx));
            }
        }
    }

    fn media_editor_event(
        &mut self,
        editor: &Entity<MediaEditor>,
        event: EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let escape = matches!(event, EditorEvent::Dismiss);
        if editor.update(cx, |e, cx| e.step_back(escape, cx)) {
            return;
        }
        match event {
            EditorEvent::Cancel | EditorEvent::Dismiss => {
                return self.leave_editor(event, window, cx);
            }
            EditorEvent::Save { .. } => {}
        }
        self.start_save(&OpenEditor::Media(editor.clone()), cx);
        let Some(tree) = &mut self.tree else {
            return;
        };
        let (mut media, path) = {
            let e = editor.read(cx);
            (e.media(cx), e.path_text(cx))
        };
        // The pages, the numbers and the links typed on the cards of its records.
        let records = editor.read(cx).cards.read(cx).changes(cx);
        if !records.is_empty() {
            match edit::save_records(&mut tree.db, &records) {
                Ok(message) => self.changed(message, cx),
                Err(error) => {
                    return self.refused(&OpenEditor::Media(editor.clone()), error, window, cx);
                }
            }
        }
        let Some(tree) = &mut self.tree else {
            return;
        };
        let paths = MediaPaths::of(&tree.db);
        let result = edit::save_media(&mut tree.db, &mut media, &path, &paths);
        if let Err(error) = result {
            return self.refused(&OpenEditor::Media(editor.clone()), error, window, cx);
        }
        let Some(handle) = media.handle.clone() else {
            return;
        };
        let label = media.get_description().clone();
        self.editor_saved(Saved::Record(handle, label), window, cx);
        self.saved(result, window, cx);
    }

    /// What an editor asks for its sections: open an object of a section in its editor, make a new note or citation, or create a tag.
    fn section_request(
        &mut self,
        owner: SectionOwner,
        request: SectionRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = &mut self.tree else {
            return;
        };
        match request {
            SectionRequest::Open(key, handle) => {
                let back = Return::Refs(owner, key);
                let db = &tree.db;
                match key {
                    ObjKey::Citation => {
                        if let Ok(o) = db.get_citation_from_handle(&handle) {
                            self.open_record(Record::Citation(o), back, window, cx);
                        }
                    }
                    ObjKey::Note => {
                        if let Ok(o) = db.get_note_from_handle(&handle) {
                            self.open_note(o, back, window, cx);
                        }
                    }
                    ObjKey::Media => {
                        if let Ok(o) = db.get_media_from_handle(&handle) {
                            self.open_media(o, back, window, cx);
                        }
                    }
                    _ => {}
                }
            }
            SectionRequest::New(key, note_type) => {
                let back = Return::Refs(owner, key);
                match key {
                    ObjKey::Note => {
                        let mut note = saga_model::note::Note::new("");
                        if note_type != 0 {
                            note.set_type(saga_model::notetype::NoteType::from_value(note_type));
                        }
                        self.open_note(note, back, window, cx);
                    }
                    ObjKey::Citation => self.open_record(
                        Record::Citation(saga_model::citation::Citation::new()),
                        back,
                        window,
                        cx,
                    ),
                    _ => {}
                }
            }
            SectionRequest::NewTag(name) => {
                let mut tag = edit::new_tag(&tree.db, &name);
                let result = edit::save_new_tag(&mut tree.db, &mut tag);
                if let (Ok(_), Some(handle)) = (&result, tag.handle.clone()) {
                    let name = tag.get_name().to_owned();
                    owner.update(cx, |e| e.tags().add(handle, name));
                }
                self.saved(result, window, cx);
            }
        }
    }

    fn record_editor_event(
        &mut self,
        editor: &Entity<RecordEditor>,
        event: EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            EditorEvent::Cancel | EditorEvent::Dismiss => {
                return self.leave_editor(event, window, cx);
            }
            EditorEvent::Save { .. } => {}
        }
        self.start_save(&OpenEditor::Record(editor.clone()), cx);
        let Some(tree) = &mut self.tree else {
            return;
        };
        let open = OpenEditor::Record(editor.clone());
        let record = editor.read(cx).result(cx);
        let note_text = editor.read(cx).note_text(cx).trim().to_owned();
        // A source's or citation's new note is written with it: a refused save leaves no note behind.
        let (result, saved) = match record {
            Record::Source(mut o) => {
                let r = edit::save_source_with_note(&mut tree.db, &mut o, &note_text);
                (r, o.handle.clone().map(|h| (h, o.get_title().clone())))
            }
            Record::Citation(mut o) => {
                let address = editor.read(cx).record_address(cx);
                for (act, is) in editor.read(cx).changed_acts() {
                    saga_usecases::records::mark_record(&tree.db, &mut o, act, is);
                }
                let r = edit::save_citation_with(&mut tree.db, &mut o, &note_text, &address);
                (r, o.handle.clone().map(|h| (h, o.get_page().clone())))
            }
            Record::Place(mut o) => {
                let r = edit::save_place(&mut tree.db, &mut o);
                let title = saga_calc::display_place::displayer()
                    .display(&tree.db, Some(&o), None, 0)
                    .unwrap_or_default();
                (r, o.handle.clone().map(|h| (h, title)))
            }
            Record::Repository(mut o) => {
                let r = edit::save_repository(&mut tree.db, &mut o);
                (r, o.handle.clone().map(|h| (h, o.get_name().to_owned())))
            }
            Record::Note(mut o) => {
                let r = edit::save_note(&mut tree.db, &mut o);
                (r, o.handle.clone().map(|h| (h, o.get())))
            }
        };
        if let Err(error) = result {
            return self.refused(&open, error, window, cx);
        }
        let Some((handle, label)) = saved else {
            return;
        };
        self.editor_saved(Saved::Record(handle, label), window, cx);
        self.saved(result, window, cx);
    }
}
