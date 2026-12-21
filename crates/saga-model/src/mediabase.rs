//! The part of gramps/gen/lib/mediabase.py that `PrimaryObject` dispatches to. The rest of `MediaBase`, which holds `MediaRef` objects, comes with the port of `gramps/gen/lib/mediaref.py`.

use crate::baseobj::Handle;

/// `MediaBase`, as far as handle references go.
pub trait MediaBase {
    /// `has_media_reference`.
    fn has_media_reference(&self, media_handle: &str) -> bool;
    /// `remove_media_references`.
    fn remove_media_references(&mut self, media_handle_list: &[Handle]);
    /// `replace_media_references`.
    fn replace_media_references(&mut self, old_handle: &str, new_handle: &str);
}
