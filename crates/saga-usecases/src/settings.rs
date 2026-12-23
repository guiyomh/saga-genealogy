//! What a tree keeps beside its objects and an interface sets: the home person, the person last shown, the media base path and the custom name formats. As in Gramps, it is the tree's metadata, outside the undo history.
//!
//! The caller asks only on a tree it may write to.

use saga_calc::display_name::NameFormat;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use serde_json::{Value, json};

/// The metadata key of the person last shown, a Saga addition.
const ACTIVE_PERSON_KEY: &str = "saga-active-person";

/// "Set Home Person": `set_default_person` of gramps/gui/views/navigationview.py and `cb_set_home` of gramps/plugins/view/pedigreeview.py. Returns whether it was set: not when the tree has no such person.
pub fn set_home_person(db: &mut DbGeneric, handle: &str) -> bool {
    if !db.has_handle(ObjKey::Person, handle) {
        return false;
    }
    db.set_default_person_handle(Some(handle));
    true
}

/// The first person of a tree becomes its home person (D30): after `handle` is saved, a tree without a home person whose only person it is takes it as home person. A Saga addition: Gramps never sets the home person by itself. Returns whether the home person was set.
pub fn first_person_saved(db: &mut DbGeneric, handle: &str) -> bool {
    let has_home = db
        .get_default_handle()
        .is_some_and(|h| !h.is_empty() && db.has_handle(ObjKey::Person, &h));
    if has_home || db.get_number_of(ObjKey::Person) != 1 {
        return false;
    }
    set_home_person(db, handle)
}

/// The person shown when the tree was last closed.
pub fn active_person(db: &DbGeneric) -> Option<Handle> {
    db.get_metadata(ACTIVE_PERSON_KEY, Value::Null)
        .as_str()
        .map(str::to_owned)
}

/// Remember the person shown, for the next opening.
pub fn set_active_person(db: &mut DbGeneric, handle: &str) {
    db.set_metadata(ACTIVE_PERSON_KEY, Value::from(handle));
}

/// The media base path of the tree (`set_mediapath`), `None` for none.
pub fn set_media_path(db: &mut DbGeneric, path: Option<&str>) {
    db.set_mediapath(path);
}

/// The custom name formats of the tree, kept as `[number, name, format, active]` lists.
pub fn set_name_formats(db: &mut DbGeneric, formats: &[NameFormat]) {
    db.name_formats = formats
        .iter()
        .map(|(num, name, fmt, act)| json!([num, name, fmt, act]))
        .collect();
    db.set_metadata("name_formats", Value::Array(db.name_formats.clone()));
}
