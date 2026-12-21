//! Port of gramps/gen/filters/rules/_hasnotesubstrbase.py: the objects with a note that contains a text, ignoring case. An empty text is in every note.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `HasNoteSubstrBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasNoteSubstrBase",
    labels: &[Msg::tr("Substring:")],
    name: Msg::plain("Objects having notes containing <substring>"),
    description: Msg::plain("Matches objects whose notes contain text matching a substring"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::hasnotesubstrbase::make,
};

/// `HasNoteSubstrBase`.
#[derive(Debug)]
pub struct HasNoteSubstrBase {
    base: RuleBase,
}

/// `HasNoteSubstrBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasNoteSubstrBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for HasNoteSubstrBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        for notehandle in obj.note_list()? {
            let note = db.get_note_from_handle(notehandle)?;
            let n = note.text.to_string();
            if n.to_uppercase().contains(&self.base.arg(0)?.to_uppercase()) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
