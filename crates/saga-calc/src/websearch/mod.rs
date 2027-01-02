//! Searches on other websites, filled in from the tree and opened in the browser: a Saga addition, Gramps has nothing like it in its core (`port/notes.md`, M9; the user's design of 2026-12-27).
//!
//! A [`Site`] is an address with keys, `https://example.org/?name=%(surname)s`. The files of sites have the format of WebSearch, an addon of Gramps (https://github.com/jurchello/WebSearch), so that its lists can be read here. [`Site::link`] fills an address in with a [`Query`], and says what the site receives: the user sees it before opening anything. Saga itself sends no request and reads no answer.
//!
//! The registers of the French departments are not searched by name: [`registers`] gives the page of the archives of a place.

mod geneanet;
pub mod registers;
mod seine_maritime;
mod spelling;
pub mod store;

use std::borrow::Cow;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use saga_date::Date;
use saga_date::date::Modifier;
use saga_db::DbError;
use saga_model::baseobj::Handle;
use saga_model::event::Event;
use saga_model::eventtype::EventType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;
use serde_json::json;

use self::spelling::{Kinds, Spelling};
use crate::ReadDb;
use crate::utils_db::{get_birth_or_fallback, get_death_or_fallback, get_marriage_or_fallback};

/// Saga's own list.
const SITES: &str = include_str!("sites.csv");

/// The first line of a file of sites.
const HEADER: [&str; 5] = ["Navigation type", "Title", "Is enabled", "URL", "Comment"];

/// What a search is about: it tells which years the keys `birth_year…`, `marriage_year…` and `death_year…` take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
    /// The whole life: from the birth to the death.
    #[default]
    Life,
    Birth,
    Marriage,
    Death,
    /// Another event.
    Other,
}

/// What a search is made of, as the user sees it. An empty text is not sent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Query {
    pub scope: Scope,
    pub surname: String,
    pub given: String,
    pub place: String,
    pub from: String,
    pub to: String,
    /// The department and the country of `place`, "Aisne, France", when Saga recognises them; for the whole life, those of the birth.
    pub department: String,
    /// For the whole life, the last year the birth may have, of which `from` is the first.
    pub birth_to: String,
    /// The number of the person in the tree of FamilySearch.
    pub familysearch: String,
    /// The language of the interface, "fr".
    pub language: String,
}

/// A part of a [`Query`] that a site receives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    Surname,
    Given,
    Place,
    From,
    To,
    FamilySearch,
    /// The kind of register, from what the search is about.
    RegisterKind,
    /// The first of the given names.
    FirstGiven,
    Department,
    /// A little before the first year of the event.
    AroundFrom,
    /// A little after its last year.
    AroundTo,
}

/// How far [`Field::AroundFrom`] and [`Field::AroundTo`] are from the years of the event: a search the user saw work (2026-12-29).
const AROUND: i64 = 2;

/// A year moved by some; empty when the text is not a year.
fn moved(year: &str, by: i64) -> String {
    year.trim()
        .parse()
        .ok()
        .and_then(|year: i64| year.checked_add(by))
        .filter(|year| *year > 0)
        .map(|year| year.to_string())
        .unwrap_or_default()
}

impl Query {
    pub fn field(&self, field: Field) -> Cow<'_, str> {
        let text: &str = match field {
            Field::Surname => &self.surname,
            Field::Given => &self.given,
            Field::Place => &self.place,
            Field::From => &self.from,
            Field::To => &self.to,
            Field::FamilySearch => &self.familysearch,
            Field::FirstGiven => self
                .given
                .split(|c: char| c.is_whitespace() || c == ',')
                .find(|name| !name.is_empty())
                .unwrap_or_default(),
            Field::Department => &self.department,
            Field::AroundFrom => return moved(&self.from, -AROUND).into(),
            Field::AroundTo => {
                let last = match self.scope {
                    // `to` is the death.
                    Scope::Life if self.birth_to.is_empty() => &self.from,
                    Scope::Life => &self.birth_to,
                    _ => &self.to,
                };
                return moved(last, AROUND).into();
            }
            // The usual words, which are not translated; a site may have its own ([`Kinds`]).
            Field::RegisterKind => spelling::usual_kind(self.scope),
        };
        text.trim().into()
    }

    /// The search with the texts the user changed. What the tree told of the former place and of the former year goes with them.
    pub fn edited(
        &self,
        surname: String,
        given: String,
        place: String,
        from: String,
        to: String,
    ) -> Query {
        let mut query = self.clone();
        if place.trim() != self.place.trim() {
            query.department.clear();
        }
        if from.trim() != self.from.trim() {
            query.birth_to.clear();
        }
        Query {
            surname,
            given,
            place,
            from,
            to,
            ..query
        }
    }

    /// The parts of the name that have a value, in the order they are said.
    fn name_fields(&self) -> impl Iterator<Item = Field> + '_ {
        [Field::Given, Field::Surname]
            .into_iter()
            .filter(|field| !self.field(*field).is_empty())
    }

    /// "Jean Moreau", or the only part of the name there is.
    pub fn full_name(&self) -> String {
        self.name_fields()
            .map(|field| self.field(field))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// What a key of an address stands for.
enum Key {
    Field(Field),
    /// The commune, as a site writes it.
    Place(Spelling),
    /// The full name in the parameter `q` of Retronews.
    Retronews,
    /// A parameter of Geneanet.
    Geneanet(geneanet::Part),
    /// A parameter of the archives of the Seine-Maritime.
    SeineMaritime(seine_maritime::Part),
    /// Known, but without a value in this search.
    Empty,
    Language,
}

/// What `name` stands for in a search about `scope`; `None` for a key Saga does not know.
///
/// The keys are those WebSearch has for people and places, and those of Saga: `year_from`, `year_to`, the years of the search whatever it is about, `place`, which WebSearch has for places only, `register_kind`, what French archives call the registers of the event, `given_first`, `birth_department` and the years `birth_around_from` and `birth_around_to`, two years wider than the event, with the same for the marriage and the death, `year_around_from` and `year_around_to`, as wide, whatever the search is about, `Retronews.query` ([`retronews`]) and those of [`geneanet`] and [`seine_maritime`]. `place_article_last` and its like are the commune in the [`Spelling`] of a site. The names of the middle names (`middle`) are in `given`, as WebSearch leaves them by default.
fn key(name: &str, scope: Scope) -> Option<Key> {
    use Scope::{Birth, Death, Life, Marriage};
    let when = |scopes: &[Scope], field| {
        Some(if scopes.contains(&scope) {
            Key::Field(field)
        } else {
            Key::Empty
        })
    };
    match name {
        "surname" => Some(Key::Field(Field::Surname)),
        "given" => Some(Key::Field(Field::Given)),
        "given_first" => Some(Key::Field(Field::FirstGiven)),
        "place" => Some(Key::Field(Field::Place)),
        "place_article_last" => Some(Key::Place(Spelling::ArticleLast)),
        "place_without_article" => Some(Key::Place(Spelling::WithoutArticle)),
        "place_accented_capitals" => Some(Key::Place(Spelling::AccentedCapitals)),
        "place_capitals" => Some(Key::Place(Spelling::Capitals)),
        "place_capitals_article_last" => Some(Key::Place(Spelling::CapitalsArticleLast)),
        "Retronews.query" => Some(Key::Retronews),
        "year_from" => Some(Key::Field(Field::From)),
        "year_to" => Some(Key::Field(Field::To)),
        "year_around_from" => Some(Key::Field(Field::AroundFrom)),
        "year_around_to" => Some(Key::Field(Field::AroundTo)),
        "birth_year" | "birth_year_from" => when(&[Life, Birth], Field::From),
        // The birth in a search on the whole life is one year, the first.
        "birth_year_to" if scope == Life => Some(Key::Field(Field::From)),
        "birth_year_to" => when(&[Birth], Field::To),
        "death_year" | "death_year_to" => when(&[Life, Death], Field::To),
        "death_year_from" if scope == Life => Some(Key::Field(Field::To)),
        "death_year_from" => when(&[Death], Field::From),
        "marriage_year" | "marriage_year_from" => when(&[Marriage], Field::From),
        "marriage_year_to" => when(&[Marriage], Field::To),
        "birth_place" => when(&[Life, Birth], Field::Place),
        "death_place" => when(&[Death], Field::Place),
        "marriage_place" => when(&[Marriage], Field::Place),
        "birth_department" => when(&[Life, Birth], Field::Department),
        "marriage_department" => when(&[Marriage], Field::Department),
        "death_department" => when(&[Death], Field::Department),
        "birth_around_from" => when(&[Life, Birth], Field::AroundFrom),
        "birth_around_to" => when(&[Life, Birth], Field::AroundTo),
        "marriage_around_from" => when(&[Marriage], Field::AroundFrom),
        "marriage_around_to" => when(&[Marriage], Field::AroundTo),
        "death_around_from" => when(&[Death], Field::AroundFrom),
        "death_around_to" => when(&[Death], Field::AroundTo),
        "FamilySearch.personID" => Some(Key::Field(Field::FamilySearch)),
        "register_kind" => Some(Key::Field(Field::RegisterKind)),
        "locale" => Some(Key::Language),
        "middle" | "birth_root_place" | "death_root_place" | "birth_year_before"
        | "birth_year_after" | "death_year_before" | "death_year_after" => Some(Key::Empty),
        _ => geneanet::Part::of(name)
            .map(Key::Geneanet)
            .or_else(|| seine_maritime::Part::of(name).map(Key::SeineMaritime)),
    }
}

/// A piece of an address: text, or the name of a key.
enum Piece<'a> {
    Text(&'a str),
    Key(&'a str),
}

/// An address cut at its keys, `%(name)s`.
fn pieces(template: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find("%(") {
        let Some(end) = rest[start..].find(")s") else {
            break;
        };
        pieces.push(Piece::Text(&rest[..start]));
        pieces.push(Piece::Key(&rest[start + 2..start + end]));
        rest = &rest[start + end + 2..];
    }
    pieces.push(Piece::Text(rest));
    pieces
}

/// A value inside an address: every byte but the unreserved ones of RFC 3986 as `%XX`.
fn encoded(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// What Retronews reads in the parameter `q` of its search: a description in JSON, percent-encoded, then in Base64.
fn retronews(text: &str) -> String {
    let description = json!({
        "search": {
            "type": "simple",
            "criteria": {"searchText": text},
            "page": 0,
            "sort": "relevance",
        },
        "sort": "relevance",
    });
    STANDARD.encode(encoded(&description.to_string()))
}

/// The text of an address, where a list may leave spaces, quotes or accents that a browser would not take.
fn tidied(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii_graphic() && !"\"<>\\^`{|}".contains(c) {
            out.push(c);
        } else {
            out.push_str(&encoded(c.encode_utf8(&mut [0; 4])));
        }
    }
    out
}

/// Why an address cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BadAddress {
    /// It does not start with `https://` or `http://` and the name of a site.
    NotWeb,
    /// It has a key Saga does not know.
    UnknownKey(String),
}

/// An address filled in, and what the site receives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub url: String,
    /// Each part once, in the order of [`Field`].
    pub sent: Vec<Field>,
    /// The words sent for [`Field::RegisterKind`], when the site is asked for narrower ones than the usual.
    pub kinds: Vec<&'static str>,
}

/// A website, with the address of its search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    /// Its name, which no other site of the list has.
    pub name: String,
    pub url: String,
    /// Whether the user wants it proposed.
    pub enabled: bool,
    /// Whether the user added it; the others are Saga's.
    pub mine: bool,
    /// The comment of the file, kept as it is.
    pub comment: String,
}

/// Check an address before it is kept.
pub fn check(template: &str) -> Result<(), BadAddress> {
    let template = template.trim();
    let rest = template
        .strip_prefix("https://")
        .or_else(|| template.strip_prefix("http://"))
        .ok_or(BadAddress::NotWeb)?;
    let host = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    // A key in the name of the site would let a tree choose where the search goes.
    if host.is_empty() || host.contains(['%', '@']) || host.contains(char::is_whitespace) {
        return Err(BadAddress::NotWeb);
    }
    for piece in pieces(template) {
        if let Piece::Key(name) = piece
            && key(name, Scope::Life).is_none()
        {
            return Err(BadAddress::UnknownKey(name.to_owned()));
        }
    }
    Ok(())
}

/// Fill in `template`; `None` when it cannot be used, or when it has keys and the search has a value for none of them.
///
/// A parameter whose keys are all empty leaves the address: "a field left empty is not sent".
pub fn fill(template: &str, query: &Query) -> Option<Link> {
    fill_with(template, query, &Kinds::default())
}

/// [`fill`], with the words of a site for the kinds of record. A parameter is given once for each word when the site has several: "Baptêmes" and "Naissances".
fn fill_with(template: &str, query: &Query, kinds: &Kinds) -> Option<Link> {
    let template = template.trim();
    check(template).ok()?;
    let mut sent: Vec<Field> = Vec::new();
    let mut narrower = Vec::new();
    let mut keyed = false;
    // The text of a part of the address, or `None` when it has keys and no value.
    let mut part = |text: &str, kind: &str| -> Option<String> {
        let mut out = String::new();
        let (mut keys, mut values) = (0, 0);
        for piece in pieces(text) {
            match piece {
                Piece::Text(text) => out.push_str(&tidied(text)),
                Piece::Key(name) => {
                    keys += 1;
                    match key(name, query.scope)? {
                        Key::Field(Field::RegisterKind) if !kind.is_empty() => {
                            values += 1;
                            sent.push(Field::RegisterKind);
                            out.push_str(&encoded(kind));
                        }
                        Key::Field(Field::RegisterKind) => {}
                        Key::Place(spelling) if !query.field(Field::Place).is_empty() => {
                            values += 1;
                            sent.push(Field::Place);
                            out.push_str(&encoded(&spelling.of(&query.field(Field::Place))));
                        }
                        Key::Field(field) if !query.field(field).is_empty() => {
                            values += 1;
                            sent.push(field);
                            out.push_str(&encoded(&query.field(field)));
                        }
                        Key::Retronews if query.name_fields().next().is_some() => {
                            values += 1;
                            sent.extend(query.name_fields());
                            out.push_str(&encoded(&retronews(&query.full_name())));
                        }
                        Key::Geneanet(part) => {
                            let value = part.value(query);
                            if !value.is_empty() {
                                values += 1;
                                sent.extend(part.field());
                                out.push_str(&encoded(&value));
                            }
                        }
                        Key::SeineMaritime(part) => {
                            let value = part.value(query);
                            if !value.is_empty() {
                                values += 1;
                                sent.extend(part.fields());
                                // The name and its code are one thing to read.
                                narrower.extend(part.name(query).filter(|n| !narrower.contains(n)));
                                out.push_str(&encoded(&value));
                            }
                        }
                        Key::Language if !query.language.is_empty() => {
                            values += 1;
                            out.push_str(&encoded(&query.language));
                        }
                        _ => {}
                    }
                }
            }
        }
        keyed |= keys > 0;
        if keys > 0 && values == 0 {
            return None;
        }
        // "Jean+" when the second of two names is empty.
        if values < keys {
            out.truncate(out.trim_end_matches('+').len());
        }
        Some(out)
    };
    let cut = template.find(['?', '#']).unwrap_or(template.len());
    let words = kinds.of(query.scope);
    let first = words.first().copied().unwrap_or_default();
    let mut url = part(&template[..cut], first)?;
    if cut < template.len() {
        let parameters: Vec<String> = template[cut + 1..]
            .split('&')
            .flat_map(|text| {
                let asks = pieces(text)
                    .iter()
                    .any(|piece| matches!(piece, Piece::Key("register_kind")));
                let words = if asks && !words.is_empty() {
                    &words[..]
                } else {
                    &[""]
                };
                words
                    .iter()
                    .filter_map(|word| part(text, word))
                    .collect::<Vec<_>>()
            })
            .collect();
        url.push_str(&template[cut..=cut]);
        url.push_str(&parameters.join("&"));
    }
    if keyed && sent.is_empty() {
        return None;
    }
    sent.sort_unstable();
    sent.dedup();
    Some(Link {
        url,
        sent,
        kinds: narrower,
    })
}

impl Site {
    /// [`fill`] its address.
    pub fn link(&self, query: &Query) -> Option<Link> {
        fill(&self.url, query)
    }

    /// [`takes`] of its address.
    pub fn takes(&self) -> Vec<Field> {
        takes(&self.url)
    }
}

/// The parts of a search an address has keys for, whatever the search is about.
pub fn takes(template: &str) -> Vec<Field> {
    let mut fields: Vec<Field> = pieces(template)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Text(_) => None,
            Piece::Key(name) => Some(name),
        })
        .flat_map(|name| {
            [Scope::Life, Scope::Marriage, Scope::Death]
                .into_iter()
                .flat_map(|scope| match key(name, scope) {
                    Some(Key::Field(field)) => vec![field],
                    Some(Key::Place(_)) => vec![Field::Place],
                    Some(Key::Retronews) => vec![Field::Surname, Field::Given],
                    Some(Key::Geneanet(part)) => part.field().into_iter().collect(),
                    Some(Key::SeineMaritime(part)) => part.fields().to_vec(),
                    _ => Vec::new(),
                })
        })
        .collect();
    fields.sort_unstable();
    fields.dedup();
    fields
}

/// The rows of a CSV text: fields between commas, those with a comma or a quote between quotes.
fn csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if field.trim().is_empty() => {
                field.clear();
                quoted = true;
            }
            ',' if !quoted => row.push(std::mem::take(&mut field)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.retain(|row| row.iter().any(|field| !field.trim().is_empty()));
    rows
}

/// The sites of a file, and the number of its lines that Saga has no use for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SiteList {
    pub sites: Vec<Site>,
    pub left_out: usize,
}

/// Read a file of sites. The lines about something else than people and places (families, sources…), and those whose address cannot be used, are left out and counted.
pub fn read_sites(text: &str, mine: bool) -> SiteList {
    let mut list = SiteList::default();
    for row in csv(text) {
        let field = |index: usize| row.get(index).map(|f| f.trim()).unwrap_or_default();
        if field(0).eq_ignore_ascii_case(HEADER[0]) {
            continue;
        }
        let usable = field(0)
            .split(',')
            .any(|kind| matches!(kind.trim(), "People" | "Places" | "*"));
        if !usable || field(1).is_empty() || check(field(3)).is_err() {
            list.left_out += 1;
            continue;
        }
        let site = Site {
            name: field(1).to_owned(),
            url: field(3).to_owned(),
            enabled: !matches!(field(2), "0" | "False" | "false"),
            mine,
            comment: field(4).to_owned(),
        };
        add(&mut list.sites, site);
    }
    list
}

/// Write a file of sites, in the format [`read_sites`] reads.
pub fn write_sites(sites: &[Site]) -> String {
    let quoted = |text: &str| {
        if text.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            text.to_owned()
        }
    };
    let mut out = HEADER.join(",");
    out.push('\n');
    for site in sites {
        let enabled = if site.enabled { "1" } else { "0" };
        let row = ["People", &site.name, enabled, &site.url, &site.comment];
        out.push_str(&row.map(quoted).join(","));
        out.push('\n');
    }
    out
}

/// Add a site to a list under a name no other has: "Geneanet (2)" beside "Geneanet". A site with the address of another is not added.
pub fn add(sites: &mut Vec<Site>, mut site: Site) -> bool {
    if sites.iter().any(|other| other.url == site.url) {
        return false;
    }
    site.name = free_name(sites, &site.name);
    sites.push(site);
    true
}

/// `name`, or `name` with a number when a site of the list has it.
pub fn free_name(sites: &[Site], name: &str) -> String {
    let taken = |name: &str| sites.iter().any(|site| site.name == name);
    if !taken(name) {
        return name.to_owned();
    }
    let mut number = 2;
    while taken(&format!("{name} ({number})")) {
        number += 1;
    }
    format!("{name} ({number})")
}

/// Saga's own sites.
pub fn saga_sites() -> Vec<Site> {
    read_sites(SITES, false).sites
}

// ---- What to search ---------------------------------------------------------

/// Something to search about a person: their whole life, or the record of an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    /// The event; `None` for the whole life.
    pub event: Option<Handle>,
    /// Its type; `None` for the whole life.
    pub kind: Option<EventType>,
    pub query: Query,
    /// The archives that keep the registers of the place, when Saga knows them.
    pub registers: Option<&'static registers::Registers>,
}

/// Whether a person can be searched on other sites: not someone who may be alive (user's decision, 2026-12-27). A person whose tree does not tell counts as alive.
pub fn searchable(db: &dyn ReadDb, person: &Person) -> bool {
    crate::alive::probably_alive(person, db, None, 0, None, None, None)
        .is_ok_and(|alive| !alive.alive)
}

/// The first and last years of a date: one year for a plain date, the span the calculations take for "about", "before" and "after".
fn years(date: &Date) -> (String, String) {
    if !date.is_valid() || date.get_year() == 0 {
        return Default::default();
    }
    let (start, stop) = match date.get_modifier() {
        Modifier::None => {
            let year = date
                .to_calendar("gregorian")
                .map_or_else(|_| date.get_year(), |date| date.get_year());
            (year, year)
        }
        _ => {
            let (start, stop) = date.get_start_stop_range();
            (start.0, stop.0)
        }
    };
    let text = |year: i64| {
        if year > 0 {
            year.to_string()
        } else {
            String::new()
        }
    };
    (text(start), text(stop))
}

fn scope_of(event: &Event) -> Scope {
    match event.get_type().value() {
        EventType::BIRTH | EventType::BAPTISM | EventType::CHRISTEN => Scope::Birth,
        EventType::MARRIAGE => Scope::Marriage,
        EventType::DEATH | EventType::BURIAL | EventType::CREMATION => Scope::Death,
        _ => Scope::Other,
    }
}

/// What can be searched about a person: the whole life first, then the birth, the marriages and the death the tree has, with their fallbacks, and `event` when it is another one.
pub fn subjects(
    db: &dyn ReadDb,
    person: &Person,
    event: Option<&str>,
    language: &str,
) -> Result<Vec<Subject>, DbError> {
    let name = person.get_primary_name();
    let base = Query {
        surname: name.get_surname(),
        given: name.get_first_name().to_owned(),
        familysearch: person
            .attribute_list
            .iter()
            .find(|a| {
                matches!(
                    a.r#type.xml_str().as_str(),
                    "_FSFTID" | "FamilySearch.personID"
                )
            })
            .map(|a| a.value.clone())
            .unwrap_or_default(),
        language: language.to_owned(),
        ..Query::default()
    };
    let of = |event: &Event| -> Result<Subject, DbError> {
        let (from, to) = years(&event.date);
        let found = registers::of_place(db, &event.place)?;
        Ok(Subject {
            event: event.handle.clone(),
            kind: Some(event.get_type().clone()),
            query: Query {
                scope: scope_of(event),
                place: found.commune,
                department: found
                    .registers
                    .and_then(registers::Registers::department)
                    .unwrap_or_default(),
                from,
                to,
                ..base.clone()
            },
            registers: found.registers,
        })
    };
    let birth = get_birth_or_fallback(db, person, None)?.map(|b| b.event);
    let death = get_death_or_fallback(db, person, None)?.map(|d| d.event);
    let mut events: Vec<Event> = birth.into_iter().collect();
    for handle in &person.family_list {
        if db.has_family_handle(handle) {
            let family = db.get_family_from_handle(handle)?;
            events.extend(get_marriage_or_fallback(db, &family, None)?.map(|m| m.event));
        }
    }
    events.extend(death);
    if let Some(handle) = event.filter(|h| db.has_event_handle(h))
        && !events.iter().any(|e| e.handle.as_deref() == Some(handle))
    {
        events.push(db.get_event_from_handle(handle)?);
    }
    let events: Vec<Subject> = events.iter().map(of).collect::<Result<_, _>>()?;
    let born = events.iter().find(|s| s.query.scope == Scope::Birth);
    let dead = events.iter().rev().find(|s| s.query.scope == Scope::Death);
    // The place of the whole life is the one it starts in, else the first known.
    let home = born
        .into_iter()
        .chain(&events)
        .find(|s| !s.query.place.is_empty());
    let life = Subject {
        event: None,
        kind: None,
        query: Query {
            scope: Scope::Life,
            place: home.map(|s| s.query.place.clone()).unwrap_or_default(),
            from: born.map(|s| s.query.from.clone()).unwrap_or_default(),
            to: dead.map(|s| s.query.to.clone()).unwrap_or_default(),
            department: born.map(|s| s.query.department.clone()).unwrap_or_default(),
            birth_to: born.map(|s| s.query.to.clone()).unwrap_or_default(),
            ..base.clone()
        },
        registers: home.and_then(|s| s.registers),
    };
    Ok(std::iter::once(life).chain(events).collect())
}
