//! What the Relationship Calculator tool shows (gramps/plugins/tool/relcalc.py, `RelCalc.on_apply_clicked`), drawn rather than written: each relationship with Gramps' sentence, its common ancestors, and the line of each person up to the first of them (the lines are a Saga addition).

use std::collections::{HashMap, VecDeque};

use saga_calc::dbread::ReadDb;
use saga_calc::relationship::RelationshipCalculator;
use saga_calc::tool::{ToolError, relcalc};
use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::person::sheet::model::{PersonCard, card};

/// One relationship between the two people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelLine {
    /// The relationship, as the calculator words it ("tenth great grandfather").
    pub relationship: String,
    pub common: Vec<PersonCard>,
    /// From the active person up to the first common ancestor, both included; empty without a common ancestor.
    pub line_a: Vec<PersonCard>,
    /// The same from the other person.
    pub line_b: Vec<PersonCard>,
}

/// The result for a pair of people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelResult {
    pub active: PersonCard,
    pub other: PersonCard,
    /// Gramps' text, one line per relationship (`relcalc::relationship_text`).
    pub text: String,
    pub lines: Vec<RelLine>,
}

/// The shortest line of ancestors from `from` up to `to`, both included, through every parent family; `None` when `to` is not an ancestor.
pub fn ancestor_line(db: &dyn ReadDb, from: &str, to: &str) -> Option<Vec<Handle>> {
    let mut came_from: HashMap<Handle, Option<Handle>> = HashMap::new();
    came_from.insert(from.to_owned(), None);
    let mut queue = VecDeque::from([from.to_owned()]);
    while let Some(handle) = queue.pop_front() {
        if handle == to {
            let mut line = vec![handle.clone()];
            let mut at = handle;
            while let Some(Some(previous)) = came_from.get(&at) {
                line.push(previous.clone());
                at = previous.clone();
            }
            line.reverse();
            return Some(line);
        }
        let Ok(person) = db.get_person_from_handle(&handle) else {
            continue;
        };
        for family in person.get_parent_family_handle_list() {
            let Ok(family) = db.get_family_from_handle(family) else {
                continue;
            };
            for parent in [family.get_father_handle(), family.get_mother_handle()]
                .into_iter()
                .flatten()
            {
                if !came_from.contains_key(parent) {
                    came_from.insert(parent.clone(), Some(handle.clone()));
                    queue.push_back(parent.clone());
                }
            }
        }
    }
    None
}

fn cards(db: &dyn ReadDb, handles: &[Handle]) -> Vec<PersonCard> {
    handles
        .iter()
        .filter_map(|h| db.get_person_from_handle(h).ok())
        .map(|p| card(db, &p))
        .collect()
}

/// The relationships of `other` to the active `person`.
pub fn compute(
    db: &dyn ReadDb,
    calculator: &mut RelationshipCalculator,
    person: &Person,
    other: &Person,
) -> Result<RelResult, ToolError> {
    let text = relcalc::relationship_text(db, calculator, person, other)?;
    let (relationships, commons) = calculator.get_all_relationships(db, Some(person), other)?;
    let a = person.handle.clone().unwrap_or_default();
    let b = other.handle.clone().unwrap_or_default();
    let lines = relationships
        .into_iter()
        .zip(commons)
        .map(|(relationship, common)| {
            let lines = common.first().and_then(|ancestor| {
                Some((
                    ancestor_line(db, &a, ancestor)?,
                    ancestor_line(db, &b, ancestor)?,
                ))
            });
            let (line_a, line_b) = lines.unwrap_or_default();
            RelLine {
                relationship,
                common: cards(db, &common),
                line_a: cards(db, &line_a),
                line_b: cards(db, &line_b),
            }
        })
        .collect();
    Ok(RelResult {
        active: card(db, person),
        other: card(db, other),
        text,
        lines,
    })
}
