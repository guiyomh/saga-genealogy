//! A person in short, as the pages link to them: name, years and gender, without GPUI.

use saga_calc::utils_db::{FallbackEvent, get_birth_or_fallback, get_death_or_fallback};
use saga_calc::{ReadDb, display_name};
use saga_model::baseobj::Handle;
use saga_model::person::{Gender, Person};
use saga_usecases::labels::birth_and_death;

/// A person as the sheet links to them: name, years and gender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonCard {
    pub handle: Handle,
    pub name: String,
    pub years: String,
    /// The year of birth alone, "?" when only the death is known; empty when neither is.
    pub birth_year: String,
    /// The dates in words, for the tooltip, when one of the years has a sign: "12 May 1842 – after 1921".
    pub dates: Option<String>,
    pub gender: Gender,
}

/// The years of a life, with the birth and death symbols, "* 1842  ✝ 1911", when the preferences say to use them (`utf8.in-use`).
pub(crate) fn with_symbols((birth, death): (&str, &str)) -> String {
    use saga_calc::symbols::Symbols;
    if !crate::settings::get_bool("utf8.in-use") {
        return saga_calc::life_label(birth, death);
    }
    let symbols = Symbols::new();
    let part = |symbol: &str, year: &str| {
        (!year.is_empty()).then(|| format!("{symbol} {year}").trim().to_owned())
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
    let (birth, death) = birth_and_death(db, person);
    let signed = |year: &str| year.contains(|c: char| !c.is_ascii_digit() && c != '-');
    let dates = (signed(&birth) || signed(&death)).then(|| {
        let words = |found: Option<FallbackEvent>| {
            found
                .map(|found| crate::ui::date_input::written(&found.event.date))
                .filter(|date| !date.is_empty())
                .unwrap_or_else(|| "?".to_owned())
        };
        format!(
            "{} – {}",
            words(get_birth_or_fallback(db, person, None).ok().flatten()),
            words(get_death_or_fallback(db, person, None).ok().flatten())
        )
    });
    PersonCard {
        dates,
        handle: person.handle.clone().unwrap_or_default(),
        name: display_name::displayer()
            .display(person)
            .unwrap_or_default(),
        birth_year: match (birth.as_str(), death.as_str()) {
            ("", "") => String::new(),
            ("", _) => "?".to_owned(),
            (birth, _) => birth.to_owned(),
        },
        years: with_symbols((&birth, &death)),
        gender: person.get_gender(),
    }
}

pub(crate) fn card_of(db: &dyn ReadDb, handle: Option<&Handle>) -> Option<PersonCard> {
    let handle = handle.filter(|h| !h.is_empty())?;
    db.get_person_from_handle(handle)
        .ok()
        .map(|person| card(db, &person))
}
