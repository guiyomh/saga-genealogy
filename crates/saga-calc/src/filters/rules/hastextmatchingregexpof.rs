//! Port of gramps/gen/filters/rules/_hastextmatchingregexpof.py: a subclass of `HasTextMatchingSubstringOf` with nothing of its own.

use crate::filters::rules::{Msg, RuleClass};

/// `HasTextMatchingRegexpOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasTextMatchingRegexpOf",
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
