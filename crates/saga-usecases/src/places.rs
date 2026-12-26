//! Several places at once, from the list of places: merging them, deleting those that nothing uses, putting them in another place.
//!
//! Saga additions (`port/notes.md`, "Several places at once"): Gramps merges two places at a time (`MergePlaceQuery`, gramps/gen/merge/mergeplacequery.py, which this uses) and deletes the places selected one question after the other (`PlaceBaseView.remove`, gramps/plugins/lib/libplaceview.py).

use saga_calc::location::located_in;
use saga_calc::merge::MergeError;
use saga_calc::merge::mergeplacequery::redirect_place;
use saga_calc::tool::alikeplaces::{self, Alike};
use saga_db::DbError;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::place::Place;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::sagatype::SagaType;
use serde_json::{Value, json};

use crate::edit::{SaveError, Saved, dialog};
use crate::i18n::tr;

/// The metadata key of the places the user said are different, a list of groups of handles.
const DISTINCT_KEY: &str = "saga-distinct-places";

/// How many records refer to a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Uses {
    pub events: usize,
    /// The places it encloses.
    pub places: usize,
    /// People, families and notes.
    pub others: usize,
}

impl Uses {
    pub fn of(db: &DbGeneric, handle: &str) -> Self {
        let mut uses = Uses::default();
        for (class, _) in db.find_backlink_handles(handle, None) {
            match class.as_str() {
                "Event" => uses.events += 1,
                "Place" => uses.places += 1,
                _ => uses.others += 1,
            }
        }
        uses
    }

    pub fn total(&self) -> usize {
        self.events + self.places + self.others
    }

    /// "6 events, contains 2 places", or "nothing".
    pub fn text(&self) -> String {
        let count = |n: usize, one: &str, many: &str| match n {
            0 => None,
            1 => Some(tr(one)),
            n => Some(tr(many).replace("%d", &n.to_string())),
        };
        let parts: Vec<String> = [
            count(self.events, "1 event", "%d events"),
            count(self.others, "1 other record", "%d other records"),
            count(self.places, "contains 1 place", "contains %d places"),
        ]
        .into_iter()
        .flatten()
        .collect();
        if parts.is_empty() {
            tr("nothing")
        } else {
            parts.join(", ")
        }
    }
}

/// What can be done with the places chosen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Choice {
    /// Those that nothing refers to: they can be deleted.
    pub unused: Vec<Handle>,
    /// Those that something refers to.
    pub used: Vec<Handle>,
    /// One of them encloses another: they cannot be merged.
    pub nested: bool,
    /// One of them is in another place at given dates: that history is changed in its editor only.
    pub dated: bool,
}

impl Choice {
    pub fn of(db: &DbGeneric, handles: &[Handle]) -> Self {
        let mut choice = Choice::default();
        for handle in handles {
            let Ok(place) = db.get_place_from_handle(handle) else {
                continue;
            };
            if Uses::of(db, handle).total() == 0 {
                choice.unused.push(handle.clone());
            } else {
                choice.used.push(handle.clone());
            }
            choice.dated |= is_dated(&place);
        }
        choice.nested = nested(db, handles);
        choice
    }

    pub fn count(&self) -> usize {
        self.unused.len() + self.used.len()
    }

    pub fn can_merge(&self) -> bool {
        self.count() > 1 && !self.nested
    }
}

fn is_dated(place: &Place) -> bool {
    place
        .placeref_list
        .iter()
        .any(|r| !r.get_date_object().is_empty())
}

/// Whether one of the places encloses another. A hierarchy that cannot be read (a missing place) counts as such: nothing is merged on a doubt.
fn nested(db: &DbGeneric, handles: &[Handle]) -> bool {
    handles.iter().any(|a| {
        handles
            .iter()
            .any(|b| a != b && located_in(db, a, b).unwrap_or(true))
    })
}

fn has_coordinates(place: &Place) -> bool {
    !place.lat.is_empty() && !place.long.is_empty()
}

/// The place to keep of those chosen, at first: one with coordinates, then one in another place, then the most used.
pub fn best(db: &DbGeneric, handles: &[Handle]) -> Option<Handle> {
    handles
        .iter()
        .rev()
        .filter_map(|h| Some((h, db.get_place_from_handle(h).ok()?)))
        .max_by_key(|(h, place)| {
            (
                has_coordinates(place),
                !place.placeref_list.is_empty(),
                Uses::of(db, h).total(),
            )
        })
        .map(|(h, _)| h.clone())
}

/// `phoenix` takes what `titanic` has, as `Place.merge` does; then the type, the code and the coordinates it lacks, which Gramps loses with the place that goes. Without `names`, the name of the place that goes does not become another name.
fn absorb(phoenix: &mut Place, titanic: &Place, names: bool) {
    let mut titanic = titanic.clone();
    if !names {
        titanic.name = phoenix.name.clone();
    }
    phoenix.merge(&titanic);
    if phoenix.place_type.value() == PlaceType::UNKNOWN {
        phoenix.place_type = titanic.place_type.clone();
    }
    if phoenix.code.is_empty() {
        phoenix.code = titanic.code.clone();
    }
    if phoenix.lat.is_empty() && phoenix.long.is_empty() {
        phoenix.lat = titanic.lat.clone();
        phoenix.long = titanic.long.clone();
    }
}

/// What the place `keep` becomes when the others of `handles` are merged into it. Nothing is written.
pub fn merged(
    db: &DbGeneric,
    keep: &str,
    handles: &[Handle],
    names: bool,
) -> Result<Place, DbError> {
    let mut phoenix = db.get_place_from_handle(keep)?;
    for handle in handles.iter().filter(|h| *h != keep) {
        absorb(&mut phoenix, &db.get_place_from_handle(handle)?, names);
    }
    Ok(phoenix)
}

/// The refusal to merge or to place a place with one that encloses it.
fn nested_refusal() -> SaveError {
    dialog(
        tr("Cannot merge places"),
        tr("A place and one that contains it cannot be merged."),
    )
}

fn merge_error(err: MergeError) -> SaveError {
    match err {
        MergeError::Db(err) => SaveError::Db(err),
        other => dialog(tr("Cannot merge places"), other.to_string()),
    }
}

/// Merge the places of `handles` into `keep`, one of them, in one transaction: what referred to them refers to it.
pub fn merge(db: &mut DbGeneric, keep: &str, handles: &[Handle], names: bool) -> Saved {
    let gone: Vec<Handle> = handles.iter().filter(|h| *h != keep).cloned().collect();
    if gone.is_empty() {
        return Ok(None);
    }
    let mut all = gone.clone();
    all.push(keep.to_owned());
    if nested(db, &all) {
        return Err(nested_refusal());
    }
    let name = db.get_place_from_handle(keep)?.name.value;
    let msg = tr("Merge %(count)d places into “%(name)s”")
        .replace("%(count)d", &all.len().to_string())
        .replace("%(name)s", &name);
    db.with_txn(&msg, |db, trans| {
        for handle in &gone {
            // Read again each time: a reference of the place kept may have changed.
            let mut phoenix = db.get_place_from_handle(keep)?;
            absorb(&mut phoenix, &db.get_place_from_handle(handle)?, names);
            redirect_place(db, &mut phoenix, handle, trans).map_err(merge_error)?;
        }
        Ok(Some(msg.clone()))
    })
}

/// Delete, in one transaction, those of the places that nothing refers to; the others stay.
pub fn delete_unused(db: &mut DbGeneric, handles: &[Handle]) -> Saved {
    let unused = Choice::of(db, handles).unused;
    let msg = match unused.as_slice() {
        [] => return Ok(None),
        [one] => {
            tr("Delete the place “%s”").replace("%s", &db.get_place_from_handle(one)?.name.value)
        }
        many => tr("Delete %d places").replace("%d", &many.len().to_string()),
    };
    db.with_txn(&msg, |db, trans| {
        for handle in &unused {
            db.remove(ObjKey::Place, handle, trans);
        }
        Ok(Some(msg.clone()))
    })
}

/// The places that can enclose those of `handles`, with their whole title, by title: neither one of them nor one they enclose. Those already in a hierarchy come first.
pub fn parents(db: &DbGeneric, handles: &[Handle]) -> Vec<(Handle, String)> {
    let display = saga_calc::display_place::displayer();
    let mut found: Vec<(bool, String, Handle)> = db
        .iter_places()
        .filter_map(Result::ok)
        .filter_map(|place| {
            let handle = place.handle.clone()?;
            let refused = handles
                .iter()
                .any(|h| *h == handle || located_in(db, &handle, h).unwrap_or(true));
            if refused {
                return None;
            }
            let alone = place.placeref_list.is_empty()
                && db
                    .find_backlink_handles(&handle, Some(&["Place"]))
                    .is_empty();
            let title = display.display(db, Some(&place), None, -1).ok()?;
            Some((alone, title, handle))
        })
        .collect();
    found.sort_by_cached_key(|(alone, title, _)| (*alone, title.to_lowercase()));
    found.into_iter().map(|(_, title, h)| (h, title)).collect()
}

/// Put the places in the place `parent`, in one transaction, in place of the one they were in. Refused when it is one of them or inside one of them, and when one is in a place at given dates.
pub fn place_in(db: &mut DbGeneric, parent: &str, handles: &[Handle]) -> Saved {
    let refuse = |text: String| Err(dialog(tr("Cannot move the places"), text));
    for handle in handles {
        if handle == parent || located_in(db, parent, handle)? {
            return refuse(tr("A place cannot be inside itself."));
        }
        if is_dated(&db.get_place_from_handle(handle)?) {
            return refuse(tr(
                "One of these places is in another one at given dates: change it in its editor.",
            ));
        }
    }
    if handles.is_empty() {
        return Ok(None);
    }
    let name = db.get_place_from_handle(parent)?.name.value;
    let msg = match handles {
        [_] => tr("Put a place in “%s”").replace("%s", &name),
        many => tr("Put %(count)d places in “%(name)s”")
            .replace("%(count)d", &many.len().to_string())
            .replace("%(name)s", &name),
    };
    db.with_txn(&msg, |db, trans| {
        for handle in handles {
            let mut place = db.get_place_from_handle(handle)?;
            place.placeref_list = vec![PlaceRef {
                r#ref: Some(parent.to_owned()),
                ..PlaceRef::default()
            }];
            db.commit(&mut place, trans, None);
        }
        Ok(Some(msg.clone()))
    })
}

/// The places that look like the same one, without those the user said are different.
pub fn alike(db: &DbGeneric) -> Result<Vec<Alike>, DbError> {
    alikeplaces::find(db, &distinct(db))
}

/// The groups of places the user said are different, those of which two places at least are still in the tree.
pub fn distinct(db: &DbGeneric) -> Vec<Vec<Handle>> {
    let groups = db.get_metadata(DISTINCT_KEY, Value::Null);
    let handles = |group: &Value| -> Vec<Handle> {
        group
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|h| h.as_str().map(str::to_owned))
            .filter(|h| db.has_handle(ObjKey::Place, h))
            .collect()
    };
    groups
        .as_array()
        .into_iter()
        .flatten()
        .map(handles)
        .filter(|group| group.len() > 1)
        .collect()
}

/// Remember that these places are different, so that they are not proposed together again. As the marks of "Verify the data", it is not a change of the tree and has no Undo: [`forget_distinct`] proposes them all again.
pub fn set_distinct(db: &mut DbGeneric, handles: &[Handle]) {
    let mut groups = distinct(db);
    groups.push(handles.to_vec());
    db.set_metadata(DISTINCT_KEY, json!(groups));
}

/// Propose again all the places said to be different.
pub fn forget_distinct(db: &mut DbGeneric) {
    db.set_metadata(DISTINCT_KEY, json!([]));
}
