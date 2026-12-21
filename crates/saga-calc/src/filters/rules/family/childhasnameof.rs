//! Port of gramps/gen/filters/rules/family/_childhasnameof.py: the families with a child whose name matches parts.

use std::sync::Arc;

use crate::filters::rules::family::membername::{Member, make_member_rule};
use crate::filters::rules::person::hasnameof;
use crate::filters::rules::{Msg, Rule, RuleClass};

/// `rules.family.ChildHasNameOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "ChildHasNameOf",
    labels: &[
        Msg::tr("Given name:"),
        Msg::tr("Full Family name:"),
        Msg::trc("Title:", "person"),
        Msg::tr("Suffix:"),
        Msg::tr("Call Name:"),
        Msg::tr("Nick Name:"),
        Msg::tr("Prefix:"),
        Msg::tr("Single Surname:"),
        Msg::tr("Connector"),
        Msg::tr("Patronymic:"),
        Msg::tr("Family Nick Name:"),
    ],
    name: Msg::tr("Families with child with the <name>"),
    description: Msg::tr("Matches families where child has a specified (partial) name"),
    category: Msg::tr("Child filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `ChildHasNameOf(arg, use_regex, use_case)`: `HasNameOf` on the child.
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
        hasnameof::apply,
    )
}
