//! Port of gramps/gen/lib/secondaryobj.py

use crate::baseobj::{BaseObject, Equivalence};

/// `SecondaryObject`: an object stored inside a primary object.
pub trait SecondaryObject: BaseObject {
    /// `is_equal`: the same serialized data.
    fn is_equal(&self, source: &dyn BaseObject) -> bool {
        self.serialize() == source.serialize()
    }

    /// `is_equivalent`: whether `other` is the same object (`Identical`), the same apart from what a merge would combine (`Equal`), or another one (`Different`).
    fn is_equivalent(&self, other: &Self) -> Equivalence
    where
        Self: Sized;

    /// `merge`: take what a merge keeps of `acquisition`. Gramps `BaseObject.merge` does nothing; each class that merges overrides it here, so that generic list merges (`reflist`) reach it.
    fn merge(&mut self, _acquisition: &Self)
    where
        Self: Sized,
    {
    }
}
