//! `FamilyRelType()` reads `preferences.family-relation-type` at each call, as gramps/gen/lib/familyreltype.py does. The preference is process-wide, so this test runs in its own test process.
//!
//! Expected values recorded from Gramps 6.0.8: for the preference 3, 0, 1, 2 and 4, `FamilyRelType()` has the value 3, 0, 1, 2 and 4, and the custom value 4 has an empty string.

use saga_model::config;
use saga_model::{FamilyRelType, GrampsType};

#[test]
fn family_rel_type_reads_its_preference() {
    assert_eq!(
        config::get().family_relation_type,
        3,
        "Gramps default: UNKNOWN"
    );
    for (preference, expected) in [(3, 3), (0, 0), (1, 1), (2, 2), (4, 4)] {
        config::update(|c| c.family_relation_type = preference);
        let new = FamilyRelType::new();
        assert_eq!(new.value(), expected, "preference {preference}");
        assert_eq!(new.custom_string(), "");
    }
    config::update(|c| *c = config::ModelConfig::GRAMPS_DEFAULTS);
    assert_eq!(FamilyRelType::new().value(), FamilyRelType::UNKNOWN);
}
