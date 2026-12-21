//! Port of gramps/gen/filters/rules/person/_deeprelationshippathbetween.py: the people on a shortest path of parents, children and spouses from a person to each person a custom filter matches.
//!
//! Gramps goes through the relatives of each person in the order of a Python `set`, which changes from run to run; when several shortest paths lead to a target, the one it keeps depends on that order. Saga goes through them in handle order.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::Arc;

use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{Selected, SubFilter, handle, matching_people};

/// `rules.person.DeepRelationshipPathBetween`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "DeepRelationshipPathBetween",
    labels: &[Msg::tr("ID:"), Msg::tr("Filter name:")],
    name: Msg::tr("Relationship path between <person> and people matching <filter>"),
    description: Msg::tr(
        "Searches over the database starting from a specified person and returns everyone between that person and a set of target people specified with a filter.  This produces a set of relationship paths (including by marriage) between the specified person and the target people.  Each path is not necessarily the shortest path.",
    ),
    category: Msg::tr("Relationship filters"),
    allow_regex: false,
    namespace: None,
    make: super::deeprelationshippathbetween::make,
};

/// `DeepRelationshipPathBetween`.
#[derive(Debug)]
pub struct DeepRelationshipPathBetween {
    base: RuleBase,
    selected: Selected,
    filt: SubFilter,
}

/// `DeepRelationshipPathBetween(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(DeepRelationshipPathBetween {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
        filt: SubFilter::default(),
    })
}

/// `get_family_handle_people`: the parents and children of the family, except `exclude_handle`.
fn get_family_handle_people(
    db: &dyn ReadDb,
    exclude_handle: &str,
    family_handle: &str,
    people: &mut BTreeSet<Handle>,
) -> Result<(), Error> {
    let family = db.get_family_from_handle(family_handle)?;
    let parents = [family.father_handle, family.mother_handle];
    let children = family
        .child_ref_list
        .into_iter()
        .map(|child_ref| child_ref.r#ref);
    for h in parents.into_iter().chain(children).flatten() {
        if h != exclude_handle {
            people.insert(h);
        }
    }
    Ok(())
}

/// `get_person_family_people`: the people of the families the person is a parent or a child in, except the person.
fn get_person_family_people(
    db: &dyn ReadDb,
    person: &Person,
    person_handle: &str,
) -> Result<BTreeSet<Handle>, Error> {
    let mut people = BTreeSet::new();
    for family_handle in person.family_list.iter().chain(&person.parent_family_list) {
        get_family_handle_people(db, person_handle, family_handle, &mut people)?;
    }
    Ok(people)
}

/// `find_deep_relations`: a breadth first search from the person; the path to each target is kept the first time the target is reached.
fn find_deep_relations(
    db: &dyn ReadDb,
    person: Option<Person>,
    mut target_people: Vec<Handle>,
) -> Result<HashSet<Handle>, Error> {
    let mut return_paths = HashSet::new();
    let Some(person) = person else {
        return Ok(return_paths);
    };
    let start = handle(&person);
    let mut todo = VecDeque::from([start.clone()]);
    let mut done: HashMap<Handle, Option<Handle>> = HashMap::from([(start, None)]);
    while let Some(person_handle) = todo.pop_front() {
        if let Some(index) = target_people.iter().position(|t| *t == person_handle) {
            let mut prev_hndl = Some(person_handle.clone());
            while let Some(prev) = prev_hndl.filter(|h| !h.is_empty()) {
                prev_hndl = done.get(&prev).cloned().flatten();
                return_paths.insert(prev);
            }
            target_people.remove(index);
            if target_people.is_empty() {
                break;
            }
        }
        let person = db.get_person_from_handle(&person_handle)?;
        for p_hndl in get_person_family_people(db, &person, &person_handle)? {
            if done.contains_key(&p_hndl) {
                continue;
            }
            todo.push_back(p_hndl.clone());
            done.insert(p_hndl, Some(person_handle.clone()));
        }
    }
    Ok(return_paths)
}

impl Rule for DeepRelationshipPathBetween {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        let root_person = db.get_person_from_gramps_id(&self.base.arg(0)?)?;
        let filter_name = self.base.arg(1)?;
        let filt = self.filt.prepare(vec![filter_name], db)?;
        let target_people = matching_people(db, &filt)?.iter().map(handle).collect();
        self.selected
            .set(find_deep_relations(db, root_person, target_people)?);
        Ok(())
    }

    fn reset(&self) {
        self.filt.reset();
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
