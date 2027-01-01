//! What the search of the archives of the Seine-Maritime asks for in its own way: the kind of register and the kind of record, each as its name and as a code.
//!
//! The parameters are those of a search the user made on the site (2027-01-01): `RECH_typo_Libel=Registre d'état civil|`, `RECH_typo_Md5=dff27467…|`, `RECH_act_Libel=Naissances|`, `RECH_act_Md5=8ed95085…|`. A code is the MD5 of the name in capitals without accents: both codes of that search are found again this way.

use saga_db::file::md5_hex;

use super::spelling::Spelling;
use super::{Field, Query, Scope};

/// The last year all in the parish registers; those of the civil status start on 20 September 1792.
const LAST_PARISH_YEAR: i64 = 1791;
/// The first year all in the civil registers.
const FIRST_CIVIL_YEAR: i64 = 1793;

/// A parameter of the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    /// "Registre d'état civil|".
    Register,
    RegisterCode,
    /// "Naissances|".
    Record,
    RecordCode,
}

/// Which registers the years are in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Period {
    Parish,
    Civil,
}

impl Part {
    pub(super) fn of(key: &str) -> Option<Part> {
        Some(match key {
            "SeineMaritime.register" => Part::Register,
            "SeineMaritime.register_code" => Part::RegisterCode,
            "SeineMaritime.record" => Part::Record,
            "SeineMaritime.record_code" => Part::RecordCode,
            _ => return None,
        })
    }

    /// The part of the search it tells the site.
    pub(super) fn field(self) -> Field {
        Field::RegisterKind
    }

    /// The name it sends, or the code of; `None` when it is not sent.
    fn name(self, query: &Query) -> Option<&'static str> {
        match self {
            Part::Register | Part::RegisterCode => register(query),
            Part::Record | Part::RecordCode => record(query),
        }
    }

    /// The name it sends in full, for the user to read.
    pub(super) fn words(self, query: &Query) -> Option<&'static str> {
        match self {
            Part::Register | Part::Record => self.name(query),
            Part::RegisterCode | Part::RecordCode => None,
        }
    }

    /// Its value in a search; empty when it is not sent.
    pub(super) fn value(self, query: &Query) -> String {
        match (self.name(query), self) {
            (None, _) => String::new(),
            (Some(name), Part::Register | Part::Record) => format!("{name}|"),
            (Some(name), Part::RegisterCode | Part::RecordCode) => {
                format!("{}|", md5_hex(Spelling::Capitals.of(name).as_bytes()))
            }
        }
    }
}

/// The registers all the years of the search are in; `None` when they may be in both: on both sides of 1792, or with the end that would tell left empty.
fn period(query: &Query) -> Option<Period> {
    let year = |field| query.field(field).parse::<i64>().ok();
    if year(Field::To).is_some_and(|last| last <= LAST_PARISH_YEAR) {
        Some(Period::Parish)
    } else if year(Field::From).is_some_and(|first| first >= FIRST_CIVIL_YEAR) {
        Some(Period::Civil)
    } else {
        None
    }
}

/// The name the site gives to the registers of an event. The whole life goes over several.
fn register(query: &Query) -> Option<&'static str> {
    if !matches!(query.scope, Scope::Birth | Scope::Marriage | Scope::Death) {
        return None;
    }
    Some(match period(query)? {
        Period::Parish => "Registre paroissial",
        Period::Civil => "Registre d'état civil",
    })
}

/// The name the site gives to the records of an event. It takes one: a birth whose years do not tell between a baptism and a birth has none.
fn record(query: &Query) -> Option<&'static str> {
    Some(match (query.scope, period(query)) {
        (Scope::Marriage, _) => "Mariages",
        (Scope::Birth, Some(Period::Parish)) => "Baptêmes",
        (Scope::Birth, Some(Period::Civil)) => "Naissances",
        (Scope::Death, Some(Period::Parish)) => "Sépultures",
        (Scope::Death, Some(Period::Civil)) => "Décès",
        _ => return None,
    })
}
