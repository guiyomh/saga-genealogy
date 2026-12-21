//! Port of gramps/gen/lib/mediabase.py

use serde_json::Value;

use crate::baseobj::{BaseObject, FromState, Handle, StateError, read};
use crate::mediaref::MediaRef;
use crate::reflist;

/// `MediaBase`: the media references of an object.
pub trait MediaBase {
    /// The `media_list` attribute.
    fn media_list(&self) -> &Vec<MediaRef>;
    fn media_list_mut(&mut self) -> &mut Vec<MediaRef>;

    /// `MediaBase.serialize`.
    fn serialize_media_list(&self) -> Value {
        Value::Array(
            self.media_list()
                .iter()
                .map(BaseObject::serialize)
                .collect(),
        )
    }

    /// `MediaBase.unserialize`.
    fn unserialize_media_list(&mut self, data: &Value) -> Result<(), StateError> {
        let mut list = Vec::new();
        for item in read::array(data, "media_list")? {
            let mut media_ref = MediaRef::default();
            media_ref.unserialize(item)?;
            list.push(media_ref);
        }
        *self.media_list_mut() = list;
        Ok(())
    }

    /// The states of the references, as `object_to_dict` writes the `media_list` of an object state.
    fn media_list_state(&self) -> Value {
        Value::Array(
            self.media_list()
                .iter()
                .map(BaseObject::get_object_state)
                .collect(),
        )
    }

    /// The references of an object state.
    fn media_list_from_state(&mut self, state: &Value) -> Result<(), StateError> {
        let mut list = Vec::new();
        for item in read::array(state, "media_list")? {
            let mut media_ref = MediaRef::default();
            media_ref.set_object_state(item)?;
            list.push(media_ref);
        }
        *self.media_list_mut() = list;
        Ok(())
    }

    /// `add_media_reference`.
    fn add_media_reference(&mut self, media_ref: MediaRef) {
        self.media_list_mut().push(media_ref);
    }

    fn get_media_list(&self) -> &Vec<MediaRef> {
        self.media_list()
    }

    fn set_media_list(&mut self, media_ref_list: Vec<MediaRef>) {
        *self.media_list_mut() = media_ref_list;
    }

    /// `_merge_media_list`.
    fn merge_media_list(&mut self, acquisition: &dyn MediaBase) {
        let addenda = acquisition.get_media_list().clone();
        reflist::merge_list(self.media_list_mut(), &addenda);
    }

    /// `has_media_reference`.
    fn has_media_reference(&self, media_handle: &str) -> bool {
        self.media_list()
            .iter()
            .any(|media_ref| media_ref.r#ref.as_deref() == Some(media_handle))
    }

    /// `remove_media_references`: drop the references to any of the handles.
    fn remove_media_references(&mut self, media_handle_list: &[Handle]) {
        self.media_list_mut().retain(|media_ref| {
            !media_ref
                .r#ref
                .as_ref()
                .is_some_and(|h| media_handle_list.contains(h))
        });
    }

    /// `replace_media_references`.
    fn replace_media_references(&mut self, old_handle: &str, new_handle: &str) {
        reflist::replace_references(self.media_list_mut(), old_handle, new_handle);
    }
}
