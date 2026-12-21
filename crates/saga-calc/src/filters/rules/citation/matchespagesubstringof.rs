//! Port of gramps/gen/filters/rules/citation/_matchespagesubstringof.py: the citations whose Volume/Page contains a text.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.citation.MatchesPageSubstringOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "citation",
    class_name: "MatchesPageSubstringOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Citations with Volume/Page containing <text>"),
    description: Msg::tr("Matches citations whose Volume/Page contains a certain substring"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: self::make,
};

/// `MatchesPageSubstringOf`.
#[derive(Debug)]
pub struct MatchesPageSubstringOf {
    base: RuleBase,
}

/// `MatchesPageSubstringOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesPageSubstringOf {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for MatchesPageSubstringOf {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Citation(citation) = obj else {
            return Err(obj.no_attribute("page"));
        };
        self.base.match_substring(0, &citation.page)
    }
}
