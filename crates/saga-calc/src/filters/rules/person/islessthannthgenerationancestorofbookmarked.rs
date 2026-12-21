//! Port of gramps/gen/filters/rules/person/_islessthannthgenerationancestorofbookmarked.py: the bookmarked people and their ancestors at most N generations away (a bookmarked person is generation 1).
//!
//! Gramps goes through the bookmarks in the order of a Python `set`, which changes from run to run; when a bookmarked person is an ancestor of another one, the generations kept above them depend on that order. Saga goes through them in the order of the bookmark list. Saga stops the scan at Python's recursion limit with its `RecursionError` (see `kin.rs`).

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

use super::kin::{RECURSION_LIMIT, Selected, int_arg, recursion_error};

/// `rules.person.IsLessThanNthGenerationAncestorOfBookmarked`.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "IsLessThanNthGenerationAncestorOfBookmarked",
    labels: &[Msg::tr("Number of generations:")],
    name: Msg::tr("Ancestors of bookmarked people not more than <N> generations away"),
    description: Msg::tr(
        "Matches ancestors of the people on the bookmark list not more than N generations away",
    ),
    category: Msg::tr("Ancestral filters"),
    allow_regex: false,
    namespace: None,
    make: super::islessthannthgenerationancestorofbookmarked::make,
};

/// `IsLessThanNthGenerationAncestorOfBookmarked`.
#[derive(Debug)]
pub struct IsLessThanNthGenerationAncestorOfBookmarked {
    base: RuleBase,
    selected: Selected,
}

/// `IsLessThanNthGenerationAncestorOfBookmarked(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(IsLessThanNthGenerationAncestorOfBookmarked {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected: Selected::default(),
    })
}

/// `init_ancestor_list` of the rules that count the generations of the ancestors of a starting person, the generation of whom is 1; the generation limit is the first argument.
pub(super) fn init_ancestor_list(
    base: &RuleBase,
    db: &dyn ReadDb,
    selected: &mut HashSet<Handle>,
    handle: &str,
    generation: i64,
    depth: usize,
) -> Result<(), Error> {
    if depth > RECURSION_LIMIT {
        return Err(recursion_error());
    }
    if handle.is_empty() || selected.contains(handle) {
        return Ok(());
    }
    if generation != 0 {
        selected.insert(handle.to_owned());
        if generation >= int_arg(base, 0)? {
            return Ok(());
        }
    }
    let p = db.get_person_from_handle(handle)?;
    let Some(fam_id) = p.parent_family_list.first().filter(|h| !h.is_empty()) else {
        return Ok(());
    };
    let fam = db.get_family_from_handle(fam_id)?;
    for parent in [&fam.father_handle, &fam.mother_handle] {
        if let Some(parent) = parent.as_deref().filter(|h| !h.is_empty()) {
            init_ancestor_list(base, db, selected, parent, generation + 1, depth + 1)?;
        }
    }
    Ok(())
}

impl Rule for IsLessThanNthGenerationAncestorOfBookmarked {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        let bookmarks = db.get_bookmarks();
        self.selected.set(HashSet::new());
        let mut selected = HashSet::new();
        let result = (|| -> Result<(), Error> {
            let mut seen = HashSet::new();
            for bookmarkhandle in &bookmarks {
                if seen.insert(bookmarkhandle) {
                    init_ancestor_list(&self.base, db, &mut selected, bookmarkhandle, 1, 0)?;
                }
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
