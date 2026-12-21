//! Port of gramps/gen/filters/rules/family/_searchchildname.py: the families with a child whose name contains a text, ignoring case.

use std::sync::Arc;

use crate::filters::rules::family::membername::{Member, make_member_rule};
use crate::filters::rules::person::searchname;
use crate::filters::rules::{Msg, Rule, RuleClass};

/// `rules.family.SearchChildName`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "SearchChildName",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("Families with any child matching the <name>"),
    description: Msg::tr("Matches families where any child has a specified (partial) name"),
    category: Msg::tr("Child filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `SearchChildName(arg, use_regex, use_case)`: `SearchName` on the child.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    make_member_rule(
        class,
        arg,
        use_regex,
        use_case,
        Member::Child,
        searchname::apply,
    )
}
