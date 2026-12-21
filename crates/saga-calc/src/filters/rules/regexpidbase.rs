//! Port of gramps/gen/filters/rules/_regexpidbase.py: the objects whose Gramps ID contains a text or matches a regular expression.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `RegExpIdBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "RegExpIdBase",
    labels: &[Msg::tr("Text:")],
    name: Msg::plain("Objects with <Id>"),
    description: Msg::plain(
        "Matches objects whose Gramps ID contains a substring or matches a regular expression",
    ),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: super::regexpidbase::make,
};

/// `RegExpIdBase`.
#[derive(Debug)]
pub struct RegExpIdBase {
    base: RuleBase,
}

/// `RegExpIdBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(RegExpIdBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for RegExpIdBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let gramps_id = obj.primary().gramps_id().cloned().unwrap_or_default();
        self.base.match_substring(0, &gramps_id)
    }
}
