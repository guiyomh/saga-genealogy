//! Port of gramps/gen/filters/rules/person/_relationshippathbetweenbookmarks.py: the bookmarked people, and for each two of them their ancestors back to their nearest common ancestors.
//!
//! Gramps catches every exception of the scan. Its search of the generations goes on, for 49 generations at most, while both people have parents to go to: the first time one of them has none, `parents` returns `None` and every later step raises, which Gramps ignores. Saga keeps that behaviour. Gramps pairs the bookmarks in the order of a Python `set`, Saga in the order of the bookmark list, which gives the same matches.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::Selected;

/// `rules.person.RelationshipPathBetweenBookmarks`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "RelationshipPathBetweenBookmarks",
    labels: &[],
    name: Msg::tr("Relationship path between bookmarked persons"),
    description: Msg::tr(
        "Matches the ancestors of bookmarked individuals back to common ancestors, producing the relationship path(s) between bookmarked persons.",
    ),
    category: Msg::tr("Relationship filters"),
    allow_regex: false,
    namespace: None,
    make: super::relationshippathbetweenbookmarks::make,
};

/// `RelationshipPathBetweenBookmarks`.
#[derive(Debug)]
pub struct RelationshipPathBetweenBookmarks {
    base: RuleBase,
    selected: Selected,
}

/// `RelationshipPathBetweenBookmarks(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(RelationshipPathBetweenBookmarks {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
    })
}

/// A generation: the ancestors met, in the order a Python `dict` keeps them, each with the path that leads to them.
type Generation = Vec<(Handle, Vec<Handle>)>;

/// `prev_generation[key] = value`: a key already there keeps its place.
fn set_item(generation: &mut Generation, key: Handle, value: Vec<Handle>) {
    match generation.iter_mut().find(|(k, _)| *k == key) {
        Some(item) => item.1 = value,
        None => generation.push((key, value)),
    }
}

/// `parents`: the parents of the first family of each person of the generation. `Err` is the `TypeError` of `len(None)`, `Ok(None)` the `None` of an empty generation.
fn parents(db: &dyn ReadDb, generation: &Option<Generation>) -> Result<Option<Generation>, ()> {
    let Some(generation) = generation else {
        return Err(());
    };
    if generation.is_empty() {
        return Ok(None);
    }
    let mut prev_generation = Generation::new();
    for (handle, path) in generation {
        // Gramps: `try: ... except: pass`, so a handle that is not in the database is skipped, and so is a person without parents, as `get_family_from_handle(None)` raises.
        let Ok(person) = db.get_person_from_handle(handle) else {
            continue;
        };
        let fam_id = person
            .parent_family_list
            .first()
            .cloned()
            .unwrap_or_default();
        let Ok(family) = db.get_family_from_handle(&fam_id) else {
            continue;
        };
        for parent in [family.father_handle, family.mother_handle] {
            if let Some(parent) = parent.filter(|h| !h.is_empty()) {
                let mut value = path.clone();
                value.push(parent.clone());
                set_item(&mut prev_generation, parent, value);
            }
        }
    }
    Ok(Some(prev_generation))
}

/// `rel_path_for_two`: the handles of the paths from the two people to their nearest common ancestors, or the two people when they have none.
fn rel_path_for_two(db: &dyn ReadDb, handle1: &str, handle2: &str) -> HashSet<Handle> {
    let mut gmap1 = Some(vec![(handle1.to_owned(), vec![handle1.to_owned()])]);
    let mut gmap2 = Some(vec![(handle2.to_owned(), vec![handle2.to_owned()])]);
    let mut map1: HashMap<Handle, Vec<Handle>> = HashMap::new();
    let mut map2: HashMap<Handle, Vec<Handle>> = HashMap::new();
    let mut overlap: HashSet<Handle> = HashSet::new();
    for _rank in 1..50 {
        // Each step that raises in Gramps ends this iteration of the `try`.
        let Ok(next1) = parents(db, &gmap1) else {
            continue;
        };
        gmap1 = next1;
        let Ok(next2) = parents(db, &gmap2) else {
            continue;
        };
        gmap2 = next2;
        let Some(generation1) = &gmap1 else {
            continue;
        };
        map1.extend(generation1.iter().cloned());
        let Some(generation2) = &gmap2 else {
            continue;
        };
        map2.extend(generation2.iter().cloned());
        overlap = map1
            .keys()
            .filter(|h| map2.contains_key(*h))
            .cloned()
            .collect();
        if !overlap.is_empty() {
            break;
        }
    }
    let mut rel_path = HashSet::new();
    if overlap.is_empty() {
        rel_path.insert(handle1.to_owned());
        rel_path.insert(handle2.to_owned());
        return rel_path;
    }
    for handle in &overlap {
        rel_path.extend(map1[handle].iter().cloned());
        rel_path.extend(map2[handle].iter().cloned());
    }
    rel_path
}

impl Rule for RelationshipPathBetweenBookmarks {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let mut bmarks: Vec<Handle> = Vec::new();
        for bookmark in db.get_bookmarks() {
            if !bmarks.contains(&bookmark) {
                bmarks.push(bookmark);
            }
        }
        let mut selected: HashSet<Handle> = bmarks.iter().cloned().collect();
        for i in 0..bmarks.len().saturating_sub(1) {
            for j in i + 1..bmarks.len() {
                selected.extend(rel_path_for_two(db, &bmarks[i], &bmarks[j]));
            }
        }
        self.selected.set(selected);
        Ok(())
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
