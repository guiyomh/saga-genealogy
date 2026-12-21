//! Port of gramps/gen/lib/placebase.py

use crate::baseobj::Handle;

/// `PlaceBase`: the place of an object, as a handle; "" when there is none, as Gramps initializes it.
pub trait PlaceBase {
    /// The `place` attribute.
    fn place(&self) -> &Handle;
    fn place_mut(&mut self) -> &mut Handle;

    fn set_place_handle(&mut self, place_handle: Handle) {
        *self.place_mut() = place_handle;
    }

    fn get_place_handle(&self) -> &Handle {
        self.place()
    }
}
