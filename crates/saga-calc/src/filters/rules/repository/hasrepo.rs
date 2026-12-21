//! Port of gramps/gen/filters/rules/repository/_hasrepo.py: the repositories with a name, a type, an address and a URL.

use std::sync::{Arc, Mutex};

use saga_model::baseobj::BaseObject;
use saga_model::grampstype::GrampsType;
use saga_model::repotype::RepositoryType;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.repository.HasRepo`.
pub static CLASS: RuleClass = RuleClass {
    module: "repository",
    class_name: "HasRepo",
    labels: &[
        Msg::trc("Name:", "repo"),
        Msg::tr("Type:"),
        Msg::tr("Address:"),
        Msg::tr("URL:"),
    ],
    name: Msg::tr("Repositories matching parameters"),
    description: Msg::tr("Matches Repositories with particular parameters"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: self::make,
};

/// `HasRepo`.
#[derive(Debug)]
pub struct HasRepo {
    base: RuleBase,
    /// `rtype`: set by `prepare` when a type is given, and kept, as in Gramps, until the next one.
    rtype: Mutex<Option<RepositoryType>>,
}

/// `HasRepo(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasRepo {
        base: RuleBase::new(class, arg, use_regex, use_case),
        rtype: Mutex::new(None),
    })
}

impl Rule for HasRepo {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let rtype = self.base.arg(1)?;
        if !rtype.is_empty() {
            *self.rtype.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(RepositoryType::from_xml_str(&rtype));
        }
        Ok(())
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Repository(repo) = obj else {
            return Err(obj.no_attribute("name"));
        };
        if !self.base.match_substring(0, &repo.name)? {
            return Ok(false);
        }
        let rtype = self.rtype.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(rtype) = rtype {
            if rtype.is_custom() && self.base.use_regex {
                // `self.regex[1].search(str(obj.type))`.
                let regex = self
                    .base
                    .regex(1)
                    .ok_or_else(|| Error::attribute("NoneType", "search"))?;
                if !regex.is_match(&repo.r#type.to_string()) {
                    return Ok(false);
                }
            } else if !repo.r#type.eq_type(&rtype) {
                return Ok(false);
            }
        }
        if !self.base.arg(2)?.is_empty() {
            let mut addr_match = false;
            for addr in &repo.address_list {
                if self
                    .base
                    .match_substring(2, &addr.get_text_data_list().join(", "))?
                {
                    addr_match = true;
                    break;
                }
            }
            if !addr_match {
                return Ok(false);
            }
        }
        if !self.base.arg(3)?.is_empty() {
            let mut url_match = false;
            for url in &repo.urls {
                if self
                    .base
                    .match_substring(3, &url.get_text_data_list().join(", "))?
                {
                    url_match = true;
                    break;
                }
            }
            if !url_match {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
