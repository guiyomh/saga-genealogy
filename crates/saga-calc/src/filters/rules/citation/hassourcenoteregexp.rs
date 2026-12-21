//! Port of gramps/gen/filters/rules/citation/_hassourcenoteregexp.py: the citations whose source has a note with a text.

use std::sync::Arc;

use crate::filters::rules::{Msg, Rule, RuleClass, hasnoteregexbase};

/// `rules.citation.HasSourceNoteRegexp`.
pub static CLASS: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasSourceNoteRegexp",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Citations having source notes containing <text>"),
    description: Msg::tr(
        "Matches citations whose source notes contain a substring or match a regular expression",
    ),
    category: Msg::tr("Source filters"),
    allow_regex: true,
    namespace: None,
    make: self::make,
};

/// `HasSourceNoteRegexp(arg, use_regex, use_case)`: `HasNoteRegexBase` on the citation's source.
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
        class,
        hasnoteregexbase::make,
    )
}
