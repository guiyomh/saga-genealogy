//! Port of gramps/gen/filters/rules/family/_regexpchildname.py: the families with a child whose name contains a text or matches a regular expression.

use std::sync::Arc;

use crate::filters::rules::family::membername::{Member, make_member_rule};
use crate::filters::rules::person::regexpname;
use crate::filters::rules::{Msg, Rule, RuleClass};

/// `rules.family.RegExpChildName`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "RegExpChildName",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Families with child matching the <regex_name>"),
    description: Msg::tr(
        "Matches families where some child has a name that matches a specified regular expression",
    ),
    category: Msg::tr("Child filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `RegExpChildName(arg, use_regex, use_case)`: `RegExpName` on the child.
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
        regexpname::apply,
    )
}
