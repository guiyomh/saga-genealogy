//! Port of gramps/gen/filters/rules/repository/_matchesnamesubstringof.py: the repositories whose name contains a text.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.repository.MatchesNameSubstringOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "repository",
    class_name: "MatchesNameSubstringOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Repositories with name containing <text>"),
    description: Msg::tr("Matches repositories whose name contains a certain substring"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: self::make,
};

/// `MatchesNameSubstringOf`.
#[derive(Debug)]
pub struct MatchesNameSubstringOf {
    base: RuleBase,
}

/// `MatchesNameSubstringOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesNameSubstringOf {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for MatchesNameSubstringOf {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Repository(object) = obj else {
            return Err(obj.no_attribute("name"));
        };
        self.base.match_substring(0, &object.name)
    }
}
