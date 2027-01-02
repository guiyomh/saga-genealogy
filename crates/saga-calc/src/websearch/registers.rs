//! The archives that keep the parish and civil registers of a place: those of its French department, or the State Archives of Belgium.
//!
//! The pages of the departments come from the map "Etat civil en ligne" of FranceArchives (https://francearchives.gouv.fr/map/223682/), read on 2026-12-27. The table also has the former names of departments, since records and trees have them.
//!
//! An address may have the keys of [`super::fill`]: the search of the site is then filled in with the commune, the kind of record and the years, as far as its form asks for them. That of the Loire-Atlantique asks for the commune among today's or the former ones, as the site keeps Varades under Loireauxence. The two last columns of the table go with such an address: the words of the site for the kinds of record ([`Kinds`]), and the page of its empty form.

use std::sync::OnceLock;

use saga_db::DbError;
use saga_model::place::Place;
use saga_model::placetype::PlaceType;
use saga_model::sagatype::SagaType;

use super::spelling::Kinds;
use super::{Link, Query, fill_with};
use crate::ReadDb;
use crate::tool::normalizeplaces::{Parsed, key, split_title};

const TABLE: &str = include_str!("registers.csv");

/// The registers of a department, or of a country.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registers {
    /// The code of the department, "02"; "BE" for Belgium.
    pub code: String,
    /// The name of the department, or of the country.
    pub name: String,
    former: String,
    /// The archives, by their own name, which is not translated: "Archives départementales de l'Aisne".
    pub archives: String,
    /// The page of the registers, or the address of a search with keys.
    pub url: String,
    /// The words of the site for the kinds of record.
    kinds: Kinds,
    /// The page of the empty form, when it is not `url` without its parameters.
    page: String,
}

impl Registers {
    /// The same registers at an address of the user, which has its own page. The words of the site stay: they are those of its form.
    pub fn at(&self, url: &str) -> Registers {
        Registers {
            url: url.to_owned(),
            page: String::new(),
            ..self.clone()
        }
    }

    /// "Aisne, France", as a site asks for a place; nothing for a country.
    pub fn department(&self) -> Option<String> {
        (self.code != BELGIUM).then(|| format!("{}, France", self.name))
    }

    /// Whether the words typed name it: its number, or a part of its name, today's or a former one, whatever the accents.
    pub fn matches(&self, words: &str) -> bool {
        let words = key(words);
        words.is_empty()
            || key(&self.code) == words
            || [&self.name, &self.former]
                .iter()
                .any(|name| key(name).contains(&words))
    }

    /// The page to open for a search, and what it receives: the page without criteria when the search has none.
    pub fn link(&self, query: &Query) -> Link {
        // The lists of the sites have the straight apostrophe: "L'Arbresle".
        let query = &Query {
            place: query.place.replace('’', "'"),
            ..query.clone()
        };
        fill_with(&self.url, query, &self.kinds).unwrap_or_else(|| Link {
            url: match self.page.as_str() {
                "" => self.url.split('?').next().unwrap_or_default(),
                page => page,
            }
            .to_owned(),
            sent: Vec::new(),
            kinds: Vec::new(),
        })
    }
}

/// The table, read once.
pub fn table() -> &'static [Registers] {
    static READ: OnceLock<Vec<Registers>> = OnceLock::new();
    READ.get_or_init(|| {
        super::csv(TABLE)
            .into_iter()
            .skip(1)
            .filter_map(|row| {
                let [code, name, former, archives, url, kinds, page] =
                    <[String; 7]>::try_from(row).ok()?;
                Some(Registers {
                    code,
                    name,
                    former,
                    archives,
                    url,
                    kinds: Kinds::read(&kinds),
                    page,
                })
            })
            .collect()
    })
}

/// The code of the registers of Belgium, which are not those of a department.
const BELGIUM: &str = "BE";

/// The State Archives of Belgium: its search page asks for the commune.
fn belgium() -> &'static Registers {
    static READ: OnceLock<Registers> = OnceLock::new();
    READ.get_or_init(|| Registers {
        code: BELGIUM.to_owned(),
        name: "Belgique".to_owned(),
        former: String::new(),
        archives: "Archives de l'État en Belgique".to_owned(),
        url: "https://agatha.arch.be/".to_owned(),
        kinds: Kinds::default(),
        page: String::new(),
    })
}

/// Every registers Saga knows: the departments in their order, then Belgium.
pub fn all() -> impl Iterator<Item = &'static Registers> {
    table().iter().chain(std::iter::once(belgium()))
}

/// The regions of France, today's and those before 2016: a title may end with one.
const REGIONS: [&str; 32] = [
    "Alsace",
    "Aquitaine",
    "Auvergne",
    "Auvergne-Rhône-Alpes",
    "Basse-Normandie",
    "Bourgogne",
    "Bourgogne-Franche-Comté",
    "Bretagne",
    "Centre",
    "Centre-Val de Loire",
    "Champagne-Ardenne",
    "Corse",
    "Franche-Comté",
    "Grand Est",
    "Haute-Normandie",
    "Hauts-de-France",
    "Île-de-France",
    "Languedoc-Roussillon",
    "Limousin",
    "Lorraine",
    "Midi-Pyrénées",
    "Nord-Pas-de-Calais",
    "Normandie",
    "Nouvelle-Aquitaine",
    "Occitanie",
    "Pays de la Loire",
    "Picardie",
    "Poitou-Charentes",
    "Provence-Alpes-Côte d'Azur",
    "PACA",
    "Rhône-Alpes",
    "DOM-TOM",
];

fn is_france(name: &str) -> bool {
    matches!(key(name).as_str(), "france" | "fr" | "fra")
}

fn is_belgium(name: &str) -> bool {
    matches!(
        key(name).as_str(),
        "belgique" | "belgie" | "belgium" | "belgien" | "bel"
    )
}

fn is_region(name: &str) -> bool {
    let name = key(name);
    REGIONS.iter().any(|region| key(region) == name)
}

/// The department of a name, today's or a former one.
fn by_name(name: &str) -> Option<&'static Registers> {
    let name = key(name);
    if name.is_empty() {
        return None;
    }
    table()
        .iter()
        .find(|r| key(&r.name) == name || key(&r.former) == name)
}

/// The department of a code: its own, or the one an INSEE or postal code starts with.
fn by_code(code: &str) -> Option<&'static Registers> {
    let code = code.trim().to_uppercase();
    let own = match code.len() {
        2 | 3 => code.as_str(),
        5 if code.starts_with("97") => code.get(..3)?,
        5 => code.get(..2)?,
        _ => return None,
    };
    table().iter().find(|r| r.code == own)
}

/// The registers of names from the smallest to the largest, and of the codes beside them. Nothing for a place that may be in another country: Vienna is not in the Vienne.
fn of_names(names: &[String], codes: &[String]) -> Option<&'static Registers> {
    let last = names.last();
    if last.is_some_and(|name| is_belgium(name)) {
        return Some(belgium());
    }
    let in_france =
        last.is_none_or(|name| is_france(name) || is_region(name) || by_name(name).is_some());
    if !in_france {
        return None;
    }
    names
        .iter()
        .find_map(|name| by_name(name))
        .or_else(|| codes.iter().find_map(|code| by_code(code)))
}

/// The registers of `commune`, inside the places `around` it. The name of a commune says nothing of its department, as Vienne is in Isère; but for Paris, which is both, and for a place that `is_department` itself.
fn of_commune(
    commune: &str,
    is_department: bool,
    mut around: Vec<String>,
    codes: &[String],
) -> Option<&'static Registers> {
    if is_department || by_name(commune).is_some_and(|registers| registers.code == "75") {
        around.insert(0, commune.to_owned());
    }
    of_names(&around, codes)
}

/// Where the records of an event are.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Found {
    /// The name of the commune; empty without a place.
    pub commune: String,
    pub registers: Option<&'static Registers>,
}

fn name_of(place: &Place) -> String {
    let name = place.get_name().get_value();
    if name.is_empty() {
        place.get_title().to_owned()
    } else {
        name.to_owned()
    }
}

/// Whether a place is smaller than a commune.
fn is_small(place: &Place) -> bool {
    matches!(
        place.get_type().value(),
        PlaceType::LOCALITY
            | PlaceType::HAMLET
            | PlaceType::FARM
            | PlaceType::BUILDING
            | PlaceType::STREET
            | PlaceType::NUMBER
            | PlaceType::NEIGHBORHOOD
            | PlaceType::PARISH
    )
}

/// The commune of a place and the archives of its registers: read up the places that enclose it, or in the title of a place that nothing encloses ("Laon, 02408, Aisne, Picardie, France").
pub fn of_place(db: &dyn ReadDb, handle: &str) -> Result<Found, DbError> {
    let mut chain: Vec<Place> = Vec::new();
    let mut visited: Vec<String> = Vec::new();
    let mut next = Some(handle.to_owned());
    while let Some(handle) = next.take() {
        if visited.contains(&handle) || !db.has_place_handle(&handle) {
            break;
        }
        let place = db.get_place_from_handle(&handle)?;
        visited.push(handle);
        next = place
            .get_placeref_list()
            .first()
            .and_then(|placeref| placeref.r#ref.clone());
        chain.push(place);
    }
    let Some(first) = chain.first() else {
        return Ok(Found::default());
    };
    if chain.len() == 1 {
        let Some(Parsed {
            commune,
            mut codes,
            context,
            ..
        }) = split_title(&name_of(first))
        else {
            return Ok(Found::default());
        };
        codes.push(first.get_code().to_owned());
        return Ok(Found {
            registers: of_commune(&commune, false, context, &codes),
            commune,
        });
    }
    let at = chain.iter().position(|place| !is_small(place)).unwrap_or(0);
    let names: Vec<String> = chain[at + 1..].iter().map(name_of).collect();
    let codes: Vec<String> = chain[at..]
        .iter()
        .map(|place| place.get_code().to_owned())
        .collect();
    let commune = name_of(&chain[at]);
    let department = chain[at].get_type().value() == PlaceType::DEPARTMENT;
    Ok(Found {
        registers: of_commune(&commune, department, names, &codes),
        commune,
    })
}
