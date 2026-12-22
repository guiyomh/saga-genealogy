//! Normalise places: a Saga addition, Gramps has no such tool (`port/plans/normalize-places.md`, `port/notes.md`).
//!
//! Flat places, whose name holds a whole location ("Benay, 02066, Aisne, Picardie, France"), become a hierarchy of places, each with its type: country, region, department or province, commune, lieu-dit. The communes are found on Wikidata ([`super::wikidata`]), which gives their official name, code, coordinates and the dated places that enclose them; the places that turn out to be one place are merged, as Gramps' `MergePlaceQuery` merges two places.
//!
//! The run has four steps. [`collect`] reads the flat places of the tree; [`resolve`] looks their communes up, without the tree, so that it may run on another thread; [`build_plan`] computes what would change, without writing anything; [`apply`] writes exactly the plan, in one undoable transaction. [`NormalizePlan::without`] leaves out communes or places.

use std::collections::{BTreeMap, HashMap, HashSet};

use icu_normalizer::DecomposingNormalizerBorrowed;
use saga_date::Date;
use saga_date::date::{DateVal, Modifier, SetArgs};
use saga_db::DbError;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_db::txn::DbTxn;
use saga_model::baseobj::Handle;
use saga_model::grampstype::GrampsType;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::url::Url;
use saga_model::urltype::UrlType;

use super::normalizesources::Existing;
use super::wikidata::{Entity, LookupError, LookupStatus, PlaceLookup, Rank, Stage, Ymd};
use crate::merge::{MergeError, replace_reference};

// ---- Splitting a flat title -------------------------------------------------

/// The comparison key of a name: lower case, without accents, spaces or punctuation, "St" and "Ste" read as "Saint" and "Sainte".
pub fn key(text: &str) -> String {
    let decomposed = DecomposingNormalizerBorrowed::new_nfkd().normalize(text);
    let lower: String = decomposed
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .flat_map(char::to_lowercase)
        .collect();
    lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| match word {
            "st" => "saint",
            "ste" => "sainte",
            word => word,
        })
        .collect()
}

/// A field that is a code: two digits (a French département), four (a Belgian postal code) or five (an INSEE or postal code, `2A`/`2B` in Corsica).
pub fn is_code(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digits = |b: &[u8]| b.iter().all(u8::is_ascii_digit);
    match bytes.len() {
        2 | 4 => digits(bytes),
        5 => {
            digits(bytes)
                || (bytes[0] == b'2' && matches!(bytes[1], b'A' | b'B') && digits(&bytes[2..]))
        }
        _ => false,
    }
}

/// A code that names a commune (four or five characters), not a département.
fn is_commune_code(text: &str) -> bool {
    is_code(text) && text.len() >= 4
}

/// Spaces collapsed, and the punctuation around taken off.
fn clean(text: &str) -> String {
    text.trim_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '-' | ',' | ';' | ':'))
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// A field split on its dashes that have a space on one side at least ("La Gravelle - Rouans", "Noyeux- Saint-Hilaire"): a hyphen inside a name ("Sainte-Pazanne") does not split.
fn split_dashes(field: &str) -> Vec<String> {
    let chars: Vec<char> = field.chars().collect();
    let mut parts = Vec::new();
    let mut current = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let dash = matches!(c, '-' | '–' | '—');
        let before = i > 0 && chars[i - 1].is_whitespace();
        let after = chars.get(i + 1).is_some_and(|c| c.is_whitespace());
        if dash && (before || after) {
            parts.push(clean(&current));
            current.clear();
        } else {
            current.push(c);
        }
    }
    parts.push(clean(&current));
    parts.retain(|p| !p.is_empty());
    parts
}

/// What a flat title says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parsed {
    /// The lieux-dits, the innermost first: "la métairie - La Boulonnière - Saint-Même-le-Tenu" gives `["la métairie", "La Boulonnière"]`.
    pub localities: Vec<String>,
    /// The commune, as written.
    pub commune: String,
    /// The codes, in order.
    pub codes: Vec<String>,
    /// The other fields (département, region, country, what was in brackets), in order.
    pub context: Vec<String>,
}

impl Parsed {
    /// The reading where the commune is the first field of the context, and the commune read first a lieu-dit inside it: "Kerouzic, Plouray, 56, Morbihan" read as the lieu-dit Kerouzic of Plouray.
    pub fn shifted(&self) -> Option<Parsed> {
        let next = self.context.first()?;
        let mut localities = self.localities.clone();
        localities.push(self.commune.clone());
        Some(Parsed {
            localities,
            commune: next.clone(),
            codes: self.codes.clone(),
            context: self.context[1..].to_vec(),
        })
    }
}

/// Split a flat title: fields on commas (and the `..` and `;` met in real trees), what is in brackets as context, codes apart, lieux-dits on dashes. The commune is the last field before the first commune code, or else the first field. `None` when no name is left.
pub fn split_title(text: &str) -> Option<Parsed> {
    let text = text.replace("..", ",").replace(';', ",");
    let mut plain = String::new();
    let mut bracketed = Vec::new();
    let mut inner = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '(' => {
                depth += 1;
                if depth == 1 {
                    plain.push(',');
                } else {
                    inner.push(c);
                }
            }
            ')' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    bracketed.extend(inner.split(',').map(clean).filter(|f| !f.is_empty()));
                    inner.clear();
                    plain.push(',');
                } else {
                    inner.push(c);
                }
            }
            _ if depth > 0 => inner.push(c),
            _ => plain.push(c),
        }
    }
    bracketed.extend(inner.split(',').map(clean).filter(|f| !f.is_empty()));
    // (is a code, text)
    let mut fields: Vec<(bool, String)> = Vec::new();
    for raw in plain.split(',') {
        let field = clean(raw);
        if field.is_empty() {
            continue;
        }
        if is_code(&field) {
            fields.push((true, field));
            continue;
        }
        // A code after the name: "Saint-Tugdual 56238".
        if let Some((head, tail)) = field.rsplit_once(' ')
            && is_code(tail)
            && !clean(head).is_empty()
        {
            fields.push((false, clean(head)));
            fields.push((true, tail.to_owned()));
            continue;
        }
        fields.push((false, field));
    }
    let codes: Vec<String> = fields.iter().filter(|f| f.0).map(|f| f.1.clone()).collect();
    let names: Vec<&String> = fields.iter().filter(|f| !f.0).map(|f| &f.1).collect();
    if names.is_empty() {
        return None;
    }
    let before = match fields.iter().position(|f| f.0 && is_commune_code(&f.1)) {
        Some(at) => fields[..at].iter().filter(|f| !f.0).count().max(1),
        None => 1,
    };
    let before = before.min(names.len());
    let mut context: Vec<String> = names[before..].iter().map(|s| (*s).clone()).collect();
    context.extend(bracketed);
    let mut localities = Vec::new();
    for field in &names[..before - 1] {
        localities.extend(split_dashes(field));
    }
    let mut last = split_dashes(names[before - 1]);
    let commune = last.pop()?;
    localities.extend(last);
    Some(Parsed {
        localities,
        commune,
        codes,
        context,
    })
}

// ---- Reading the tree ---------------------------------------------------------

/// A flat place of the tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Original {
    pub place: Existing,
    /// Its name (its title when it has no name).
    pub text: String,
    /// The number of objects that refer to it.
    pub refs: usize,
}

/// A flat place and what its title says.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub original: Original,
    pub parsed: Parsed,
}

/// The flat places of the tree, and the places of an earlier run.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Collected {
    pub candidates: Vec<Candidate>,
    /// Flat places whose title gives no name.
    pub unreadable: Vec<Original>,
    /// The places that hold a Wikidata link, by item: an earlier run made them.
    pub by_item: BTreeMap<String, Existing>,
}

/// The address of a Wikidata item, as the places of a run hold it.
pub const WIKIDATA_URL: &str = "https://www.wikidata.org/wiki/";

/// The item a place's Wikidata link names.
fn item_of(place: &Place) -> Option<String> {
    place.urls.iter().find_map(|url| {
        url.path
            .strip_prefix(WIKIDATA_URL)
            .filter(|id| id.starts_with('Q'))
            .map(str::to_owned)
    })
}

/// Read the tree: the places that are in no hierarchy (no enclosing place, enclosing none) and hold no Wikidata link, and the places that hold one.
pub fn collect(db: &DbGeneric) -> Result<Collected, DbError> {
    let mut collected = Collected::default();
    let mut places: Vec<Place> = db.iter_objects::<Place>().collect::<Result<_, _>>()?;
    places.sort_by(|a, b| a.gramps_id.cmp(&b.gramps_id));
    for place in &places {
        let handle = place.handle.clone().unwrap_or_default();
        let me = Existing {
            handle: handle.clone(),
            gramps_id: place.gramps_id.clone().unwrap_or_default(),
        };
        if let Some(item) = item_of(place) {
            collected.by_item.entry(item).or_insert(me);
            continue;
        }
        if !place.placeref_list.is_empty() {
            continue;
        }
        let backlinks = db.find_backlink_handles(&handle, None);
        if backlinks.iter().any(|(class, _)| class == "Place") {
            continue;
        }
        let text = if place.name.value.trim().is_empty() {
            place.title.clone()
        } else {
            place.name.value.clone()
        };
        let original = Original {
            place: me,
            text: text.clone(),
            refs: backlinks.len(),
        };
        match split_title(&text) {
            Some(parsed) => collected.candidates.push(Candidate { original, parsed }),
            None => collected.unreadable.push(original),
        }
    }
    Ok(collected)
}

// ---- Wikidata's classes -----------------------------------------------------------

/// A level of the hierarchy, from the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Country,
    Region,
    Department,
    Province,
    Commune,
    Municipality,
}

/// Countries: country, sovereign state.
const COUNTRY: &[&str] = &["Q6256", "Q3624078"];
/// Regions: region of France, region of Belgium.
const REGION: &[&str] = &["Q36784", "Q83057"];
/// French départements.
const DEPARTMENT: &[&str] = &["Q6465"];
/// Provinces of Belgium.
const PROVINCE: &[&str] = &["Q83116"];
/// French communes: commune, delegated commune, associated commune, former commune.
const COMMUNE: &[&str] = &["Q484170", "Q21869758", "Q666943", "Q112176968", "Q18821702"];
/// Other municipalities: of Belgium, section of a Belgian municipality, of the Netherlands, Germany, Switzerland, Italy, Spain, Luxembourg, and municipality in general.
const MUNICIPALITY: &[&str] = &[
    "Q493522", "Q2785216", "Q2039348", "Q262166", "Q70208", "Q747074", "Q2074737", "Q2919801",
    "Q15284",
];

/// The level of an item, if the hierarchy keeps it.
pub fn level(entity: &Entity) -> Option<Level> {
    [
        (COMMUNE, Level::Commune),
        (MUNICIPALITY, Level::Municipality),
        (DEPARTMENT, Level::Department),
        (PROVINCE, Level::Province),
        (REGION, Level::Region),
        (COUNTRY, Level::Country),
    ]
    .into_iter()
    .find(|(classes, _)| entity.is_a(classes))
    .map(|(_, level)| level)
}

/// The date a former place ceased to be one: every class the hierarchy keeps that it is an instance of has an end (`P582`), as the communes merged into another (Beauvais before 1943, Q84321409, replaced by Beauvais, Q174257). `None` for a current place.
pub fn former_until(entity: &Entity) -> Option<Ymd> {
    let kept: Vec<&str> = [COMMUNE, MUNICIPALITY, DEPARTMENT, PROVINCE, REGION, COUNTRY].concat();
    let claims: Vec<_> = entity
        .instance_of
        .iter()
        .filter(|c| c.rank != Rank::Deprecated && kept.contains(&c.item.as_str()))
        .collect();
    if claims.is_empty() || claims.iter().any(|c| c.end.is_none()) {
        return None;
    }
    claims.iter().filter_map(|c| c.end).max()
}

fn is_commune(entity: &Entity) -> bool {
    matches!(level(entity), Some(Level::Commune | Level::Municipality))
}

// ---- Looking up -------------------------------------------------------------------

/// What a commune was found to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// One item. `certain` when a code or the context confirmed it; `shifted` when it is the reading of [`Parsed::shifted`].
    Item {
        id: String,
        certain: bool,
        shifted: bool,
    },
    /// Several items fit equally.
    Ambiguous(Vec<String>),
    NotFound,
}

/// What the lookup found: an answer per candidate, in their order, and every item met.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Resolution {
    pub found: Vec<Found>,
    pub entities: HashMap<String, Entity>,
}

/// The languages names are searched in, the first first.
pub const SEARCH_LANGUAGES: [&str; 3] = ["fr", "nl", "en"];

struct Resolver<'a> {
    lookup: &'a mut dyn PlaceLookup,
    entities: HashMap<String, Entity>,
}

impl Resolver<'_> {
    /// The items of `ids` not fetched yet.
    fn fetch(&mut self, ids: &[String]) -> Result<(), LookupError> {
        let missing: Vec<String> = ids
            .iter()
            .filter(|id| !self.entities.contains_key(*id))
            .cloned()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        for entity in self.lookup.entities(&missing)? {
            self.entities.insert(entity.id.clone(), entity);
        }
        Ok(())
    }

    /// The items that enclose `ids`, to six levels up (`P131`, `P17`).
    fn fetch_up(&mut self, ids: &[String]) -> Result<(), LookupError> {
        let mut frontier: Vec<String> = ids.to_vec();
        let mut seen: HashSet<String> = HashSet::new();
        for _ in 0..6 {
            self.fetch(&frontier)?;
            let mut next = Vec::new();
            for id in &frontier {
                if !seen.insert(id.clone()) {
                    continue;
                }
                if let Some(entity) = self.entities.get(id) {
                    for claim in entity.located_in.iter().chain(&entity.country) {
                        if claim.rank != Rank::Deprecated && !seen.contains(&claim.item) {
                            next.push(claim.item.clone());
                        }
                    }
                }
            }
            if next.is_empty() {
                break;
            }
            frontier = next;
        }
        Ok(())
    }

    /// The names of every item that encloses `id`, as keys.
    fn ancestor_keys(&self, id: &str) -> HashSet<String> {
        let mut keys = HashSet::new();
        let mut frontier = vec![id.to_owned()];
        let mut seen = HashSet::new();
        for _ in 0..6 {
            let mut next = Vec::new();
            for id in frontier {
                if !seen.insert(id.clone()) {
                    continue;
                }
                let Some(entity) = self.entities.get(&id) else {
                    continue;
                };
                for claim in entity.located_in.iter().chain(&entity.country) {
                    if claim.rank == Rank::Deprecated {
                        continue;
                    }
                    if let Some(parent) = self.entities.get(&claim.item) {
                        keys.extend(parent.names().map(key));
                        for code in parent.codes.values().flatten() {
                            keys.insert(key(code));
                        }
                    }
                    next.push(claim.item.clone());
                }
            }
            frontier = next;
        }
        keys
    }

    /// The items an item is in, to six levels up.
    fn ancestor_ids(&self, id: &str) -> HashSet<String> {
        let mut ids = HashSet::new();
        let mut frontier = vec![id.to_owned()];
        for _ in 0..6 {
            let mut next = Vec::new();
            for id in frontier {
                let Some(entity) = self.entities.get(&id) else {
                    continue;
                };
                for claim in entity.located_in.iter().chain(&entity.country) {
                    if claim.rank != Rank::Deprecated && ids.insert(claim.item.clone()) {
                        next.push(claim.item.clone());
                    }
                }
            }
            frontier = next;
        }
        ids
    }

    /// Of items that bear the same name, the one to keep: a current place rather than a former one (a commune merged into its namesake), and a place rather than a part of it of the same name (the section Oostkamp of the municipality Oostkamp). The order is kept.
    fn prefer(&mut self, ids: Vec<String>) -> Result<Vec<String>, LookupError> {
        if ids.len() < 2 {
            return Ok(ids);
        }
        self.fetch_up(&ids)?;
        let names = |id: &String| -> HashSet<String> {
            self.entities
                .get(id)
                .map(|e| e.names().map(key).collect())
                .unwrap_or_default()
        };
        let keep: Vec<String> = ids
            .iter()
            .filter(|id| {
                let mine = names(id);
                let namesake = |other: &&String| *other != *id && !names(other).is_disjoint(&mine);
                let former = self.entities.get(*id).and_then(former_until).is_some();
                let current_namesake = ids.iter().filter(namesake).any(|other| {
                    self.entities
                        .get(other)
                        .is_some_and(|e| former_until(e).is_none())
                });
                let ancestors = self.ancestor_ids(id);
                let inside_namesake = ids.iter().filter(namesake).any(|o| ancestors.contains(o));
                !(former && current_namesake) && !inside_namesake
            })
            .cloned()
            .collect();
        Ok(if keep.is_empty() { ids } else { keep })
    }

    /// The communes among `ids` that bear the name `name`.
    fn named(&self, ids: &[String], name: &str) -> Vec<String> {
        let wanted = key(name);
        let mut out: Vec<String> = Vec::new();
        for id in ids {
            if let Some(entity) = self.entities.get(id)
                && is_commune(entity)
                && entity.names().any(|n| key(n) == wanted)
                && !out.contains(id)
            {
                out.push(id.clone());
            }
        }
        out
    }

    /// How well an item fits the context: the fields that name a place enclosing it, and a two-digit code that is its département.
    fn score(&self, id: &str, parsed: &Parsed) -> usize {
        let ancestors = self.ancestor_keys(id);
        let entity = self.entities.get(id);
        let mut score = parsed
            .context
            .iter()
            .filter(|field| ancestors.contains(&key(field)))
            .count();
        for code in &parsed.codes {
            if code.len() == 2
                && entity
                    .and_then(|e| e.code("P374"))
                    .is_some_and(|insee| insee.starts_with(code.as_str()))
            {
                score += 1;
            }
            if code.len() >= 4
                && entity.is_some_and(|e| {
                    e.codes
                        .get("P281")
                        .is_some_and(|postal| postal.iter().any(|p| p == code))
                })
            {
                score += 1;
            }
        }
        score
    }

    /// Choose among communes of the right name: the one the context fits best.
    fn choose(
        &mut self,
        ids: Vec<String>,
        parsed: &Parsed,
        shifted: bool,
    ) -> Result<Found, LookupError> {
        if ids.is_empty() {
            return Ok(Found::NotFound);
        }
        self.fetch_up(&ids)?;
        let ids = self.prefer(ids)?;
        let scored: Vec<(usize, String)> = ids
            .iter()
            .map(|id| (self.score(id, parsed), id.clone()))
            .collect();
        let best = scored.iter().map(|s| s.0).max().unwrap_or(0);
        let tops: Vec<String> = scored
            .into_iter()
            .filter(|s| s.0 == best)
            .map(|s| s.1)
            .collect();
        Ok(match tops.as_slice() {
            [one] => Found::Item {
                id: one.clone(),
                certain: best > 0
                    || parsed.context.is_empty() && ids.len() == 1 && !parsed.codes.is_empty(),
                shifted,
            },
            _ => Found::Ambiguous(tops),
        })
    }

    fn find(&mut self, parsed: &Parsed, shifted: bool) -> Result<Found, LookupError> {
        // A code: INSEE, NIS, then postal.
        for code in parsed.codes.iter().filter(|c| is_commune_code(c)) {
            for property in ["P374", "P1567"] {
                if code.len() != 5 {
                    continue;
                }
                let ids = self.lookup.by_code(property, code)?;
                self.fetch(&ids)?;
                let named = self.named(&ids, &parsed.commune);
                let named = self.prefer(named)?;
                if let [one] = named.as_slice() {
                    return Ok(Found::Item {
                        id: one.clone(),
                        certain: true,
                        shifted,
                    });
                }
            }
            let ids = self.lookup.by_code("P281", code)?;
            self.fetch(&ids)?;
            let named = self.named(&ids, &parsed.commune);
            let named = self.prefer(named)?;
            if let [one] = named.as_slice() {
                self.fetch_up(std::slice::from_ref(one))?;
                return Ok(Found::Item {
                    id: one.clone(),
                    certain: true,
                    shifted,
                });
            }
            if named.len() > 1 {
                return self.choose(named, parsed, shifted);
            }
        }
        // The name, in the first language that knows it.
        for language in SEARCH_LANGUAGES {
            let ids = self.lookup.by_name(&parsed.commune, language)?;
            self.fetch(&ids)?;
            let named = self.named(&ids, &parsed.commune);
            if !named.is_empty() {
                return self.choose(named, parsed, shifted);
            }
        }
        Ok(Found::NotFound)
    }
}

/// Look up the commune of each candidate; the same reading is asked once. `status` says the stage, the reading under way and how many are done; the lookup adds its requests and pauses to it.
pub fn resolve(
    candidates: &[Candidate],
    lookup: &mut dyn PlaceLookup,
    status: &LookupStatus,
) -> Result<Resolution, LookupError> {
    lookup.watch(status.clone());
    status.lock().stage = Stage::Codes;
    let mut resolver = Resolver {
        lookup,
        entities: HashMap::new(),
    };
    let signature = |p: &Parsed| {
        format!(
            "{}|{}|{}",
            key(&p.commune),
            p.codes.join(","),
            p.context
                .iter()
                .map(|c| key(c))
                .collect::<Vec<_>>()
                .join(",")
        )
    };
    let codes: Vec<String> = candidates
        .iter()
        .flat_map(|c| {
            c.parsed
                .codes
                .iter()
                .filter(|code| is_commune_code(code))
                .cloned()
        })
        .collect();
    resolver.lookup.prefetch_codes(&codes)?;
    // The items of every code, and what encloses them, at once: a few requests of fifty items instead of some for each place.
    let mut coded: Vec<String> = Vec::new();
    for code in &codes {
        for property in ["P374", "P1567", "P281"] {
            if property != "P281" && code.len() != 5 {
                continue;
            }
            coded.extend(resolver.lookup.by_code(property, code)?);
        }
    }
    coded.sort();
    coded.dedup();
    status.lock().stage = Stage::Enclosing;
    resolver.fetch_up(&coded)?;
    let mut memo: HashMap<String, Found> = HashMap::new();
    let total = candidates
        .iter()
        .map(|c| signature(&c.parsed))
        .collect::<HashSet<_>>()
        .len();
    {
        let mut state = status.lock();
        state.stage = Stage::Communes;
        state.total = total;
    }
    let mut found = Vec::new();
    for candidate in candidates {
        let sig = signature(&candidate.parsed);
        if let Some(known) = memo.get(&sig) {
            found.push(known.clone());
            continue;
        }
        status.lock().current = candidate.parsed.commune.clone();
        let mut answer = resolver.find(&candidate.parsed, false)?;
        if matches!(answer, Found::NotFound)
            && let Some(shifted) = candidate.parsed.shifted()
        {
            let other = resolver.find(&shifted, true)?;
            if matches!(other, Found::Item { .. }) {
                answer = other;
            }
        }
        if let Found::Item { id, .. } = &answer {
            resolver.fetch_up(std::slice::from_ref(id))?;
        }
        memo.insert(sig, answer.clone());
        found.push(answer);
        status.lock().done = memo.len();
    }
    Ok(Resolution {
        found,
        entities: resolver.entities,
    })
}

// ---- The plan -----------------------------------------------------------------

/// What the tool writes in the tree that depends on the user: the languages of names, the first one the main name, and the type of a French commune.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub languages: Vec<String>,
    /// The custom place type of a French commune.
    pub commune_type: String,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            languages: ["fr", "nl", "de", "en"].map(str::to_owned).to_vec(),
            commune_type: "Commune".to_owned(),
        }
    }
}

/// A link to an enclosing place, with the dates it held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentLink {
    pub key: String,
    pub start: Option<Ymd>,
    pub end: Option<Ymd>,
}

/// An original place that becomes a node: kept (the first) or merged into it. A doubtful one is left out unless ticked.
#[derive(Debug, Clone, PartialEq)]
pub struct Merged {
    pub original: Original,
    pub doubtful: bool,
}

/// What a node is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    /// A Wikidata item.
    Item(Level),
    /// A lieu-dit, from the titles.
    Locality,
    /// A commune not found on Wikidata, placed by its context.
    Unknown,
}

/// A place of the target hierarchy.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// The Wikidata item, or `<parent key>/<name key>`.
    pub key: String,
    pub kind: NodeKind,
    pub name: String,
    pub lang: String,
    /// Names in other languages: (name, language).
    pub alt_names: Vec<(String, String)>,
    pub code: String,
    pub lat: String,
    pub long: String,
    /// The enclosing places, in the order Gramps tries them: dated first, the latest first, then undated.
    pub parents: Vec<ParentLink>,
    pub wikidata: Option<String>,
    /// The place of an earlier run that already is this node.
    pub reuse: Option<Existing>,
    /// The original places that become this node.
    pub originals: Vec<Merged>,
    /// The title it gets: its name and those of the places that enclose it now.
    pub title: String,
}

/// A candidate left as it is, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct LeftAlone {
    pub original: Original,
    /// The items it might be, when several fit (label and id).
    pub ambiguous: Vec<(String, String)>,
}

/// What a run would do. Built by [`build_plan`], written by [`apply`].
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizePlan {
    pub options: Options,
    /// Parents before children.
    pub nodes: Vec<Node>,
    /// The flat places not found, or found ambiguous, and not placed.
    pub left_alone: Vec<LeftAlone>,
}

/// `place_type` of a node.
pub fn place_type(kind: NodeKind, options: &Options) -> PlaceType {
    match kind {
        NodeKind::Item(Level::Country) => PlaceType::from_value(PlaceType::COUNTRY),
        NodeKind::Item(Level::Region) => PlaceType::from_value(PlaceType::REGION),
        NodeKind::Item(Level::Department) => PlaceType::from_value(PlaceType::DEPARTMENT),
        NodeKind::Item(Level::Province) => PlaceType::from_value(PlaceType::PROVINCE),
        NodeKind::Item(Level::Commune) => PlaceType::from_string(&options.commune_type),
        NodeKind::Item(Level::Municipality) => PlaceType::from_value(PlaceType::MUNICIPALITY),
        NodeKind::Locality => PlaceType::from_value(PlaceType::LOCALITY),
        NodeKind::Unknown => PlaceType::from_value(PlaceType::UNKNOWN),
    }
}

/// The links of an item to the places the hierarchy keeps: its `P131`, through the levels it does not keep (arrondissements, cantons); its `P17` when they lead nowhere.
fn mapped_parents(id: &str, entities: &HashMap<String, Entity>, depth: usize) -> Vec<ParentLink> {
    let Some(entity) = entities.get(id) else {
        return Vec::new();
    };
    let mut out: Vec<ParentLink> = Vec::new();
    let push = |out: &mut Vec<ParentLink>, link: ParentLink| {
        if link.key != id && !out.contains(&link) {
            out.push(link);
        }
    };
    for claim in &entity.located_in {
        if claim.rank == Rank::Deprecated {
            continue;
        }
        let Some(parent) = entities.get(&claim.item) else {
            continue;
        };
        if level(parent).is_some() {
            push(
                &mut out,
                ParentLink {
                    key: claim.item.clone(),
                    start: claim.start,
                    end: claim.end,
                },
            );
        } else if depth < 4 {
            for link in mapped_parents(&claim.item, entities, depth + 1) {
                push(
                    &mut out,
                    ParentLink {
                        key: link.key,
                        start: claim.start.or(link.start),
                        end: claim.end.or(link.end),
                    },
                );
            }
        }
    }
    if out.is_empty() && depth == 0 {
        for claim in &entity.country {
            if claim.rank != Rank::Deprecated
                && entities
                    .get(&claim.item)
                    .is_some_and(|c| level(c).is_some())
            {
                push(
                    &mut out,
                    ParentLink {
                        key: claim.item.clone(),
                        start: claim.start,
                        end: claim.end,
                    },
                );
            }
        }
    }
    order_parents(out)
}

/// The links in Gramps' order (`get_location_list` takes the first whose date matches): dated, the latest start first, then undated. When none is undated, the earliest is opened towards the past, so that the place keeps an enclosing place before its first date (Laon is in the Aisne from 1790, and shown so before).
fn order_parents(mut links: Vec<ParentLink>) -> Vec<ParentLink> {
    if !links.is_empty() && links.iter().all(|l| l.start.is_some() || l.end.is_some()) {
        let earliest = links
            .iter()
            .enumerate()
            .min_by_key(|(_, l)| l.start)
            .map(|(i, _)| i)
            .unwrap_or(0);
        links[earliest].start = None;
    }
    links.sort_by(|a, b| {
        let undated = |l: &ParentLink| l.start.is_none() && l.end.is_none();
        undated(a)
            .cmp(&undated(b))
            .then_with(|| b.start.cmp(&a.start))
    });
    links
}

/// Gramps' text form of a coordinate: at most six decimals, no trailing zeros.
fn coordinate(value: f64) -> String {
    let text = format!("{value:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The edit distance of two keys.
fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut prev = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let cur = row[j];
            row[j] = (row[j] + 1)
                .min(row[j - 1] + 1)
                .min(prev + usize::from(a[i - 1] != b[j - 1]));
            prev = cur;
        }
    }
    row[b.len()]
}

/// The spelling most used, the one with a capital first on a tie.
fn best_spelling(spellings: &[String]) -> String {
    let mut counts: Vec<(&String, usize)> = Vec::new();
    for s in spellings {
        match counts.iter_mut().find(|(t, _)| *t == s) {
            Some((_, n)) => *n += 1,
            None => counts.push((s, 1)),
        }
    }
    counts
        .iter()
        .max_by_key(|(s, n)| (*n, s.chars().next().is_some_and(char::is_uppercase)))
        .map(|(s, _)| (*s).clone())
        .unwrap_or_default()
}

/// What a node is built from while the plan is made.
struct Draft {
    node: Node,
    spellings: Vec<String>,
}

/// Compute what a run would do, without writing anything.
pub fn build_plan(
    collected: &Collected,
    resolution: &Resolution,
    options: &Options,
) -> NormalizePlan {
    let entities = &resolution.entities;
    let mut drafts: BTreeMap<String, Draft> = BTreeMap::new();
    let mut left_alone = Vec::new();
    let new_draft = |key: String, kind: NodeKind, parents: Vec<ParentLink>| Draft {
        node: Node {
            key,
            kind,
            name: String::new(),
            lang: String::new(),
            alt_names: Vec::new(),
            code: String::new(),
            lat: String::new(),
            long: String::new(),
            parents,
            wikidata: None,
            reuse: None,
            originals: Vec::new(),
            title: String::new(),
        },
        spellings: Vec::new(),
    };
    // The items of the hierarchy, from each commune up.
    fn add_item(
        id: &str,
        entities: &HashMap<String, Entity>,
        collected: &Collected,
        options: &Options,
        drafts: &mut BTreeMap<String, Draft>,
        depth: usize,
    ) {
        if drafts.contains_key(id) || depth > 8 {
            return;
        }
        let Some(entity) = entities.get(id) else {
            return;
        };
        let level = level(entity).unwrap_or(Level::Municipality);
        let parents = mapped_parents(id, entities, 0);
        let (name, lang) = entity
            .label(&options.languages)
            .map(|(n, l)| (n.to_owned(), l.to_owned()))
            .unwrap_or_default();
        let mut alt_names = Vec::new();
        for language in &options.languages {
            if let Some(label) = entity.labels.get(language)
                && *label != name
                && !alt_names.iter().any(|(n, _): &(String, String)| n == label)
            {
                alt_names.push((label.clone(), language.clone()));
            }
        }
        let code = ["P374", "P1567", "P2586", "P2585", "P297"]
            .iter()
            .find_map(|p| entity.code(p))
            .unwrap_or_default()
            .to_owned();
        let (lat, long) = entity
            .coordinates
            .map(|(lat, long)| (coordinate(lat), coordinate(long)))
            .unwrap_or_default();
        drafts.insert(
            id.to_owned(),
            Draft {
                node: Node {
                    key: id.to_owned(),
                    kind: NodeKind::Item(level),
                    name,
                    lang,
                    alt_names,
                    code,
                    lat,
                    long,
                    parents: parents.clone(),
                    wikidata: Some(id.to_owned()),
                    reuse: collected.by_item.get(id).cloned(),
                    originals: Vec::new(),
                    title: String::new(),
                },
                spellings: Vec::new(),
            },
        );
        for parent in parents {
            add_item(&parent.key, entities, collected, options, drafts, depth + 1);
        }
    }
    // The names of the items kept, to place what Wikidata did not find.
    let mut placed: Vec<(Level, String, HashSet<String>)> = Vec::new();
    for found in &resolution.found {
        if let Found::Item { id, .. } = found {
            add_item(id, entities, collected, options, &mut drafts, 0);
        }
    }
    for draft in drafts.values() {
        if let NodeKind::Item(level) = draft.node.kind
            && let Some(entity) = entities.get(&draft.node.key)
        {
            placed.push((
                level,
                draft.node.key.clone(),
                entity.names().map(key).collect(),
            ));
        }
    }
    // The ancestors' names of an item, to tell a lieu-dit from a département written before the commune.
    let ancestor_names = |id: &str| -> HashSet<String> {
        let mut names = HashSet::new();
        let mut frontier = vec![id.to_owned()];
        let mut seen = HashSet::new();
        while let Some(current) = frontier.pop() {
            if !seen.insert(current.clone()) {
                continue;
            }
            if let Some(draft) = drafts.get(&current) {
                for parent in &draft.node.parents {
                    if let Some(entity) = entities.get(&parent.key) {
                        names.extend(entity.names().map(key));
                    }
                    frontier.push(parent.key.clone());
                }
            }
        }
        names
    };
    // Each candidate goes to its innermost node.
    let mut targets: Vec<(usize, String, bool)> = Vec::new();
    let mut locality_drafts: Vec<(String, Draft)> = Vec::new();
    let add_localities = |parent: String,
                          localities: &[String],
                          doubtful: bool,
                          index: usize,
                          targets: &mut Vec<(usize, String, bool)>,
                          locality_drafts: &mut Vec<(String, Draft)>| {
        let mut current = parent;
        for name in localities.iter().rev() {
            let child = format!("{current}/{}", key(name));
            match locality_drafts.iter_mut().find(|(k, _)| *k == child) {
                Some((_, draft)) => draft.spellings.push(name.clone()),
                None => {
                    let mut draft = new_draft(
                        child.clone(),
                        NodeKind::Locality,
                        vec![ParentLink {
                            key: current.clone(),
                            start: None,
                            end: None,
                        }],
                    );
                    draft.spellings.push(name.clone());
                    locality_drafts.push((child.clone(), draft));
                }
            }
            current = child;
        }
        targets.push((index, current, doubtful));
    };
    for (index, candidate) in collected.candidates.iter().enumerate() {
        let found = resolution
            .found
            .get(index)
            .cloned()
            .unwrap_or(Found::NotFound);
        match found {
            Found::Item {
                id,
                certain,
                shifted,
            } => {
                let parsed = if shifted {
                    candidate
                        .parsed
                        .shifted()
                        .unwrap_or_else(|| candidate.parsed.clone())
                } else {
                    candidate.parsed.clone()
                };
                let above = ancestor_names(&id);
                let localities: Vec<String> = parsed
                    .localities
                    .iter()
                    .filter(|l| !above.contains(&key(l)))
                    .cloned()
                    .collect();
                add_localities(
                    id,
                    &localities,
                    !certain,
                    index,
                    &mut targets,
                    &mut locality_drafts,
                );
            }
            Found::NotFound | Found::Ambiguous(_) => {
                let ambiguous = match &found {
                    Found::Ambiguous(ids) => ids
                        .iter()
                        .map(|id| {
                            let label = entities
                                .get(id)
                                .and_then(|e| e.label(&options.languages))
                                .map(|(n, _)| n.to_owned())
                                .unwrap_or_default();
                            (label, id.clone())
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                // The innermost item the context names.
                let parent = candidate
                    .parsed
                    .context
                    .iter()
                    .filter_map(|field| {
                        let field = key(field);
                        placed
                            .iter()
                            .filter(|(level, _, names)| {
                                !matches!(level, Level::Commune | Level::Municipality)
                                    && names.contains(&field)
                            })
                            .max_by_key(|(level, _, _)| *level)
                    })
                    .max_by_key(|(level, _, _)| *level)
                    .map(|(level, key, _)| (*level, key.clone()));
                match (parent, ambiguous.is_empty()) {
                    (Some((level, parent)), true) => {
                        let node_key = format!("{parent}/{}", key(&candidate.parsed.commune));
                        let kind = match level {
                            Level::Department => NodeKind::Item(Level::Commune),
                            Level::Province => NodeKind::Item(Level::Municipality),
                            _ => NodeKind::Unknown,
                        };
                        match locality_drafts.iter_mut().find(|(k, _)| *k == node_key) {
                            Some((_, draft)) => {
                                draft.spellings.push(candidate.parsed.commune.clone())
                            }
                            None => {
                                let mut draft = new_draft(
                                    node_key.clone(),
                                    kind,
                                    vec![ParentLink {
                                        key: parent.clone(),
                                        start: None,
                                        end: None,
                                    }],
                                );
                                draft.spellings.push(candidate.parsed.commune.clone());
                                locality_drafts.push((node_key.clone(), draft));
                            }
                        }
                        add_localities(
                            node_key,
                            &candidate.parsed.localities,
                            true,
                            index,
                            &mut targets,
                            &mut locality_drafts,
                        );
                    }
                    _ => left_alone.push(LeftAlone {
                        original: candidate.original.clone(),
                        ambiguous,
                    }),
                }
            }
        }
    }
    for (key, mut draft) in locality_drafts {
        draft.node.name = best_spelling(&draft.spellings);
        drafts.insert(key, draft);
    }
    for (index, target, doubtful) in targets {
        if let Some(draft) = drafts.get_mut(&target) {
            draft.node.originals.push(Merged {
                original: collected.candidates[index].original.clone(),
                doubtful,
            });
        }
    }
    // Lieux-dits of one parent whose names differ by a letter or two: proposed for merging, unticked.
    let localities: Vec<String> = drafts
        .values()
        .filter(|d| d.node.kind == NodeKind::Locality)
        .map(|d| d.node.key.clone())
        .collect();
    let mut gone: HashSet<String> = HashSet::new();
    for (i, a) in localities.iter().enumerate() {
        for b in &localities[i + 1..] {
            if gone.contains(a) || gone.contains(b) {
                continue;
            }
            let (Some(da), Some(db)) = (drafts.get(a), drafts.get(b)) else {
                continue;
            };
            if da.node.parents != db.node.parents {
                continue;
            }
            let (ka, kb) = (key(&da.node.name), key(&db.node.name));
            if ka.chars().count().min(kb.chars().count()) < 6
                || ka.chars().next() != kb.chars().next()
                || distance(&ka, &kb) > 2
            {
                continue;
            }
            let has_children = |k: &str| {
                drafts
                    .values()
                    .any(|d| d.node.parents.iter().any(|p| p.key == k))
            };
            if has_children(a) || has_children(b) {
                continue;
            }
            let (keep, drop) = if db.node.originals.len() > da.node.originals.len() {
                (b, a)
            } else {
                (a, b)
            };
            let moved: Vec<Merged> = drafts[drop]
                .node
                .originals
                .iter()
                .map(|m| Merged {
                    original: m.original.clone(),
                    doubtful: true,
                })
                .collect();
            if let Some(draft) = drafts.get_mut(keep) {
                draft.node.originals.extend(moved);
            }
            gone.insert(drop.clone());
        }
    }
    for key in &gone {
        drafts.remove(key);
    }
    for draft in drafts.values_mut() {
        draft.node.originals.sort_by(|a, b| {
            a.doubtful
                .cmp(&b.doubtful)
                .then_with(|| a.original.place.gramps_id.cmp(&b.original.place.gramps_id))
        });
    }
    let nodes = order_nodes(drafts.into_values().map(|d| d.node).collect());
    let mut plan = NormalizePlan {
        options: options.clone(),
        nodes,
        left_alone,
    };
    plan.left_alone
        .extend(collected.unreadable.iter().map(|original| LeftAlone {
            original: original.clone(),
            ambiguous: Vec::new(),
        }));
    plan.left_alone
        .sort_by(|a, b| a.original.place.gramps_id.cmp(&b.original.place.gramps_id));
    plan.prune();
    plan
}

/// Nodes in an order where each comes after the places that enclose it, by name under each parent; titles filled.
fn order_nodes(nodes: Vec<Node>) -> Vec<Node> {
    let keys: HashSet<String> = nodes.iter().map(|n| n.key.clone()).collect();
    let mut by_key: HashMap<String, Node> = nodes.into_iter().map(|n| (n.key.clone(), n)).collect();
    let mut order: Vec<String> = Vec::new();
    let mut done: HashSet<String> = HashSet::new();
    fn visit(
        key: &str,
        by_key: &HashMap<String, Node>,
        keys: &HashSet<String>,
        done: &mut HashSet<String>,
        order: &mut Vec<String>,
        depth: usize,
    ) {
        if done.contains(key) || depth > 16 {
            return;
        }
        let Some(node) = by_key.get(key) else {
            return;
        };
        done.insert(key.to_owned());
        for parent in &node.parents {
            if keys.contains(&parent.key) {
                visit(&parent.key, by_key, keys, done, order, depth + 1);
            }
        }
        order.push(key.to_owned());
    }
    let mut sorted: Vec<&String> = keys.iter().collect();
    sorted.sort_by_key(|k| {
        let node = &by_key[*k];
        (key(&node.name), (*k).clone())
    });
    for k in sorted {
        visit(k, &by_key, &keys, &mut done, &mut order, 0);
    }
    let mut out = Vec::new();
    let mut titles: HashMap<String, String> = HashMap::new();
    for k in order {
        let mut node = by_key.remove(&k).unwrap_or_else(|| unreachable!());
        let parent_title = node
            .primary_parent()
            .and_then(|p| titles.get(&p.key).cloned())
            .unwrap_or_default();
        node.title = if parent_title.is_empty() {
            node.name.clone()
        } else {
            format!("{}, {parent_title}", node.name)
        };
        titles.insert(k.clone(), node.title.clone());
        out.push(node);
    }
    out
}

impl Node {
    /// The enclosing place it is in now, and is shown under: the first link that has not ended, else the last.
    pub fn primary_parent(&self) -> Option<&ParentLink> {
        self.parents
            .iter()
            .find(|p| p.end.is_none())
            .or_else(|| self.parents.last())
    }

    /// The original it keeps, if no place of an earlier run is reused: its first not doubtful, or first, original.
    pub fn kept(&self) -> Option<&Existing> {
        self.reuse
            .as_ref()
            .or_else(|| self.originals.first().map(|m| &m.original.place))
    }
}

/// The numbers at the top of the preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    /// Places created (enclosing places, lieux-dits).
    pub created: usize,
    /// Places of an earlier run reused.
    pub reused: usize,
    /// Original places kept and changed.
    pub changed: usize,
    /// Original places merged into another.
    pub merged: usize,
    /// Of those, the doubtful ones.
    pub doubtful: usize,
    /// Places left alone.
    pub left_alone: usize,
}

impl NormalizePlan {
    /// Drop the nodes that change nothing: those without originals that enclose no node with one.
    fn prune(&mut self) {
        let mut needed: HashSet<String> = HashSet::new();
        let by_key: HashMap<String, &Node> =
            self.nodes.iter().map(|n| (n.key.clone(), n)).collect();
        for node in &self.nodes {
            if node.originals.is_empty() {
                continue;
            }
            let mut frontier = vec![node.key.clone()];
            while let Some(k) = frontier.pop() {
                if !needed.insert(k.clone()) {
                    continue;
                }
                if let Some(n) = by_key.get(&k) {
                    frontier.extend(n.parents.iter().map(|p| p.key.clone()));
                }
            }
        }
        self.nodes.retain(|n| needed.contains(&n.key));
        let keys: HashSet<String> = self.nodes.iter().map(|n| n.key.clone()).collect();
        for node in &mut self.nodes {
            node.parents.retain(|p| keys.contains(&p.key));
        }
    }

    /// The Gramps IDs of the doubtful merges: what is left out unless ticked.
    pub fn doubtful(&self) -> Vec<String> {
        self.nodes
            .iter()
            .flat_map(|n| &n.originals)
            .filter(|m| m.doubtful)
            .map(|m| m.original.place.gramps_id.clone())
            .collect()
    }

    /// The plan less the nodes of these keys, with what they enclose, and less the original places of these Gramps IDs, which are then left as they are.
    pub fn without(&self, excluded: &[String]) -> NormalizePlan {
        let mut plan = self.clone();
        let mut dropped: HashSet<String> = excluded.iter().cloned().collect();
        // What an excluded node encloses goes with it.
        loop {
            let more: Vec<String> = plan
                .nodes
                .iter()
                .filter(|n| {
                    !dropped.contains(&n.key)
                        && n.parents.iter().any(|p| dropped.contains(&p.key))
                        && n.parents.iter().all(|p| dropped.contains(&p.key))
                })
                .map(|n| n.key.clone())
                .collect();
            if more.is_empty() {
                break;
            }
            dropped.extend(more);
        }
        for node in &mut plan.nodes {
            if dropped.contains(&node.key) {
                node.originals.clear();
            } else {
                node.originals
                    .retain(|m| !excluded.contains(&m.original.place.gramps_id));
            }
        }
        plan.nodes.retain(|n| !dropped.contains(&n.key));
        plan.prune();
        plan
    }

    /// The numbers of the preview.
    pub fn summary(&self) -> Summary {
        let mut s = Summary {
            left_alone: self.left_alone.len(),
            ..Summary::default()
        };
        for node in &self.nodes {
            if node.reuse.is_some() {
                s.reused += 1;
            } else if node.originals.is_empty() {
                s.created += 1;
            } else {
                s.changed += 1;
            }
            let merged = if node.reuse.is_some() {
                node.originals.len()
            } else {
                node.originals.len().saturating_sub(1)
            };
            s.merged += merged;
            s.doubtful += node.originals.iter().filter(|m| m.doubtful).count();
        }
        s
    }

    /// The depth of each node under its primary parent, in the order of [`NormalizePlan::nodes`] read as a tree: (index, depth).
    pub fn tree(&self) -> Vec<(usize, usize)> {
        let index: HashMap<&str, usize> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.key.as_str(), i))
            .collect();
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); self.nodes.len()];
        let mut roots = Vec::new();
        for (i, node) in self.nodes.iter().enumerate() {
            match node
                .primary_parent()
                .and_then(|p| index.get(p.key.as_str()))
            {
                Some(&parent) => children[parent].push(i),
                None => roots.push(i),
            }
        }
        let mut out = Vec::new();
        fn walk(i: usize, depth: usize, children: &[Vec<usize>], out: &mut Vec<(usize, usize)>) {
            out.push((i, depth));
            for &c in &children[i] {
                walk(c, depth + 1, children, out);
            }
        }
        for r in roots {
            walk(r, 0, &children, &mut out);
        }
        out
    }

    /// The preview as text, as the command line prints it.
    pub fn report(&self) -> Vec<String> {
        let s = self.summary();
        let mut lines = vec![
            format!(
                "Places created: {}, reused: {}, changed: {}",
                s.created, s.reused, s.changed
            ),
            format!("Places merged: {} (doubtful: {})", s.merged, s.doubtful),
            format!("Places left alone: {}", s.left_alone),
        ];
        let type_name = |n: &Node| place_type(n.kind, &self.options).xml_str();
        for (i, depth) in self.tree() {
            let node = &self.nodes[i];
            let indent = "  ".repeat(depth);
            let status = match (&node.reuse, node.kept()) {
                (Some(e), _) => format!("reused {}", e.gramps_id),
                (None, Some(e)) => format!("{} changed", e.gramps_id),
                (None, None) => "new".to_owned(),
            };
            let mut details = vec![type_name(node)];
            if !node.code.is_empty() {
                details.push(format!("code {}", node.code));
            }
            if !node.lat.is_empty() {
                details.push(format!("{}, {}", node.lat, node.long));
            }
            if let Some(id) = &node.wikidata {
                details.push(id.clone());
            } else if node.kind != NodeKind::Locality {
                details.push("not found on Wikidata".to_owned());
            }
            lines.push(String::new());
            lines.push(format!(
                "{indent}{} ({}), {status}",
                node.name,
                details.join(", ")
            ));
            for alt in &node.alt_names {
                lines.push(format!("{indent}  also {} ({})", alt.0, alt.1));
            }
            let dated: Vec<String> = node
                .parents
                .iter()
                .filter(|p| p.start.is_some() || p.end.is_some())
                .map(|p| {
                    let name = self
                        .nodes
                        .iter()
                        .find(|n| n.key == p.key)
                        .map(|n| n.name.as_str())
                        .unwrap_or("?");
                    format!("{name} {}", span_text(p))
                })
                .collect();
            if !dated.is_empty() {
                lines.push(format!("{indent}  in {}", dated.join("; ")));
            }
            for (j, merged) in node.originals.iter().enumerate() {
                let what = if node.reuse.is_none() && j == 0 {
                    "keeps"
                } else {
                    "merges"
                };
                let doubt = if merged.doubtful { " (doubtful)" } else { "" };
                lines.push(format!(
                    "{indent}  {what} {} \"{}\", {} references{doubt}",
                    merged.original.place.gramps_id, merged.original.text, merged.original.refs
                ));
            }
        }
        if !self.left_alone.is_empty() {
            lines.push(String::new());
            lines.push("Places left alone:".to_owned());
            for left in &self.left_alone {
                let why = if left.ambiguous.is_empty() {
                    "not found".to_owned()
                } else {
                    format!(
                        "several fit: {}",
                        left.ambiguous
                            .iter()
                            .map(|(n, id)| format!("{n} {id}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                lines.push(format!(
                    "  {} \"{}\": {why}",
                    left.original.place.gramps_id, left.original.text
                ));
            }
        }
        lines
    }
}

/// "from 1790", "to 1814", "from 1795 to 1814".
pub fn span_text(link: &ParentLink) -> String {
    let y = |d: &Ymd| d.year.to_string();
    match (&link.start, &link.end) {
        (Some(s), Some(e)) => format!("from {} to {}", y(s), y(e)),
        (Some(s), None) => format!("from {}", y(s)),
        (None, Some(e)) => format!("to {}", y(e)),
        (None, None) => String::new(),
    }
}

// ---- Applying -------------------------------------------------------------------

/// The transaction's name, for Edit > Undo.
pub const TRANSACTION: &str = "Normalise places";

/// The date of a link: "from", "to" or a span, as Gramps holds it.
pub fn link_date(link: &ParentLink) -> Date {
    let mut date = Date::new();
    let dmy = |d: &Ymd| (d.day, d.month, d.year);
    let value = |start: &Ymd, stop: Option<&Ymd>| {
        let (d1, m1, y1) = dmy(start);
        match stop {
            Some(stop) => {
                let (d2, m2, y2) = dmy(stop);
                DateVal::compound(d1, m1, y1, false, d2, m2, y2, false)
            }
            None => DateVal::single(d1, m1, y1, false),
        }
    };
    let set = |date: &mut Date, modifier, val| {
        let _ = date.set(SetArgs {
            modifier: Some(modifier),
            value: Some(val),
            ..SetArgs::default()
        });
    };
    match (&link.start, &link.end) {
        (Some(s), Some(e)) => set(&mut date, Modifier::Span, value(s, Some(e))),
        (Some(s), None) => set(&mut date, Modifier::From, value(s, None)),
        (None, Some(e)) => set(&mut date, Modifier::To, value(e, None)),
        (None, None) => {}
    }
    date
}

/// What a run did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Applied {
    pub created: usize,
    pub changed: usize,
    pub merged: usize,
}

/// Write the plan in one transaction named `name` ([`TRANSACTION`], translated by the interface), which Edit > Undo takes back. An error rolls the transaction back.
pub fn apply(db: &mut DbGeneric, plan: &NormalizePlan, name: &str) -> Result<Applied, DbError> {
    let mut trans = db.transaction_begin(name, false);
    match write(db, plan, &mut trans) {
        Ok(applied) => {
            db.transaction_commit(&mut trans)?;
            Ok(applied)
        }
        Err(err) => {
            db.transaction_abort(&mut trans);
            Err(err)
        }
    }
}

fn place_name(value: &str, lang: &str) -> PlaceName {
    PlaceName {
        value: value.to_owned(),
        lang: lang.to_owned(),
        ..PlaceName::new()
    }
}

fn db_error(err: MergeError) -> DbError {
    match err {
        MergeError::Db(err) => err,
        other => DbError::Storage(other.to_string()),
    }
}

fn write(db: &mut DbGeneric, plan: &NormalizePlan, trans: &mut DbTxn) -> Result<Applied, DbError> {
    let mut applied = Applied::default();
    let mut handles: HashMap<&str, Handle> = HashMap::new();
    for node in &plan.nodes {
        let kept = node.kept().cloned();
        let mut place: Place = match &kept {
            Some(e) => db.get_from_handle(&e.handle)?,
            None => Place::new(),
        };
        place.name = place_name(&node.name, &node.lang);
        for (value, lang) in &node.alt_names {
            if !place.alt_names.iter().any(|n| n.value == *value) {
                place.alt_names.push(place_name(value, lang));
            }
        }
        place.place_type = place_type(node.kind, &plan.options);
        if !node.code.is_empty() {
            place.code = node.code.clone();
        }
        if place.lat.is_empty() && place.long.is_empty() && !node.lat.is_empty() {
            place.lat = node.lat.clone();
            place.long = node.long.clone();
        }
        place.placeref_list = node
            .parents
            .iter()
            .filter_map(|link| {
                handles.get(link.key.as_str()).map(|handle| PlaceRef {
                    r#ref: Some(handle.clone()),
                    date: link_date(link),
                })
            })
            .collect();
        place.title = node.title.clone();
        if let Some(id) = &node.wikidata {
            let path = format!("{WIKIDATA_URL}{id}");
            if !place.urls.iter().any(|u| u.path == path) {
                let mut url = Url::new();
                url.set_path(path);
                url.set_type(UrlType::from_value(UrlType::WEB_HOME));
                url.desc = "Wikidata".to_owned();
                place.urls.push(url);
            }
        }
        let handle = match &kept {
            Some(e) => {
                db.commit(&mut place, trans, None);
                applied.changed += 1;
                e.handle.clone()
            }
            None => {
                applied.created += 1;
                db.add(&mut place, trans, true)?
            }
        };
        for merged in &node.originals {
            if merged.original.place.handle == handle {
                continue;
            }
            merge_into(db, &handle, &merged.original.place.handle, trans)?;
            applied.merged += 1;
        }
        handles.insert(&node.key, handle);
    }
    db.request_rebuild();
    Ok(applied)
}

/// Merge the place `gone` into `keep`, as `MergePlaceQuery.execute` does, inside the run's transaction: `gone` takes `keep`'s name first, so that its flat title does not become an alternative name.
fn merge_into(
    db: &mut DbGeneric,
    keep: &str,
    gone: &str,
    trans: &mut DbTxn,
) -> Result<(), DbError> {
    let mut phoenix: Place = db.get_from_handle(keep)?;
    let mut titanic: Place = db.get_from_handle(gone)?;
    titanic.name = phoenix.name.clone();
    titanic.placeref_list.clear();
    phoenix.merge(&titanic);
    db.commit(&mut phoenix, trans, None);
    for (class_name, handle) in db.find_backlink_handles(gone, None) {
        replace_reference(db, &class_name, &handle, trans, "Place", gone, keep, true)
            .map_err(db_error)?;
    }
    db.remove(ObjKey::Place, gone, trans);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_ignore_case_accents_and_punctuation() {
        assert_eq!(key("Béthisy Saint Martin"), key("Béthisy-Saint-Martin"));
        assert_eq!(key("St Hernec"), key("Saint-Hernec"));
        assert_eq!(key("FRANCE"), "france");
        assert_ne!(key("Béthisy-Saint-Pierre"), key("Béthisy-Saint-Martin"));
    }

    #[test]
    fn edit_distance() {
        assert_eq!(distance("brouniere", "bronniere"), 1);
        assert_eq!(distance("abc", "abc"), 0);
        assert_eq!(distance("", "ab"), 2);
    }

    #[test]
    fn earliest_link_opens_towards_the_past() {
        let ymd = |year| {
            Some(Ymd {
                year,
                month: 0,
                day: 0,
            })
        };
        let links = order_parents(vec![
            ParentLink {
                key: "France".into(),
                start: ymd(1790),
                end: None,
            },
            ParentLink {
                key: "Picardie".into(),
                start: ymd(1960),
                end: ymd(2016),
            },
            ParentLink {
                key: "Hauts".into(),
                start: ymd(2016),
                end: None,
            },
        ]);
        let keys: Vec<&str> = links.iter().map(|l| l.key.as_str()).collect();
        assert_eq!(keys, ["Hauts", "Picardie", "France"]);
        assert_eq!(links[2].start, None);
    }
}

// ---- Suggesting ------------------------------------------------------------------

/// A place Wikidata suggests for what the place editor holds: what the editor fills in when it is chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    /// The Wikidata item.
    pub id: String,
    /// The name in the first of the languages that has one, and that language.
    pub name: String,
    pub lang: String,
    /// The names in the other languages, with their language.
    pub alt_names: Vec<(String, String)>,
    /// The level the hierarchy keeps it at; `None` for a place of another kind that bears the name (a historical region such as the Cambrésis).
    pub level: Option<Level>,
    /// The official code: INSEE, NIS, département, region or ISO code.
    pub code: String,
    /// Gramps' text form of the coordinates, empty when Wikidata has none.
    pub lat: String,
    pub long: String,
    /// The places that enclose it today, the nearest first: their items and names.
    pub enclosing: Vec<(String, String)>,
    /// For a former place, the year it ceased to be one.
    pub former_until: Option<i64>,
}

impl Suggestion {
    /// The line the editor shows: the enclosing places, then the code.
    pub fn context(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if !self.enclosing.is_empty() {
            parts.push(
                self.enclosing
                    .iter()
                    .map(|(_, name)| name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
        if !self.code.is_empty() {
            parts.push(self.code.clone());
        }
        parts.join(" · ")
    }
}

/// The most suggestions given.
pub const SUGGESTIONS: usize = 5;

/// The places Wikidata suggests for `text`, the best first: what `split_title` reads in it is looked up by code (INSEE, NIS, postal), then by name in the search languages, then by a full-text search that forgives a misspelling; any level the hierarchy keeps (country to commune) is suggested, scored by the fields of `text` that name a place enclosing it.
pub fn suggest(
    text: &str,
    lookup: &mut dyn PlaceLookup,
    options: &Options,
) -> Result<Vec<Suggestion>, LookupError> {
    let Some(parsed) = split_title(text) else {
        return Ok(Vec::new());
    };
    let mut resolver = Resolver {
        lookup,
        entities: HashMap::new(),
    };
    let mut ids: Vec<String> = Vec::new();
    let add = |ids: &mut Vec<String>, found: Vec<String>| {
        for id in found {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    };
    for code in parsed.codes.iter().filter(|c| is_commune_code(c)) {
        for property in ["P374", "P1567", "P281"] {
            if property != "P281" && code.len() != 5 {
                continue;
            }
            add(&mut ids, resolver.lookup.by_code(property, code)?);
        }
    }
    // The names to look for: the commune, then the lieux-dits (a title "Avernes le Comte - Pas de calais" names the commune first).
    let mut names: Vec<&str> = vec![parsed.commune.as_str()];
    names.extend(parsed.localities.iter().rev().map(String::as_str));
    // The codes may lead only to other communes (a postal code that is another commune's INSEE code): then the name is looked up too.
    resolver.fetch(&ids)?;
    let wanted: HashSet<String> = names.iter().map(|n| key(n)).collect();
    let named_among = |resolver: &Resolver, ids: &[String]| {
        ids.iter().any(|id| {
            resolver
                .entities
                .get(id)
                .is_some_and(|e| e.names().any(|n| wanted.contains(&key(n))))
        })
    };
    if !named_among(&resolver, &ids) {
        for name in &names {
            for language in SEARCH_LANGUAGES {
                add(&mut ids, resolver.lookup.by_name(name, language)?);
            }
        }
    }
    resolver.fetch(&ids)?;
    if !named_among(&resolver, &ids) {
        for name in &names {
            add(&mut ids, resolver.lookup.search_text(name)?);
        }
    }
    resolver.fetch_up(&ids)?;
    let ids = resolver.prefer(ids)?;
    let any_named = named_among(&resolver, &ids);
    // The order: the name first (a postal code is shared by several communes, and may be another commune's INSEE code: 59122 is Cambrai's INSEE code and Hondschoote's postal code), then an official code of the text, then the context.
    let mut scored: Vec<((bool, bool, usize), usize, String)> = ids
        .iter()
        .enumerate()
        .filter(|(_, id)| {
            // Once a place bears the name, only the places that bear it are suggested, of any kind: a code then only orders them (59000, the postal code of Lille, does not make Lille a suggestion for "Cambrésis, 59000").
            resolver.entities.get(*id).is_some_and(|e| {
                if any_named {
                    e.names().any(|n| wanted.contains(&key(n)))
                } else {
                    level(e).is_some()
                }
            })
        })
        .map(|(rank, id)| {
            let entity = &resolver.entities[id];
            let named = entity.names().any(|n| wanted.contains(&key(n)));
            let coded = ["P374", "P1567"].iter().any(|p| {
                entity
                    .code(p)
                    .is_some_and(|c| parsed.codes.iter().any(|code| code == c))
            });
            (
                (named, coded, resolver.score(id, &parsed)),
                rank,
                id.clone(),
            )
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let entities = &resolver.entities;
    Ok(scored
        .into_iter()
        .take(SUGGESTIONS)
        .filter_map(|(_, _, id)| suggestion(&id, entities, options))
        .collect())
}

/// What a suggestion holds of the item `id`.
fn suggestion(
    id: &str,
    entities: &HashMap<String, Entity>,
    options: &Options,
) -> Option<Suggestion> {
    let entity = entities.get(id)?;
    let level = level(entity);
    let (name, lang) = entity.label(&options.languages)?;
    let (name, lang) = (name.to_owned(), lang.to_owned());
    let mut alt_names: Vec<(String, String)> = Vec::new();
    for language in &options.languages {
        if let Some(other) = entity.labels.get(language)
            && *other != name
            && !alt_names.iter().any(|(n, _)| n == other)
        {
            alt_names.push((other.clone(), language.clone()));
        }
    }
    let code = ["P374", "P1567", "P2586", "P2585", "P297"]
        .iter()
        .find_map(|p| entity.code(p))
        .unwrap_or_default()
        .to_owned();
    let (lat, long) = entity
        .coordinates
        .map(|(lat, long)| (coordinate(lat), coordinate(long)))
        .unwrap_or_default();
    // The enclosing places of today: from each, its first link without an end (else its last), as a hierarchy's primary parent.
    let mut enclosing: Vec<(String, String)> = Vec::new();
    let mut at = id.to_owned();
    for _ in 0..6 {
        let links = order_parents(mapped_parents(&at, entities, 0));
        let Some(next) = links
            .iter()
            .find(|l| l.end.is_none())
            .or_else(|| links.last())
            .map(|l| l.key.clone())
        else {
            break;
        };
        if next == id || enclosing.iter().any(|(e, _)| *e == next) {
            break;
        }
        let Some(parent) = entities.get(&next) else {
            break;
        };
        let parent_name = parent
            .label(&options.languages)
            .map(|(n, _)| n.to_owned())
            .unwrap_or_else(|| next.clone());
        enclosing.push((next.clone(), parent_name));
        at = next;
    }
    Some(Suggestion {
        id: id.to_owned(),
        name,
        lang,
        alt_names,
        level,
        code,
        lat,
        long,
        enclosing,
        former_until: former_until(entity).map(|d| d.year),
    })
}

/// The place type of a suggestion, as the plan types its places.
pub fn suggestion_type(suggestion: &Suggestion, options: &Options) -> PlaceType {
    match suggestion.level {
        Some(level) => place_type(NodeKind::Item(level), options),
        None => place_type(NodeKind::Unknown, options),
    }
}

/// The places of the tree that hold a Wikidata link, by item: the enclosing places a suggestion can be linked to.
pub fn places_by_item(db: &DbGeneric) -> BTreeMap<String, Handle> {
    let mut out = BTreeMap::new();
    for place in db.iter_places().filter_map(Result::ok) {
        if let (Some(item), Some(handle)) = (item_of(&place), place.handle.clone()) {
            out.entry(item).or_insert(handle);
        }
    }
    out
}
