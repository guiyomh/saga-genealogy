//! Port of gramps/gen/filters/rules/_hasnoteregexbase.py: the objects with a note that contains a text or matches a regular expression.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `HasNoteRegexBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasNoteRegexBase",
    labels: &[Msg::tr("Text:")],
    name: Msg::plain("Objects having notes containing <text>"),
    description: Msg::plain(
        "Matches objects whose notes contain a substring or match a regular expression",
    ),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: super::hasnoteregexbase::make,
};

/// `HasNoteRegexBase`.
#[derive(Debug)]
pub struct HasNoteRegexBase {
    base: RuleBase,
}

/// `HasNoteRegexBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasNoteRegexBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for HasNoteRegexBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        for handle in obj.note_list()? {
            let note = db.get_note_from_handle(handle)?;
            if self.base.match_substring(0, &note.text.to_string())? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
