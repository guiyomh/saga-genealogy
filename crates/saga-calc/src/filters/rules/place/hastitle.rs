//! Port of gramps/gen/filters/rules/place/_hastitle.py: the places whose displayed title matches.

use std::sync::Arc;

use crate::dbread::ReadDb;
use crate::display_place::displayer;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.place.HasTitle`.
pub static CLASS: RuleClass = RuleClass {
    module: "place",
    class_name: "HasTitle",
    labels: &[Msg::tr("Title:")],
    name: Msg::tr("Places matching a title"),
    description: Msg::tr("Matches places with a particular title"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: self::make,
};

/// `HasTitle`.
#[derive(Debug)]
pub struct HasTitle {
    base: RuleBase,
}

/// `HasTitle(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasTitle {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl Rule for HasTitle {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Place(place) = obj else {
            return Err(obj.no_attribute("placeref_list"));
        };
        let title = displayer().display(db, Some(place), None, -1)?;
        self.base.match_substring(0, &title)
    }
}
