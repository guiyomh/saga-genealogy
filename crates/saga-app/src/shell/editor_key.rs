//! What an open editor edits: the key the window keeps it under, shown or set aside as a draft.
//!
//! A Saga addition, not a port. Two editors with the same key are the same editor: opening one again brings its draft back.

use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;

/// The key of an editor. `None` in place of a handle is a record not yet in the tree.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum EditorKey {
    /// The page of a person.
    Person(Option<Handle>),
    /// The order of the unions of a person.
    Reorder(Handle),
    /// The page of a union of the tree.
    Family(Handle),
    /// A union about to be added, with the people and events it starts from.
    NewFamily(Vec<Handle>),
    /// An event of the person or the union `owner`.
    Event {
        event: Option<Handle>,
        owner: Handle,
    },
    /// A source, a citation, a place, a repository or a note in the record editor.
    Record(ObjKey, Option<Handle>),
    /// A note in the note editor.
    Note(Option<Handle>),
    /// A media.
    Media(Option<Handle>),
}

impl EditorKey {
    /// Whether this is the editor of the event `handle`, whoever it belongs to.
    pub(crate) fn is_event(&self, handle: &str) -> bool {
        matches!(self, Self::Event { event: Some(event), .. } if event == handle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_of_an_event_is_known_by_its_event() {
        let of = |event: Option<&str>| EditorKey::Event {
            event: event.map(str::to_owned),
            owner: "p1".to_owned(),
        };
        assert!(of(Some("e1")).is_event("e1"));
        assert!(!of(Some("e2")).is_event("e1"));
        assert!(!of(None).is_event("new"));
        assert!(!EditorKey::Person(Some("e1".to_owned())).is_event("e1"));
    }

    #[test]
    fn two_new_records_of_different_kinds_are_two_editors() {
        assert_ne!(
            EditorKey::Record(ObjKey::Source, None),
            EditorKey::Record(ObjKey::Place, None)
        );
        assert_ne!(EditorKey::Note(None), EditorKey::Record(ObjKey::Note, None));
        assert_eq!(EditorKey::Person(None), EditorKey::Person(None));
    }
}
