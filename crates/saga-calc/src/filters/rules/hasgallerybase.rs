//! Port of gramps/gen/filters/rules/_hasgallerybase.py: the objects with a number of media references.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{CountState, Msg, Rule, RuleBase, RuleClass};

/// `HasGalleryBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasGalleryBase",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::plain("Object with <count> Media references"),
    description: Msg::plain("Matches objects with certain number of items in the gallery"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::hasgallerybase::make,
};

/// `HasGalleryBase`.
#[derive(Debug)]
pub struct HasGalleryBase {
    base: RuleBase,
    count: CountState,
}

/// `HasGalleryBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasGalleryBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        count: CountState::default(),
    })
}

impl Rule for HasGalleryBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        self.count.prepare(&self.base.arg(1)?, &self.base.arg(0)?)
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let count = obj.media_count()?;
        self.count.matches(&self.base, count)
    }
}
