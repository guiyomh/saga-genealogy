//! Port of gramps/gen/lib/primaryobj.py
//!
//! Gramps has two classes: `BasicPrimaryObject` (a table object with a Gramps ID, privacy and tags; `Note` derives from it) and `PrimaryObject`, which adds the dispatch of handle references to the citation, media and note mixins. Here one trait holds both: an object says whether it is a `PrimaryObject` ([`BasicPrimaryObject::is_primary_object`]) and which mixins it has (`as_citation_base`…), and the default methods do what the Gramps method resolution order gives.

use crate::baseobj::Handle;
use crate::citationbase::CitationBase;
use crate::mediabase::MediaBase;
use crate::notebase::NoteBase;
use crate::privacybase::PrivacyBase;
use crate::tableobj::TableObject;
use crate::tagbase::TagBase;

/// `BasicPrimaryObject` and `PrimaryObject`.
pub trait BasicPrimaryObject: TableObject + PrivacyBase + TagBase {
    /// The `gramps_id` attribute.
    fn gramps_id(&self) -> Option<&String>;
    fn gramps_id_mut(&mut self) -> &mut Option<String>;

    /// Whether the class derives from `PrimaryObject`, not only `BasicPrimaryObject`.
    fn is_primary_object(&self) -> bool {
        true
    }

    /// The object as a `CitationBase`, when its class derives from it.
    fn as_citation_base(&self) -> Option<&dyn CitationBase> {
        None
    }
    fn as_citation_base_mut(&mut self) -> Option<&mut dyn CitationBase> {
        None
    }

    /// The object as a `MediaBase`, when its class derives from it.
    fn as_media_base(&self) -> Option<&dyn MediaBase> {
        None
    }
    fn as_media_base_mut(&mut self) -> Option<&mut dyn MediaBase> {
        None
    }

    /// The object as a `NoteBase`, when its class derives from it.
    fn as_note_base_mut(&mut self) -> Option<&mut dyn NoteBase> {
        None
    }

    fn set_gramps_id(&mut self, gramps_id: Option<String>) {
        *self.gramps_id_mut() = gramps_id;
    }

    fn get_gramps_id(&self) -> Option<&String> {
        self.gramps_id()
    }

    /// `has_handle_reference`. `BasicPrimaryObject` answers false; `PrimaryObject` asks its citation or media mixin, or `_has_handle_reference`. There is no note branch, as in Gramps.
    fn has_handle_reference(&self, classname: &str, handle: &str) -> bool {
        if !self.is_primary_object() {
            return false;
        }
        if classname == "Citation" {
            if let Some(citations) = self.as_citation_base() {
                return citations.has_citation_reference(handle);
            }
        }
        if classname == "Media" {
            if let Some(media) = self.as_media_base() {
                return media.has_media_reference(handle);
            }
        }
        self.has_handle_reference_other(classname, handle)
    }

    /// `remove_handle_references`. `BasicPrimaryObject` does nothing; `PrimaryObject` asks its citation, media or note mixin, or `_remove_handle_references`.
    fn remove_handle_references(&mut self, classname: &str, handle_list: &[Handle]) {
        if !self.is_primary_object() {
            return;
        }
        if classname == "Citation" {
            if let Some(citations) = self.as_citation_base_mut() {
                citations.remove_citation_references(handle_list);
                return;
            }
        }
        if classname == "Media" {
            if let Some(media) = self.as_media_base_mut() {
                media.remove_media_references(handle_list);
                return;
            }
        }
        if classname == "Note" {
            if let Some(notes) = self.as_note_base_mut() {
                notes.remove_note_references(handle_list);
                return;
            }
        }
        self.remove_handle_references_other(classname, handle_list);
    }

    /// `replace_handle_reference`. `BasicPrimaryObject` does nothing; `PrimaryObject` asks its citation or media mixin, or `_replace_handle_reference`. There is no note branch, as in Gramps.
    fn replace_handle_reference(&mut self, classname: &str, old_handle: &str, new_handle: &str) {
        if !self.is_primary_object() {
            return;
        }
        if classname == "Citation" {
            if let Some(citations) = self.as_citation_base_mut() {
                citations.replace_citation_references(old_handle, new_handle);
                return;
            }
        }
        if classname == "Media" {
            if let Some(media) = self.as_media_base_mut() {
                media.replace_media_references(old_handle, new_handle);
                return;
            }
        }
        self.replace_handle_reference_other(classname, old_handle, new_handle);
    }

    /// `PrimaryObject._has_handle_reference`: the references the class handles itself.
    fn has_handle_reference_other(&self, _classname: &str, _handle: &str) -> bool {
        false
    }

    /// `PrimaryObject._remove_handle_references`.
    fn remove_handle_references_other(&mut self, _classname: &str, _handle_list: &[Handle]) {}

    /// `PrimaryObject._replace_handle_reference`.
    fn replace_handle_reference_other(
        &mut self,
        _classname: &str,
        _old_handle: &str,
        _new_handle: &str,
    ) {
    }
}
