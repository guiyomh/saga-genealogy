//! Port of gramps/gen/filters/rules/note/_matchesregexpof.py: the notes whose text contains a text or matches a regular expression.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.note.MatchesRegexpOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "note",
    class_name: "MatchesRegexpOf",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Notes containing <text>"),
    description: Msg::tr("Matches notes that contain a substring or match a regular expression"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `MatchesRegexpOf`.
#[derive(Debug)]
pub struct MatchesRegexpOf {
    base: RuleBase,
}

/// `MatchesRegexpOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesRegexpOf {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for MatchesRegexpOf {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Note(note) = obj else {
            return Err(obj.no_attribute("text"));
        };
        self.base.match_substring(0, &note.text.to_string())
    }
}
