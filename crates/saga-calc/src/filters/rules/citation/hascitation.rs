//! Port of gramps/gen/filters/rules/citation/_hascitation.py: the citations with a Volume/Page, a date and a confidence level.

use std::sync::{Arc, Mutex};

use saga_date::date::{Comparison, Date};

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, py_int};

/// `rules.citation.HasCitation`.
pub static CLASS: RuleClass = RuleClass {
    module: "citation",
    class_name: "HasCitation",
    labels: &[
        Msg::tr("Volume/Page:"),
        Msg::tr("Date:"),
        Msg::tr("Confidence level:"),
    ],
    name: Msg::tr("Citations matching parameters"),
    description: Msg::tr("Matches citations with particular parameters"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: self::make,
};

/// `HasCitation`.
#[derive(Debug)]
pub struct HasCitation {
    base: RuleBase,
    /// `date`, once prepared.
    date: Mutex<Option<Option<Date>>>,
}

/// `HasCitation(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasCitation {
        base: RuleBase::new(class, arg, use_regex, use_case),
        date: Mutex::new(None),
    })
}

impl Rule for HasCitation {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    /// Gramps ignores any error of the date, a missing argument included.
    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let date = match self.base.arg(1) {
            Ok(text) if !text.is_empty() => Some(saga_date::datehandler::parse(&text)),
            _ => None,
        };
        *self.date.lock().unwrap_or_else(|e| e.into_inner()) = Some(date);
        Ok(())
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Citation(citation) = obj else {
            return Err(obj.no_attribute("page"));
        };
        if !self.base.match_substring(0, &citation.page)? {
            return Ok(false);
        }
        let date = self
            .date
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(|| Error::attribute(self.base.class().class_name, "date"))?;
        if let Some(date) = date {
            if !citation.date.match_date(&date, Comparison::Overlaps) {
                return Ok(false);
            }
        }
        let confidence = self.base.arg(2)?;
        Ok(confidence.is_empty() || citation.confidence >= py_int(&confidence)?)
    }
}
