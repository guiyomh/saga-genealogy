//! Dates and calendars, with their parsing and display in each language.
//!
//! Ports `gramps/gen/lib/date.py`, `gramps/gen/lib/gcalendar.py` and `gramps/gen/datehandler` (milestone M2).

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub mod civil_year;
pub mod config;
pub mod date;
pub mod date_ar;
pub mod date_bg;
pub mod date_ca;
pub mod date_cs;
pub mod date_da;
pub mod date_de;
pub mod date_el;
pub mod date_es;
pub mod date_fi;
pub mod date_fr;
pub mod date_he;
pub mod date_hr;
pub mod date_hu;
pub mod date_is;
pub mod date_it;
pub mod date_ja;
pub mod date_lt;
pub mod date_nb;
pub mod date_nl;
pub mod date_pl;
pub mod date_pt;
pub mod date_ru;
pub mod date_sk;
pub mod date_sl;
pub mod date_sr;
pub mod date_sv;
pub mod date_uk;
pub mod date_zh_cn;
pub mod date_zh_tw;
pub mod datedisplay;
pub mod datehandler;
pub mod dateparser;
pub mod datestrings;
mod ends;
pub mod gcalendar;

pub use civil_year::{civil_year, life_label, year_label};
pub use date::{
    Calendar, Date, DateError, DateVal, Dmy, Modifier, NewYear, Quality, SetArgs, Span,
};
