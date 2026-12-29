//! What the search of Geneanet asks for in its own way: a place in several parameters, and the event the years are about.
//!
//! The parameters are those of searches the user made on the site (2026-12-29): `zonegeo__0__=Loire-Atlantique, France`, `country__0__=FRA`, `subregion__0__=F44`, `type_periode=birth_between`, `wedding_between` or `death_between`.

use super::registers;
use super::{Field, Query, Scope};

/// A parameter of the search of Geneanet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    /// "Aisne, France".
    Zone,
    /// "FRA", with a zone.
    Country,
    /// "F02", with a zone.
    Department,
    /// The commune, when there is no zone to send.
    Place,
    /// What the years are about.
    Period,
}

impl Part {
    pub(super) fn of(key: &str) -> Option<Part> {
        Some(match key {
            "Geneanet.zone" => Part::Zone,
            "Geneanet.country" => Part::Country,
            "Geneanet.department" => Part::Department,
            "Geneanet.place" => Part::Place,
            "Geneanet.period" => Part::Period,
            _ => return None,
        })
    }

    /// The part of the search it tells the site; `None` for the period, which says nothing without the years.
    pub(super) fn field(self) -> Option<Field> {
        match self {
            Part::Zone | Part::Country | Part::Department => Some(Field::Department),
            Part::Place => Some(Field::Place),
            Part::Period => None,
        }
    }

    /// Its value in a search; empty when it is not sent.
    pub(super) fn value(self, query: &Query) -> String {
        let code = department(query);
        match self {
            Part::Zone if code.is_some() => query.field(Field::Department).into_owned(),
            Part::Country if code.is_some() => "FRA".to_owned(),
            Part::Department => code.map(|code| format!("F{code}")).unwrap_or_default(),
            Part::Place if code.is_none() => query.field(Field::Place).into_owned(),
            Part::Period if has_years(query) => match query.scope {
                Scope::Life | Scope::Birth => "birth_between",
                Scope::Marriage => "wedding_between",
                Scope::Death => "death_between",
                // Any date of the person: the site has no other event.
                Scope::Other => "between",
            }
            .to_owned(),
            _ => String::new(),
        }
    }
}

fn has_years(query: &Query) -> bool {
    [Field::AroundFrom, Field::AroundTo]
        .into_iter()
        .any(|field| !query.field(field).is_empty())
}

/// The number of the department of a search. Corsica and the departments overseas have none here: how Geneanet writes theirs is not known, so that the commune is sent for them.
fn department(query: &Query) -> Option<&'static str> {
    let name = query.field(Field::Department);
    registers::table()
        .iter()
        .find(|registers| registers.department().as_deref() == Some(&*name))
        .map(|registers| registers.code.as_str())
        .filter(|code| code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_digit()))
}
