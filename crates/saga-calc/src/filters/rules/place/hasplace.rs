//! Port of gramps/gen/filters/rules/place/_hasplace.py: the places with a title, a code and the names of their enclosing places by type.

use std::sync::Arc;

use saga_model::placetype::PlaceType;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use crate::location::{Location, get_locations};

/// `rules.place.HasPlace`.
pub static CLASS: RuleClass = RuleClass {
    module: "place",
    class_name: "HasPlace",
    labels: &[
        Msg::tr("Title:"),
        Msg::tr("Street:"),
        Msg::tr("Locality:"),
        Msg::tr("City:"),
        Msg::tr("County:"),
        Msg::tr("State:"),
        Msg::tr("Country:"),
        Msg::tr("ZIP/Postal Code:"),
        Msg::tr("Church Parish:"),
    ],
    name: Msg::tr("Places matching parameters"),
    description: Msg::tr("Matches places with particular parameters"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make: self::make,
};

/// `TYPE2FIELD`: the argument of each place type, in Gramps' order.
const TYPE2FIELD: [(i32, usize); 7] = [
    (PlaceType::STREET, 1),
    (PlaceType::LOCALITY, 2),
    (PlaceType::CITY, 3),
    (PlaceType::COUNTY, 4),
    (PlaceType::STATE, 5),
    (PlaceType::COUNTRY, 6),
    (PlaceType::PARISH, 8),
];

/// `HasPlace`.
#[derive(Debug)]
pub struct HasPlace {
    base: RuleBase,
}

/// `HasPlace(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasPlace {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

impl HasPlace {
    /// `check`: whether every place type of the route matches its argument.
    fn check(&self, location: &Location) -> Result<bool, Error> {
        let empty = vec![String::new()];
        for (place_type, field) in TYPE2FIELD {
            let name_list = location
                .iter()
                .find(|(t, _)| *t == place_type)
                .map_or(&empty, |(_, names)| names);
            if !self.match_name(field, name_list)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `match_name`: whether any of the names matches the argument.
    fn match_name(&self, field: usize, name_list: &[String]) -> Result<bool, Error> {
        for name in name_list {
            if self.base.match_substring(field, name)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl Rule for HasPlace {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Place(place) = obj else {
            return Err(obj.no_attribute("title"));
        };
        if !self.base.match_substring(0, &place.title)? {
            return Ok(false);
        }
        if !self.base.match_substring(7, &place.code)? {
            return Ok(false);
        }
        // `self.list[1:7] + [self.list[8]]`: slicing never fails, the index does.
        let list = self.base.list();
        let given = list.iter().take(7).skip(1).any(|v| !v.is_empty());
        let parish = list.get(8).ok_or_else(Error::index)?;
        if !given && parish.is_empty() {
            return Ok(true);
        }
        for location in get_locations(db, place)? {
            if self.check(&location)? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
