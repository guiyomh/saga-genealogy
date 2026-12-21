//! Port of gramps/gen/filters/rules/place/_inlatlonneighborhood.py: the places inside a rectangle around a position.
//!
//! As in Gramps, `prepare` replaces an empty latitude or longitude argument with `0.0` in the rule's arguments.

use std::sync::{Arc, Mutex};

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};
use crate::pyconv::{py_float, py_strip};
use crate::utils_place::conv_lat_lon;

/// `rules.place.InLatLonNeighborhood`.
pub static CLASS: RuleClass = RuleClass {
    module: "place",
    class_name: "InLatLonNeighborhood",
    labels: &[
        Msg::tr("Latitude:"),
        Msg::tr("Longitude:"),
        Msg::tr("Rectangle height:"),
        Msg::tr("Rectangle width:"),
    ],
    name: Msg::tr("Places in neighborhood of given position"),
    description: Msg::tr(
        "Matches places with latitude or longitude positioned in a rectangle of given height and width (in degrees), and with middlepoint the given latitude and longitude.",
    ),
    category: Msg::tr("Position filters"),
    allow_regex: false,
    namespace: None,
    make: self::make,
};

/// A half size: `None` when invalid, `-1` when the position is not given.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Half {
    Invalid,
    NotGiven,
    Value(f64),
}

/// What `prepare` computes. The bounds Gramps leaves unset are `NaN` here; they are never read then.
#[derive(Debug, Clone, Copy)]
struct Prepared {
    halfheight: Half,
    halfwidth: Half,
    lat: Option<f64>,
    lon: Option<f64>,
    south: f64,
    north: f64,
    east: f64,
    west: f64,
    east2: f64,
    west2: f64,
    doublesquares: bool,
}

/// `InLatLonNeighborhood`.
#[derive(Debug)]
pub struct InLatLonNeighborhood {
    base: RuleBase,
    prepared: Mutex<Option<Prepared>>,
}

/// `InLatLonNeighborhood(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(InLatLonNeighborhood {
        base: RuleBase::new(class, arg, use_regex, use_case),
        prepared: Mutex::new(None),
    })
}

/// `float(text) / 2.0`, `None` when `float` raises `ValueError` or the half is `<= 0.0` (a NaN is kept, as in Gramps).
fn half(text: &str) -> Half {
    match py_float(text) {
        Some(value) if value / 2.0 <= 0.0 => Half::Invalid,
        Some(value) => Half::Value(value / 2.0),
        None => Half::Invalid,
    }
}

/// `conv_lat_lon(lat, lon, "D.D8")` as two floats, `None` when it does not convert.
fn position(lat: &str, lon: &str) -> (Option<f64>, Option<f64>) {
    match conv_lat_lon(lat, lon, "D.D8") {
        Ok(result) => {
            let (lat, lon) = result.pair();
            (
                lat.and_then(|v| py_float(&v)),
                lon.and_then(|v| py_float(&v)),
            )
        }
        Err(_) => (None, None),
    }
}

impl Rule for InLatLonNeighborhood {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let mut list = self.base.list();
        let halfheight = if !self.base.arg(0)?.is_empty() {
            half(&self.base.arg(2)?)
        } else {
            list[0] = "0.0".to_owned();
            self.base.set_list(list.clone());
            Half::NotGiven
        };
        let halfwidth = if !self.base.arg(1)?.is_empty() {
            half(&self.base.arg(3)?)
        } else {
            list[1] = "0.0".to_owned();
            self.base.set_list(list.clone());
            Half::NotGiven
        };
        let (mut lat, mut lon) = position(&list[0], &list[1]);
        if lat.is_none() || lon.is_none() {
            lat = None;
            lon = None;
        }
        let mut p = Prepared {
            halfheight,
            halfwidth,
            lat,
            lon,
            south: f64::NAN,
            north: f64::NAN,
            east: f64::NAN,
            west: f64::NAN,
            east2: f64::NAN,
            west2: f64::NAN,
            doublesquares: false,
        };
        if let (Some(lat), Half::Value(halfheight)) = (lat, halfheight) {
            p.south = (lat + halfheight).min(90.0);
            p.north = (lat - halfheight).max(-90.0);
        }
        if let (Some(lon), Half::Value(halfwidth)) = (lon, halfwidth) {
            if halfwidth >= 180.0 {
                p.lon = Some(0.0);
                p.east = 180.0;
                p.west = -180.0;
            } else {
                p.east = lon + halfwidth;
                p.west = lon - halfwidth;
                if p.east > 180.0 {
                    p.doublesquares = true;
                    p.east2 = p.east - 360.0;
                    p.west2 = -180.0;
                    p.east = 180.0;
                }
                if p.west < -180.0 {
                    p.doublesquares = true;
                    p.west2 = p.west + 360.0;
                    p.east2 = 180.0;
                    p.west = -180.0;
                }
            }
        }
        *self.prepared.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
        Ok(())
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let p = self
            .prepared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .ok_or_else(|| Error::attribute(self.base.class().class_name, "halfheight"))?;
        if p.halfheight == Half::NotGiven && p.halfwidth == Half::NotGiven {
            return Ok(false);
        }
        if p.lat.is_none() || p.lon.is_none() {
            return Ok(false);
        }
        if p.halfheight == Half::Invalid || p.halfwidth == Half::Invalid {
            return Ok(false);
        }
        let Obj::Place(place) = obj else {
            return Err(obj.no_attribute("lat"));
        };
        if py_strip(&place.lat).is_empty() || py_strip(&place.long).is_empty() {
            return Ok(false);
        }
        // `if latpl and lonpl`: the texts `conv_lat_lon` returns are never empty.
        let (Some(latpl), Some(lonpl)) = position(&place.lat, &place.long) else {
            return Ok(false);
        };
        if p.halfheight != Half::NotGiven && (latpl < p.north || latpl > p.south) {
            return Ok(false);
        }
        if p.halfwidth != Half::NotGiven {
            if p.doublesquares {
                let left = lonpl < p.west || lonpl > p.east;
                let right = lonpl < p.west2 || lonpl > p.east2;
                if left && right {
                    return Ok(false);
                }
            } else if lonpl < p.west || lonpl > p.east {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
