//! GEDCOM import and export, and GeneWeb import (milestone M4).
//!
//! Ports `gramps/plugins/lib/libgedcom.py` (the GEDCOM reader), `gramps/plugins/importer/importgedcom.py`, `gramps/plugins/export/exportgedcom.py`, `gramps/plugins/importer/importgeneweb.py`, and the utilities they use: `gramps/plugins/lib/libmixin.py`, `gramps/gen/utils/lds.py`, `location.py`, `place.py`, `libformatting.py`, and part of `gramps/gen/display/place.py`.

#![forbid(unsafe_code)]

pub mod displayplace;
pub mod exportgedcom;
mod htmlentities;
pub mod importgedcom;
pub mod importgeneweb;
pub mod lds;
mod ldsdata;
pub mod libformatting;
pub mod libgedcom;
pub mod libmixin;
pub mod location;
pub mod mimetypes;
mod mimetypes_data;
pub mod options;
/// Python's conversions, in `saga-calc`.
pub use saga_calc::pyconv;
/// `gramps/gen/utils/place.py`, ported in `saga-calc`.
pub use saga_calc::utils_place as place;

/// `_(msgid)`: the message in the Gramps locale.
pub fn tr(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}
