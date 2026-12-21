//! Port of gramps/gen/filters/rules/_hascitationbase.py: the objects with a citation of a page, a date and a confidence.

use std::sync::{Arc, Mutex};

use saga_date::date::{Comparison, Date};
use saga_model::citation::Citation;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, py_int};

/// `HasCitationBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasCitationBase",
    labels: &[
        Msg::tr("Volume/Page:"),
        Msg::tr("Date:"),
        Msg::tr("Confidence:"),
    ],
    name: Msg::tr("Citations matching parameters"),
    description: Msg::tr("Matches citations with particular parameters"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: true,
    namespace: None,
    make: super::hascitationbase::make,
};

/// `HasCitationBase`.
#[derive(Debug)]
pub struct HasCitationBase {
    base: RuleBase,
    /// `date`.
    date: Mutex<Option<Date>>,
}

/// `HasCitationBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasCitationBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        date: Mutex::new(None),
    })
}

impl HasCitationBase {
    /// `_apply`.
    fn apply_citation(&self, citation: &Citation) -> Result<bool, Error> {
        if !self.base.match_substring(0, &citation.page)? {
            return Ok(false);
        }
        if let Some(date) = &*self.date.lock().unwrap_or_else(|e| e.into_inner()) {
            if !citation.date.match_date(date, Comparison::Overlaps) {
                return Ok(false);
            }
        }
        let confidence = self.base.arg(2)?;
        Ok(confidence.is_empty() || citation.confidence >= py_int(&confidence)?)
    }
}

impl Rule for HasCitationBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    /// Gramps ignores any error of the date, a missing argument included.
    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let date = match self.base.arg(1) {
            Ok(text) if !text.is_empty() => Some(saga_date::datehandler::parse(&text)),
            _ => None,
        };
        *self.date.lock().unwrap_or_else(|e| e.into_inner()) = date;
        Ok(())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        for citation_handle in obj.citation_list()? {
            let citation = db.get_citation_from_handle(citation_handle)?;
            if self.apply_citation(&citation)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
