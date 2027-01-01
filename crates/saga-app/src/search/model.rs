//! The search of the D2 mockup, without GPUI: an index of the tree's people, families, events, places, sources and notes, held in memory, and the free-text query over it.
//!
//! Gramps has no global search: its views each filter their own list, through the sidebar filter and the filter rules of gramps/gen/filters/. Saga's ⌘K search is an addition of the interface (`port/notes.md`, M7). The index is built once from the tree, on a background thread through a read-only connection, and again after each change: reading every event's JSON on each keystroke would take seconds on a tree of 100,000 people, and SQL's `LIKE '%…%'` uses no index.
//!
//! A query is words, all of which must match (and). A word matches when the object's text contains it, case and accents ignored; a word ending in `*` matches a word of the text that starts with it (`18*`: any year 18xx). A person's text holds their names, with the nickname, the first name used and the particles, their Gramps ID, and the type, year and place of their events, so `delorme lanvézec 18*` finds the Delormes with an event at Lanvézec in the 1800s. A query that is a Gramps ID also offers to go to that object. "Sounds like" matches the people's names by soundex (gramps/gen/soundex.py), word by word; the particles are left out, so that "du" does not find every "de".

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use saga_calc::dbread::ReadDb;
use saga_calc::filters::{Error as FilterError, FilterList, GenericFilter, Namespace, Rule};
use saga_calc::soundex::soundex;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::eventbase::EventBase;
use saga_model::eventroletype::EventRoleType;
use saga_model::person::Gender;
use saga_model::placebase::PlaceBase;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::sagatype::SagaType;

use crate::i18n::{fold, gramps, joins, tr, with_particle};

/// The kinds of objects searched, in the order the results show them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Person,
    Family,
    Event,
    Place,
    Source,
    Note,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Person,
        Kind::Family,
        Kind::Event,
        Kind::Place,
        Kind::Source,
        Kind::Note,
    ];

    /// The plural label of the kind's group.
    pub fn label(self) -> String {
        match self {
            Kind::Person => gramps("People"),
            Kind::Family => gramps("Families"),
            Kind::Event => gramps("Events"),
            Kind::Place => gramps("Places"),
            Kind::Source => gramps("Sources"),
            Kind::Note => gramps("Notes"),
        }
    }
}

/// One object of the index.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub kind: Kind,
    pub handle: Handle,
    pub saga_id: String,
    /// What the result shows first: a name, an event type, a title.
    pub label: String,
    /// The second line: years, date, who, place.
    pub detail: String,
    /// A person's gender; unknown for the other objects.
    pub gender: Gender,
    /// The searched text, folded (`fold`).
    text: String,
    /// A person's events, one line each ("Birth, Lanvézec, 1870"), to say why the person matched; their folded text beside.
    events: Vec<(String, String)>,
    /// The soundex codes of a person's names.
    soundex: Vec<String>,
    /// The particles of a person's names.
    particles: Vec<String>,
}

/// The index of a tree.
#[derive(Debug, Clone, Default)]
pub struct SearchIndex {
    pub entries: Vec<Entry>,
    /// Gramps ID (upper case) to the entry.
    by_id: HashMap<String, usize>,
    /// A child to the names of their parents, of each family: what tells two people of the same name apart.
    parents: HashMap<Handle, String>,
    /// How long the index took to build.
    pub built_in: Duration,
}

/// The small words of a surname: searched as they are written, never by their sound, or "Léa" would find every "Le Goff".
const PARTICLES: [&str; 17] = [
    "a", "d", "da", "de", "del", "den", "der", "des", "di", "du", "l", "la", "le", "les", "van",
    "von", "y",
];

/// The names of a person, as they are searched.
#[derive(Debug, Default, PartialEq)]
struct Names {
    /// Every name as it is written, its particle before it.
    text: String,
    /// The soundex codes: of a name as a whole ("Le Goff" answers "legoff"), and of each of its words.
    sounds: Vec<String>,
    /// The particles, folded.
    particles: Vec<String>,
}

fn names_of(person: &saga_model::person::Person) -> Names {
    let mut names = Names::default();
    for name in std::iter::once(&person.primary_name).chain(&person.alternate_names) {
        for given in [&name.first_name, &name.call, &name.nick, &name.famnick] {
            names.write(given);
            names.add_sounds(given, &[]);
        }
        for surname in &name.surname_list {
            let whole = with_particle(&surname.prefix, &surname.surname);
            names.write(&whole);
            names.write(&surname.connector);
            names.add_sounds(&surname.surname, &PARTICLES);
            if !surname.surname.is_empty() {
                names.sounds.push(soundex(&fold(&whole)));
            }
            for particle in [&surname.prefix, &surname.connector] {
                let words = fold(particle);
                let words = words.split(|c: char| !c.is_alphabetic());
                let words = words.filter(|word| !word.is_empty());
                names.particles.extend(words.map(str::to_owned));
            }
        }
    }
    for known in [&mut names.sounds, &mut names.particles] {
        known.sort();
        known.dedup();
    }
    names
}

impl Names {
    fn write(&mut self, name: &str) {
        if !name.is_empty() {
            self.text.push_str(name);
            self.text.push(' ');
        }
    }

    /// Add the codes of a name, but for its `particles`. It is folded first, as the words of a query are, so that "Œ" has the same code in both.
    fn add_sounds(&mut self, name: &str, particles: &[&str]) {
        let name = fold(name);
        if !name.is_empty() {
            self.sounds.push(soundex(&name));
        }
        for word in name.split(|c: char| !c.is_alphabetic()) {
            if particles.contains(&word) {
                self.particles.push(word.to_owned());
            } else if !word.is_empty() {
                self.sounds.push(soundex(word));
            }
        }
    }
}

/// The parts of a word of a query, each with its code; none when it is not a name, such as a year.
fn parts_of(word: &str) -> Vec<(&str, String)> {
    if !word.chars().all(|c| c.is_alphabetic() || joins(c)) {
        return Vec::new();
    }
    let parts = word.split(joins).filter(|part| !part.is_empty());
    parts.map(|part| (part, soundex(part))).collect()
}

impl SearchIndex {
    /// Read the whole tree.
    pub fn build(db: &DbGeneric) -> SearchIndex {
        let started = Instant::now();
        let displayer = saga_calc::display_name::displayer();
        let place_display = saga_calc::display_place::displayer();
        let mut entries = Vec::new();

        let mut places: HashMap<Handle, String> = HashMap::new();
        for place in db.iter_places().filter_map(Result::ok) {
            let Some(handle) = place.handle.clone() else {
                continue;
            };
            let title = place_display
                .display(db, Some(&place), None, 0)
                .unwrap_or_default();
            places.insert(handle.clone(), title.clone());
            let id = place.get_saga_id().cloned().unwrap_or_default();
            entries.push(Entry {
                kind: Kind::Place,
                gender: saga_model::person::Person::UNKNOWN,
                handle,
                text: fold(&format!("{title} {id} {}", place.get_type())),
                detail: place.get_type().to_string(),
                label: title,
                saga_id: id,
                events: Vec::new(),
                soundex: Vec::new(),
                particles: Vec::new(),
            });
        }

        // The events: type, date, year, place, description; who comes from the people and families below.
        struct EventInfo {
            line: String,
            text: String,
            date: String,
            place: String,
            year: String,
            id: String,
            who: Vec<String>,
        }
        let mut events: HashMap<Handle, EventInfo> = HashMap::new();
        let mut event_order = Vec::new();
        for event in db.iter_events().filter_map(Result::ok) {
            let Some(handle) = event.handle.clone() else {
                continue;
            };
            let date_obj = event.get_date_object();
            let date = if date_obj.is_empty() {
                String::new()
            } else {
                saga_date::datehandler::display(date_obj)
            };
            let year = saga_date::year_label(date_obj);
            let place = places
                .get(event.get_place_handle())
                .cloned()
                .unwrap_or_default();
            let kind = event.get_type().to_string();
            let mut line = kind.clone();
            for part in [&place, &year] {
                if !part.is_empty() {
                    line.push_str(", ");
                    line.push_str(part);
                }
            }
            let id = event.get_saga_id().cloned().unwrap_or_default();
            let text = fold(&format!(
                "{kind} {} {place} {}",
                // The sign and the year are two words.
                year.replace('\u{a0}', " "),
                event.get_description()
            ));
            events.insert(
                handle.clone(),
                EventInfo {
                    line,
                    text,
                    date,
                    place,
                    year,
                    id,
                    who: Vec::new(),
                },
            );
            event_order.push(handle);
        }

        let mut names: HashMap<Handle, String> = HashMap::new();
        for person in db.iter_people().filter_map(Result::ok) {
            let Some(handle) = person.handle.clone() else {
                continue;
            };
            let name = displayer.display(&person).unwrap_or_default();
            names.insert(handle.clone(), name.clone());
            let year = |r: Option<&saga_model::eventref::EventRef>| {
                r.and_then(|r| r.r#ref.as_ref())
                    .and_then(|h| events.get(h))
                    .map(|e| e.year.clone())
                    .unwrap_or_default()
            };
            let (birth, death) = (year(person.get_birth_ref()), year(person.get_death_ref()));
            let detail = saga_date::life_label(&birth, &death);
            let mut own = Vec::new();
            for event_ref in person.get_event_ref_list() {
                let Some(info) = event_ref.r#ref.as_ref().and_then(|h| events.get_mut(h)) else {
                    continue;
                };
                if event_ref.get_role().value() == EventRoleType::PRIMARY
                    || event_ref.get_role().value() == EventRoleType::FAMILY
                {
                    info.who.push(name.clone());
                }
                own.push((info.line.clone(), info.text.clone()));
            }
            let id = person.get_saga_id().cloned().unwrap_or_default();
            let Names {
                text: written,
                sounds,
                particles,
            } = names_of(&person);
            let mut text = fold(&format!("{name} {written} {id}"));
            for (_, t) in &own {
                text.push(' ');
                text.push_str(t);
            }
            entries.push(Entry {
                kind: Kind::Person,
                gender: person.get_gender(),
                handle,
                saga_id: id,
                label: name,
                detail,
                text,
                events: own,
                soundex: sounds,
                particles,
            });
        }

        let mut parents: HashMap<Handle, String> = HashMap::new();
        for family in db.iter_families().filter_map(Result::ok) {
            let Some(handle) = family.handle.clone() else {
                continue;
            };
            let name =
                |h: Option<&Handle>| h.and_then(|h| names.get(h)).cloned().unwrap_or_default();
            let (father, mother) = (
                name(family.get_father_handle()),
                name(family.get_mother_handle()),
            );
            let couple: Vec<&str> = [father.as_str(), mother.as_str()]
                .into_iter()
                .filter(|n| !n.is_empty())
                .collect();
            if !couple.is_empty() {
                for child in family.get_child_ref_list() {
                    if let Some(child) = &child.r#ref {
                        parents
                            .entry(child.clone())
                            .or_insert_with(|| couple.join(" ⚭ "));
                    }
                }
            }
            let label = format!("{father} ⚭ {mother}");
            let mut text = fold(&format!("{father} {mother} {}", family.get_relationship()));
            for event_ref in family.get_event_ref_list() {
                let Some(info) = event_ref.r#ref.as_ref().and_then(|h| events.get_mut(h)) else {
                    continue;
                };
                info.who.push(label.clone());
                text.push(' ');
                text.push_str(&info.text);
            }
            let id = family.get_saga_id().cloned().unwrap_or_default();
            text.push(' ');
            text.push_str(&fold(&id));
            entries.push(Entry {
                kind: Kind::Family,
                gender: saga_model::person::Person::UNKNOWN,
                handle,
                saga_id: id,
                label,
                detail: family.get_relationship().to_string(),
                text,
                events: Vec::new(),
                soundex: Vec::new(),
                particles: Vec::new(),
            });
        }

        for handle in event_order {
            let info = events.remove(&handle).unwrap_or_else(|| unreachable!());
            let who = info.who.join(", ");
            let mut detail = info.date.clone();
            for part in [&info.place, &who] {
                if !part.is_empty() {
                    if !detail.is_empty() {
                        detail.push_str(" · ");
                    }
                    detail.push_str(part);
                }
            }
            entries.push(Entry {
                kind: Kind::Event,
                gender: saga_model::person::Person::UNKNOWN,
                handle,
                text: format!("{} {} {}", info.text, fold(&who), fold(&info.id)),
                label: info.line.split(',').next().unwrap_or_default().to_owned(),
                saga_id: info.id,
                detail,
                events: Vec::new(),
                soundex: Vec::new(),
                particles: Vec::new(),
            });
        }

        for source in db.iter_sources().filter_map(Result::ok) {
            let Some(handle) = source.handle.clone() else {
                continue;
            };
            let id = source.get_saga_id().cloned().unwrap_or_default();
            entries.push(Entry {
                kind: Kind::Source,
                gender: saga_model::person::Person::UNKNOWN,
                handle,
                text: fold(&format!(
                    "{} {} {} {} {id}",
                    source.get_title(),
                    source.get_author(),
                    source.get_publication_info(),
                    source.get_abbreviation()
                )),
                label: source.get_title().clone(),
                detail: source.get_author().clone(),
                saga_id: id,
                events: Vec::new(),
                soundex: Vec::new(),
                particles: Vec::new(),
            });
        }

        for note in db.iter_notes().filter_map(Result::ok) {
            let Some(handle) = note.handle.clone() else {
                continue;
            };
            let id = note.get_saga_id().cloned().unwrap_or_default();
            let body = note.get();
            let first: String = body
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(120)
                .collect();
            entries.push(Entry {
                kind: Kind::Note,
                gender: saga_model::person::Person::UNKNOWN,
                handle,
                text: fold(&format!("{body} {id}")),
                label: first,
                detail: note.get_type().to_string(),
                saga_id: id,
                events: Vec::new(),
                soundex: Vec::new(),
                particles: Vec::new(),
            });
        }

        entries.sort_by_key(|e| e.kind);
        let by_id = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| !e.saga_id.is_empty())
            .map(|(i, e)| (e.saga_id.to_uppercase(), i))
            .collect();
        SearchIndex {
            entries,
            by_id,
            parents,
            built_in: started.elapsed(),
        }
    }

    /// The names of a person's parents, empty when none is known.
    pub fn parents_of(&self, handle: &str) -> &str {
        self.parents.get(handle).map_or("", String::as_str)
    }

    /// The entry of a Gramps ID, any case.
    pub fn by_saga_id(&self, id: &str) -> Option<&Entry> {
        self.by_id
            .get(&id.trim().to_uppercase())
            .map(|&i| &self.entries[i])
    }

    /// Run a query: the matches of each kind wanted, at most `limit` kept per kind, all counted.
    pub fn search(&self, query: &str, kinds: &[Kind], sounds_like: bool, limit: usize) -> Results {
        self.search_with(query, kinds, sounds_like, limit, None)
    }

    /// Run a query with the people the rule bar keeps: only they are found among the people, and an empty query finds them all.
    pub fn search_with(
        &self,
        query: &str,
        kinds: &[Kind],
        sounds_like: bool,
        limit: usize,
        people: Option<&HashSet<Handle>>,
    ) -> Results {
        let started = Instant::now();
        let words: Vec<String> = fold(query).split_whitespace().map(str::to_owned).collect();
        let mut results = Results {
            id: None,
            groups: Vec::new(),
            took: Duration::ZERO,
        };
        if words.is_empty() && people.is_none() {
            return results;
        }
        if words.len() == 1 {
            results.id = self.by_id.get(&words[0].to_uppercase()).copied();
        }
        let parts: Vec<Vec<(&str, String)>> = words
            .iter()
            .map(|w| if sounds_like { parts_of(w) } else { Vec::new() })
            .collect();
        let mut groups: Vec<Group> = Vec::new();
        for (i, entry) in self.entries.iter().enumerate() {
            if !kinds.contains(&entry.kind) {
                continue;
            }
            if let Some(people) = people {
                if entry.kind != Kind::Person {
                    if words.is_empty() {
                        continue;
                    }
                } else if !people.contains(&entry.handle) {
                    continue;
                }
            }
            let all = words.iter().zip(&parts).all(|(word, parts)| {
                matches_word(&entry.text, word)
                    || !parts.is_empty()
                        && parts.iter().all(|(part, code)| {
                            entry.soundex.contains(code)
                                || entry.particles.iter().any(|p| p == part)
                        })
            });
            if !all {
                continue;
            }
            if groups.last().is_none_or(|g| g.kind != entry.kind) {
                groups.push(Group {
                    kind: entry.kind,
                    count: 0,
                    hits: Vec::new(),
                });
            }
            let group = groups.last_mut().unwrap_or_else(|| unreachable!());
            group.count += 1;
            if group.hits.len() < limit {
                group.hits.push(Hit {
                    entry: i,
                    why: why(entry, &words),
                });
            }
        }
        results.groups = groups;
        results.took = started.elapsed();
        results
    }
}

/// Whether a folded text matches one folded word of the query.
fn matches_word(text: &str, word: &str) -> bool {
    match word.strip_suffix('*') {
        Some(prefix) if !prefix.is_empty() => text
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w.starts_with(prefix)),
        Some(_) => true,
        None => text.contains(word),
    }
}

/// Why a person matched: the first of their events that a word of the query names and their name does not.
fn why(entry: &Entry, words: &[String]) -> String {
    if entry.kind != Kind::Person {
        return String::new();
    }
    let name = fold(&format!("{} {}", entry.label, entry.saga_id));
    let others: Vec<&String> = words.iter().filter(|w| !matches_word(&name, w)).collect();
    if others.is_empty() {
        return String::new();
    }
    entry
        .events
        .iter()
        .find(|(_, text)| others.iter().any(|w| matches_word(text, w)))
        .map(|(line, _)| line.clone())
        .unwrap_or_default()
}

/// One result.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// Its entry in the index.
    pub entry: usize,
    /// For a person: the event that the query named.
    pub why: String,
}

/// The results of one kind.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub kind: Kind,
    /// Every match of the kind.
    pub count: usize,
    /// The first matches, up to the limit.
    pub hits: Vec<Hit>,
}

/// The results of a query.
#[derive(Debug, Clone, PartialEq)]
pub struct Results {
    /// The entry whose Gramps ID the query is.
    pub id: Option<usize>,
    pub groups: Vec<Group>,
    pub took: Duration,
}

impl Results {
    /// Every match.
    pub fn total(&self) -> usize {
        self.groups.iter().map(|g| g.count).sum()
    }

    /// The count of a kind.
    pub fn count(&self, kind: Kind) -> usize {
        self.groups
            .iter()
            .find(|g| g.kind == kind)
            .map_or(0, |g| g.count)
    }

    /// "56 results · 4 ms".
    pub fn summary(&self) -> String {
        format!(
            "{} · {} ms",
            tr("%d results").replace("%d", &self.total().to_string()),
            self.took.as_millis()
        )
    }
}

/// The kinds of rule of the D2 rule bar, each a person filter rule of gramps/gen/filters/rules/person/.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuleKind {
    /// "Name contains …": `SearchName` (_searchname.py), on every name of the person.
    Name,
    /// "An event at …": `HasEvent` (_hasevent.py) with only the place, in any role.
    Place,
    /// "Date between … and …": `HasEvent` with only a date range, in any role.
    Dates,
}

impl RuleKind {
    pub const ALL: [RuleKind; 3] = [RuleKind::Name, RuleKind::Place, RuleKind::Dates];

    /// The label of the kind in the "+ Rule" form.
    pub fn label(self) -> String {
        match self {
            RuleKind::Name => tr("Name contains"),
            RuleKind::Place => tr("An event at"),
            RuleKind::Dates => tr("Date between"),
        }
    }
}

/// A rule of the rule bar.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SearchRule {
    pub kind: RuleKind,
    /// The name, the place, or the first year.
    pub value: String,
    /// The last year of a date rule.
    pub value2: String,
}

impl SearchRule {
    pub fn new(kind: RuleKind, value: &str, value2: &str) -> SearchRule {
        SearchRule {
            kind,
            value: value.trim().to_owned(),
            value2: value2.trim().to_owned(),
        }
    }

    /// Whether the rule has what it needs: a text, or two years.
    pub fn is_complete(&self) -> bool {
        match self.kind {
            RuleKind::Dates => self.years().is_some(),
            _ => !self.value.is_empty(),
        }
    }

    fn years(&self) -> Option<(i64, i64)> {
        let first = self.value.parse::<i64>().ok()?;
        let last = self.value2.parse::<i64>().ok()?;
        Some((first.min(last), first.max(last)))
    }

    /// The chip of the rule bar: Name contains “Delorme”.
    pub fn label(&self) -> String {
        match self.kind {
            RuleKind::Name => tr("Name contains “%s”").replace("%s", &self.value),
            RuleKind::Place => tr("An event at %s").replace("%s", &self.value),
            RuleKind::Dates => {
                let (first, last) = self.years().unwrap_or_default();
                tr("Date between %1 and %2")
                    .replace("%1", &first.to_string())
                    .replace("%2", &last.to_string())
            }
        }
    }

    /// The date of a date rule, in the words of the date displayer, which the rule's date parser reads back: "between 1800 and 1899".
    fn date_text(&self) -> String {
        let Some((first, last)) = self.years() else {
            return String::new();
        };
        let mut date = saga_date::date::Date::new();
        let value = saga_date::date::DateVal {
            start: saga_date::date::Dmy::new(0, 0, first, false),
            stop: Some(saga_date::date::Dmy::new(0, 0, last, false)),
        };
        let args = saga_date::date::SetArgs {
            modifier: Some(saga_date::date::Modifier::Range),
            value: Some(value),
            ..Default::default()
        };
        if date.set(args).is_err() {
            return String::new();
        }
        saga_date::datehandler::display(&date)
    }

    /// The Gramps rule: `SearchName([name])`, or `HasEvent([type, date, place, description, participants, primary role])` with the type empty (any) and the primary role off (any role).
    pub fn gramps_rule(&self) -> Arc<dyn Rule> {
        use saga_calc::filters::rules::person::{hasevent, searchname};
        match self.kind {
            RuleKind::Name => searchname::CLASS.new_rule(vec![self.value.clone()], false, false),
            RuleKind::Place => hasevent::CLASS.new_rule(
                vec![
                    String::new(),
                    String::new(),
                    self.value.clone(),
                    String::new(),
                    String::new(),
                    "0".to_owned(),
                ],
                false,
                false,
            ),
            RuleKind::Dates => hasevent::CLASS.new_rule(
                vec![
                    String::new(),
                    self.date_text(),
                    String::new(),
                    String::new(),
                    String::new(),
                    "0".to_owned(),
                ],
                false,
                false,
            ),
        }
    }
}

/// The person filter of the rules: all of them must match (`and`), as the rule bar says.
pub fn rules_filter(rules: &[SearchRule]) -> GenericFilter {
    let mut filter = GenericFilter::new(Namespace::Person);
    for rule in rules.iter().filter(|r| r.is_complete()) {
        filter.add_rule(rule.gramps_rule());
    }
    filter
}

/// The people the rules keep.
pub fn apply_rules(db: &dyn ReadDb, rules: &[SearchRule]) -> Result<HashSet<Handle>, FilterError> {
    Ok(rules_filter(rules)
        .apply(db, None, false)?
        .into_iter()
        .collect())
}

/// Why a filter could not be saved.
#[derive(Debug)]
pub enum SaveError {
    /// The name is empty.
    NoName,
    /// A person filter of that name exists. Gramps' filter editor replaces it (`EditFilter.on_ok` removes it from the list `get_filters` returns); `saga_calc::filters::FilterList` gives no way to remove a filter, so Saga asks for another name.
    Exists,
    Io(std::io::Error),
}

/// "Save as filter": the rules become the custom person filter `name` of `list`, which is written to its file (`custom_filters.xml`, as Gramps' filter editor saves it).
pub fn save_filter(list: &FilterList, name: &str, rules: &[SearchRule]) -> Result<(), SaveError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(SaveError::NoName);
    }
    if list
        .get_filters(Namespace::Person.name())
        .iter()
        .any(|f| f.get_name() == name)
    {
        return Err(SaveError::Exists);
    }
    let mut filter = rules_filter(rules);
    filter.set_name(name);
    list.add(Namespace::Person.name(), Arc::new(filter));
    list.save().map_err(SaveError::Io)
}

#[cfg(test)]
mod tests {
    use super::*;
    use saga_model::name::Name;
    use saga_model::person::Person;
    use saga_model::surname::Surname;

    fn names(first: &str, famnick: &str, surname: [&str; 3]) -> Names {
        let [prefix, surname, connector] = surname.map(str::to_owned);
        let surname = Surname {
            prefix,
            surname,
            connector,
            ..Surname::new()
        };
        names_of(&Person {
            primary_name: Name {
                first_name: first.to_owned(),
                famnick: famnick.to_owned(),
                surname_list: vec![surname],
                ..Name::new()
            },
            ..Person::new()
        })
    }

    #[test]
    fn a_family_nickname_and_a_connector_are_searched() {
        let names = names("", "Les Roux", ["", "Garcia", "y"]);
        assert_eq!(names.text, "Les Roux Garcia y ");
        assert_eq!(names.particles, ["y"]);
        assert!(names.sounds.contains(&soundex("roux")));
        assert!(!names.sounds.contains(&soundex("y")));
    }

    #[test]
    fn any_particle_is_left_out_of_the_sounds() {
        let names = names("", "", ["zu", "Carmo", ""]);
        assert_eq!(names.particles, ["zu"]);
        assert!(!names.sounds.contains(&soundex("zoe")));
        assert!(names.sounds.contains(&soundex("zucarmo")));
    }

    #[test]
    fn a_missing_surname_has_no_sound() {
        let names = names("Jean (Paul)", "", ["", "", ""]);
        assert!(!names.sounds.contains(&soundex("zoe")));
        assert!(names.sounds.contains(&soundex("pol")));
    }
}
