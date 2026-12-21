//! Port of gramps/gen/filters/rules/note/_matchessubstringof.py: the notes whose text contains a text, ignoring case.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.note.MatchesSubstringOf`.
pub static CLASS: RuleClass = RuleClass {
    module: "note",
    class_name: "MatchesSubstringOf",
    labels: &[Msg::tr("Substring:")],
    name: Msg::tr("Notes containing <substring>"),
    description: Msg::tr("Matches notes that contain text which matches a substring"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make,
};

/// `MatchesSubstringOf`.
#[derive(Debug)]
pub struct MatchesSubstringOf {
    base: RuleBase,
}

/// `MatchesSubstringOf(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesSubstringOf {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for MatchesSubstringOf {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Note(note) = obj else {
            return Err(obj.no_attribute("text"));
        };
        Ok(note
            .text
            .to_string()
            .to_uppercase()
            .contains(&self.base.arg(0)?.to_uppercase()))
    }
}
