//! Dates and calendars, with their parsing and display in each language.
//!
//! Ports `gramps/gen/lib/date.py`, `gramps/gen/lib/gcalendar.py` and `gramps/gen/datehandler` (milestone M2).

#![forbid(unsafe_code)]

pub mod config;
pub mod date;
pub mod date_bg;
pub mod date_cs;
pub mod date_fr;
pub mod date_hr;
pub mod date_pl;
pub mod date_ru;
pub mod date_sk;
pub mod date_sl;
pub mod date_sr;
pub mod date_uk;
pub mod datedisplay;
pub mod datehandler;
pub mod dateparser;
pub mod datestrings;
pub mod gcalendar;

pub use date::{
    Calendar, Date, DateError, DateVal, Dmy, Modifier, NewYear, Quality, SetArgs, Span,
};
