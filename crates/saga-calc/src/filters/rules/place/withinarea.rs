//! Port of gramps/gen/filters/rules/place/_withinarea.py: the places within a distance of a place.

use std::f64::consts::PI;
use std::sync::{Arc, Mutex};

use saga_db::pyformat::int_of_digits;
use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass, py_int};
use crate::filters::{Error, FilterError, tr};
use crate::pyconv::{self, py_float};
use crate::utils_place::conv_lat_lon;

/// `rules.place.WithinArea`.
pub static CLASS: RuleClass = RuleClass {
    module: "place",
    class_name: "WithinArea",
    labels: &[Msg::tr("ID:"), Msg::tr("Value:"), Msg::tr("Units:")],
    name: Msg::tr("Places within an area"),
    description: Msg::tr("Matches places within a given distance of another place"),
    category: Msg::tr("Position filters"),
    allow_regex: false,
    namespace: None,
    make: self::make,
};

/// The attributes `prepare` sets; their defaults are Gramps' class attributes.
#[derive(Debug, Clone, Default)]
struct State {
    handle: Option<Handle>,
    radius: f64,
    latitude: Option<String>,
    longitude: Option<String>,
}

/// `WithinArea`.
#[derive(Debug)]
pub struct WithinArea {
    base: RuleBase,
    state: Mutex<State>,
}

/// `WithinArea(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(WithinArea {
        base: RuleBase::new(class, arg, use_regex, use_case),
        state: Mutex::new(State::default()),
    })
}

/// Python's `int(text)`, Unicode digits included.
fn int(text: &str) -> Result<i64, Error> {
    match pyconv::py_int(text) {
        Some(value) => Ok(value),
        None => py_int(text),
    }
}

/// `conv_lat_lon(lat, lon, "D.D8")`.
fn convert(lat: &str, lon: &str) -> (Option<String>, Option<String>) {
    conv_lat_lon(lat, lon, "D.D8").map_or((None, None), |result| result.pair())
}

/// Python's `float` of a text `conv_lat_lon` wrote.
fn float(text: &str) -> f64 {
    py_float(text).unwrap_or(f64::NAN)
}

impl Rule for WithinArea {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        let ref_place = db.get_place_from_gramps_id(&self.base.arg(0)?)?;
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.handle = None;
        state.latitude = None;
        state.longitude = None;
        let Some(ref_place) = ref_place else {
            return Ok(());
        };
        state.handle = ref_place.handle.clone();
        if ref_place.lat.is_empty() {
            return Ok(());
        }
        let (latitude, longitude) = convert(&ref_place.lat, &ref_place.long);
        state.latitude = latitude.clone();
        state.longitude = longitude.clone();
        let Some(latitude) = latitude.filter(|_| longitude.is_some()) else {
            return Err(FilterError::new(
                tr("Cannot use the filter 'within area'"),
                tr("The place you selected contains bad coordinates. Please, run the tool 'clean input data'"),
            )
            .into());
        };
        // `re.sub(r"\D", "", val)`: only the decimal digits stay.
        let val: String = self
            .base
            .arg(1)?
            .chars()
            .filter(|c| int_of_digits(c.encode_utf8(&mut [0; 4])).is_some())
            .collect();
        let value = int(&val)? as f64;
        let unit = int(&self.base.arg(2)?)?;
        let earth_perimeter = 2.0 * PI * (6371.0 * (float(&latitude) / 180.0 * PI).cos());
        let radius = match unit {
            0 => value / (earth_perimeter / 360.0),
            1 => (value / (earth_perimeter / 360.0)) / 0.62138,
            _ => value,
        };
        state.radius = radius / 2.0;
        Ok(())
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let (Some(handle), Some(latitude), Some(longitude)) =
            (&state.handle, &state.latitude, &state.longitude)
        else {
            return Ok(false);
        };
        if handle.is_empty() || latitude.is_empty() || longitude.is_empty() {
            return Ok(false);
        }
        let Obj::Place(place) = obj else {
            return Err(obj.no_attribute("lat"));
        };
        if place.lat.is_empty() || place.long.is_empty() {
            return Ok(false);
        }
        let (Some(latit), Some(longit)) = convert(&place.lat, &place.long) else {
            return Ok(false);
        };
        if latit.is_empty() || longit.is_empty() {
            return Ok(false);
        }
        Ok(
            (float(latitude) - float(&latit)).hypot(float(longitude) - float(&longit))
                <= state.radius,
        )
    }
}
