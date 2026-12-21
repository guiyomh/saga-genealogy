//! Port of gramps/gen/lib/familyreltype.py

use crate::gramps_type;

gramps_type! {
    /// Gramps `FamilyRelType`: class for type of relationship between two partners forming the family.
    pub enum FamilyRelType: "FamilyRelType" {
        Married = MARRIED = 0,
        Unmarried = UNMARRIED = 1,
        CivilUnion = CIVIL_UNION = 2,
        Unknown = UNKNOWN = 3,
    }
    custom: CUSTOM = 4;
    default: MARRIED;
    // Gramps `FamilyRelType()` reads the preference `preferences.family-relation-type`, whose default is UNKNOWN.
    initial: UNKNOWN;
    initial_from: crate::config::family_relation_type;
    datamap: [
        (MARRIED, "Married", "Married"),
        (UNMARRIED, "Unmarried", "Unmarried"),
        (CIVIL_UNION, "Civil Union", "Civil Union"),
        (UNKNOWN, "Unknown", "Unknown"),
        (CUSTOM, "Custom", "Custom"),
    ];
}
