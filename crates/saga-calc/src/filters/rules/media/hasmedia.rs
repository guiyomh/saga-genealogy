//! Port of gramps/gen/filters/rules/media/_hasmedia.py: the media objects with a title, a type, a path and a date.

use std::sync::{Arc, Mutex};

use saga_date::date::{Comparison, Date};

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.media.HasMedia`.
pub static CLASS: RuleClass = RuleClass {
    module: "media",
    class_name: "HasMedia",
    labels: &[
        Msg::tr("Title:"),
        Msg::tr("Type:"),
        Msg::tr("Path:"),
        Msg::tr("Date:"),
    ],
    name: Msg::tr("Media objects matching parameters"),
    description: Msg::tr("Matches media objects with particular parameters"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `HasMedia`.
#[derive(Debug)]
pub struct HasMedia {
    base: RuleBase,
    /// `date`, once prepared.
    date: Mutex<Option<Date>>,
}

/// `HasMedia(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasMedia {
        base: RuleBase::new(class, arg, use_regex, use_case),
        date: Mutex::new(None),
    })
}

impl Rule for HasMedia {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    /// Gramps ignores any error of the date, a missing argument included.
    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let date = self
            .base
            .arg(3)
            .ok()
            .filter(|date| !date.is_empty())
            .map(|date| saga_date::datehandler::parse(&date));
        *self.date.lock().unwrap_or_else(|e| e.into_inner()) = date;
        Ok(())
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Media(media) = obj else {
            return Err(obj.no_attribute("desc"));
        };
        if !self.base.match_substring(0, &media.desc)?
            || !self.base.match_substring(1, &media.mime)?
            || !self.base.match_substring(2, &media.path)?
        {
            return Ok(false);
        }
        let date = self.date.lock().unwrap_or_else(|e| e.into_inner()).clone();
        Ok(date.is_none_or(|date| media.date.match_date(&date, Comparison::Overlaps)))
    }
}
