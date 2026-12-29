//! What the "Merge with…" search offers: the other person, or the other family.

use saga_calc::ReadDb;
use saga_model::baseobj::Handle;

use super::{get_person, gid, handle, person_name, person_text};
use crate::i18n::tr;

/// The people the "Merge with…" search offers, "Name [ID]", without `except`.
pub fn people_choices(db: &dyn ReadDb, except: &str) -> Vec<(Handle, String)> {
    db.iter_person_handles()
        .filter(|h| h != except)
        .filter_map(|h| db.get_person_from_handle(&h).ok())
        .map(|p| (handle(&p), person_text(Some(&p))))
        .collect()
}

/// The families the "Merge with…" search offers, "Father and Mother [ID]", without `except`.
pub fn family_choices(db: &dyn ReadDb, except: &str) -> Vec<(Handle, String)> {
    db.iter_family_handles()
        .filter(|h| h != except)
        .filter_map(|h| db.get_family_from_handle(&h).ok())
        .map(|f| {
            let name = |h: Option<&Handle>| {
                get_person(db, h)
                    .map(|p| person_name(&p))
                    .unwrap_or_else(|| "?".to_owned())
            };
            let label = format!(
                "{} {} {} [{}]",
                name(f.get_father_handle()),
                tr("and"),
                name(f.get_mother_handle()),
                gid(&f)
            );
            (handle(&f), label)
        })
        .collect()
}
