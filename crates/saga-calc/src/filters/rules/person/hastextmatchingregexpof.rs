//! Port of gramps/gen/filters/rules/person/_hastextmatchingregexpof.py: `HasTextMatchingSubstringOf` whose `prepare` neither reads the case argument (case is ignored) nor caches the repositories.

use std::sync::Arc;

use crate::filters::rules::person::hastextmatchingsubstringof;
use crate::filters::rules::{Msg, Rule, RuleClass};

/// `rules.person.HasTextMatchingRegexpOf`: the class attributes of `HasTextMatchingSubstringOf`, which it inherits.
pub static CLASS: RuleClass = RuleClass {
    module: "person",
    class_name: "HasTextMatchingRegexpOf",
    labels: &[Msg::tr("Substring:"), Msg::tr("Case sensitive:")],
    name: Msg::tr("People with records containing <substring>"),
    description: Msg::tr("Matches people whose records contain text matching a substring"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `HasTextMatchingRegexpOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    hastextmatchingsubstringof::new(class, arg, use_regex, use_case, true)
}
