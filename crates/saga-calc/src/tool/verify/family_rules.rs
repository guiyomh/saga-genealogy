//! The rules on a family, in the order the user reads them.

use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::person::Gender;

use super::records::{Day, Recorded, VerifyFamily, VerifyPerson, goes_back};
use super::{Broken, VerifyOptions, error, error_if, exceeds, falls_short, warning, warning_if};

/// How long after the death of the father a child can be born, in days.
const PREGNANCY: i64 = 294;

/// A parent, and what the rules ask of their children.
struct Parent {
    birth: Option<Day>,
    death: Option<Day>,
    youngest: i64,
    oldest: i64,
    /// How long after the death of this parent a child can be born, in days.
    delay: i64,
    relation: fn(&ChildRef) -> &ChildRefType,
}

/// The rules a family breaks. `children` is in the order of the family, with the day of each birth.
pub(super) fn broken_rules(
    o: &VerifyOptions,
    family: &VerifyFamily,
    father: &VerifyPerson,
    mother: &VerifyPerson,
    children: &[(&ChildRef, Option<Day>)],
) -> Vec<Broken> {
    let estimate = i64::from(o.estimate_age);
    let day = |date: Recorded| date.day(o.estimate_age);
    let parents = [
        Parent {
            birth: day(father.birth),
            death: day(father.death),
            youngest: o.yngdad,
            oldest: o.olddad,
            delay: PREGNANCY,
            relation: |child| &child.frel,
        },
        Parent {
            birth: day(mother.birth),
            death: day(mother.death),
            youngest: o.yngmom,
            oldest: o.oldmom,
            delay: 0,
            relation: |child| &child.mrel,
        },
    ];

    let age_gap = (parents[0].birth.zip(parents[1].birth)).map(|(a, b)| (a - b).abs());
    // The ages of the spouses at their marriage, in days.
    let ages: Vec<i64> = (parents.iter())
        .filter_map(|parent| Some(family.marriage? - parent.birth?))
        .collect();
    let died_before_marriage = (parents.iter())
        .filter_map(|parent| Some(parent.death? < family.marriage?))
        .any(|before| before);
    let births: Vec<Day> = children.iter().filter_map(|(_, birth)| *birth).collect();
    let span = (births.iter().max().zip(births.iter().min())).map(|(last, first)| last - first);
    // A birth without a date breaks the chain.
    let births_by_mother: Vec<Option<Day>> = (children.iter())
        .filter(|(child, _)| child.mrel == ChildRefType::Birth)
        .map(|(_, birth)| *birth)
        .collect();

    // The message for the parent of the first child that breaks a rule, the father looked at first. The test receives the age of the parent, in days.
    let by_age = |messages: [&'static str; 2], test: fn(&Parent, i64) -> bool| {
        births.iter().find_map(|birth| {
            (parents.iter().zip(messages))
                .find(|(parent, _)| parent.birth.is_some_and(|own| test(parent, birth - own)))
                .map(|(_, message)| message)
        })
    };
    let dead_parent = children.iter().find_map(|&(child, birth)| {
        (parents.iter().zip(["Dead father", "Dead mother"]))
            .find(|(parent, _)| {
                *(parent.relation)(child) == ChildRefType::Birth
                    && (parent.death.zip(birth))
                        .is_some_and(|(death, birth)| death + parent.delay < birth)
            })
            .map(|(_, message)| message)
    });
    let old_parent = by_age(["Old father", "Old mother"], |parent, age| {
        exceeds(age, parent.oldest)
    });
    let young_parent = by_age(["Young father", "Young mother"], |parent, age| {
        falls_short(age, parent.youngest)
    });
    let unborn_parent = by_age(["Unborn father", "Unborn mother"], |_, age| age < 0);

    [
        warning_if(
            mother.gender == father.gender && mother.gender != Gender::Unknown,
            (13, "Same sex marriage", &[]),
        ),
        warning_if(father.gender == Gender::Female, (14, "Female husband", &[])),
        warning_if(mother.gender == Gender::Male, (15, "Male wife", &[])),
        warning_if(
            father.birth_surname.is_some() && father.birth_surname == mother.birth_surname,
            (16, "Husband and wife with the same surname", &[]),
        ),
        warning_if(
            age_gap.is_some_and(|gap| exceeds(gap, o.hwdif)),
            (
                17,
                "Large age difference between spouses",
                &[o.hwdif, estimate],
            ),
        ),
        error_if(
            ages.iter().any(|age| *age < 0),
            (18, "Marriage before birth", &[estimate]),
        ),
        error_if(
            died_before_marriage,
            (19, "Marriage after death", &[estimate]),
        ),
        warning_if(
            ages.iter()
                .any(|age| *age > 0 && falls_short(*age, o.yngmar)),
            (20, "Early marriage", &[o.yngmar, estimate]),
        ),
        warning_if(
            ages.iter().any(|age| exceeds(*age, o.oldmar)),
            (21, "Late marriage", &[o.oldmar, estimate]),
        ),
        old_parent.map(|message| warning((22, message, &[o.oldmom, o.olddad, estimate]))),
        young_parent.map(|message| warning((23, message, &[o.yngmom, o.yngdad, estimate]))),
        unborn_parent.map(|message| error((24, message, &[estimate]))),
        dead_parent.map(|message| error((25, message, &[estimate]))),
        warning_if(
            span.is_some_and(|span| exceeds(span, o.cbspan)),
            (
                26,
                "Large year span for all children",
                &[o.cbspan, estimate],
            ),
        ),
        warning_if(
            births
                .windows(2)
                .any(|pair| exceeds(pair[1] - pair[0], o.cspace)),
            (
                27,
                "Large age differences between children",
                &[o.cspace, estimate],
            ),
        ),
        warning_if(
            !family.is_married && family.marriage.is_some(),
            (31, "Marriage date but not married", &[]),
        ),
        error_if(
            births_by_mother
                .windows(2)
                .any(|pair| goes_back(pair[0], pair[1])),
            (38, "Children are not in chronological order", &[estimate]),
        ),
        error_if(
            family.has_unknown_role,
            (40, "Family has events with role Unknown", &[]),
        ),
        error_if(
            family.events_in_wrong_order,
            (42, "Family events are not in chronological order", &[]),
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}
