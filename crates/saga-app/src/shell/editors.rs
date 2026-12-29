//! The editors the window shows: which one is on top, the drafts set aside, and what happens when one is saved or left.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::shell::open_editor::Saved;

impl Workspace {
    /// The editor shown: the top of the stack.
    pub fn editor(&self) -> Option<&OpenEditor> {
        self.editors.last().map(|(_, e, _)| e)
    }

    /// The editors open, the bottom one first.
    pub fn editors(&self) -> Vec<OpenEditor> {
        self.editors.iter().map(|(_, e, _)| e.clone()).collect()
    }

    /// The number of editors open, one over the other.
    pub fn editor_depth(&self) -> usize {
        self.editors.len()
    }

    /// The number of drafts kept.
    pub fn draft_count(&self) -> usize {
        self.drafts.len()
    }

    /// Show an editor alone: the one open, if any, is kept as a draft, its nested editors forgotten.
    pub(super) fn show_editor(
        &mut self,
        key: EditorKey,
        editor: OpenEditor,
        cx: &mut Context<Self>,
    ) {
        if !self.editors.is_empty() {
            let (old_key, old, _) = self.editors.swap_remove(0);
            self.drafts.insert(old_key, old);
            self.editors.clear();
        }
        self.drafts.remove(&key);
        let over = self
            .drafts_over
            .remove(&key)
            .filter(|(_, _, back)| matches!((back, &editor), (Return::Slot(of, _), OpenEditor::Family(e)) if of == e));
        self.note_opened(&editor, cx);
        self.editors.push((key, editor, Return::None));
        self.editors.extend(over);
        cx.notify();
    }

    /// Open an editor over the one shown; what it saves goes back to it.
    pub(super) fn push_editor(
        &mut self,
        key: EditorKey,
        editor: OpenEditor,
        back: Return,
        cx: &mut Context<Self>,
    ) {
        if matches!(back, Return::None) {
            return self.show_editor(key, editor, cx);
        }
        self.note_opened(&editor, cx);
        self.editors.push((key, editor, back));
        cx.notify();
    }

    /// Keep what an editor shows as it opens; a draft that comes back keeps what it showed the first time.
    fn note_opened(&mut self, editor: &OpenEditor, cx: &gpui::App) {
        let state = editor.state(cx);
        self.opened.entry(editor.id()).or_insert(state);
    }

    /// `EditPrimary.data_has_changed`: whether an editor shows something else than when it opened.
    pub(super) fn data_has_changed(&self, editor: &OpenEditor, cx: &gpui::App) -> bool {
        self.opened
            .get(&editor.id())
            .is_some_and(|opened| *opened != editor.state(cx))
    }

    /// `EditPrimary.close`: Cancel, the link back or Escape on a page, or Escape in a nested editor, asks before leaving changes (`SaveDialog`), unless the preferences say not to. Its "Do not ask again" is in the preferences only. Escape in an editor that is a dialog keeps a draft, as its footer says; so does a page left when the preferences say not to ask.
    pub(super) fn leave_editor(
        &mut self,
        event: EditorEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((_, editor, back)) = self.editors.last() else {
            return;
        };
        let page = matches!(editor, OpenEditor::Person(_) | OpenEditor::Family(_));
        let keep = matches!(event, EditorEvent::Dismiss);
        let changed = self.data_has_changed(editor, cx);
        let draft = keep && !page && matches!(back, Return::None);
        if draft || !changed || crate::settings::get_bool("interface.dont-ask") {
            if keep && page && changed {
                self.tell_not_saved(cx);
            }
            // A page without changes is read again from the tree next time.
            self.close_editor(keep && (changed || !page), cx);
            return self.focus_page(window, cx);
        }
        let editor = editor.clone();
        let label = |text: &str| tr(text).replace('_', "");
        let answer = window.prompt(
            PromptLevel::Warning,
            &tr("Save Changes?"),
            Some(&tr(
                "If you close without saving, the changes you have made will be lost",
            )),
            &[
                label("_Save").as_str(),
                label("_Cancel").as_str(),
                label("Close _without saving").as_str(),
            ],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let Ok(answer) = answer.await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                // The editor may have been closed, or covered, while the question was shown.
                if this.editor().map(OpenEditor::id) != Some(editor.id()) {
                    return;
                }
                match answer {
                    0 => editor.save(cx),
                    2 => {
                        this.close_editor(false, cx);
                        this.focus_page(window, cx);
                    }
                    _ => {}
                }
            });
        })
        .detach();
    }

    /// A page with changes is left and kept as a draft: say that the tree does not have them.
    pub(super) fn tell_not_saved(&mut self, cx: &mut Context<Self>) {
        self.toast(
            tr("Your changes are not saved. Edit the same record again to find them and save them."),
            cx,
        );
    }

    /// Close the editor shown: kept as a draft when it is not nested, or forgotten.
    pub fn close_editor(&mut self, keep: bool, cx: &mut Context<Self>) {
        if let Some((key, editor, back)) = self.editors.pop()
            && keep
            && matches!(back, Return::None)
        {
            self.drafts.insert(key, editor);
        }
        self.forget_opened();
        cx.notify();
    }

    /// A media object was deleted: its editor closes without a draft, and no other editor, shown or kept as a draft, refers to it any more. That is no change of theirs.
    pub(super) fn media_deleted(
        &mut self,
        media: &Handle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let gone = EditorKey::Media(Some(media.clone()));
        self.editors.retain(|(key, _, _)| *key != gone);
        self.drafts.remove(&gone);
        self.forget_opened();
        let Some(tree) = &self.tree else {
            return;
        };
        let editors: Vec<OpenEditor> = self
            .editors
            .iter()
            .chain(self.drafts_over.values())
            .map(|(_, editor, _)| editor)
            .chain(self.drafts.values())
            .cloned()
            .collect();
        for editor in editors {
            let changed = self.data_has_changed(&editor, cx);
            match &editor {
                OpenEditor::Event(e) => e.update(cx, |e, _| e.forget_media(media)),
                OpenEditor::Person(e) => e.update(cx, |e, cx| e.forget_media(media, cx)),
                OpenEditor::Family(e) => e.update(cx, |e, cx| e.forget_media(media, cx)),
                OpenEditor::Record(e) => e.update(cx, |e, cx| e.forget_media(&tree.db, media, cx)),
                OpenEditor::Reorder(_) | OpenEditor::Media(_) | OpenEditor::Note(_) => {}
            }
            if !changed {
                self.opened.insert(editor.id(), editor.state(cx));
            }
        }
        self.focus_page(window, cx);
        cx.notify();
    }

    /// Forget what the editors closed for good showed.
    fn forget_opened(&mut self) {
        let kept: std::collections::HashSet<gpui::EntityId> = self
            .editors
            .iter()
            .map(|(_, e, _)| e.id())
            .chain(self.drafts.values().map(OpenEditor::id))
            .chain(self.drafts_over.values().map(|(_, e, _)| e.id()))
            .collect();
        self.opened.retain(|id, _| kept.contains(id));
        self.collaboration.holding.keep_only(&kept);
    }

    /// Close the editor shown after a save, and give what it saved back to the editor under it.
    pub(super) fn editor_saved(
        &mut self,
        saved: Saved,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Return {
        let (key, back) = self
            .editors
            .pop()
            .map_or((None, Return::None), |(key, _, back)| (Some(key), back));
        self.forget_opened();
        if let Some(key) = &key {
            self.started_from_saved(key);
        }
        // What was saved to the tree itself, then reloaded in the editor under, is not a change of that editor.
        let unchanged = self
            .editor()
            .filter(|under| {
                matches!(
                    back,
                    Return::PersonEvents(_)
                        | Return::FamilyEvents(_)
                        | Return::EventNotes(_)
                        | Return::Notes(_)
                        | Return::FamilyNotes(_)
                ) && !self.data_has_changed(under, cx)
            })
            .cloned();
        // D30: the first person of a tree becomes its home person.
        if let (Saved::Person(handle), Some(tree)) = (&saved, &mut self.tree) {
            settings::first_person_saved(&mut tree.db, handle);
        }
        let Some(tree) = &self.tree else {
            return back;
        };
        match (&back, saved) {
            (Return::Slot(family, slot), Saved::Person(handle)) => {
                let label = crate::family::family_editor::person_label(&tree.db, &handle);
                family.update(cx, |e, cx| e.set_person(*slot, Some((handle, label)), cx));
            }
            (Return::PersonEvents(person), Saved::Event) => {
                let db = &tree.db;
                person.update(cx, |e, cx| e.refresh_events(db, window, cx));
            }
            (Return::FamilyEvents(family), Saved::Event) => {
                let db = &tree.db;
                family.update(cx, |e, cx| e.refresh_events(db, window, cx));
            }
            (Return::Place(event), Saved::Record(handle, label)) => {
                event.update(cx, |e, cx| e.add_place((handle, label), cx));
            }
            (Return::EventNotes(event), Saved::Record(..)) => {
                let db = &tree.db;
                event.update(cx, |e, cx| e.refresh_lists(db, window, cx));
            }
            (Return::Repository(source), Saved::Record(handle, label)) => {
                source.update(cx, |e, cx| e.queue_link((handle, label), cx));
            }
            (Return::Refs(owner, key), Saved::Record(handle, label)) => {
                let key = *key;
                owner.update(cx, |e| {
                    if let Some(list) = e.lists().iter_mut().find(|l| l.key == key) {
                        list.add(handle, label);
                    }
                });
            }
            (Return::Notes(person), Saved::Record(..)) => {
                let db = &tree.db;
                person.update(cx, |e, cx| e.refresh_notes(db, window, cx));
            }
            (Return::FamilyNotes(family), Saved::Record(..)) => {
                let db = &tree.db;
                family.update(cx, |e, cx| e.refresh_notes(db, window, cx));
            }
            _ => {}
        }
        if let Some(under) = unchanged {
            let state = under.state(cx);
            self.opened.insert(under.id(), state);
        }
        self.focus_page(window, cx);
        cx.notify();
        back
    }
}
