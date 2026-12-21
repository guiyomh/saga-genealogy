//! Port of gramps/gen/lib/privacybase.py

/// `PrivacyBase`: the private flag of an object.
pub trait PrivacyBase {
    /// The `private` attribute.
    fn private(&self) -> bool;
    fn private_mut(&mut self) -> &mut bool;

    fn set_privacy(&mut self, val: bool) {
        *self.private_mut() = val;
    }

    fn get_privacy(&self) -> bool {
        self.private()
    }

    /// `_merge_privacy`: private if either is.
    fn merge_privacy(&mut self, other: &dyn PrivacyBase) {
        let merged = self.private() || other.private();
        *self.private_mut() = merged;
    }
}
