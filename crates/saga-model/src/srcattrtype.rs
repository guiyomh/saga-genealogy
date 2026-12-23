//! Port of gramps/gen/lib/srcattrtype.py

use crate::saga_type;

saga_type! {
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
