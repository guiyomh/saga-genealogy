//! Port of gramps/gen/lib/childreftype.py

use crate::gramps_type;

gramps_type! {
    /// Gramps `ChildRefType`: provide the different ChildRef types.
    pub enum ChildRefType: "ChildRefType" {
        None = NONE = 0,
        Birth = BIRTH = 1,
        Adopted = ADOPTED = 2,
        Stepchild = STEPCHILD = 3,
        Sponsored = SPONSORED = 4,
        Foster = FOSTER = 5,
        Unknown = UNKNOWN = 6,
    }
    custom: CUSTOM = 7;
    default: BIRTH;
    datamap: [
        (NONE, "None", "None"),
        (BIRTH, "Birth" @ "relationship", "Birth"),
        (ADOPTED, "Adopted" @ "relationship", "Adopted"),
        (STEPCHILD, "Stepchild", "Stepchild"),
        (SPONSORED, "Sponsored", "Sponsored"),
        (FOSTER, "Foster", "Foster"),
        (UNKNOWN, "Unknown", "Unknown"),
        (CUSTOM, "Custom", "Custom"),
    ];
}
