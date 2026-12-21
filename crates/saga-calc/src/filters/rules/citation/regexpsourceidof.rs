//! Port of gramps/gen/filters/rules/citation/_regexpsourceidof.py: the citations whose source has a Gramps ID matching a regular expression.

use std::sync::Arc;

use crate::filters::rules::{Msg, Rule, RuleClass, regexpidbase};

/// `rules.citation.RegExpSourceIdOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "citation",
    class_name: "RegExpSourceIdOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Citations with Source Id containing <text>"),
    description: Msg::tr(
        "Matches citations whose source has a Gramps ID that matches the regular expression",
    ),
    category: Msg::tr("Source filters"),
    allow_regex: true,
    namespace: None,
    make: self::make,
};

/// `RegExpSourceIdOf(arg, use_regex, use_case)`: `RegExpIdBase` on the citation's source.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    super::onsource::make(class, arg, use_regex, use_case, class, regexpidbase::make)
}
