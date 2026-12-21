//! Port of gramps/gen/filters/rules/source/_hasrepository.py: the sources with a number of repository references.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{CountState, Msg, Rule, RuleBase, RuleClass};

/// `rules.source.HasRepository`.
pub static CLASS: RuleClass = RuleClass {
    module: "source",
    class_name: "HasRepository",
    labels: &[Msg::tr("Number of instances:"), Msg::tr("Number must be:")],
    name: Msg::tr("Sources with <count> Repository references"),
    description: Msg::tr("Matches sources with a certain number of repository references"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: self::make,
};

/// `HasRepository`.
#[derive(Debug)]
pub struct HasRepository {
    base: RuleBase,
    count: CountState,
}

/// `HasRepository(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasRepository {
        base: RuleBase::new(class, arg, use_regex, use_case),
        count: CountState::default(),
    })
}

impl Rule for HasRepository {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let count_type = self.base.arg(1)?;
        self.count.prepare(&count_type, &self.base.arg(0)?)
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Source(source) = obj else {
            return Err(obj.no_attribute("reporef_list"));
        };
        self.count.matches(&self.base, source.reporef_list.len())
    }
}
