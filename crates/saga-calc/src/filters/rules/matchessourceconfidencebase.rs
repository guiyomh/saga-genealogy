//! Port of gramps/gen/filters/rules/_matchessourceconfidencebase.py: the objects with a direct citation of at least a confidence.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, py_int};

/// `MatchesSourceConfidenceBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "MatchesSourceConfidenceBase",
    labels: &[Msg::plain("Confidence level:")],
    name: Msg::plain("Object with at least one direct source >= <confidence level>"),
    description: Msg::plain(
        "Matches objects with at least one direct source with confidence level(s)",
    ),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: super::matchessourceconfidencebase::make,
};

/// `MatchesSourceConfidenceBase`.
#[derive(Debug)]
pub struct MatchesSourceConfidenceBase {
    base: RuleBase,
}

/// `MatchesSourceConfidenceBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesSourceConfidenceBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for MatchesSourceConfidenceBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let required_conf = py_int(&self.base.arg(0)?)?;
        for citation_handle in obj.citation_list()? {
            let citation = db.get_citation_from_handle(citation_handle)?;
            if required_conf <= citation.confidence {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
