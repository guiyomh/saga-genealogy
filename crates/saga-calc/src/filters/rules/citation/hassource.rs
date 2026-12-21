//! Port of gramps/gen/filters/rules/citation/_hassource.py: the citations whose source has a title, an author, an abbreviation and a publication.

use std::sync::Arc;

use crate::filters::rules::{Msg, Rule, RuleClass, hassourcebase};

/// `rules.citation.HasSource`.
pub static CLASS: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasSource",
    labels: &[
        Msg::tr("Title:"),
        Msg::tr("Author:"),
        Msg::tr("Abbreviation:"),
        Msg::tr("Publication:"),
    ],
    name: Msg::tr("Sources matching parameters"),
    description: Msg::tr("Matches citations with a source of a particular value"),
    category: Msg::tr("Source filters"),
    allow_regex: true,
    namespace: None,
    make: self::make,
};

/// `HasSource(arg, use_regex, use_case)`: `HasSourceBase` on the citation's source.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    super::onsource::make(class, arg, use_regex, use_case, class, hassourcebase::make)
}
