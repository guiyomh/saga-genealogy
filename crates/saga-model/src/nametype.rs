//! Port of gramps/gen/lib/nametype.py

use crate::gramps_type;

gramps_type! {
    /// Gramps `NameType`: class encapsulating the type of name.
    pub enum NameType: "NameType" {
        Unknown = UNKNOWN = -1,
        Aka = AKA = 1,
        Birth = BIRTH = 2,
        Married = MARRIED = 3,
    }
    custom: CUSTOM = 0;
    default: BIRTH;
    datamap: [
        (UNKNOWN, "Unknown", "Unknown"),
        (CUSTOM, "Custom", "Custom"),
        (AKA, "Also Known As", "Also Known As"),
        (BIRTH, "Birth Name", "Birth Name"),
        (MARRIED, "Married Name", "Married Name"),
    ];
}
