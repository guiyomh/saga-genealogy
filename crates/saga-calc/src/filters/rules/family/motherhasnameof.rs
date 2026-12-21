//! Port of gramps/gen/filters/rules/family/_motherhasnameof.py: the families whose mother has a name matching parts.

use std::sync::Arc;

use crate::filters::rules::family::membername::{Member, make_member_rule};
use crate::filters::rules::person::hasnameof;
use crate::filters::rules::{Msg, Rule, RuleClass};

/// `rules.family.MotherHasNameOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "MotherHasNameOf",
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
    name: Msg::tr("Families with mother with the <name>"),
    description: Msg::tr("Matches families whose mother has a specified (partial) name"),
    category: Msg::tr("Mother filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `MotherHasNameOf(arg, use_regex, use_case)`: `HasNameOf` on the mother.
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
        hasnameof::apply,
    )
}
