//! Port of gramps/gen/filters/rules/family/_fatherhasnameof.py: the families whose father has a name matching parts.

use std::sync::Arc;

use crate::filters::rules::family::membername::{Member, make_member_rule};
use crate::filters::rules::person::hasnameof;
use crate::filters::rules::{Msg, Rule, RuleClass};

/// `rules.family.FatherHasNameOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "family",
    class_name: "FatherHasNameOf",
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
    name: Msg::tr("Families with father with the <name>"),
    description: Msg::tr("Matches families whose father has a specified (partial) name"),
    category: Msg::tr("Father filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `FatherHasNameOf(arg, use_regex, use_case)`: `HasNameOf` on the father.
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
        hasnameof::apply,
    )
}
