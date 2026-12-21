//! The Gramps preferences that the model objects read, from gramps/gen/config.py.
//!
//! Gramps keeps every preference in one process-wide store (`config.get`, `config.set`); this module ports the keys `gramps/gen/lib` reads, with their Gramps defaults, in the same process-wide way, as `saga_date::config` does for dates.

use std::sync::RwLock;

/// The preferences read by the model, with the Gramps key of each field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelConfig {
    /// `preferences.family-relation-type`: the relationship type of a new family (`FamilyRelType()`), a `FamilyRelType` code.
    pub family_relation_type: i32,
}

impl ModelConfig {
    /// The Gramps 6.0.8 defaults (`gramps/gen/config.py`): UNKNOWN for the relationship type.
    pub const GRAMPS_DEFAULTS: Self = Self {
        family_relation_type: 3,
    };
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self::GRAMPS_DEFAULTS
    }
}

static CONFIG: RwLock<ModelConfig> = RwLock::new(ModelConfig::GRAMPS_DEFAULTS);

/// The current preferences, like Gramps `config.get`.
pub fn get() -> ModelConfig {
    *CONFIG
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Change some preferences, like a series of Gramps `config.set` calls.
pub fn update(change: impl FnOnce(&mut ModelConfig)) {
    let mut config = CONFIG
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    change(&mut config);
}

/// `config.get("preferences.family-relation-type")`.
pub fn family_relation_type() -> i32 {
    get().family_relation_type
}
