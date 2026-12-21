//! Port of gramps/gen/filters/rules/citation/_hassourceidof.py: the citations whose source has a Gramps ID.
//!
//! As in Gramps 6.0.8, the rule matches no citation: it is a `HasGrampsId` that never fills `selected_handles` (only the `HasIdOf` rules prepare it), so it shares the class's empty set.

use std::sync::Arc;

use crate::filters::rules::{Msg, Rule, RuleClass, hasgrampsid};

/// `rules.citation.HasSourceIdOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasSourceIdOf",
    labels: &[Msg::tr("ID:")],
    name: Msg::tr("Citation with Source <Id>"),
    description: Msg::tr("Matches a citation with a source with a specified Gramps ID"),
    category: Msg::tr("Source filters"),
    allow_regex: false,
    namespace: None,
    make: self::make,
};

/// `HasSourceIdOf(arg, use_regex, use_case)`: `HasGrampsId` on the citation's source.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    super::onsource::make(
        class,
        arg,
        use_regex,
        use_case,
        &hasgrampsid::CLASS,
        hasgrampsid::make,
    )
}
