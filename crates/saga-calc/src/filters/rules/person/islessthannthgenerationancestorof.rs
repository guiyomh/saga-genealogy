//! Port of gramps/gen/filters/rules/person/_islessthannthgenerationancestorof.py: the ancestors of a person, and the person, at most N generations away (the person is generation 1), found breadth first.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{Selected, int_arg};

/// `rules.person.IsLessThanNthGenerationAncestorOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsLessThanNthGenerationAncestorOf",
    labels: &[Msg::tr("ID:"), Msg::tr("Number of generations:")],
    name: Msg::tr("Ancestors of <person> not more than <N> generations away"),
    description: Msg::tr(
        "Matches people that are ancestors of a specified person not more than N generations away",
    ),
    category: Msg::tr("Ancestral filters"),
    allow_regex: false,
    namespace: None,
    make: super::islessthannthgenerationancestorof::make,
};

/// `IsLessThanNthGenerationAncestorOf`.
#[derive(Debug)]
pub struct IsLessThanNthGenerationAncestorOf {
    base: RuleBase,
    selected: Selected,
}

/// `IsLessThanNthGenerationAncestorOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsLessThanNthGenerationAncestorOf {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
    })
}

impl IsLessThanNthGenerationAncestorOf {
    /// `init_ancestor_list`.
    fn init_ancestor_list(
        &self,
        db: &dyn ReadDb,
        selected: &mut HashSet<Handle>,
        root_handle: Handle,
    ) -> Result<(), Error> {
        let mut queue = VecDeque::from([(root_handle, 1)]);
        while let Some((handle, generation)) = queue.pop_front() {
            if selected.contains(&handle) {
                continue;
            }
            selected.insert(handle.clone());
            let generation = generation + 1;
            if generation <= int_arg(&self.base, 1)? {
                let p = db.get_person_from_handle(&handle)?;
                let Some(fam_id) = p.parent_family_list.first().filter(|h| !h.is_empty()) else {
                    continue;
                };
                let fam = db.get_family_from_handle(fam_id)?;
                for parent in [fam.father_handle, fam.mother_handle] {
                    if let Some(parent) = parent.filter(|h| !h.is_empty()) {
                        queue.push_back((parent, generation));
                    }
                }
            }
        }
        Ok(())
    }
}

impl Rule for IsLessThanNthGenerationAncestorOf {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.selected.set(HashSet::new());
        let mut selected = HashSet::new();
        let result = (|| -> Result<(), Error> {
            if let Some(person) = db.get_person_from_gramps_id(&self.base.arg(0)?)?
                && let Some(root_handle) = person.handle.filter(|h| !h.is_empty())
            {
                self.init_ancestor_list(db, &mut selected, root_handle)?;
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
