//! Port of gramps/gen/filters/rules/_hastextmatchingsubstringof.py: the base of the rules on the objects with a text that contains a substring; it has no `apply_to_one`.

use crate::filters::rules::{Msg, RuleClass};

/// `HasTextMatchingSubstringOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasTextMatchingSubstringOf",
    labels: &[
        Msg::plain("Substring:"),
        Msg::plain("Case sensitive:"),
        Msg::plain("Regular-Expression matching:"),
    ],
    name: Msg::plain("Objects with records containing <substring>"),
    description: Msg::plain("Matches objects whose records contain text matching a substring"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::rule::make_base_rule,
};
