//! Port of gramps/plugins/lib/libplaceimport.py
//!
//! `PlaceImport` helps the importers (Gramps XML, GEDCOM) build a place hierarchy from flat locations: a location is a tuple of seven names, from the street to the country, and the missing enclosing places are created.

use indexmap::IndexMap;
use saga_model::baseobj::Handle;
use saga_model::grampstype::GrampsType;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::tableobj::TableObject;

use crate::generic::{DbError, DbGeneric};
use crate::txn::DbTxn;

/// A location: seven names, from the most precise (street) to the widest (country); empty when unknown.
pub type Location = [String; 7];

/// `PlaceImport`.
#[derive(Debug, Clone, Default)]
pub struct PlaceImport {
    pub loc2handle: IndexMap<Location, Handle>,
    pub handle2loc: IndexMap<Handle, Location>,
}

impl PlaceImport {
    pub fn new() -> Self {
        Self::default()
    }

    /// `store_location`: the location of a place already in the database.
    pub fn store_location(&mut self, location: Location, handle: Handle) {
        self.loc2handle.insert(location.clone(), handle.clone());
        self.handle2loc.insert(handle, location);
    }

    /// `remove_location`.
    pub fn remove_location(&mut self, handle: &str) {
        if let Some(loc) = self.handle2loc.shift_remove(handle) {
            self.loc2handle.shift_remove(&loc);
        }
    }

    /// `generate_hierarchy`: create the missing enclosing places and link each stored place to its parent.
    pub fn generate_hierarchy(
        &mut self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
    ) -> Result<(), DbError> {
        let entries: Vec<(Handle, Location)> = self
            .handle2loc
            .iter()
            .map(|(h, l)| (h.clone(), l.clone()))
            .collect();
        for (handle, location) in entries {
            // The first name is the place's own; without any, Python's loop leaves the last index.
            let type_num = location
                .iter()
                .position(|name| !name.is_empty())
                .unwrap_or(6);
            let mut loc = location.clone();
            loc[type_num] = String::new();
            // find top parent
            let mut parent: Option<Handle> = None;
            let mut n: i64 = 0;
            for i in 0..7 {
                n = i as i64;
                if !loc[i].is_empty() {
                    parent = self.loc2handle.get(&suffix(&loc, i)).cloned();
                    if parent.is_some() {
                        break;
                    }
                }
            }
            // create missing parent places
            if parent.is_some() {
                n -= 1;
            }
            while n > type_num as i64 {
                let i = n as usize;
                if !loc[i].is_empty() {
                    let title = loc[i..]
                        .iter()
                        .filter(|item| !item.is_empty())
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ");
                    let name = loc[i].clone();
                    let new = add_place(db, &name, i, parent.take(), &title, trans)?;
                    self.loc2handle.insert(suffix(&loc, i), new.clone());
                    parent = Some(new);
                }
                n -= 1;
            }
            // link to existing place
            if let Some(parent) = parent {
                let mut place = db.get_place_from_handle(&handle)?;
                let mut placeref = PlaceRef::new();
                placeref.r#ref = Some(parent);
                place.set_placeref_list(vec![placeref]);
                let change = place.get_change_time() as f64;
                db.commit_place(&mut place, trans, Some(change));
            }
        }
        Ok(())
    }
}

/// `tuple([""] * n + loc[n:])`.
fn suffix(loc: &Location, n: usize) -> Location {
    let mut tup: Location = Default::default();
    for (i, name) in loc.iter().enumerate().skip(n) {
        tup[i] = name.clone();
    }
    tup
}

/// `__add_place`: a missing place, of the type of its rank (`PlaceType(7 - type_num)`), inside `parent`.
fn add_place(
    db: &mut DbGeneric,
    name: &str,
    type_num: usize,
    parent: Option<Handle>,
    title: &str,
    trans: &mut DbTxn,
) -> Result<Handle, DbError> {
    let mut place = Place::new();
    let mut place_name = PlaceName::new();
    place_name.set_value(name.to_owned());
    place.name = place_name;
    place.title = title.to_owned();
    place.place_type = PlaceType::from_value(7 - type_num as i32);
    if let Some(parent) = parent {
        let mut placeref = PlaceRef::new();
        placeref.r#ref = Some(parent);
        place.set_placeref_list(vec![placeref]);
    }
    let handle = db.add_place(&mut place, trans, true)?;
    db.commit_place(&mut place, trans, None);
    Ok(handle)
}
