//! The two ends of a range or of a span, as an age is counted from them.

use crate::{Date, Quality};

/// A range or a span without its quality: "estimated between 1968 and 1978" says how its two ends are known, and does not move them, as Gramps does, by 50 years each (its bug 13387). Another date as it is.
pub(crate) fn with_sure_ends(date: &Date) -> Date {
    let mut date = date.clone();
    if date.is_compound() {
        date.quality = Quality::None;
    }
    date
}
