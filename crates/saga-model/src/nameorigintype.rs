//! Port of gramps/gen/lib/nameorigintype.py

use crate::gramps_type;

gramps_type! {
    /// Gramps `NameOriginType`: name origin types.
    pub enum NameOriginType: "NameOriginType" {
        Unknown = UNKNOWN = -1,
        None = NONE = 1,
        Inherited = INHERITED = 2,
        Given = GIVEN = 3,
        Taken = TAKEN = 4,
        Patronymic = PATRONYMIC = 5,
        Matronymic = MATRONYMIC = 6,
        Feudal = FEUDAL = 7,
        Pseudonym = PSEUDONYM = 8,
        Patrilineal = PATRILINEAL = 9,
        Matrilineal = MATRILINEAL = 10,
        Occupation = OCCUPATION = 11,
        Location = LOCATION = 12,
    }
    custom: CUSTOM = 0;
    default: NONE;
    datamap: [
        (UNKNOWN, "Unknown" @ "Surname", "Unknown "),
        (CUSTOM, "Custom", "Custom"),
        (NONE, "", ""),
        (INHERITED, "Inherited" @ "Surname", "Inherited"),
        (GIVEN, "Given" @ "Surname", "Given"),
        (TAKEN, "Taken" @ "Surname", "Taken"),
        (PATRONYMIC, "Patronymic", "Patronymic"),
        (MATRONYMIC, "Matronymic", "Matronymic"),
        (FEUDAL, "Feudal" @ "Surname", "Feudal"),
        (PSEUDONYM, "Pseudonym", "Pseudonym"),
        (PATRILINEAL, "Patrilineal", "Patrilineal"),
        (MATRILINEAL, "Matrilineal", "Matrilineal"),
        (OCCUPATION, "Occupation" @ "Surname", "Occupation"),
        (LOCATION, "Location" @ "Surname", "Location"),
    ];
}
