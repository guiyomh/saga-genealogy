//! Port of gramps/gen/utils/string.py: the strings of some constants.
//!
//! Gramps translates these tables once, at import; Saga translates at each call, in the current language (`saga_i18n::glocale`).

use saga_i18n::glocale;
use saga_model::citation::Citation;
use saga_model::person::Gender;
use saga_model::person::Person;

/// `_T_`: a msgid kept untranslated, with its context in front, as `sgettext` reads it.
fn t_(value: &str, context: &str) -> String {
    if context.is_empty() {
        value.to_owned()
    } else {
        format!("{context}\x04{value}")
    }
}

/// `gender`: the translated name of each gender.
pub fn gender() -> Vec<(Gender, String)> {
    let tr = glocale();
    vec![
        (Person::MALE, tr.sgettext("male", "")),
        (Person::FEMALE, tr.sgettext("female", "")),
        (Person::UNKNOWN, tr.sgettext("unknown", "gender")),
        (Person::OTHER, tr.sgettext("other", "gender")),
    ]
}

/// `format_gender`: the name of the gender `type[0]`.
pub fn format_gender(gender_value: Gender) -> String {
    gender()
        .into_iter()
        .find(|(g, _)| *g == gender_value)
        .map_or_else(|| glocale().sgettext("Invalid", ""), |(_, name)| name)
}

/// `conf_strings`: the untranslated name of each confidence level.
pub fn conf_strings() -> Vec<(i64, String)> {
    vec![
        (Citation::CONF_VERY_HIGH, t_("Very High", "")),
        (Citation::CONF_HIGH, t_("High", "")),
        (Citation::CONF_NORMAL, t_("Normal", "")),
        (Citation::CONF_LOW, t_("Low", "")),
        (Citation::CONF_VERY_LOW, t_("Very Low", "")),
    ]
}

/// `family_rel_descriptions`: the translated description of each family relationship type.
pub fn family_rel_descriptions() -> Vec<(i64, String)> {
    use saga_model::familyreltype::FamilyRelType;
    let tr = glocale();
    vec![
        (
            i64::from(FamilyRelType::MARRIED),
            tr.sgettext(
                "A legal or common-law relationship between a husband and wife",
                "",
            ),
        ),
        (
            i64::from(FamilyRelType::UNMARRIED),
            tr.sgettext(
                "No legal or common-law relationship between man and woman",
                "",
            ),
        ),
        (
            i64::from(FamilyRelType::CIVIL_UNION),
            tr.sgettext(
                "An established relationship between members of the same sex",
                "",
            ),
        ),
        (
            i64::from(FamilyRelType::UNKNOWN),
            tr.sgettext("Unknown relationship between a man and woman", ""),
        ),
        (
            i64::from(FamilyRelType::CUSTOM),
            tr.sgettext("An unspecified relationship between a man and woman", ""),
        ),
    ]
}

/// `data_recover_msg`.
pub fn data_recover_msg() -> String {
    glocale().sgettext(
        "The data can only be recovered by Undo operation or by quitting with abandoning changes.",
        "",
    )
}
