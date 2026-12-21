//! Port of gramps/gen/filters/rules/source/_hasrepositorycallnumberref.py: the sources with a repository reference whose call number contains a text.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.source.HasRepositoryCallNumberRef`.
pub static CLASS: RuleClass = RuleClass {
    module: "source",
    class_name: "HasRepositoryCallNumberRef",
    labels: &[Msg::tr("Text:")],
    name: Msg::tr("Sources with repository reference containing <text> in \"Call Number\""),
    description: Msg::tr(
        "Matches sources with a repository reference\ncontaining a substring in \"Call Number\"",
    ),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: self::make,
};

/// `HasRepositoryCallNumberRef`.
#[derive(Debug)]
pub struct HasRepositoryCallNumberRef {
    base: RuleBase,
}

/// `HasRepositoryCallNumberRef(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasRepositoryCallNumberRef {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for HasRepositoryCallNumberRef {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Source(source) = obj else {
            return Err(obj.no_attribute("reporef_list"));
        };
        for repo_ref in &source.reporef_list {
            if self.base.match_substring(0, &repo_ref.call_number)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
