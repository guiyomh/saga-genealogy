//! The history a person lived through: the wars, epidemics and revolutions of the countries and regions of their events, on the timeline of their sheet. A Saga addition, Gramps has nothing like it (`port/notes.md`, M9; the user's decisions of 2026-12-26).
//!
//! Nothing ships with Saga: every event comes from Wikidata, asked by place and never by person ([`wikidata`] writes the questions and reads the answers, [`fetch`] asks what is missing through a port, `saga_net::history` answers it), and is kept in tables shared by all the trees of the computer ([`store`]). A sheet only reads the tables: [`places`] finds the places of a person in the tree, and [`select`] chooses what to show.

pub mod fetch;
pub mod places;
pub mod store;
pub mod wikidata;

use std::collections::{BTreeMap, BTreeSet};

pub use crate::tool::wikidata::Ymd;

/// The item that stands for the whole world: Earth. The pandemics are asked once, for it.
pub const WORLD: &str = "Q2";

/// What an area is: the world, a country, or a part of a country (a French département, a Belgian province, a state).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AreaKind {
    World,
    Country,
    Region,
}

impl AreaKind {
    /// The word the tables keep.
    pub fn code(self) -> &'static str {
        match self {
            AreaKind::World => "world",
            AreaKind::Country => "country",
            AreaKind::Region => "region",
        }
    }

    pub fn from_code(code: &str) -> Option<AreaKind> {
        match code {
            "world" => Some(AreaKind::World),
            "country" => Some(AreaKind::Country),
            "region" => Some(AreaKind::Region),
            _ => None,
        }
    }
}

/// How an event was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// A war, found through its battles in the country.
    War,
    /// An epidemic of the country.
    Epidemic,
    /// A revolution of the country.
    Revolution,
    /// A pandemic, anywhere.
    Pandemic,
    /// What took place in a region: a battle, a siege, a disaster, a riot.
    Local,
}

impl Category {
    pub fn code(self) -> &'static str {
        match self {
            Category::War => "war",
            Category::Epidemic => "epidemic",
            Category::Revolution => "revolution",
            Category::Pandemic => "pandemic",
            Category::Local => "local",
        }
    }

    pub fn from_code(code: &str) -> Option<Category> {
        match code {
            "war" => Some(Category::War),
            "epidemic" => Some(Category::Epidemic),
            "revolution" => Some(Category::Revolution),
            "pandemic" => Some(Category::Pandemic),
            "local" => Some(Category::Local),
            _ => None,
        }
    }
}

/// An event of history, as an area has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEvent {
    /// Its Wikidata item.
    pub id: String,
    /// Its name in French and in English; one of them may be empty.
    pub label_fr: String,
    pub label_en: String,
    /// When it started, or the day it took place. The month and the day are 0 when Wikidata gives the year alone.
    pub start: Ymd,
    pub end: Option<Ymd>,
    /// The number of Wikipedias that have an article on it: how well known it is.
    pub sitelinks: i64,
    pub category: Category,
    /// Everything it is a part of (`P361`, to the top): the war of a battle, the wars a war belongs to.
    pub parents: Vec<String>,
    /// For a war, the number of its battles in the country.
    pub battles: i64,
    /// For a local event, the items of the places it took place at.
    pub places: Vec<String>,
}

impl HistoryEvent {
    /// Its name in `language` ("fr", "en"), else in the other one.
    pub fn label(&self, language: &str) -> &str {
        let (first, second) = if language.starts_with("fr") {
            (&self.label_fr, &self.label_en)
        } else {
            (&self.label_en, &self.label_fr)
        };
        if first.is_empty() { second } else { first }
    }

    /// The first day it can have started and the last it can have ended, as (year, month, day).
    pub fn span(&self) -> ((i64, i64, i64), (i64, i64, i64)) {
        let or = |value: i64, missing: i64| if value == 0 { missing } else { value };
        let end = self.end.unwrap_or(self.start);
        (
            (
                self.start.year,
                or(self.start.month, 1),
                or(self.start.day, 1),
            ),
            (end.year, or(end.month, 12), or(end.day, 31)),
        )
    }

    /// The year it ended, or took place.
    pub fn end_year(&self) -> i64 {
        self.end.map_or(self.start.year, |end| end.year)
    }

    /// Whether it is worth a line among the events of a country or of the world. A war needs three battles in the country (one skirmish brings the American Civil War to France), fifteen Wikipedias, an end, and forty years at most (the Crusades of two centuries and the Cold War are periods, not events; the French Wars of Religion, thirty-six years, are kept); an epidemic or a revolution ten Wikipedias; a pandemic fifteen and an end.
    pub fn of_note(&self) -> bool {
        if self.label_fr.is_empty() && self.label_en.is_empty() {
            return false;
        }
        match self.category {
            Category::War => {
                self.battles >= MIN_BATTLES
                    && self.sitelinks >= 15
                    && self
                        .end
                        .is_some_and(|end| end.year - self.start.year <= MAX_WAR_YEARS)
            }
            Category::Epidemic | Category::Revolution => self.sitelinks >= 10,
            Category::Pandemic => self.sitelinks >= 15 && self.end.is_some(),
            Category::Local => true,
        }
    }
}

/// The fewest battles in a country for a war to be one of its wars.
pub const MIN_BATTLES: i64 = 3;
/// The longest war that is shown.
pub const MAX_WAR_YEARS: i64 = 40;
/// A local event that is part of no war shown needs this many Wikipedias, unless it took place where the person lived.
pub const MIN_LOCAL_SITELINKS: i64 = 5;
/// The most local events listed under a war.
pub const MAX_LOCAL: usize = 8;

/// Where a person was at a date: an event of theirs that has a date and a place.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stop {
    pub year: i64,
    /// The items of the country and of the region of the place.
    pub areas: Vec<String>,
    /// The items of the place and of everything that encloses it.
    pub places: Vec<String>,
}

/// The events an area has, with what it is.
pub type AreaEvents = BTreeMap<String, (AreaKind, Vec<HistoryEvent>)>;

/// A line of history on a timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub event: HistoryEvent,
    /// The areas of the person it comes from, in the order of [`select`]'s `stops`.
    pub areas: Vec<String>,
    /// What took place in the regions of the person as a part of it, the best known first: the battles of a war.
    pub local: Vec<(String, HistoryEvent)>,
}

fn ymd_in(
    span: ((i64, i64, i64), (i64, i64, i64)),
    life: ((i64, i64, i64), (i64, i64, i64)),
) -> bool {
    span.0 <= life.1 && span.1 >= life.0
}

/// The areas a person was in during `[from, to]` (years): those of the stops in it, of the last stop before and of the first after. Between two places, both count: nobody knows when the person moved.
fn areas_during(stops: &[Stop], from: i64, to: i64) -> (Vec<&str>, BTreeSet<&str>) {
    let mut areas: Vec<&str> = Vec::new();
    let mut places = BTreeSet::new();
    let before = stops.iter().filter(|s| s.year < from).map(|s| s.year).max();
    let after = stops.iter().filter(|s| s.year > to).map(|s| s.year).min();
    for stop in stops {
        let inside = (from..=to).contains(&stop.year);
        if inside || Some(stop.year) == before || Some(stop.year) == after {
            for area in &stop.areas {
                if !areas.contains(&area.as_str()) {
                    areas.push(area);
                }
            }
            places.extend(stop.places.iter().map(String::as_str));
        }
    }
    (areas, places)
}

/// Of events that are parts of one another, keep the best known: "French Revolutionary Wars" rather than "War of the First Coalition" and "Coalition Wars". A tie keeps the larger one.
fn prune_nested(found: &mut Vec<Shown>) {
    let all: Vec<(String, i64, Vec<String>)> = found
        .iter()
        .map(|s| {
            (
                s.event.id.clone(),
                s.event.sitelinks,
                s.event.parents.clone(),
            )
        })
        .collect();
    found.retain(|shown| {
        let event = &shown.event;
        !all.iter().any(|(id, sitelinks, parents)| {
            let above = event.parents.contains(id);
            let below = parents.contains(&event.id);
            (above && *sitelinks >= event.sitelinks) || (below && *sitelinks > event.sitelinks)
        })
    });
}

/// The history to show for a life. `life` is the first and the last day of it; `stops` where the person was, in the order of time; `events` what the tables have for each area; `hidden` what the user does not want to see.
///
/// The events of the world are always in; those of a country or of a region when the person was there ([`areas_during`]). The events of the countries and of the world come first, the events of note alone ([`HistoryEvent::of_note`]) and without those that are parts of a better known one. A local event that is a part of one of them is listed under it; another one has a line of its own when it is known enough or took place where the person was.
pub fn select(
    life: ((i64, i64, i64), (i64, i64, i64)),
    stops: &[Stop],
    events: &AreaEvents,
    hidden: &BTreeSet<String>,
) -> Vec<Shown> {
    let mut wide: Vec<Shown> = Vec::new();
    let mut local: Vec<(String, HistoryEvent, bool)> = Vec::new();
    let candidates = events
        .iter()
        .flat_map(|(area, (kind, list))| list.iter().map(move |event| (area, *kind, event)));
    for (area, kind, event) in candidates {
        if hidden.contains(&event.id) || !ymd_in(event.span(), life) || !event.of_note() {
            continue;
        }
        let (areas, places) = areas_during(stops, event.start.year, event.end_year());
        if kind != AreaKind::World && !areas.contains(&area.as_str()) {
            continue;
        }
        if event.category == Category::Local {
            let here = event.places.iter().any(|p| places.contains(p.as_str()));
            if !local.iter().any(|(_, e, _)| e.id == event.id) {
                local.push((area.clone(), event.clone(), here));
            }
        } else if let Some(shown) = wide.iter_mut().find(|s| s.event.id == event.id) {
            shown.areas.push(area.clone());
        } else {
            wide.push(Shown {
                event: event.clone(),
                areas: vec![area.clone()],
                local: Vec::new(),
            });
        }
    }
    // The areas of a line in the order the person was in them.
    let order: Vec<&str> = stops
        .iter()
        .flat_map(|s| s.areas.iter().map(String::as_str))
        .collect();
    let rank = |area: &String| order.iter().position(|a| a == area).unwrap_or(usize::MAX);
    for shown in &mut wide {
        shown.areas.sort_by_key(rank);
    }
    prune_nested(&mut wide);

    let mut alone: Vec<Shown> = Vec::new();
    for (area, event, here) in local {
        if wide.iter().any(|s| s.event.id == event.id) {
            continue;
        }
        if let Some(shown) = wide
            .iter_mut()
            .find(|s| event.parents.contains(&s.event.id))
        {
            shown.local.push((area, event));
        } else if here || event.sitelinks >= MIN_LOCAL_SITELINKS {
            alone.push(Shown {
                event,
                areas: vec![area],
                local: Vec::new(),
            });
        }
    }
    prune_nested(&mut alone);
    for shown in &mut wide {
        shown
            .local
            .sort_by(|a, b| b.1.sitelinks.cmp(&a.1.sitelinks).then(a.1.id.cmp(&b.1.id)));
        shown.local.truncate(MAX_LOCAL);
    }
    wide.extend(alone);
    wide.sort_by(|a, b| {
        a.event
            .span()
            .0
            .cmp(&b.event.span().0)
            .then(b.event.sitelinks.cmp(&a.event.sitelinks))
            .then(a.event.id.cmp(&b.event.id))
    });
    wide
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ymd(year: i64, month: i64, day: i64) -> Ymd {
        Ymd { year, month, day }
    }

    fn event(id: &str, category: Category, from: i64, to: i64, sitelinks: i64) -> HistoryEvent {
        HistoryEvent {
            id: id.to_owned(),
            label_fr: id.to_owned(),
            label_en: String::new(),
            start: ymd(from, 0, 0),
            end: Some(ymd(to, 0, 0)),
            sitelinks,
            category,
            parents: Vec::new(),
            battles: if category == Category::War { 10 } else { 0 },
            places: Vec::new(),
        }
    }

    fn stop(year: i64, areas: &[&str]) -> Stop {
        Stop {
            year,
            areas: areas.iter().map(|a| (*a).to_owned()).collect(),
            places: areas.iter().map(|a| (*a).to_owned()).collect(),
        }
    }

    fn ids(shown: &[Shown]) -> Vec<&str> {
        shown.iter().map(|s| s.event.id.as_str()).collect()
    }

    const LIFE: ((i64, i64, i64), (i64, i64, i64)) = ((1892, 3, 12), (1965, 2, 3));

    fn tables() -> AreaEvents {
        let mut ww1 = event("ww1", Category::War, 1914, 1918, 269);
        ww1.start = ymd(1914, 7, 28);
        let mut guise = event("guise", Category::Local, 1914, 1914, 19);
        guise.parents = vec!["frontiers".to_owned(), "ww1".to_owned()];
        let mut etreux = event("etreux", Category::Local, 1914, 1914, 2);
        etreux.parents = vec!["ww1".to_owned()];
        let strike = event("strike", Category::Local, 1893, 1893, 5);
        let murder = event("murder", Category::Local, 1950, 1950, 0);
        AreaEvents::from([
            (
                "france".to_owned(),
                (
                    AreaKind::Country,
                    vec![
                        ww1.clone(),
                        event("1870", Category::War, 1870, 1871, 98),
                        event("ww2", Category::War, 1939, 1945, 294),
                    ],
                ),
            ),
            (
                "belgium".to_owned(),
                (
                    AreaKind::Country,
                    vec![ww1, event("be", Category::Revolution, 1930, 1931, 40)],
                ),
            ),
            (
                "aisne".to_owned(),
                (AreaKind::Region, vec![guise, etreux, strike, murder]),
            ),
            (
                WORLD.to_owned(),
                (
                    AreaKind::World,
                    vec![event("flu", Category::Pandemic, 1918, 1920, 103)],
                ),
            ),
        ])
    }

    #[test]
    fn a_life_gets_the_history_of_its_places() {
        let stops = [
            stop(1892, &["france", "aisne"]),
            stop(1965, &["france", "aisne"]),
        ];
        let shown = select(LIFE, &stops, &tables(), &BTreeSet::new());
        // 1870 is before the birth; Belgium's revolution is another country's; the murder is unknown and elsewhere in the region.
        assert_eq!(ids(&shown), ["strike", "ww1", "flu", "ww2"]);
        let ww1 = &shown[1];
        assert_eq!(ww1.areas, ["france"]);
        // The battles of the war in the region, the best known first.
        let local: Vec<&str> = ww1.local.iter().map(|(_, e)| e.id.as_str()).collect();
        assert_eq!(local, ["guise", "etreux"]);
    }

    #[test]
    fn the_history_follows_the_moves() {
        // Born in France, died in Belgium: between the two, both countries count; a war both have is one line.
        let stops = [stop(1892, &["france"]), stop(1965, &["belgium"])];
        let shown = select(LIFE, &stops, &tables(), &BTreeSet::new());
        assert_eq!(ids(&shown), ["ww1", "flu", "be", "ww2"]);
        assert_eq!(shown[0].areas, ["france", "belgium"]);
        // In Belgium from 1925 on: Belgium's revolution of 1930, but no more of France's wars.
        let stops = [
            stop(1892, &["france"]),
            stop(1925, &["belgium"]),
            stop(1965, &["belgium"]),
        ];
        let shown = select(LIFE, &stops, &tables(), &BTreeSet::new());
        assert_eq!(ids(&shown), ["ww1", "flu", "be"]);
    }

    #[test]
    fn without_a_place_only_the_world_is_left() {
        let shown = select(LIFE, &[], &tables(), &BTreeSet::new());
        assert_eq!(ids(&shown), ["flu"]);
    }

    #[test]
    fn a_hidden_event_is_not_shown() {
        let stops = [stop(1892, &["france"])];
        let hidden = BTreeSet::from(["ww1".to_owned(), "flu".to_owned()]);
        assert_eq!(ids(&select(LIFE, &stops, &tables(), &hidden)), ["ww2"]);
    }

    #[test]
    fn an_event_where_the_person_lived_is_shown_however_little_known() {
        let mut tables = tables();
        let murder = tables.get_mut("aisne").unwrap().1.last_mut().unwrap();
        murder.places = vec!["laon".to_owned()];
        let mut home = stop(1892, &["france", "aisne"]);
        home.places.push("laon".to_owned());
        let shown = select(LIFE, &[home], &tables, &BTreeSet::new());
        assert!(ids(&shown).contains(&"murder"));
    }

    #[test]
    fn of_nested_wars_the_best_known_is_kept() {
        let mut coalitions = event("coalitions", Category::War, 1792, 1815, 32);
        let mut revolution = event("revolutionary", Category::War, 1792, 1802, 58);
        revolution.parents = vec!["coalitions".to_owned()];
        let mut first = event("first", Category::War, 1792, 1797, 47);
        first.parents = vec!["revolutionary".to_owned(), "coalitions".to_owned()];
        coalitions.parents = Vec::new();
        let tables = AreaEvents::from([(
            "france".to_owned(),
            (AreaKind::Country, vec![coalitions, revolution, first]),
        )]);
        let shown = select(
            ((1770, 1, 1), (1830, 1, 1)),
            &[stop(1770, &["france"])],
            &tables,
            &BTreeSet::new(),
        );
        assert_eq!(ids(&shown), ["revolutionary"]);
    }

    #[test]
    fn what_is_of_note() {
        let mut war = event("w", Category::War, 1914, 1918, 269);
        assert!(war.of_note());
        war.battles = 1;
        assert!(!war.of_note());
        // Two centuries of crusades are a period.
        assert!(!event("c", Category::War, 1095, 1291, 171).of_note());
        // So is the Cold War, which Wikidata gives France as a war; the Wars of Religion are not.
        assert!(!event("k", Category::War, 1945, 1991, 211).of_note());
        assert!(event("r", Category::War, 1562, 1598, 60).of_note());
        let mut aids = event("a", Category::Pandemic, 1959, 1959, 213);
        aids.end = None;
        assert!(!aids.of_note());
        assert!(!event("e", Category::Epidemic, 1832, 1832, 1).of_note());
        let mut nameless = event("n", Category::Local, 1900, 1900, 9);
        nameless.label_fr = String::new();
        assert!(!nameless.of_note());
    }
}
