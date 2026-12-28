//! The half-siblings on the person sheet: the children a parent had in another union, on that parent's side (a Saga addition; `port/notes.md`, M9). Gramps' relationship view shows only the children of the parents' own family.
//!
//! `RelationshipCalculator::get_sibling_type` is not used: it needs the four parents, and answers "unknown" as soon as one of them is, which is the common case here.

use std::collections::HashSet;

use saga_calc::ReadDb;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use crate::person::card::{PersonCard, card_of};
use crate::person::home_link::Side;
use crate::person::sheet::model::marriage_text;

/// Another union of one of the person's parents, with the children born of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HalfSiblings {
    /// The parent they share with the person.
    pub side: Side,
    /// The union they were born of.
    pub handle: Handle,
    /// Their other parent, when known.
    pub other_parent: Option<PersonCard>,
    pub marriage: String,
    pub children: Vec<PersonCard>,
}

/// The half-siblings of `person`, the father's side first, one entry per union in the order of the parent's unions.
///
/// Only the links by birth count, on both sides: neither an adopted child nor a stepchild of the parent is a half-sibling. A link whose nature is unknown is taken for a birth.
pub(crate) fn half_siblings(db: &dyn ReadDb, person: &Person) -> Vec<HalfSiblings> {
    let Some(handle) = person.handle.as_ref() else {
        return Vec::new();
    };
    let families: Vec<Family> = person
        .get_parent_family_handle_list()
        .iter()
        .filter_map(|h| db.get_family_from_handle(h).ok())
        .collect();
    // The person, and the children the sheet already shows as siblings.
    let mut shown: HashSet<Handle> = families
        .iter()
        .flat_map(Family::get_child_ref_list)
        .filter_map(|child| child.r#ref.clone())
        .chain([handle.clone()])
        .collect();

    let mut found = Vec::new();
    for side in [Side::Father, Side::Mother] {
        for family in &families {
            let born_here = family
                .get_child_ref_list()
                .iter()
                .any(|child| child.r#ref.as_ref() == Some(handle) && by_birth(child, side));
            let (parent, partner) = couple(family, side);
            let Some(parent) = parent
                .filter(|_| born_here)
                .and_then(|h| db.get_person_from_handle(h).ok())
            else {
                continue;
            };
            for other in parent
                .get_family_handle_list()
                .iter()
                .filter_map(|h| db.get_family_from_handle(h).ok())
            {
                // The parent may be recorded on either side of the other union.
                let there = if other.get_father_handle() == parent.handle.as_ref() {
                    Side::Father
                } else {
                    Side::Mother
                };
                let (_, other_parent) = couple(&other, there);
                // The same couple recorded twice: its children are full siblings.
                if other_parent.is_some() && other_parent == partner {
                    continue;
                }
                let children: Vec<PersonCard> = other
                    .get_child_ref_list()
                    .iter()
                    .filter(|child| by_birth(child, there))
                    .filter_map(|child| child.r#ref.as_ref())
                    .filter(|child| shown.insert((*child).clone()))
                    .filter_map(|child| card_of(db, Some(child)))
                    .collect();
                if !children.is_empty() {
                    found.push(HalfSiblings {
                        side,
                        handle: other.handle.clone().unwrap_or_default(),
                        other_parent: card_of(db, other_parent),
                        marriage: marriage_text(db, &other),
                        children,
                    });
                }
            }
        }
    }
    found
}

/// The parent of a family on one side, then the other one.
fn couple(family: &Family, side: Side) -> (Option<&Handle>, Option<&Handle>) {
    let (father, mother) = (family.get_father_handle(), family.get_mother_handle());
    match side {
        Side::Father => (father, mother),
        Side::Mother => (mother, father),
    }
}

/// Whether nothing says that the child is not born of the parent on that side.
fn by_birth(child: &ChildRef, side: Side) -> bool {
    let relation = match side {
        Side::Father => child.get_father_relation(),
        Side::Mother => child.get_mother_relation(),
    };
    [ChildRefType::BIRTH, ChildRefType::UNKNOWN].contains(&relation.value())
}
