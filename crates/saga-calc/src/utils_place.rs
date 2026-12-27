//! Port of gramps/gen/utils/place.py
//!
//! `conv_lat_lon`: read a latitude and a longitude in any of the notations Gramps accepts, and write them in a chosen format; with the RT90 conversion of the Swedish grid.

use std::f64::consts::PI;

use crate::pyconv::{py_float, py_int, py_lstrip, py_strip};

/// `translate_en_loc`: the localised letters of the four directions, or the English ones when they conflict.
fn translate_en_loc() -> [String; 4] {
    let letter = |msgid: &str, key: &str| {
        saga_i18n::glocale()
            .gettext(msgid, "")
            .replace(&format!("%({key})s"), "1")
            .replace('1', " ")
            .trim()
            .to_owned()
    };
    let north = letter("%(north_latitude)s N", "north_latitude");
    let south = letter("%(south_latitude)s S", "south_latitude");
    let east = letter("%(east_longitude)s E", "east_longitude");
    let west = letter("%(west_longitude)s W", "west_longitude");
    if south == "N" || north == "S" || west == "E" || east == "W" {
        return ["N".into(), "S".into(), "E".into(), "W".into()];
    }
    [north, south, east, west]
}

/// The result of [`conv_lat_lon`]: a pair for the pair formats, a single text for the ISO formats.
#[derive(Debug, Clone, PartialEq)]
pub enum LatLon {
    /// `(latitude, longitude)`, or `(None, None)` when the input does not convert.
    Pair(Option<String>, Option<String>),
    /// An ISO 6709 text, or `None` when the input does not convert.
    Iso(Option<String>),
}

impl LatLon {
    /// The pair, for the pair formats.
    pub fn pair(self) -> (Option<String>, Option<String>) {
        match self {
            LatLon::Pair(a, b) => (a, b),
            LatLon::Iso(s) => (s, None),
        }
    }
}

/// `__convert_structure_to_float`.
fn convert_structure_to_float(sign: &str, degs: i64, mins: i64, secs: f64) -> f64 {
    let mut v = degs as f64;
    v += mins as f64 / 60.0;
    v += secs / 3600.0;
    if sign == "-" { -v } else { v }
}

/// `__convert_using_float_repr`.
fn convert_using_float_repr(value: &str) -> Option<f64> {
    py_float(value)
}

/// `__convert_using_colon_repr`.
fn convert_using_colon_repr(value: &str) -> Option<f64> {
    if !value.contains(':') {
        return None;
    }
    let mut l: Vec<String> = value.split(':').map(str::to_owned).collect();
    if l.len() < 2 || l.len() > 3 {
        return None;
    }
    l[0] = py_strip(&l[0]).to_owned();
    if l[0].is_empty() {
        return None;
    }
    let sign;
    if l[0].starts_with(['+', '-']) {
        sign = l[0][..1].to_owned();
        l[0] = py_strip(&l[0][1..]).to_owned();
        // `l[0][0]` on an empty text raises IndexError, which nothing catches: `"+:1"` fails here.
        if l[0].starts_with(['+', '-']) || l[0].is_empty() {
            return None;
        }
    } else {
        sign = "+".to_owned();
    }
    let degs = py_int(&l[0]).filter(|d| *d >= 0)?;
    let mins = py_int(&l[1]).filter(|m| (0..60).contains(m))?;
    let mut secs = 0.0;
    if l.len() == 3 {
        secs = py_float(&l[2]).filter(|s| (0.0..60.0).contains(s))?;
    }
    Some(convert_structure_to_float(&sign, degs, mins, secs))
}

/// `__convert_using_classic_repr`.
fn convert_using_classic_repr(value: &str, typedeg: &str) -> Option<f64> {
    if value.contains('_') {
        return None;
    }
    let value = value
        .replace(['°', 'º', '#'], "_")
        .replace("''", "\"")
        .replace('\u{2033}', "\"")
        .replace('\u{2032}', "'")
        .replace(' ', "")
        .replace("\\t", "");
    if !value.contains('_') {
        return None;
    }
    let l: Vec<&str> = value.split('_').collect();
    if l.len() != 2 {
        return None;
    }
    let degs = py_int(l[0]).filter(|d| *d >= 0)?;
    let mut l2: Vec<String> = l[1].split('\'').map(str::to_owned).collect();
    let mut l3 = l2.clone();
    let mut mins = 0;
    // `l2[0].find(".") > 0`: a dot after the first character.
    if l2[0].find('.').is_some_and(|p| p > 0) {
        let l4: Vec<String> = l2[0].split('.').map(str::to_owned).collect();
        l2[0] = l4[0].clone();
        let lsecs = py_float(&format!("0.{}", l4[1]))? * 60.0;
        // `l2[1] = ...` raises IndexError, caught by the bare `except`, when there is no `'`.
        if l2.len() < 2 {
            return None;
        }
        l2[1] = format!("{}\"{}", py_repr_float(lsecs), l2[1]);
    }
    if l2.len() > 2 {
        return None;
    }
    if l2.len() == 2 {
        l3 = vec![l2[1].clone()];
        mins = py_int(&l2[0]).filter(|m| (0..60).contains(m))?;
    }
    let l3: Vec<&str> = l3[0].split('"').collect();
    let mut last = l3[0];
    let mut secs = 0.0;
    if l3.len() > 2 {
        return None;
    }
    if l3.len() == 2 {
        last = l3[1];
        secs = py_float(l3[0]).filter(|s| (0.0..60.0).contains(s))?;
    }
    let sign = match (typedeg, last) {
        ("lat", "N") | ("lon", "E") => "+",
        ("lat", "S") | ("lon", "W") => "-",
        _ => return None,
    };
    Some(convert_structure_to_float(sign, degs, mins, secs))
}

/// Python's `str(float)`: the shortest text that reads back as the same float.
pub fn py_repr_float(value: f64) -> String {
    if value.is_nan() {
        return "nan".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "inf" } else { "-inf" }.into();
    }
    let shortest = format!("{value:e}");
    let (mantissa, exp) = shortest.split_once('e').unwrap_or((&shortest, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let sign = if negative { "-" } else { "" };
    if (-4..16).contains(&exp) {
        let n = digits.len() as i32;
        if exp >= n - 1 {
            format!("{sign}{digits}{}.0", "0".repeat((exp - (n - 1)) as usize))
        } else if exp >= 0 {
            let point = (exp + 1) as usize;
            format!("{sign}{}.{}", &digits[..point], &digits[point..])
        } else {
            format!("{sign}0.{}{digits}", "0".repeat((-exp - 1) as usize))
        }
    } else {
        let frac = if digits.len() > 1 {
            format!("{}.{}", &digits[..1], &digits[1..])
        } else {
            digits.clone()
        };
        format!(
            "{sign}{frac}e{}{:02}",
            if exp < 0 { "-" } else { "+" },
            exp.abs()
        )
    }
}

/// `__convert_using_modgedcom_repr`.
fn convert_using_modgedcom_repr(val: &str, typedeg: &str) -> Option<f64> {
    let (pos_letter, neg_letter) = if typedeg == "lat" {
        ('N', 'S')
    } else {
        ('E', 'W')
    };
    let value = if let Some(pos) = val.find(pos_letter) {
        val[..pos].to_owned()
    } else {
        let pos = val.find(neg_letter)?;
        format!("-{}", &val[..pos])
    };
    py_float(&value)
}

/// `__convert_float_val`.
fn convert_float_val(val: &str, typedeg: &str) -> Option<f64> {
    convert_using_float_repr(val)
        .or_else(|| convert_using_colon_repr(val))
        .or_else(|| convert_using_classic_repr(val, typedeg))
        .or_else(|| convert_using_modgedcom_repr(val, typedeg))
}

/// Python's `"%d°%02d'%05.2f\""`.
fn deg_text(deg: i64, min: i64, sec: f64) -> String {
    format!("{deg}°{min:02}'{sec:05.2}\"")
}

/// Python's `"%d:%02d:%05.2f"`.
fn colon_text(deg: i64, min: i64, sec: f64) -> String {
    format!("{deg}:{min:02}:{sec:05.2}")
}

/// The character at `index` from the end (`-1` the last), as Python indexes a text.
fn char_from_end(text: &str, back: usize) -> Option<char> {
    text.chars().rev().nth(back - 1)
}

/// A format name that [`conv_lat_lon`] does not know; the field is the name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownFormat(pub String);

impl std::fmt::Display for UnknownFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "conv_lat_lon: unknown format: {}", self.0)
    }
}

impl std::error::Error for UnknownFormat {}

/// `conv_lat_lon`. An unknown format is the `ValueError` Gramps raises: `Err`.
pub fn conv_lat_lon(
    latitude: &str,
    longitude: &str,
    format: &str,
) -> Result<LatLon, UnknownFormat> {
    let loc = translate_en_loc();
    let [loc_n, loc_s, loc_e, loc_w] = &loc;
    let mut latitude = latitude.to_owned();
    let mut longitude = longitude.to_owned();
    if !latitude.contains('N') && !latitude.contains('S') {
        latitude = latitude
            .replace(loc_n.as_str(), "N")
            .replace(loc_s.as_str(), "S");
    }
    if !longitude.contains('E') && !longitude.contains('W') {
        longitude = longitude
            .replace(loc_w.as_str(), "W")
            .replace(loc_e.as_str(), "E");
    }
    let mut latitude = py_lstrip(&latitude).to_owned();
    let mut longitude = py_lstrip(&longitude).to_owned();
    let rotate = |text: &mut String| {
        let mut chars = text.chars();
        if text.chars().count() > 1
            && let Some(first) = chars.next()
            && first.is_alphabetic()
        {
            *text = format!("{}{first}", chars.as_str());
        }
    };
    rotate(&mut latitude);
    rotate(&mut longitude);

    let iso = matches!(format, "ISO-D" | "ISO-DM" | "ISO-DMS");
    let fail = || {
        if iso {
            LatLon::Iso(None)
        } else {
            LatLon::Pair(None, None)
        }
    };
    let (Some(lat_float), Some(lon_float)) = (
        convert_float_val(&latitude, "lat"),
        convert_float_val(&longitude, "lon"),
    ) else {
        return Ok(fail());
    };
    if lat_float > 90.0 || lat_float < -90.0 || lon_float >= 180.0 || lon_float < -180.0 {
        return Ok(fail());
    }
    // NaN passes the range test in Python too; it then formats as "nan".

    if format == "D.D4" {
        let mut str_lon = format!("{lon_float:.4}");
        if str_lon == "180.0000" {
            str_lon = "-180.0000".into();
        }
        return Ok(LatLon::Pair(Some(format!("{lat_float:.4}")), Some(str_lon)));
    }
    if format == "D.D8" || format == "RT90" {
        let mut str_lon = format!("{lon_float:.8}");
        if str_lon == "180.00000000" {
            str_lon = "-180.00000000".into();
        }
        if format == "RT90" {
            let (x, y) = conv_wgs84_swed_rt90(lat_float, lon_float);
            return Ok(LatLon::Pair(
                Some(format!("{}", x as i64)),
                Some(format!("{}", y as i64)),
            ));
        }
        return Ok(LatLon::Pair(Some(format!("{lat_float:.8}")), Some(str_lon)));
    }
    if format == "GEDCOM" {
        let mut str_lon = if lon_float >= 0.0 {
            let s = format!("{lon_float:.6}");
            if s == "180.000000" {
                "W180.000000".to_owned()
            } else {
                format!("E{s}")
            }
        } else {
            format!("W{:.6}", -lon_float)
        };
        str_lon = trim_fraction(&str_lon);
        let str_lat = if lat_float >= 0.0 {
            format!("N{lat_float:.6}")
        } else {
            format!("S{:.6}", -lat_float)
        };
        return Ok(LatLon::Pair(Some(trim_fraction(&str_lat)), Some(str_lon)));
    }

    let mut deg_lat = lat_float as i64;
    let mut deg_lon = lon_float as i64;
    let mut min_lat = (60.0 * (lat_float - deg_lat as f64)) as i64;
    let mut min_lon = (60.0 * (lon_float - deg_lon as f64)) as i64;
    let mut sec_lat = 3600.0 * (lat_float - deg_lat as f64 - min_lat as f64 / 60.0);
    let mut sec_lon = 3600.0 * (lon_float - deg_lon as f64 - min_lon as f64 / 60.0);
    deg_lat = deg_lat.abs();
    min_lat = min_lat.abs();
    if sec_lat < 0.0 {
        sec_lat = -sec_lat;
    }
    deg_lon = deg_lon.abs();
    min_lon = min_lon.abs();
    if sec_lon < 0.0 {
        sec_lon = -sec_lon;
    }
    let (sign_lat, dir_lat) = if lat_float >= 0.0 {
        ("+", loc_n.clone())
    } else {
        ("-", loc_s.clone())
    };
    let (sign_lon, dir_lon) = if lon_float >= 0.0 {
        ("+", loc_e.clone())
    } else {
        ("-", loc_w.clone())
    };

    if format == "DEG" {
        let mut str_lat = deg_text(deg_lat, min_lat, sec_lat) + &dir_lat;
        let mut str_lon = deg_text(deg_lon, min_lon, sec_lon) + &dir_lon;
        if char_from_end(&str_lat, 6 + dir_lat.chars().count()) == Some('6') {
            str_lat = if min_lat == 59 {
                deg_text(deg_lat + 1, 0, 0.0) + &dir_lat
            } else {
                deg_text(deg_lat, min_lat + 1, 0.0) + &dir_lat
            };
        }
        if char_from_end(&str_lon, 6 + dir_lon.chars().count()) == Some('6') {
            str_lon = if min_lon == 59 {
                if deg_lon == 179 && sign_lon == "+" {
                    deg_text(180, 0, 0.0) + loc_w
                } else {
                    deg_text(deg_lon + 1, 0, 0.0) + &dir_lon
                }
            } else {
                deg_text(deg_lon, min_lon + 1, 0.0) + &dir_lon
            };
        }
        return Ok(LatLon::Pair(Some(str_lat), Some(str_lon)));
    }

    if format == "DEG-:" {
        let sign_lat = if sign_lat == "+" { "" } else { sign_lat };
        let sign_lon_h = if sign_lon == "+" { "" } else { sign_lon };
        let mut str_lat = format!("{sign_lat}{}", colon_text(deg_lat, min_lat, sec_lat));
        let mut str_lon = format!("{sign_lon_h}{}", colon_text(deg_lon, min_lon, sec_lon));
        if char_from_end(&str_lat, 5) == Some('6') {
            str_lat = if min_lat == 59 {
                format!("{sign_lat}{}", colon_text(deg_lat + 1, 0, 0.0))
            } else {
                format!("{sign_lat}{}", colon_text(deg_lat, min_lat + 1, 0.0))
            };
        }
        if char_from_end(&str_lon, 5) == Some('6') {
            str_lon = if min_lon == 59 {
                if deg_lon == 179 && sign_lon == "+" {
                    format!("-{}", colon_text(180, 0, 0.0))
                } else {
                    format!("{sign_lon_h}{}", colon_text(deg_lon + 1, 0, 0.0))
                }
            } else {
                format!("{sign_lon_h}{}", colon_text(deg_lon, min_lon + 1, 0.0))
            };
        }
        return Ok(LatLon::Pair(Some(str_lat), Some(str_lon)));
    }

    if format == "ISO-D" {
        let mut str_lon = format!("{lon_float:+09.4}");
        if str_lon == "+180.0000" {
            str_lon = "-180.0000".into();
        }
        return Ok(LatLon::Iso(Some(format!("{lat_float:+08.4}{str_lon}"))));
    }

    if format == "ISO-DM" {
        let min_fl_lat = min_lat as f64 + sec_lat / 60.0;
        let min_fl_lon = min_lon as f64 + sec_lon / 60.0;
        let mut str_lat = format!("{sign_lat}{deg_lat:02}{min_fl_lat:06.3}");
        let mut str_lon = format!("{sign_lon}{deg_lon:03}{min_fl_lon:06.3}");
        if str_lat.get(3..) == Some("60.000") {
            str_lat = format!("{sign_lat}{:02}{:06.3}", deg_lat + 1, 0.0);
        }
        if str_lon.get(4..) == Some("60.000") {
            str_lon = if deg_lon == 179 && sign_lon == "+" {
                format!("-{:03}{:06.3}", 180, 0.0)
            } else {
                format!("{sign_lon}{:03}{:06.3}", deg_lon + 1, 0.0)
            };
        }
        return Ok(LatLon::Iso(Some(str_lat + &str_lon)));
    }

    if format == "ISO-DMS" {
        let mut str_lat = format!("{sign_lat}{deg_lat:02}{min_lat:02}{sec_lat:06.3}");
        let mut str_lon = format!("{sign_lon}{deg_lon:03}{min_lon:02}{sec_lon:06.3}");
        if str_lat.get(5..) == Some("60.000") {
            str_lat = if min_lat == 59 {
                format!("{sign_lat}{:02}{:02}{:06.3}", deg_lat + 1, 0, 0.0)
            } else {
                format!("{sign_lat}{deg_lat:02}{:02}{:06.3}", min_lat + 1, 0.0)
            };
        }
        if str_lon.get(6..) == Some("60.000") {
            str_lon = if min_lon == 59 {
                if deg_lon == 179 && sign_lon == "+" {
                    format!("-{:03}{:02}{:06.3}", 180, 0, 0.0)
                } else {
                    format!("{sign_lon}{:03}{:02}{:06.3}", deg_lon + 1, 0, 0.0)
                }
            } else {
                format!("{sign_lon}{deg_lon:03}{:02}{:06.3}", min_lon + 1, 0.0)
            };
        }
        return Ok(LatLon::Iso(Some(str_lat + &str_lon)));
    }

    Err(UnknownFormat(format.to_owned()))
}

/// `s[:-5] + s[-5:].rstrip("0")` on an ASCII text.
fn trim_fraction(text: &str) -> String {
    let cut = text.len().saturating_sub(5);
    format!("{}{}", &text[..cut], text[cut..].trim_end_matches('0'))
}

/// `atanh`.
pub fn atanh(x: f64) -> f64 {
    1.0 / 2.0 * ((1.0 + x) / (1.0 - x)).ln()
}

fn radians(deg: f64) -> f64 {
    deg * PI / 180.0
}

/// `__conv_WGS84_SWED_RT90`.
fn conv_wgs84_swed_rt90(lat: f64, lon: f64) -> (f64, f64) {
    let f: f64 = 1.0 / 298.257222101;
    let e2 = f * (2.0 - f);
    let n = f / (2.0 - f);
    let l0 = radians(15.8062845294);
    let k0 = 1.00000561024;
    let a = 6378137.0;
    let at = a / (1.0 + n) * (1.0 + 1.0 / 4.0 * n.powf(2.0) + 1.0 / 64.0 * n.powf(4.0));
    let fn_ = -667.711;
    let fe = 1500064.274;
    let lat_rad = radians(lat);
    let lon_rad = radians(lon);
    let a_ = e2;
    let b = 1.0 / 6.0 * (5.0 * e2.powf(2.0) - e2.powf(3.0));
    let c = 1.0 / 120.0 * (104.0 * e2.powf(3.0) - 45.0 * e2.powf(4.0));
    let d = 1.0 / 1260.0 * (1237.0 * e2.powf(4.0));
    let dl = lon_rad - l0;
    let e = a_
        + b * lat_rad.sin().powf(2.0)
        + c * lat_rad.sin().powf(4.0)
        + d * lat_rad.sin().powf(6.0);
    let psi = lat_rad - lat_rad.sin() * lat_rad.cos() * e;
    let xi = psi.tan().atan2(dl.cos());
    let eta = atanh(psi.cos() * dl.sin());
    let b1 = 1.0 / 2.0 * n - 2.0 / 3.0 * n.powf(2.0)
        + 5.0 / 16.0 * n.powf(3.0)
        + 41.0 / 180.0 * n.powf(4.0);
    let b2 = 13.0 / 48.0 * n.powf(2.0) - 3.0 / 5.0 * n.powf(3.0) + 557.0 / 1440.0 * n.powf(4.0);
    let b3 = 61.0 / 240.0 * n.powf(3.0) - 103.0 / 140.0 * n.powf(4.0);
    let b4 = 49561.0 / 161280.0 * n.powf(4.0);
    let x = xi
        + b1 * (2.0 * xi).sin() * (2.0 * eta).cosh()
        + b2 * (4.0 * xi).sin() * (4.0 * eta).cosh()
        + b3 * (6.0 * xi).sin() * (6.0 * eta).cosh()
        + b4 * (8.0 * xi).sin() * (8.0 * eta).cosh();
    let y = eta
        + b1 * (2.0 * xi).cos() * (2.0 * eta).sinh()
        + b2 * (4.0 * xi).cos() * (4.0 * eta).sinh()
        + b3 * (6.0 * xi).cos() * (6.0 * eta).sinh()
        + b4 * (8.0 * xi).cos() * (8.0 * eta).sinh();
    (x * k0 * at + fn_, y * k0 * at + fe)
}

/// `__conv_SWED_RT90_WGS84`.
pub fn conv_swed_rt90_wgs84(x: f64, y: f64) -> (f64, f64) {
    let f: f64 = 1.0 / 298.257222101;
    let e2 = f * (2.0 - f);
    let n = f / (2.0 - f);
    let l0 = radians(15.8062845294);
    let k0 = 1.00000561024;
    let a = 6378137.0;
    let at = a / (1.0 + n) * (1.0 + 1.0 / 4.0 * n.powf(2.0) + 1.0 / 64.0 * n.powf(4.0));
    let fn_ = -667.711;
    let fe = 1500064.274;
    let xi = (x - fn_) / (k0 * at);
    let eta = (y - fe) / (k0 * at);
    let d1 = 1.0 / 2.0 * n - 2.0 / 3.0 * n.powf(2.0) + 37.0 / 96.0 * n.powf(3.0)
        - 1.0 / 360.0 * n.powf(4.0);
    let d2 = 1.0 / 48.0 * n.powf(2.0) + 1.0 / 15.0 * n.powf(3.0) - 437.0 / 1440.0 * n.powf(4.0);
    let d3 = 17.0 / 480.0 * n.powf(3.0) - 37.0 / 840.0 * n.powf(4.0);
    let d4 = 4397.0 / 161280.0 * n.powf(4.0);
    let xip = xi
        - d1 * (2.0 * xi).sin() * (2.0 * eta).cosh()
        - d2 * (4.0 * xi).sin() * (4.0 * eta).cosh()
        - d3 * (6.0 * xi).sin() * (6.0 * eta).cosh()
        - d4 * (8.0 * xi).sin() * (8.0 * eta).cosh();
    let etap = eta
        - d1 * (2.0 * xi).cos() * (2.0 * eta).sinh()
        - d2 * (4.0 * xi).cos() * (4.0 * eta).sinh()
        - d3 * (6.0 * xi).cos() * (6.0 * eta).sinh()
        - d4 * (8.0 * xi).cos() * (8.0 * eta).sinh();
    let psi = (xip.sin() / etap.cosh()).asin();
    let dl = etap.sinh().atan2(xip.cos());
    let lon = l0 + dl;
    let a_ = e2 + e2.powf(2.0) + e2.powf(3.0) + e2.powf(4.0);
    let b = -1.0 / 6.0 * (7.0 * e2.powf(2.0) + 17.0 * e2.powf(3.0) + 30.0 * e2.powf(4.0));
    let c = 1.0 / 120.0 * (224.0 * e2.powf(3.0) + 889.0 * e2.powf(4.0));
    let d = 1.0 / 1260.0 * (4279.0 * e2.powf(4.0));
    let e = a_ + b * psi.sin().powf(2.0) + c * psi.sin().powf(4.0) + d * psi.sin().powf(6.0);
    let lat = psi + psi.sin() * psi.cos() * e;
    (lat * 180.0 / PI, lon * 180.0 / PI)
}

#[cfg(test)]
mod tests {
    //! The cases of gramps/gen/utils/test/place_test.py, `PlaceTest`.
    use super::*;

    fn test_formats_success(lat: &str, lon: &str) {
        for format in ["D.D4", "D.D8", "DEG", "DEG-:", "RT90", "GEDCOM"] {
            let (a, b) = conv_lat_lon(lat, lon, format).unwrap().pair();
            assert!(
                a.is_some() && b.is_some(),
                "Failed for {lat} {lon} {format}"
            );
        }
        for format in ["ISO-D", "ISO-DM", "ISO-DMS"] {
            let res = conv_lat_lon(lat, lon, format).unwrap();
            assert!(
                matches!(res, LatLon::Iso(Some(_))),
                "Failed for {lat} {lon}"
            );
        }
    }

    fn test_formats_fail(lat: &str, lon: &str) {
        let (a, b) = conv_lat_lon(lat, lon, "D.D4").unwrap().pair();
        assert!(
            a.is_none() && b.is_none(),
            "Expected failure for {lat} {lon}"
        );
    }

    #[test]
    fn test_decimal() {
        test_formats_success("50.849888888888", "2.885897222222");
    }

    #[test]
    fn test_dms() {
        test_formats_success(" 50°50'59.60\"N", "  2°53'9.23\"E");
    }

    #[test]
    fn test_colon() {
        test_formats_success(" 50 : 50 : 59.60 ", " -2:53 : 9.23   ");
        test_formats_success("+50:1", "-2:1:2");
    }

    #[test]
    fn test_bad_latitude() {
        test_formats_fail(" dummy", "  2#53 ' 9.23  \"  E ");
    }

    #[test]
    fn test_bad_longitude() {
        test_formats_fail(" 50:50: 59.60", "  d u m my");
    }

    #[test]
    fn test_dm_ds() {
        test_formats_success(" 50°59.60'N", "  2°53'E");
    }

    #[test]
    fn test_both_in_latitude() {
        test_formats_fail(" 11° 11' 11\" N, 11° 11' 11\" O", " ");
    }

    #[test]
    fn test_very_small_negative() {
        test_formats_success("-0.00006", "-0.00006");
    }

    #[test]
    fn test_missing_direction() {
        test_formats_fail(" 50°59.60\"", "  2°53'E");
    }

    #[test]
    fn test_wrong_direction() {
        test_formats_fail(" 50°59.60\"E", "  2°53'N");
        test_formats_fail(" 50°59.99\"E", "  2°59'59.99\"N");
    }

    #[test]
    fn test_precision() {
        test_formats_success(" 50°59'59.99\"S", "  2°59'59.99\"E");
        test_formats_success("N50.849888888888", "E2.885897222222");
    }

    #[test]
    fn test_large_latitude() {
        test_formats_fail("90.849888888888", "2.885897222222");
        test_formats_fail("-91.2", "-1");
    }

    #[test]
    fn test_extreme_values() {
        test_formats_success("90", "-180");
        test_formats_success("90° 00' 00.00\" S ", "179° 59'59.99\"W");
        test_formats_fail("90° 00' 00.00\" N", "180° 00'00.00\" E");
        test_formats_success("90: 00: 00.00 ", "-179: 59:59.99");
        test_formats_fail("90° 00' 00.00\" N", "180:00:00.00");
        test_formats_fail("90", "180");
        test_formats_fail(" 89°59'60\"N", "  2°53'W");
        test_formats_fail(" 89°60'00\"N", "  2°53'W");
        test_formats_fail(" 89.1°40'00\"N", "  2°53'W");
        test_formats_success(" 89°40'00\"N", "  2°53.1'W");
        test_formats_fail("+61° 43' 60.00\"", "+17° 7' 60.00\"");
    }

    #[test]
    fn test_zero_crossing() {
        test_formats_success("0", "0");
    }

    #[test]
    fn test_near_equator() {
        test_formats_success(" 1°1\"N", "  1°1'E");
    }

    #[test]
    fn test_roundoff() {
        test_formats_success(" 1°59.999'N", "  1°59.999'E");
        test_formats_success(" 1°59'59.9999\"N", "  1°59'59.9999\"E");
        test_formats_success("89°59'59.9999\"S", "179°59'59.9999\"W");
        test_formats_success("89°59'59.9999\"N", "179°59'59.9999\"E");
    }

    #[test]
    fn test_number_of_decimals() {
        test_formats_success("89°59'59.99999999\"N", "179°59'59.99999999\"E");
    }

    #[test]
    fn test_quote_notation() {
        test_formats_success("89°59'59.99'' N", "179°59'59.99''E");
    }

    #[test]
    fn test_decimal_localization() {
        test_formats_fail("50.849888888888", "2,885897222222");
        test_formats_fail("89°59'59.9999\"S", "179°59'59,9999\"W");
        test_formats_fail("89°59'1.599,999\"S", "179°59'59,9999\"W");
    }

    #[test]
    fn test_large_longitude() {
        test_formats_fail("81.2", "-182.3");
    }

    #[test]
    fn test_bad_sign() {
        test_formats_fail("++50:10:1", "2:1:2");
        test_formats_fail("-50:10:1", "-+2:1:2");
    }

    #[test]
    fn test_missing_minute() {
        test_formats_fail("-50::1", "-2:1:2");
        test_formats_fail("+50:", "-2:1:2");
    }

    #[test]
    fn test_extra_whitespace() {
        test_formats_success("- 50  : 2 : 1 ", "-2:1:2");
        test_formats_success("+ 50:2 :  1", "-2:1:2");
    }

    #[test]
    fn test_sign_and_direction() {
        test_formats_success("+61° 44' 00.00\"N", "+17° 8' 00.00\"E");
    }

    #[test]
    fn test_extra_colon() {
        test_formats_fail("+50: 0 : 1 : 1", "-2:1:2");
    }

    #[test]
    fn test_leading_colon() {
        test_formats_fail(": 0 : 1 : 1", ":1:2");
    }

    #[test]
    fn test_degree_symbol() {
        test_formats_success("N 50º52'21.92\"", "E 124º52'21.92\"");
        test_formats_success("S 50º52'21.92\"", "W 124º52'21.92\"");
    }

    #[test]
    #[allow(non_snake_case)]
    fn test_RT90_conversion() {
        let (x, y) = conv_lat_lon("59:40:9.09", "12:58:57.74", "RT90")
            .unwrap()
            .pair();
        let (lat, lon) =
            conv_swed_rt90_wgs84(x.unwrap().parse().unwrap(), y.unwrap().parse().unwrap());
        let expected_lat = 59.0 + 40.0 / 60.0 + 9.09 / 3600.0;
        let expected_lon = 12.0 + 58.0 / 60.0 + 57.74 / 3600.0;
        assert!(((lat - expected_lat) * 1000.0).round() == 0.0);
        assert!(((lon - expected_lon) * 1000.0).round() == 0.0);
    }

    #[test]
    fn py_repr_float_matches_python() {
        assert_eq!(py_repr_float(35.76), "35.76");
        assert_eq!(py_repr_float(1.0), "1.0");
        assert_eq!(py_repr_float(1e16), "1e+16");
        assert_eq!(py_repr_float(0.0001), "0.0001");
        assert_eq!(py_repr_float(0.00001), "1e-05");
        assert_eq!(py_repr_float(-2.5), "-2.5");
    }
}
