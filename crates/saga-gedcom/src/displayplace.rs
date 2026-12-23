//! Port of gramps/gen/display/place.py, as far as the GEDCOM import and export use it.
//!
//! `PlaceDisplay.display` with Gramps' built-in "Full" format (`PlaceFormat(_("Full"), ":", "", 0, False)`) and the default preferences (`place-auto` on, `place-format` 0). Not ported: the `place_formats.xml` file of user formats, `display_event`, and the preferences themselves (M6).

use saga_calc::ReadDb;
use saga_date::date::Date;
use saga_db::DbError;
use saga_model::grampstype::GrampsType;
use saga_model::place::Place;
use saga_model::placetype::PlaceType;

use crate::location::get_location_list;
use crate::pyconv::py_int;

/// `PlaceFormat`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceFormat {
    pub name: String,
    pub levels: String,
    pub language: String,
    pub street: i64,
    pub reverse: bool,
}

/// `PlaceDisplay`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceDisplay {
    pub place_formats: Vec<PlaceFormat>,
    /// `config.get("preferences.place-auto")`.
    pub place_auto: bool,
    /// `config.get("preferences.place-format")`.
    pub default_format: usize,
}

impl Default for PlaceDisplay {
    fn default() -> Self {
        PlaceDisplay {
            place_formats: vec![PlaceFormat {
                name: crate::tr("Full"),
                levels: ":".into(),
                language: String::new(),
                street: 0,
                reverse: false,
            }],
            place_auto: true,
            default_format: 0,
        }
    }
}

/// Python's index of a list of `len` items: negative counts from the end; `None` is the `IndexError`.
fn py_index(len: usize, offset: i64) -> Option<usize> {
    let len = len as i64;
    let index = if offset < 0 { offset + len } else { offset };
    (0..len).contains(&index).then_some(index as usize)
}

/// Python's slice bound of a list of `len` items.
fn py_bound(len: usize, offset: Option<i64>, default: usize) -> usize {
    let len_i = len as i64;
    match offset {
        None => default,
        Some(o) if o < 0 => (o + len_i).max(0) as usize,
        Some(o) => o.min(len_i) as usize,
    }
}

impl PlaceDisplay {
    /// `display`: the place's name, per the format `fmt` (`None` for the preferred one).
    pub fn display(
        &self,
        db: &dyn ReadDb,
        place: Option<&Place>,
        date: Option<&Date>,
        fmt: Option<usize>,
    ) -> Result<String, DbError> {
        let Some(place) = place else {
            return Ok(String::new());
        };
        if !self.place_auto {
            return Ok(place.title.clone());
        }
        let pf = &self.place_formats[fmt.unwrap_or(self.default_format)];
        let all_places = get_location_list(db, place, date, &pf.language)?;
        let index = find_populated_place(&all_places);
        let mut places: Vec<(String, PlaceType)> = Vec::new();
        for slice in pf.levels.split(',') {
            let parts: Vec<&str> = slice.split(':').collect();
            if parts.len() == 1 {
                if let Some(offset) = get_offset(parts[0], index)
                    && let Some(i) = py_index(all_places.len(), offset)
                {
                    places.push(all_places[i].clone());
                }
            } else if parts.len() == 2 {
                let start = get_offset(parts[0], index);
                let end = get_offset(parts[1], index);
                let len = all_places.len();
                let lo = py_bound(len, start, 0);
                let hi = py_bound(len, end, len);
                if lo < hi {
                    places.extend_from_slice(&all_places[lo..hi]);
                }
            }
        }
        if pf.street != 0 {
            let idx = places
                .iter()
                .position(|item| item.1.value() == PlaceType::NUMBER);
            if let Some(idx) = idx
                && places.len() > idx + 1
            {
                let combined = if pf.street == 1 {
                    (
                        format!("{} {}", places[idx].0, places[idx + 1].0),
                        places[idx + 1].1.clone(),
                    )
                } else {
                    (
                        format!("{} {}", places[idx + 1].0, places[idx].0),
                        places[idx + 1].1.clone(),
                    )
                };
                let mut joined = places[..idx].to_vec();
                joined.push(combined);
                joined.extend_from_slice(&places[idx + 2..]);
                places = joined;
            }
        }
        let mut names: Vec<String> = places.into_iter().map(|item| item.0).collect();
        if pf.reverse {
            names.reverse();
        }
        Ok(names.join(", "))
    }
}

/// `_get_offset`.
fn get_offset(value: &str, index: Option<usize>) -> Option<i64> {
    match index {
        Some(index) if value.starts_with('p') => {
            Some(py_int(&value[1..]).unwrap_or(0) + index as i64)
        }
        _ => py_int(value),
    }
}

/// `_find_populated_place`: the index of the last hamlet, village, town or city.
fn find_populated_place(places: &[(String, PlaceType)]) -> Option<usize> {
    let mut populated_place = None;
    for (index, item) in places.iter().enumerate() {
        if [
            PlaceType::HAMLET,
            PlaceType::VILLAGE,
            PlaceType::TOWN,
            PlaceType::CITY,
        ]
        .contains(&item.1.value())
        {
            populated_place = Some(index);
        }
    }
    populated_place
}
