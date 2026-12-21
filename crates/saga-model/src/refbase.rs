//! Port of gramps/gen/lib/refbase.py

use crate::baseobj::Handle;

/// `RefBase`: the handle of the primary object a reference points to.
pub trait RefBase {
    /// The `ref` attribute.
    fn reference(&self) -> Option<&Handle>;
    fn reference_mut(&mut self) -> &mut Option<Handle>;

    fn set_reference_handle(&mut self, handle: Option<Handle>) {
        *self.reference_mut() = handle;
    }

    fn get_reference_handle(&self) -> Option<&Handle> {
        self.reference()
    }
}
