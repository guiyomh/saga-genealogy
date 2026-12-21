//! Port of gramps/gen/filters/rules/family/_searchmothername.py: the families whose mother has a name containing a text, ignoring case.

use std::sync::Arc;

use crate::filters::rules::family::membername::{Member, make_member_rule};
use crate::filters::rules::person::searchname;
use crate::filters::rules::{Msg, Rule, RuleClass};

/// `rules.family.SearchMotherName`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "SearchMotherName",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("Families with mother matching the <name>"),
    description: Msg::tr("Matches families whose mother has a specified (partial) name"),
    category: Msg::tr("Mother filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `SearchMotherName(arg, use_regex, use_case)`: `SearchName` on the mother.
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
        Member::Mother,
        searchname::apply,
    )
}
