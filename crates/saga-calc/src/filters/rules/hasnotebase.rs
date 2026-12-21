//! Port of gramps/gen/filters/rules/_hasnotebase.py: the objects with a number of notes.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{CountState, Msg, Rule, RuleBase, RuleClass};

/// `HasNoteBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasNoteBase",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::plain("Object with notes"),
    description: Msg::plain("Matches objects that have a certain number of notes"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::hasnotebase::make,
};

/// `HasNoteBase`.
#[derive(Debug)]
pub struct HasNoteBase {
    base: RuleBase,
    count: CountState,
}

/// `HasNoteBase(arg, use_regex, use_case)`, and the classes built on it.
/// Without arguments, the rule counts more than 0 notes.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    let arg = if arg.is_empty() {
        vec!["0".to_owned(), "greater than".to_owned()]
    } else {
        arg
    };
    Arc::new(HasNoteBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        count: CountState::default(),
    })
}

impl Rule for HasNoteBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        self.count.prepare(&self.base.arg(1)?, &self.base.arg(0)?)
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let count = obj.note_list()?.len();
        self.count.matches(&self.base, count)
    }
}
