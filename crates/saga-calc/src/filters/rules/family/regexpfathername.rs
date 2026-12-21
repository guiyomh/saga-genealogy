//! Port of gramps/gen/filters/rules/family/_regexpfathername.py: the families whose father has a name containing a text or matching a regular expression.

use std::sync::Arc;

use crate::filters::rules::family::membername::{Member, make_member_rule};
use crate::filters::rules::person::regexpname;
use crate::filters::rules::{Msg, Rule, RuleClass};

/// `rules.family.RegExpFatherName`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "RegExpFatherName",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Families with father matching the <regex_name>"),
    description: Msg::tr(
        "Matches families whose father has a name matching a specified regular expression",
    ),
    category: Msg::tr("Father filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `RegExpFatherName(arg, use_regex, use_case)`: `RegExpName` on the father.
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
        regexpname::apply,
    )
}
