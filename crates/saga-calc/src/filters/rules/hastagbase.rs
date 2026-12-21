//! Port of gramps/gen/filters/rules/_hastagbase.py: the objects with a tag.

use std::sync::{Arc, Mutex};

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `HasTagBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasTagBase",
    labels: &[Msg::plain("Tag:")],
    name: Msg::plain("Objects with the <tag>"),
    description: Msg::plain("Matches objects with the given tag"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::hastagbase::make,
};

/// `HasTagBase`.
#[derive(Debug)]
pub struct HasTagBase {
    base: RuleBase,
    /// `tag_handle`, once prepared.
    tag_handle: Mutex<Option<Option<Handle>>>,
}

/// `HasTagBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasTagBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        tag_handle: Mutex::new(None),
    })
}

impl Rule for HasTagBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        let tag = db.get_tag_from_name(&self.base.arg(0)?)?;
        *self.tag_handle.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(tag.and_then(|t| t.handle));
        Ok(())
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let tag_handle = self
            .tag_handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(|| Error::attribute(self.base.class().class_name, "tag_handle"))?;
        Ok(match tag_handle {
            None => false,
            Some(handle) => obj.primary().tag_list().contains(&handle),
        })
    }
}
