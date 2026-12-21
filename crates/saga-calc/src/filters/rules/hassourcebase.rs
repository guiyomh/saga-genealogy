//! Port of gramps/gen/filters/rules/_hassourcebase.py: the sources of a title, an author, an abbreviation and a publication.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `HasSourceBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasSourceBase",
    labels: &[
        Msg::plain("Title:"),
        Msg::plain("Author:"),
        Msg::plain("Abbreviation:"),
        Msg::plain("Publication:"),
    ],
    name: Msg::plain("Sources matching parameters"),
    description: Msg::plain("Matches sources with particular parameters"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: true,
    namespace: None,
    make: super::hassourcebase::make,
};

/// `HasSourceBase`.
#[derive(Debug)]
pub struct HasSourceBase {
    base: RuleBase,
}

/// `HasSourceBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasSourceBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for HasSourceBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Source(source) = obj else {
            return Err(obj.no_attribute("title"));
        };
        Ok(self.base.match_substring(0, &source.title)?
            && self.base.match_substring(1, &source.author)?
            && self.base.match_substring(2, &source.abbrev)?
            && self.base.match_substring(3, &source.pubinfo)?)
    }
}
