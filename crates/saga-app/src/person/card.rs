//! A person in short, as the pages link to them: name, years and gender, without GPUI.

use saga_calc::{ReadDb, display_name};
use saga_model::baseobj::Handle;
use saga_model::person::{Gender, Person};
use saga_usecases::labels::years;

/// A person as the sheet links to them: name, years and gender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonCard {
    pub handle: Handle,
    pub name: String,
    pub years: String,
    /// The year of birth alone, "?" when only the death is known; empty when neither is.
    pub birth_year: String,
    pub gender: Gender,
}

/// The years with the birth and death symbols, "* 1842  ✝ 1911", when the preferences say to use them (`utf8.in-use`); as they are otherwise.
pub(crate) fn with_symbols(years: String) -> String {
    use saga_calc::symbols::Symbols;
    if !crate::settings::get_bool("utf8.in-use") {
        return years;
    }
    let Some((birth, death)) = years.split_once('–') else {
        return years;
    };
    let symbols = Symbols::new();
    let part = |symbol: &str, year: &str| {
        (year != "?").then(|| format!("{symbol} {year}").trim().to_owned())
    };
    [
        part(symbols.get_symbol_for_string(Symbols::SYMBOL_BIRTH), birth),
        part(crate::person::libformatting::death_symbol(&symbols), death),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("  ")
}

/// The card of a person.
pub fn card(db: &dyn ReadDb, person: &Person) -> PersonCard {
    let years = years(db, person);
    PersonCard {
        handle: person.handle.clone().unwrap_or_default(),
        name: display_name::displayer()
            .display(person)
            .unwrap_or_default(),
        birth_year: years.split('–').next().unwrap_or_default().to_owned(),
        years: with_symbols(years),
        gender: person.get_gender(),
    }
}

pub(crate) fn card_of(db: &dyn ReadDb, handle: Option<&Handle>) -> Option<PersonCard> {
    let handle = handle.filter(|h| !h.is_empty())?;
    db.get_person_from_handle(handle)
        .ok()
        .map(|person| card(db, &person))
}
