//! Port of gramps/gen/lib/attrtype.py

use crate::gramps_type;
use crate::grampstype::GrampsType;

gramps_type! {
    /// Gramps `AttributeType`: class describing the type of an attribute.
    pub enum AttributeType: "AttributeType" {
        Unknown = UNKNOWN = -1,
        Caste = CASTE = 1,
        Description = DESCRIPTION = 2,
        Id = ID = 3,
        National = NATIONAL = 4,
        NumChild = NUM_CHILD = 5,
        Ssn = SSN = 6,
        Nickname = NICKNAME = 7,
        Cause = CAUSE = 8,
        Agency = AGENCY = 9,
        Age = AGE = 10,
        FatherAge = FATHER_AGE = 11,
        MotherAge = MOTHER_AGE = 12,
        Witness = WITNESS = 13,
        Time = TIME = 14,
        Occupation = OCCUPATION = 15,
    }
    custom: CUSTOM = 0;
    default: ID;
    datamap: [
        (UNKNOWN, "Unknown", "Unknown"),
        (CUSTOM, "Custom", "Custom"),
        (CASTE, "Caste", "Caste"),
        (DESCRIPTION, "Description", "Description"),
        (ID, "Identification Number", "Identification Number"),
        (NATIONAL, "National Origin", "National Origin"),
        (NUM_CHILD, "Number of Children", "Number of Children"),
        (SSN, "Social Security Number", "Social Security Number"),
        (NICKNAME, "Nickname", "Nickname"),
        (CAUSE, "Cause", "Cause"),
        (AGENCY, "Agency", "Agency"),
        (AGE, "Age", "Age"),
        (FATHER_AGE, "Father's Age", "Father Age"),
        (MOTHER_AGE, "Mother's Age", "Mother Age"),
        (WITNESS, "Witness", "Witness"),
        (TIME, "Time", "Time"),
        (OCCUPATION, "Occupation", "Occupation"),
    ];
}

impl AttributeType {
    /// Gramps `type2base`: the untranslated string of the type, for a translation later. For a custom value, its text.
    ///
    /// Gramps reads `_BASEMAP[value + 1]`, a Python list index: a code below -1 counts from the end of the table (-2 gives the last row), and `None` stands for the `IndexError` of a code out of the table.
    pub fn type2base(&self) -> Option<String> {
        if self.is_custom() {
            return Some(self.string());
        }
        let len = i64::try_from(Self::DATAMAP.len()).ok()?;
        let mut index = i64::from(self.value()) + 1;
        if index < 0 {
            index += len;
        }
        let row = Self::DATAMAP.get(usize::try_from(index).ok()?)?;
        Some(row.msgid.to_owned())
    }
}
