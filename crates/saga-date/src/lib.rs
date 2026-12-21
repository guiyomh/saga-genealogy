//! Dates and calendars, with their parsing and display in each language.
//!
//! Ports `gramps/gen/lib/date.py`, `gramps/gen/lib/gcalendar.py` and `gramps/gen/datehandler` (milestone M2).

#![forbid(unsafe_code)]

pub mod config;
pub mod date;
pub mod date_da;
pub mod date_de;
pub mod date_fr;
pub mod date_is;
pub mod date_nb;
pub mod date_nl;
pub mod date_sv;
pub mod datedisplay;
pub mod datehandler;
pub mod dateparser;
pub mod datestrings;
pub mod gcalendar;

pub use date::{
    Calendar, Date, DateError, DateVal, Dmy, Modifier, NewYear, Quality, SetArgs, Span,
};
