//! Port of gramps/gen/lib/eventroletype.py

use crate::gramps_type;
use crate::grampstype::GrampsType;

gramps_type! {
    /// Gramps `EventRoleType`: class representing role a participant played in an event.
    pub enum EventRoleType: "EventRoleType" {
        Unknown = UNKNOWN = -1,
        Primary = PRIMARY = 1,
        Clergy = CLERGY = 2,
        Celebrant = CELEBRANT = 3,
        Aide = AIDE = 4,
        Bride = BRIDE = 5,
        Groom = GROOM = 6,
        Witness = WITNESS = 7,
        Family = FAMILY = 8,
        Informant = INFORMANT = 9,
        Godparent = GODPARENT = 10,
        Father = FATHER = 11,
        Mother = MOTHER = 12,
        Parent = PARENT = 13,
        Child = CHILD = 14,
        Multiple = MULTIPLE = 15,
        Friend = FRIEND = 16,
        Neighbor = NEIGHBOR = 17,
        Officiator = OFFICIATOR = 18,
    }
    custom: CUSTOM = 0;
    default: PRIMARY;
    datamap: [
        (UNKNOWN, "Unknown", "Unknown"),
        (CUSTOM, "Custom", "Custom"),
        (PRIMARY, "Primary" @ "Role", "Primary"),
        (CLERGY, "Clergy", "Clergy"),
        (CELEBRANT, "Celebrant", "Celebrant"),
        (AIDE, "Aide", "Aide"),
        (BRIDE, "Bride", "Bride"),
        (GROOM, "Groom", "Groom"),
        (WITNESS, "Witness", "Witness"),
        (FAMILY, "Family" @ "Role", "Family"),
        (INFORMANT, "Informant", "Informant"),
        (GODPARENT, "Godparent", "Godparent"),
        (FATHER, "Father", "Father"),
        (MOTHER, "Mother", "Mother"),
        (PARENT, "Parent", "Parent"),
        (CHILD, "Child", "Child"),
        (MULTIPLE, "Multiple birth", "Multiple birth"),
        (FRIEND, "Friend", "Friend"),
        (NEIGHBOR, "Neighbor", "Neighbor"),
        (OFFICIATOR, "Officiator", "Officiator"),
    ];
}

impl EventRoleType {
    /// Gramps `is_primary`.
    pub fn is_primary(&self) -> bool {
        self.value() == Self::PRIMARY
    }

    /// Gramps `is_family`.
    pub fn is_family(&self) -> bool {
        self.value() == Self::FAMILY
    }
}
