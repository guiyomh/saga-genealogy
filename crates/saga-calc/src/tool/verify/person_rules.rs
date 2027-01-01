//! The rules on a person, in the order the user reads them.

use std::collections::HashSet;

use saga_model::childreftype::ChildRefType;
use saga_model::person::Gender;

use super::records::{Day, Recorded, VerifyFamily, VerifyPerson, goes_back};
use super::{Broken, Verify, error_if, exceeds, warning_if};
use crate::tool::ToolError;

/// How long after the death a burial is still usual, in days.
const USUAL_BURIAL: i64 = 14;
/// How much later than their siblings a child can be baptised, in days.
const USUAL_BAPTISM: f64 = 120.0;

/// The rules a person breaks.
pub(super) fn broken_rules(tool: &Verify, person: &VerifyPerson) -> Result<Vec<Broken>, ToolError> {
    let o = &tool.options;
    let estimate = i64::from(o.estimate_age);
    let &VerifyPerson {
        birth,
        baptism,
        death,
        burial,
        ..
    } = person;
    let (families, parents) = (&person.families, &person.parent_families);

    /// Whether `first` is known to come after `then`, which should follow it.
    fn after(first: Recorded, then: Recorded) -> bool {
        goes_back(first.exact(), then.exact())
    }
    let born = birth.day(o.estimate_age);
    // An age nobody knows counts as 0: only a limit under 0 finds it too old.
    let age_at_death =
        (death.day(o.estimate_age).zip(born)).map_or(0, |(death, birth)| death - birth);
    let limit_of_children = match person.gender {
        Gender::Male => Some(o.mxchilddad),
        Gender::Female => Some(o.mxchildmom),
        _ => None,
    };
    let too_many_children = match limit_of_children {
        Some(limit) => count_children(tool, person)? as i64 > limit,
        None => false,
    };
    // The marriage of the first family only.
    let marriage = match families.first() {
        Some(family) => tool.find_family(family)?.marriage,
        None => None,
    };
    let burial_delay = (burial.exact().zip(death.exact())).map(|(burial, death)| burial - death);

    let broken = [
        error_if(after(birth, baptism), (1, "Baptism before birth", &[])),
        error_if(after(baptism, death), (2, "Death before baptism", &[])),
        error_if(after(birth, burial), (3, "Burial before birth", &[])),
        error_if(after(death, burial), (4, "Burial before death", &[])),
        error_if(after(birth, death), (5, "Death before birth", &[])),
        error_if(after(baptism, burial), (6, "Burial before baptism", &[])),
        warning_if(
            exceeds(age_at_death, o.oldage),
            (7, "Old age at death", &[o.oldage, estimate]),
        ),
        warning_if(
            !person.is_dead
                && death.sort(true).is_none()
                && (birth.sort(o.estimate_age))
                    .is_some_and(|birth| exceeds(tool.today - birth, o.oldage)),
            (32, "Old age but no death", &[o.oldage, estimate]),
        ),
        warning_if(person.gender == Gender::Unknown, (8, "Unknown gender", &[])),
        warning_if(parents.len() > 1, (9, "Multiple parents", &[])),
        warning_if(
            families.len() as i64 > o.wedder,
            (10, "Married often", &[o.wedder]),
        ),
        warning_if(
            exceeds(age_at_death, o.oldunm) && families.is_empty(),
            (11, "Old and unmarried", &[o.oldunm, estimate]),
        ),
        warning_if(
            too_many_children,
            (12, "Too many children", &[o.mxchilddad, o.mxchildmom]),
        ),
        warning_if(
            parents.is_empty() && families.is_empty(),
            (28, "Disconnected individual", &[]),
        ),
        error_if(
            o.invdate && person.birth_date_invalid,
            (29, "Invalid birth date", &[]),
        ),
        error_if(
            o.invdate && person.death_date_invalid,
            (30, "Invalid death date", &[]),
        ),
        warning_if(
            birth.exact().is_some() && birth.exact() == death.exact(),
            (33, "Birth date equals death date", &[]),
        ),
        error_if(
            marriage.is_some() && marriage == birth.exact(),
            (34, "Birth date equals marriage date", &[]),
        ),
        warning_if(
            marriage.is_some() && marriage == death.exact(),
            (35, "Death date equals marriage date", &[]),
        ),
        warning_if(
            baptised_too_late(tool, person)?,
            (36, "Baptism too late according to family tradition", &[]),
        ),
        warning_if(
            burial_delay.is_some_and(|delay| delay > USUAL_BURIAL),
            (37, "Burial too late", &[]),
        ),
        warning_if(
            families_out_of_order(tool, person)?,
            (39, "Families are not in chronological order", &[estimate]),
        ),
        error_if(
            person.has_unknown_role,
            (41, "Person has events with role Unknown", &[]),
        ),
        error_if(
            person.events_in_wrong_order,
            (43, "Person events are not in chronological order", &[]),
        ),
    ];
    Ok(broken.into_iter().flatten().collect())
}

/// The children of all the unions, each once.
fn count_children(tool: &Verify, person: &VerifyPerson) -> Result<usize, ToolError> {
    let mut children = HashSet::new();
    for family in &person.families {
        let family = tool.find_family(family)?;
        children.extend(family.children.iter().filter_map(|c| c.r#ref.as_ref()));
    }
    Ok(children.len())
}

/// Whether the person was baptised more than 120 days later than the median of the siblings born to the same mother.
fn baptised_too_late(tool: &Verify, person: &VerifyPerson) -> Result<bool, ToolError> {
    /// The days between the birth and the baptism, when they follow each other.
    fn delay(person: &VerifyPerson) -> Option<i64> {
        let delay = person.baptism.exact()? - person.birth.exact()?;
        (delay >= 0).then_some(delay)
    }
    let [parents] = person.parent_families.as_slice() else {
        return Ok(false);
    };
    let family = tool.find_family(parents)?;
    // An only child has no family tradition, even when the family names someone else as that child.
    let Some(own) = delay(person).filter(|_| family.children.len() > 1) else {
        return Ok(false);
    };
    let mut delays = Vec::new();
    for child_ref in &family.children {
        if child_ref.mrel == ChildRefType::Birth {
            let child = tool.child(child_ref)?;
            if child.saga_id != person.saga_id {
                delays.extend(delay(child));
            }
        }
    }
    Ok(median(delays).is_some_and(|usual| own as f64 > usual + USUAL_BAPTISM))
}

/// `statistics.median`, `None` without a value.
fn median(mut values: Vec<i64>) -> Option<f64> {
    values.sort_unstable();
    let middle = values.len() / 2;
    let high = *values.get(middle)?;
    Some(if values.len() % 2 == 1 {
        high as f64
    } else {
        (values[middle - 1] + high) as f64 / 2.0
    })
}

/// Whether a family starts before the previous one, as far as both are known.
fn families_out_of_order(tool: &Verify, person: &VerifyPerson) -> Result<bool, ToolError> {
    if person.families.len() < 2 {
        return Ok(false);
    }
    let mut previous = 0;
    for family in &person.families {
        let start = start_of(tool, tool.find_family(family)?)?;
        if start.is_some_and(|start| start < previous) {
            return Ok(true);
        }
        previous = start.unwrap_or(0);
    }
    Ok(false)
}

/// The day a family starts: its marriage, else its divorce, else its first birth.
fn start_of(tool: &Verify, family: &VerifyFamily) -> Result<Option<Day>, ToolError> {
    let mut start = family.marriage.or(family.divorce);
    if start.is_none() {
        for child_ref in &family.children {
            if child_ref.mrel == ChildRefType::Birth {
                let birth = tool.child(child_ref)?.birth.sort(tool.options.estimate_age);
                // A birth before 4713 BC only counts when it is the first one read.
                let birth = birth.filter(|day| start.is_none() || *day > 0);
                start = start.into_iter().chain(birth).min();
            }
        }
    }
    Ok(start)
}
