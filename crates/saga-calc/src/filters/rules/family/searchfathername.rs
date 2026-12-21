//! Port of gramps/gen/filters/rules/family/_searchfathername.py: the families whose father has a name containing a text, ignoring case.

use std::sync::Arc;

use crate::filters::rules::family::membername::{Member, make_member_rule};
use crate::filters::rules::person::searchname;
use crate::filters::rules::{Msg, Rule, RuleClass};

/// `rules.family.SearchFatherName`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "SearchFatherName",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("Families with father matching the <name>"),
    description: Msg::tr("Matches families whose father has a specified (partial) name"),
    category: Msg::tr("Father filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `SearchFatherName(arg, use_regex, use_case)`: `SearchName` on the father.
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
        Member::Father,
        searchname::apply,
    )
}
