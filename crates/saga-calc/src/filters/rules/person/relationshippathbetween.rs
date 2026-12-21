//! Port of gramps/gen/filters/rules/person/_relationshippathbetween.py: the two people and their ancestors back to their nearest common ancestors, with those ancestors.
//!
//! As in Gramps, the scans keep no list of the people they have seen: an ancestor or a descendant met through several lines is visited once per line. Saga stops them at Python's recursion limit with its `RecursionError` (see `kin.rs`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{RECURSION_LIMIT, Selected, handle, recursion_error};

/// `rules.person.RelationshipPathBetween`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "RelationshipPathBetween",
    labels: &[Msg::tr("ID:"), Msg::tr("ID:")],
    name: Msg::tr("Relationship path between <persons>"),
    description: Msg::tr(
        "Matches the ancestors of two persons back to a common ancestor, producing the relationship path between two persons.",
    ),
    category: Msg::tr("Relationship filters"),
    allow_regex: false,
    namespace: None,
    make: super::relationshippathbetween::make,
};

/// `RelationshipPathBetween`.
#[derive(Debug)]
pub struct RelationshipPathBetween {
    base: RuleBase,
    selected: Selected,
}

/// `RelationshipPathBetween(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(RelationshipPathBetween {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
    })
}

/// `desc_list`: add the descendants of the person, and the person unless `first`.
fn desc_list(
    db: &dyn ReadDb,
    person_handle: &str,
    map: &mut HashSet<Handle>,
    first: bool,
    depth: usize,
) -> Result<(), Error> {
    if depth > RECURSION_LIMIT {
        return Err(recursion_error());
    }
    if !first {
        map.insert(person_handle.to_owned());
    }
    let p = db.get_person_from_handle(person_handle)?;
    for fam_id in &p.family_list {
        let fam = db.get_family_from_handle(fam_id)?;
        for child_ref in &fam.child_ref_list {
            if let Some(child) = child_ref.r#ref.as_deref().filter(|h| !h.is_empty()) {
                desc_list(db, child, map, false, depth + 1)?;
            }
        }
    }
    Ok(())
}

/// `apply_filter`: the person and their ancestors through the first family of their parents, with their rank (the number of generations above the person, the last one found for an ancestor met twice).
fn apply_filter(
    db: &dyn ReadDb,
    rank: i64,
    person_handle: Option<&str>,
    plist: &mut HashSet<Handle>,
    pmap: &mut HashMap<Handle, i64>,
    depth: usize,
) -> Result<(), Error> {
    if depth > RECURSION_LIMIT {
        return Err(recursion_error());
    }
    let Some(person_handle) = person_handle.filter(|h| !h.is_empty()) else {
        return Ok(());
    };
    let person = db.get_person_from_handle(person_handle)?;
    plist.insert(person_handle.to_owned());
    pmap.insert(handle(&person), rank);
    let Some(fam_id) = person.parent_family_list.first().filter(|h| !h.is_empty()) else {
        return Ok(());
    };
    let family = db.get_family_from_handle(fam_id)?;
    apply_filter(
        db,
        rank + 1,
        family.father_handle.as_deref(),
        plist,
        pmap,
        depth + 1,
    )?;
    apply_filter(
        db,
        rank + 1,
        family.mother_handle.as_deref(),
        plist,
        pmap,
        depth + 1,
    )
}

/// `init_list`.
fn init_list(
    db: &dyn ReadDb,
    selected: &mut HashSet<Handle>,
    p1_handle: &str,
    p2_handle: &str,
) -> Result<(), Error> {
    let mut first_map = HashMap::new();
    let mut first_set = HashSet::new();
    let mut second_map = HashMap::new();
    let mut second_set = HashSet::new();
    let mut common: Vec<Handle> = Vec::new();
    let mut rank = 9_999_999;
    apply_filter(db, 0, Some(p1_handle), &mut first_set, &mut first_map, 0)?;
    apply_filter(db, 0, Some(p2_handle), &mut second_set, &mut second_map, 0)?;
    for person_handle in first_set.intersection(&second_set) {
        let new_rank = first_map[person_handle];
        if new_rank < rank {
            rank = new_rank;
            common = vec![person_handle.clone()];
        } else if new_rank == rank {
            common.push(person_handle.clone());
        }
    }
    let mut path1 = HashSet::from([p1_handle.to_owned()]);
    let mut path2 = HashSet::from([p2_handle.to_owned()]);
    for person_handle in &common {
        let mut new_map = HashSet::new();
        desc_list(db, person_handle, &mut new_map, true, 0)?;
        path1.extend(
            new_map
                .iter()
                .filter(|h| first_map.contains_key(*h))
                .cloned(),
        );
        path2.extend(
            new_map
                .iter()
                .filter(|h| second_map.contains_key(*h))
                .cloned(),
        );
    }
    selected.extend(path1);
    selected.extend(path2);
    selected.extend(common);
    Ok(())
}

impl Rule for RelationshipPathBetween {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let mut selected = HashSet::new();
        let result = (|| -> Result<(), Error> {
            let root1 = db.get_person_from_gramps_id(&self.base.arg(0)?)?;
            let root2 = db.get_person_from_gramps_id(&self.base.arg(1)?)?;
            if let (Some(root1), Some(root2)) = (root1, root2) {
                init_list(db, &mut selected, &handle(&root1), &handle(&root2))?;
            }
            Ok(())
        })();
        self.selected.set(selected);
        result
    }

    fn reset(&self) {
        self.selected.clear();
    }

    fn selected_handles(&self) -> Option<HashSet<Handle>> {
        self.selected.get()
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        self.selected
            .contains(self.base.class().class_name, &obj.handle())
    }
}
