//! Port of gramps/gen/filters/rules/family/_regexpmothername.py: the families whose mother has a name containing a text or matching a regular expression.

use std::sync::Arc;

use crate::filters::rules::family::membername::{Member, make_member_rule};
use crate::filters::rules::person::regexpname;
use crate::filters::rules::{Msg, Rule, RuleClass};

/// `rules.family.RegExpMotherName`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "RegExpMotherName",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Families with mother matching the <regex_name>"),
    description: Msg::tr(
        "Matches families whose mother has a name matching a specified regular expression",
    ),
    category: Msg::tr("Mother filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `RegExpMotherName(arg, use_regex, use_case)`: `RegExpName` on the mother.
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
        regexpname::apply,
    )
}
