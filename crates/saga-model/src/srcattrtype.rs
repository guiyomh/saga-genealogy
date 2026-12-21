//! Port of gramps/gen/lib/srcattrtype.py

use crate::gramps_type;

gramps_type! {
    /// Gramps `SrcAttributeType`: class encapsulating the type of source attribute.
    pub enum SrcAttributeType: "SrcAttributeType" {
        Unknown = UNKNOWN = -1,
    }
    custom: CUSTOM = 0;
    default: UNKNOWN;
    datamap: [
        (UNKNOWN, "Unknown", "Unknown"),
        (CUSTOM, "Custom", "Custom"),
    ];
}
