//! The Gramps preferences that dates read, from gramps/gen/config.py.
//!
//! Gramps keeps every preference in one process-wide store (`config.get`, `config.set`). This module ports the keys `gramps/gen/lib/date.py` reads, with their Gramps defaults, in the same process-wide way.

use std::sync::RwLock;

/// The preferences read by dates, with the Gramps key of each field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateConfig {
    /// `behavior.date-before-range`: years before a "before" date that it may cover.
    pub date_before_range: i64,
    /// `behavior.date-after-range`: years after an "after" date that it may cover.
    pub date_after_range: i64,
    /// `behavior.date-about-range`: years around an "about" or estimated date.
    pub date_about_range: i64,
    /// `behavior.max-age-prob-alive`: age above which a person is probably dead.
    pub max_age_prob_alive: i64,
    /// `preferences.age-rounded-year`: round an age of N years and 6 months or more up to N + 1 years.
    pub age_rounded_year: bool,
    /// `preferences.february-29`: anniversary of 29 February in other years: 0 is 28 February, 1 is 1 March, anything else keeps 29 February.
    pub february_29: i64,
}

impl DateConfig {
    /// The Gramps 6.0.8 defaults (`gramps/gen/config.py`).
    pub const GRAMPS_DEFAULTS: Self = Self {
        date_before_range: 50,
        date_after_range: 50,
        date_about_range: 50,
        max_age_prob_alive: 110,
        age_rounded_year: true,
        february_29: 0,
    };
}

impl Default for DateConfig {
    fn default() -> Self {
        Self::GRAMPS_DEFAULTS
    }
}

static CONFIG: RwLock<DateConfig> = RwLock::new(DateConfig::GRAMPS_DEFAULTS);

/// The current preferences, like Gramps `config.get`.
pub fn get() -> DateConfig {
    *CONFIG
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Replace the current preferences, like Gramps `config.set`.
pub fn set(config: DateConfig) {
    *CONFIG
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = config;
}

/// Change some preferences, like a series of Gramps `config.set` calls.
pub fn update(change: impl FnOnce(&mut DateConfig)) {
    let mut config = CONFIG
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    change(&mut config);
}
