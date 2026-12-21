//! Port of gramps/gen/filters/rules/source/_matchestitlesubstringof.py: the sources whose title contains a text.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.source.MatchesTitleSubstringOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "source",
    class_name: "MatchesTitleSubstringOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Sources with title containing <text>"),
    description: Msg::tr("Matches sources whose title contains a certain substring"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: self::make,
};

/// `MatchesTitleSubstringOf`.
#[derive(Debug)]
pub struct MatchesTitleSubstringOf {
    base: RuleBase,
}

/// `MatchesTitleSubstringOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesTitleSubstringOf {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for MatchesTitleSubstringOf {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Source(object) = obj else {
            return Err(obj.no_attribute("title"));
        };
        self.base.match_substring(0, &object.title)
    }
}
