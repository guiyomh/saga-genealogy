//! The window's editor of an event of a person or a union.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::shell::open_editor::Saved;

impl Workspace {
    /// Open the event editor (D7) on an event of `target`, or on a new one.
    pub fn edit_event(
        &mut self,
        target: EventTarget,
        event: Option<Handle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_event(target, event, Return::None, window, cx);
    }

    pub(super) fn open_event(
        &mut self,
        target: EventTarget,
        event: Option<Handle>,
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
        let owner = match &target {
            EventTarget::Person(h) | EventTarget::Family(h) => h.clone(),
        };
        let key = EditorKey::Event {
            event: event.clone(),
            owner: owner.clone(),
        };
        if !self.hold_for(&key, window, cx) {
            return;
        }
        let Some(tree) = &self.tree else {
            return;
        };
        if matches!(back, Return::None)
            && let Some(draft) = self.drafts.get(&key).cloned()
        {
            self.show_editor(key, draft, cx);
            return;
        }
        let (object, role) = match &event {
            Some(handle) => {
                let Ok(object) = tree.db.get_event_from_handle(handle) else {
                    return;
                };
                let role = owner_role(&tree.db, &target, handle);
                (object, role)
            }
            None => (
                saga_model::event::Event::default(),
                saga_model::eventroletype::EventRoleType::from_value(match target {
                    EventTarget::Person(_) => saga_model::eventroletype::EventRoleType::PRIMARY,
                    EventTarget::Family(_) => saga_model::eventroletype::EventRoleType::FAMILY,
                }),
            ),
        };
        let owner_name = match &target {
            EventTarget::Person(h) => tree
                .db
                .get_person_from_handle(h)
                .ok()
                .map(|p| crate::person::card::card(&tree.db, &p).name)
                .unwrap_or_default(),
            EventTarget::Family(h) => tree
                .db
                .get_family_from_handle(h)
                .ok()
                .map(|f| saga_calc::utils_db::family_name(&f, &tree.db, None).unwrap_or_default())
                .unwrap_or_default(),
        };
        let title = match &event {
            Some(_) => format!("{} · {owner_name}", object.get_type()),
            None => format!("{} · {owner_name}", tr("New event")),
        };
        let people = people_choices(tree);
        let db = &tree.db;
        let owner = EventOwner {
            target,
            role,
            title,
        };
        let entity = cx.new(|cx| EventEditor::new(db, owner, object, people, window, cx));
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, event: &EditorEvent, window, cx| {
                this.event_editor_event(editor, *event, window, cx)
            },
        )
        .detach();
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, request: &EventRequest, window, cx| match request {
                EventRequest::NewPlace => {
                    let back = Return::Place(editor.clone());
                    this.open_record(
                        Record::Place(saga_model::place::Place::new()),
                        back,
                        window,
                        cx,
                    );
                }
                EventRequest::Delete(handle) => {
                    let target = editor.read(cx).target.clone();
                    this.delete_event(handle, Some(&target), window, cx);
                }
                EventRequest::Citation(handle) => {
                    let citation = this
                        .tree
                        .as_ref()
                        .and_then(|t| t.db.get_citation_from_handle(handle).ok());
                    if let Some(citation) = citation {
                        let back = Return::EventNotes(editor.clone());
                        this.open_record(Record::Citation(citation), back, window, cx);
                    }
                }
            },
        )
        .detach();
        self.follow_images(&entity, window, cx);
        cx.subscribe_in(
            &entity,
            window,
            |this, editor, note: &OpenNote, window, cx| {
                let object = this
                    .tree
                    .as_ref()
                    .and_then(|t| t.db.get_note_from_handle(&note.0).ok());
                if let Some(object) = object {
                    this.open_record(
                        Record::Note(object),
                        Return::EventNotes(editor.clone()),
                        window,
                        cx,
                    );
                }
            },
        )
        .detach();
        self.push_editor(key, OpenEditor::Event(entity), back, cx);
    }

    fn event_editor_event(
        &mut self,
        editor: &Entity<EventEditor>,
        event: EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let another = match event {
            EditorEvent::Cancel | EditorEvent::Dismiss => {
                return self.leave_editor(event, window, cx);
            }
            EditorEvent::Save { another } => another,
        };
        self.start_save(&OpenEditor::Event(editor.clone()), cx);
        let Some(tree) = &mut self.tree else {
            return;
        };
        if let Some((_, title, text)) = editor.read(cx).unfinished_block(cx) {
            let error = edit::SaveError::Dialog { title, text };
            return self.refused(&OpenEditor::Event(editor.clone()), error, window, cx);
        }
        let form = editor.read(cx).form(cx);
        let target = editor.read(cx).target.clone();
        let role = editor.read(cx).role.clone();
        let wording = crate::tools::model::sources::normalize_wording();
        let result =
            saga_usecases::event_form::save_for(&mut tree.db, &target, role, form, &wording);
        if let Err(error) = result {
            return self.refused(&OpenEditor::Event(editor.clone()), error, window, cx);
        }
        let back = self.editor_saved(Saved::Event, window, cx);
        if self.saved(result, window, cx) && another {
            self.open_event(target, None, back, window, cx);
        }
    }
}
