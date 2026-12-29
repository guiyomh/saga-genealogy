//! The notes of an object on a page that edits it: a row for each, edited in place when it is plain. A Saga addition, of the pages with event blocks (`crate::records::event_block`).

use gpui::{App, AppContext, Context, Entity, Window};
use gpui_component::input::TextareaState;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::note::Note;
use saga_usecases::event_form::{self, NoteForm};

/// A note of the page.
pub struct NoteRow {
    pub handle: Option<Handle>,
    pub original: String,
    /// Edited here; a note with links or styles is edited in the note editor.
    pub plain: bool,
    pub text: Entity<TextareaState>,
    /// Taken off: it leaves its object when the page is saved.
    pub off: bool,
}

impl NoteRow {
    /// A row for `note`, or for a new one.
    pub fn new<P: 'static>(
        note: Option<(Handle, Note)>,
        placeholder: String,
        window: &mut Window,
        cx: &mut Context<P>,
    ) -> Self {
        let plain = note.as_ref().is_none_or(|(_, n)| event_form::is_plain(n));
        let (handle, original) = match note {
            Some((handle, note)) => (Some(handle), note.get()),
            None => (None, String::new()),
        };
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(placeholder)
                .rows(3)
                .default_value(original.clone())
        });
        cx.observe(&text, |_, _, cx| cx.notify()).detach();
        NoteRow {
            handle,
            original,
            plain,
            text,
            off: false,
        }
    }

    pub fn value(&self, cx: &App) -> String {
        if self.off {
            return String::new();
        }
        self.text.read(cx).value().to_string()
    }

    /// What the row saves; `None` when it changes nothing.
    pub fn form(&self, cx: &App) -> Option<NoteForm> {
        let text = self.value(cx);
        ((self.plain || self.off) && text != self.original).then(|| NoteForm {
            handle: self.handle.clone(),
            text,
        })
    }
}

/// The rows of the notes of an object.
pub fn note_rows<P: 'static>(
    db: &DbGeneric,
    notes: &[Handle],
    window: &mut Window,
    cx: &mut Context<P>,
) -> Vec<NoteRow> {
    notes
        .iter()
        .filter_map(|h| Some((h.clone(), db.get_note_from_handle(h).ok()?)))
        .map(|note| NoteRow::new(Some(note), String::new(), window, cx))
        .collect()
}

/// Reload the rows the note editor saved: a text changed here stays.
pub fn refresh_notes<'a, P: 'static>(
    rows: impl Iterator<Item = &'a mut NoteRow>,
    db: &DbGeneric,
    window: &mut Window,
    cx: &mut Context<P>,
) {
    for row in rows {
        let Some(note) = row
            .handle
            .as_ref()
            .and_then(|h| db.get_note_from_handle(h).ok())
        else {
            continue;
        };
        if row.value(cx) == row.original {
            row.text
                .update(cx, |s, cx| s.set_value(note.get(), window, cx));
        }
        row.original = note.get();
        row.plain = event_form::is_plain(&note);
    }
}
