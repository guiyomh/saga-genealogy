//! Port of gramps/gen/utils/db.py, as far as the Gramps XML import uses it
//!
//! `family_name`, which names old family events. The rest of the module (birth and death fallbacks, referents, navigation…) comes with the user interface; see `port/notes.md`, M3.

use saga_db::{DbError, DbGeneric};
use saga_i18n::glocale;
use saga_model::family::Family;

use crate::name_display;

/// `family_name`: the names of the parents, or `noname` (the translated "unknown" when `None`).
pub fn family_name(
    family: &Family,
    db: &DbGeneric,
    noname: Option<&str>,
) -> Result<String, DbError> {
    let father = match family.father_handle.as_deref() {
        Some(h) if !h.is_empty() => Some(db.get_person_from_handle(h)?),
        _ => None,
    };
    let mother = match family.mother_handle.as_deref() {
        Some(h) if !h.is_empty() => Some(db.get_person_from_handle(h)?),
        _ => None,
    };
    Ok(match (father, mother) {
        (Some(f), Some(m)) => glocale()
            .gettext("%(father)s and %(mother)s", "")
            .replace("%(father)s", &name_display::display(&f))
            .replace("%(mother)s", &name_display::display(&m)),
        (Some(p), None) | (None, Some(p)) => name_display::display(&p),
        (None, None) => match noname {
            Some(n) => n.to_owned(),
            None => glocale().gettext("unknown", ""),
        },
    })
}
