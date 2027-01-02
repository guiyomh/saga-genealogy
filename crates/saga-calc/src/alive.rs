//! Port of gramps/gen/utils/alive.py: a best guess of whether a person is alive, from the dates of their events and of their family's.
//!
//! Deviations (`port/notes.md`, M6): the four preferences are read when a [`ProbablyAlive`] is made, where Gramps caches them at import and `update_constants` refreshes them; `Today()` is the date of `saga_db::clock`, which tests fix as the oracle fixes Gramps' clock; Gramps turns Python's `RuntimeError` (the recursion limit) in the descendant or ancestor scan into a `DatabaseError`, Saga stops at a depth of [`MAX_DEPTH`] generations; the message of that error names the person with the process name displayer, so it must not be called while that displayer is locked; nothing is logged; the whole tree is read, even through a proxy that hides a part of it.

use std::collections::HashSet;

use saga_date::date::{Comparison, Date, Modifier};
use saga_db::DbError;
use saga_i18n::glocale;
use saga_model::baseobj::Handle;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::person::Person;

use crate::config::config;
use crate::dbread::ReadDb;

/// The depth at which Saga stops a descendant or ancestor scan, where Gramps reaches Python's recursion limit.
pub const MAX_DEPTH: i64 = 1000;

/// What `probably_alive_range` can raise.
#[derive(Debug)]
pub enum AliveError {
    /// A `HandleError` reading the tree.
    Db(DbError),
    /// `DatabaseError`: a loop in the descendants or ancestors.
    Loop(String),
}

impl From<DbError> for AliveError {
    fn from(err: DbError) -> Self {
        AliveError::Db(err)
    }
}

impl std::fmt::Display for AliveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AliveError::Db(err) => write!(f, "{err}"),
            AliveError::Loop(msg) => write!(f, "DatabaseError: {msg}"),
        }
    }
}

impl std::error::Error for AliveError {}

/// `(birth_date, death_date, explain_text, related_person)`.
#[derive(Debug, Clone, Default)]
pub struct AliveRange {
    pub birth: Option<Date>,
    pub death: Option<Date>,
    pub explain: String,
    pub relative: Option<Person>,
}

/// The birth and the death reckoned for someone, and the clue they come from.
#[derive(Debug)]
struct Estimate {
    birth: Date,
    death: Date,
    explain: String,
    /// Whose dates they come from.
    relative: Option<Person>,
}

impl From<Option<Estimate>> for AliveRange {
    fn from(estimate: Option<Estimate>) -> Self {
        estimate.map_or_else(AliveRange::default, |estimate| AliveRange {
            birth: Some(estimate.birth),
            death: Some(estimate.death),
            explain: estimate.explain,
            relative: estimate.relative,
        })
    }
}

/// A date read in the tree, and the words that say where it comes from.
#[derive(Debug, Clone)]
struct Clue {
    date: Date,
    source: String,
}

impl Clue {
    fn new(date: Date, source: &str) -> Self {
        Clue {
            date,
            source: tr(source),
        }
    }

    fn year(&self) -> i64 {
        self.date.get_year()
    }
}

/// `get_person_bd`: what the tree records of the life of a person. The dates are valid, and their year is known.
#[derive(Debug, Default)]
struct Recorded {
    birth: Option<Clue>,
    death: Option<Clue>,
    /// A death, or what stands for one, is recorded, dated or not.
    is_dead: bool,
}

/// The first and the last of some years.
#[derive(Debug, Clone, Copy)]
struct YearRange {
    min: i64,
    max: i64,
}

impl YearRange {
    /// The smallest range that holds all of these, `None` without any.
    fn over(ranges: impl IntoIterator<Item = YearRange>) -> Option<Self> {
        ranges.into_iter().reduce(|a, b| YearRange {
            min: a.min.min(b.min),
            max: a.max.max(b.max),
        })
    }
}

impl From<i64> for YearRange {
    fn from(year: i64) -> Self {
        YearRange {
            min: year,
            max: year,
        }
    }
}

/// The earliest or the latest year someone can be born, as the clues bring it closer, and the clue that says so.
#[derive(Debug, Default)]
struct Limit {
    year: Option<i64>,
    because: String,
}

impl Limit {
    /// Not before this year.
    fn raise(&mut self, year: i64, because: &str) {
        if self.year.is_none_or(|known| year > known) {
            self.set(year, because);
        }
    }

    /// Not after this year.
    fn lower(&mut self, year: i64, because: &str) {
        if self.year.is_none_or(|known| year < known) {
            self.set(year, because);
        }
    }

    fn set(&mut self, year: i64, because: &str) {
        self.year = Some(year);
        self.because = tr(because);
    }

    /// The year, 0 being none.
    fn year(&self) -> Option<i64> {
        self.year.filter(|year| *year != 0)
    }
}

/// When someone can be born.
#[derive(Debug, Default)]
struct BirthLimits {
    earliest: Limit,
    latest: Limit,
}

impl BirthLimits {
    /// The birth, as a date. Without a limit, it is not valid.
    fn date(&self) -> Date {
        match (self.earliest.year(), self.latest.year()) {
            (Some(earliest), Some(latest)) => until(Date::from_year(earliest), latest, 0, 0),
            (Some(earliest), None) => {
                let mut date = Date::from_ymd(earliest, 1, 1);
                date.set_modifier(Modifier::After);
                date
            }
            (None, Some(latest)) => {
                let mut date = Date::from_ymd(latest, 12, 31);
                date.set_modifier(Modifier::Before);
                date
            }
            (None, None) => Date::new(),
        }
    }
}

/// The closest generation of descendants with a date.
#[derive(Debug)]
struct Descendants {
    births: Option<YearRange>,
    deaths: Option<YearRange>,
    generations: i64,
    /// The parent of those with the dates.
    parent: Person,
}

/// From this date until that day.
fn until(mut date: Date, year: i64, month: i64, day: i64) -> Date {
    date.set_modifier(Modifier::Range);
    date.set2_yr_mon_day(year, month, day)
        .expect("a range has an end");
    date
}

fn tr(msgid: &str) -> String {
    glocale().sgettext(msgid, "")
}

/// Python's `str.format` with named string arguments.
fn format(template: &str, args: &[(&str, &str)]) -> String {
    args.iter()
        .fold(template.to_owned(), |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
}

/// `Today()`, from the clock tests fix.
pub fn today() -> Date {
    let secs = saga_db::clock::time() as i64;
    // 2440588 is the serial day number of 1970-01-01.
    let (y, m, d) = saga_date::gcalendar::gregorian_ymd(2_440_588 + secs.div_euclid(86_400));
    Date::from_ymd(y, m, d)
}

/// Today, as Saga keeps the day of a search or a task: "2026-12-27".
pub fn today_text() -> String {
    let today = today();
    format!(
        "{:04}-{:02}-{:02}",
        today.get_year(),
        today.get_month(),
        today.get_day()
    )
}

/// A handle that leads somewhere.
fn handle_of(handle: Option<&Handle>) -> Option<&str> {
    handle.map(String::as_str).filter(|h| !h.is_empty())
}

/// `ProbablyAlive`: the tree, and how long people live and how far apart they are born, in years.
struct ProbablyAlive<'a> {
    db: &'a dyn ReadDb,
    max_sib_age_diff: i64,
    max_age_prob_alive: i64,
    avg_generation_gap: i64,
    min_generation_years: i64,
}

impl<'a> ProbablyAlive<'a> {
    /// `ProbablyAlive(db, ...)`: a `None` takes the preference.
    fn new(
        db: &'a dyn ReadDb,
        max_sib_age_diff: Option<i64>,
        max_age_prob_alive: Option<i64>,
        avg_generation_gap: Option<i64>,
    ) -> Self {
        let cfg = config();
        let pref = |key: &str, default: i64| {
            cfg.get(key)
                .ok()
                .and_then(|v| v.as_int())
                .unwrap_or(default)
        };
        Self {
            db,
            max_sib_age_diff: max_sib_age_diff
                .unwrap_or_else(|| pref("behavior.max-sib-age-diff", 20)),
            max_age_prob_alive: max_age_prob_alive
                .unwrap_or_else(|| pref("behavior.max-age-prob-alive", 110)),
            avg_generation_gap: avg_generation_gap
                .unwrap_or_else(|| pref("behavior.avg-generation-gap", 20)),
            min_generation_years: pref("behavior.min-generation-years", 13),
        }
    }

    /// `probably_alive_range`: likely birth and death dates, from the person's events, or else from those of their family, the closest first.
    fn estimate(&self, person: &Person) -> Result<Option<Estimate>, AliveError> {
        if let Some(found) = self.by_close_family(person)? {
            return Ok(Some(found));
        }
        if let Some(found) = self.by_couples(person, |spouse| self.by_close_family(spouse))? {
            return Ok(Some(found));
        }
        if let Some(found) = self.by_lineage(person)? {
            return Ok(Some(found));
        }
        // The spouse is asked again, this time with their own lineage.
        self.by_couples(person, |spouse| match self.by_close_family(spouse)? {
            Some(found) => Ok(Some(found)),
            None => self.by_lineage(spouse),
        })
    }

    /// The events a person has in their own right, read one by one.
    fn own_events(&self, person: &Person) -> impl Iterator<Item = Result<Event, DbError>> {
        person
            .get_event_ref_list()
            .iter()
            .filter(|event_ref| event_ref.get_role().is_primary())
            .map(|event_ref| self.event_of(event_ref))
    }

    fn event_of(&self, event_ref: &EventRef) -> Result<Event, DbError> {
        self.db
            .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())
    }

    fn recorded(&self, person: &Person) -> Result<Recorded, DbError> {
        let (death, is_dead) = self.recorded_death(person)?;
        let birth = self.recorded_birth(person)?;
        Ok(Recorded {
            birth,
            death,
            is_dead,
        })
    }

    /// The death, or else what stands for it, such as a burial; and whether there is one, dated or not.
    fn recorded_death(&self, person: &Person) -> Result<(Option<Clue>, bool), DbError> {
        let mut is_dead = false;
        if let Some(death_ref) = person.get_death_ref()
            && death_ref.get_role().is_primary()
        {
            let date = self.event_of(death_ref)?.date;
            is_dead = true;
            if is_dated(&date) {
                return Ok((Some(Clue::new(date, "date")), is_dead));
            }
        }
        for event in self.own_events(person) {
            let event = event?;
            if event.r#type.is_death_fallback() {
                is_dead = true;
                let mut date = event.date;
                if is_dated(&date) {
                    if date.get_modifier() == Modifier::None {
                        date.set_modifier(Modifier::Before);
                    }
                    return Ok((Some(Clue::new(date, "date fallback")), is_dead));
                }
            }
        }
        Ok((None, is_dead))
    }

    /// The birth, or else what stands for it, such as a baptism.
    fn recorded_birth(&self, person: &Person) -> Result<Option<Clue>, DbError> {
        if let Some(birth_ref) = person.get_birth_ref()
            && birth_ref.get_role().is_primary()
        {
            let date = self.event_of(birth_ref)?.date;
            if is_dated(&date) {
                return Ok(Some(Clue::new(date, "date")));
            }
        }
        for event in self.own_events(person) {
            let event = event?;
            if event.r#type.is_birth_fallback() && is_dated(&event.date) {
                return Ok(Some(Clue::new(event.date, "date fallback")));
            }
        }
        Ok(None)
    }

    /// The years of the births of a person, or else of what stands for them.
    fn birth_years(&self, person: &Person) -> Result<Option<YearRange>, DbError> {
        let events = self.own_events(person).collect::<Result<Vec<_>, _>>()?;
        let years = |counts: fn(&EventType) -> bool| {
            let dated = events
                .iter()
                .filter(|event| counts(&event.r#type) && event.date.get_year_valid());
            YearRange::over(dated.map(|event| event.date.get_year().into()))
        };
        Ok(years(EventType::is_birth).or_else(|| years(EventType::is_birth_fallback)))
    }

    /// From what is recorded of the person, completed by their parents and siblings.
    fn by_close_family(&self, person: &Person) -> Result<Option<Estimate>, AliveError> {
        let recorded = self.recorded(person)?;
        let (birth, birth_source, latest_source) = match &recorded.birth {
            Some(birth) => (birth.date.clone(), birth.source.clone(), None),
            None => {
                let limits = self.birth_limits(person, recorded.death.as_ref())?;
                let latest = Some(limits.latest.because.clone());
                (limits.date(), limits.earliest.because, latest)
            }
        };
        if !birth.is_valid() {
            return Ok(None);
        }
        let death = match recorded.death {
            Some(death) => death,
            None => self.death_after(&birth, recorded.is_dead),
        };
        if !death.date.is_valid() {
            return Ok(None);
        }
        let (explanation, birth_max) = match latest_source {
            None => (
                "Direct evidence for this person - birth: {birth_min_src}, death: {death_src}",
                String::new(),
            ),
            Some(latest) if latest.is_empty() => (
                "inferred from parents and siblings - birth: {birth_min_src}, death: {death_src}",
                latest,
            ),
            Some(latest) => (
                "inferred from parents and siblings - birth: {birth_min_src} (earliest) to {birth_max_src} (latest), death: {death_src}",
                latest,
            ),
        };
        let explain = format(
            &tr(explanation),
            &[
                ("birth_min_src", &birth_source),
                ("birth_max_src", &birth_max),
                ("death_src", &death.source),
            ],
        );
        Ok(Some(Estimate {
            birth,
            death: death.date,
            explain,
            relative: Some(person.clone()),
        }))
    }

    /// When someone without a recorded birth can be born: their parents old enough and still living, themselves not too old at their death, and their siblings not too far.
    fn birth_limits(
        &self,
        person: &Person,
        death: Option<&Clue>,
    ) -> Result<BirthLimits, AliveError> {
        let mut limits = BirthLimits::default();
        let BirthLimits { earliest, latest } = &mut limits;
        let main_parents = main_parents_of(person);
        let (mut mother, mut father) = (Recorded::default(), Recorded::default());
        if let Some(parents) = main_parents {
            let parents = self.db.get_family_from_handle(parents)?;
            mother = self.recorded_of(handle_of(parents.mother_handle.as_ref()))?;
            father = self.recorded_of(handle_of(parents.father_handle.as_ref()))?;
        }
        let siblings = self.sibling_years(person, main_parents)?;
        let death_year = death
            .filter(|death| death.date.get_year_valid())
            .map(Clue::year);

        if let Some(birth) = &mother.birth {
            earliest.raise(birth.year() + self.min_generation_years, "mother's age");
        }
        if let Some(birth) = &father.birth {
            earliest.raise(birth.year() + self.min_generation_years, "father's age");
        }
        if let Some(year) = death_year.map(|year| year - self.max_age_prob_alive)
            && year != 0
        {
            earliest.raise(year, "from death date");
        }
        if let Some(death) = &mother.death {
            latest.lower(death.year(), "mother's death");
        }
        if let Some(death) = &father.death {
            latest.lower(death.year() + 1, "father's death");
        }
        if let Some(year) = death_year {
            latest.lower(year, "person's death");
        }
        if let Some(siblings) = siblings.filter(|years| years.max != 0) {
            earliest.raise(siblings.max - self.max_sib_age_diff, "oldest sibling's age");
            latest.lower(
                siblings.min + self.max_sib_age_diff,
                "youngest sibling's age",
            );
        }
        Ok(limits)
    }

    /// The years of birth of the siblings in the main family of parents.
    fn sibling_years(
        &self,
        person: &Person,
        main_parents: Option<&str>,
    ) -> Result<Option<YearRange>, DbError> {
        let mut years = Vec::new();
        for family_handle in person.get_parent_family_handle_list() {
            let family = self.db.get_family_from_handle(family_handle)?;
            if main_parents.is_some_and(|main| family_handle != main) {
                continue;
            }
            for child_ref in &family.child_ref_list {
                let child = self
                    .db
                    .get_person_from_handle(referenced_child(child_ref))?;
                if child.handle != person.handle {
                    years.extend(self.birth_years(&child)?);
                }
            }
        }
        Ok(YearRange::over(years))
    }

    /// The death of someone born on this date: `max_age_prob_alive` later, or any day until then, and until yesterday, for someone known to be dead.
    fn death_after(&self, birth: &Date, is_dead: bool) -> Clue {
        let mut oldest = birth.copy_offset_ymd(self.max_age_prob_alive, 0, 0);
        let mut death = birth.clone();
        let source = if is_dead {
            let now = today();
            if oldest.match_date(&now, Comparison::Ge) {
                oldest = now;
                oldest.set_yr_mon_day_offset(0, 0, -1);
            }
            death.set_text_value("");
            let (year, month, day) = (oldest.get_year(), oldest.get_month(), oldest.get_day());
            death = until(death, year, month, day);
            "birth date and known to be dead"
        } else {
            death.set_yr_mon_day_offset(self.max_age_prob_alive, 0, 0);
            "offset from birth date"
        };
        death.recalc_sort_value();
        Clue::new(death, source)
    }

    /// `spouse_test`: from the dates `estimate` gives a spouse, or from the events of the couple.
    fn by_couples(
        &self,
        person: &Person,
        estimate: impl Fn(&Person) -> Result<Option<Estimate>, AliveError>,
    ) -> Result<Option<Estimate>, AliveError> {
        for family_handle in person.get_family_handle_list() {
            let family = self.db.get_family_from_handle(family_handle)?;
            let (Some(mother), Some(father)) = (
                handle_of(family.mother_handle.as_ref()),
                handle_of(family.father_handle.as_ref()),
            ) else {
                continue;
            };
            let spouse = match person.handle.as_deref() {
                Some(handle) if handle == mother => Some(father),
                Some(handle) if handle == father => Some(mother),
                _ => None,
            };
            let spouse = self.person_of(spouse)?;
            if let Some(spouse) = &spouse
                && let Some(found) = estimate(spouse)?
                && let Some(found) = self.beside_spouse(found)
            {
                return Ok(Some(found));
            }
            for event_ref in family.get_event_ref_list() {
                let year = self.event_of(event_ref)?.date.get_year();
                if year != 0 {
                    let birth = year - self.avg_generation_gap;
                    return Ok(Some(Estimate {
                        birth: Date::from_year(birth),
                        death: Date::from_year(birth + self.max_age_prob_alive),
                        explain: tr("event with spouse"),
                        relative: spouse,
                    }));
                }
            }
        }
        Ok(None)
    }

    /// The dates of someone whose spouse has these: born within `avg_generation_gap` years of them.
    fn beside_spouse(&self, spouse: Estimate) -> Option<Estimate> {
        if spouse.birth.get_year() != 0 {
            let mut birth = spouse.birth.copy_offset_ymd(-self.avg_generation_gap, 0, 0);
            let years_after = if birth.is_compound() {
                2 * self.avg_generation_gap
            } else {
                birth.set_text_value("");
                let (year, month, day) = spouse.birth.get_ymd();
                birth = until(birth, year, month, day);
                self.avg_generation_gap
            };
            birth
                .set2_yr_mon_day_offset(years_after, 0, 0)
                .expect("a range has an end");
            return Some(Estimate {
                death: birth.copy_offset_ymd(self.max_age_prob_alive, 0, 0),
                birth,
                explain: tr("a spouse's birth-related date, ") + &spouse.explain,
                relative: spouse.relative,
            });
        }
        if spouse.death.get_year() != 0 {
            let death = spouse.death.get_year() + self.avg_generation_gap;
            return Some(Estimate {
                birth: Date::from_year(death - self.max_age_prob_alive),
                death: Date::from_year(death),
                explain: tr("a spouse's death-related date, ") + &spouse.explain,
                relative: spouse.relative,
            });
        }
        None
    }

    /// From the descendants, or else from the ancestors.
    fn by_lineage(&self, person: &Person) -> Result<Option<Estimate>, AliveError> {
        let descendants = self.walk(
            person,
            "Database error: loop in descendants of %s.",
            |person, generation| self.look_at_children(person, generation),
            closest_generation,
        )?;
        if let Some(found) = descendants {
            return Ok(Some(self.before_descendants(found)));
        }
        let ancestors = self.walk(
            person,
            "Database error: loop in ancestors of %s.",
            |person, generation| self.look_at_parents(person, generation),
            // The mother's side, when both are as close.
            |found| found.into_iter().min_by_key(|(_, generation)| *generation),
        )?;
        Ok(ancestors.map(|(estimate, _)| estimate))
    }

    /// From a person, generation after generation, each branch to its first clue; `closest` chooses between the branches of a person. Nobody is visited twice. The branches still open are in a list, not on the stack, which a long line without a date would fill.
    fn walk<T>(
        &self,
        person: &Person,
        too_deep: &str,
        look: impl Fn(&Person, i64) -> Result<Step<T>, AliveError>,
        closest: impl Fn(Vec<T>) -> Option<T>,
    ) -> Result<Option<T>, AliveError> {
        let mut seen = HashSet::new();
        // For each generation, the relatives left to visit, and what the others found.
        let mut open = vec![(Vec::new().into_iter(), Vec::new())];
        let mut next = Some(person.clone());
        loop {
            let generation = open.len() as i64;
            let Some((relatives, found)) = open.last_mut() else {
                return Ok(None);
            };
            if let Some(person) = next.take() {
                if enter(&person, generation, &mut seen, too_deep)? {
                    match look(&person, generation)? {
                        Step::Found(clue) => found.push(clue),
                        Step::Further(relatives) => open.push((relatives.into_iter(), Vec::new())),
                    }
                }
            } else if let Some(relative) = relatives.next() {
                next = Some(self.db.get_person_from_handle(&relative)?);
            } else {
                let clue = closest(std::mem::take(found));
                open.pop();
                match open.last_mut() {
                    Some((_, found)) => found.extend(clue),
                    None => return Ok(clue),
                }
            }
        }
    }

    /// `recurse_descendants`: the birth and death years of the children, or the children when they have none.
    fn look_at_children(
        &self,
        person: &Person,
        generation: i64,
    ) -> Result<Step<Descendants>, AliveError> {
        let mut children = Vec::new();
        let (mut births, mut deaths) = (Vec::new(), Vec::new());
        for family_handle in person.get_family_handle_list() {
            let family = self.db.get_family_from_handle(family_handle)?;
            for child_ref in &family.child_ref_list {
                let child = self.recorded_of(handle_of(child_ref.r#ref.as_ref()))?;
                children.push(referenced_child(child_ref).to_owned());
                births.extend(child.birth.map(|clue| YearRange::from(clue.year())));
                deaths.extend(child.death.map(|clue| YearRange::from(clue.year())));
            }
        }
        if births.is_empty() && deaths.is_empty() {
            return Ok(Step::Further(children));
        }
        Ok(Step::Found(Descendants {
            births: YearRange::over(births),
            deaths: YearRange::over(deaths),
            generations: generation,
            parent: person.clone(),
        }))
    }

    /// `estimate_bd_range_from_descendants`: born long enough before the descendants.
    fn before_descendants(&self, found: Descendants) -> Estimate {
        let generations = found.generations;
        let (birth, singular, plural) = match (found.births, found.deaths) {
            (Some(births), _) => {
                let mean = (births.min + births.max) as f64 / 2.0;
                // The year is cut, not rounded.
                let year = (mean - (generations * self.avg_generation_gap) as f64) as i64;
                let mut birth = Date::from_ymd(year, 1, 1);
                birth.set_modifier(Modifier::About);
                (
                    birth,
                    "descendant birth: {number_of} generation ",
                    "descendant birth: {number_of} generations ",
                )
            }
            (None, deaths) => {
                let deaths = deaths.expect("descendants are kept for a birth or a death");
                let latest = deaths.min - generations * self.min_generation_years;
                let earliest =
                    deaths.max - (generations * self.avg_generation_gap + self.max_age_prob_alive);
                let birth = Date::from_ymd(earliest.min(latest), 1, 1);
                (
                    until(birth, earliest.max(latest), 1, 1),
                    "descendant death: {number_of} generation ",
                    "descendant death: {number_of} generations ",
                )
            }
        };
        Estimate {
            death: birth.copy_offset_ymd(self.max_age_prob_alive, 0, 0),
            birth,
            explain: glocale()
                .ngettext(singular, plural, generations)
                .replace("{number_of}", &generations.to_string()),
            relative: Some(found.parent),
        }
    }

    /// `estimate_bd_range_by_ancestors`: what the dates of the parents tell, with their generation, or the parents when they have none.
    fn look_at_parents(
        &self,
        person: &Person,
        generation: i64,
    ) -> Result<Step<(Estimate, i64)>, AliveError> {
        let Some(family) = main_parents_of(person) else {
            return Ok(Step::Further(Vec::new()));
        };
        let family = self.db.get_family_from_handle(family)?;
        let mother = handle_of(family.mother_handle.as_ref());
        let father = handle_of(family.father_handle.as_ref());
        let years = generation * self.avg_generation_gap;
        Ok(match self.by_parents(mother, father, years)? {
            Some(found) => Step::Found((found, generation)),
            None => Step::Further(
                [mother, father]
                    .into_iter()
                    .flatten()
                    .map(Handle::from)
                    .collect(),
            ),
        })
    }

    /// From the birth of the parent born last, or else from the deaths of the parents, `years` before.
    fn by_parents(
        &self,
        mother: Option<&str>,
        father: Option<&str>,
        years: i64,
    ) -> Result<Option<Estimate>, AliveError> {
        let of_mother = self.recorded_of(mother)?;
        let of_father = self.recorded_of(father)?;
        let (birth, parent, clue) = match (of_mother.birth, of_father.birth) {
            (Some(hers), Some(his)) if his.date.match_date(&hers.date, Comparison::Gt) => {
                (his.date, father, tr("father birth ") + &his.source)
            }
            (Some(hers), _) => (hers.date, mother, tr("mother birth ") + &hers.source),
            (None, Some(his)) => (his.date, father, tr("father birth ") + &his.source),
            (None, None) => {
                let (first, last, parent, clue) = match (of_mother.death, of_father.death) {
                    (Some(hers), Some(his)) if his.date.match_date(&hers.date, Comparison::Gt) => {
                        // Gramps leaves out where the death comes from here.
                        (hers.date, his.date, father, tr("father death "))
                    }
                    (Some(hers), _) => {
                        let clue = tr("mother death ") + &hers.source;
                        (hers.date.clone(), hers.date, mother, clue)
                    }
                    (None, Some(his)) => {
                        let clue = tr("father death ") + &his.source;
                        (his.date.clone(), his.date, father, clue)
                    }
                    (None, None) => return Ok(None),
                };
                let birth = last.copy_offset_ymd(years - self.max_age_prob_alive, 0, 0);
                let birth = until(birth, years + first.get_year(), 1, 1);
                return self.after_ancestor(birth, parent, &clue);
            }
        };
        self.after_ancestor(birth.copy_offset_ymd(years, 0, 0), parent, &clue)
    }

    fn after_ancestor(
        &self,
        birth: Date,
        ancestor: Option<&str>,
        clue: &str,
    ) -> Result<Option<Estimate>, AliveError> {
        Ok(Some(Estimate {
            death: birth.copy_offset_ymd(self.max_age_prob_alive, 0, 0),
            birth,
            explain: tr("ancestor ") + clue,
            relative: self.person_of(ancestor)?,
        }))
    }

    /// What is recorded of a person given by handle; nothing for no handle.
    fn recorded_of(&self, handle: Option<&str>) -> Result<Recorded, DbError> {
        match self.person_of(handle)? {
            Some(person) => self.recorded(&person),
            None => Ok(Recorded::default()),
        }
    }

    fn person_of(&self, handle: Option<&str>) -> Result<Option<Person>, DbError> {
        handle
            .map(|handle| self.db.get_person_from_handle(handle))
            .transpose()
    }
}

/// Whether a date tells when someone lived. A day without its year does not, nor does a period when one of its ends has none: it would be of the year 0, and someone living would pass for dead.
fn is_dated(date: &Date) -> bool {
    date.is_valid() && date.get_year_valid() && (!date.is_compound() || date.get_stop_year() != 0)
}

/// What a person of a lineage gives: a clue, or the relatives to visit after them.
enum Step<T> {
    Found(T),
    Further(Vec<Handle>),
}

/// Marks a person as visited: `false` when they already were. Too deep a visit is a loop, which `message` names.
fn enter(
    person: &Person,
    generation: i64,
    seen: &mut HashSet<Handle>,
    message: &str,
) -> Result<bool, AliveError> {
    let handle = person.handle.clone().unwrap_or_default();
    if seen.contains(&handle) {
        return Ok(false);
    }
    if generation > MAX_DEPTH {
        let name = crate::display_name::displayer()
            .display(person)
            .unwrap_or_default();
        return Err(AliveError::Loop(tr(message).replacen("%s", &name, 1)));
    }
    Ok(seen.insert(handle))
}

/// What the children of a person found, when they have no date themselves: the closest generation alone counts.
fn closest_generation(mut found: Vec<Descendants>) -> Option<Descendants> {
    let generations = found.iter().map(|branch| branch.generations).min()?;
    found.retain(|branch| branch.generations == generations);
    let births = YearRange::over(found.iter().filter_map(|branch| branch.births));
    let deaths = YearRange::over(found.iter().filter_map(|branch| branch.deaths));
    // Named after the earliest birth, or else the latest death; the first branch of several.
    let named = found.iter().position(|branch| match births {
        Some(births) => branch.births.is_some_and(|years| years.min == births.min),
        None => branch.deaths.map(|years| years.max) == deaths.map(|years| years.max),
    })?;
    Some(Descendants {
        births,
        deaths,
        generations,
        parent: found.swap_remove(named).parent,
    })
}

/// The main family of parents.
fn main_parents_of(person: &Person) -> Option<&str> {
    handle_of(person.get_main_parents_family_handle())
}

fn referenced_child(child_ref: &saga_model::childref::ChildRef) -> &str {
    child_ref.r#ref.as_deref().unwrap_or_default()
}

/// `probably_alive_range`: likely birth and death dates of a person.
pub fn probably_alive_range(
    person: &Person,
    db: &dyn ReadDb,
    max_sib_age_diff: Option<i64>,
    max_age_prob_alive: Option<i64>,
    avg_generation_gap: Option<i64>,
) -> Result<AliveRange, AliveError> {
    // First, find the real database to use all people for determining alive status.
    let tree = ProbablyAlive::new(
        crate::proxy::basedb(db),
        max_sib_age_diff,
        max_age_prob_alive,
        avg_generation_gap,
    );
    Ok(tree.estimate(person)?.into())
}

/// `probably_alive(..., return_range=True)`: whether the person may be alive on `current_date` (today for `None` or an invalid date), with the range and its explanation.
#[derive(Debug, Clone)]
pub struct Alive {
    pub alive: bool,
    pub range: AliveRange,
}

/// `probably_alive`: whether the person may be alive on `current_date`, `limit` years past the estimated death.
pub fn probably_alive(
    person: &Person,
    db: &dyn ReadDb,
    current_date: Option<&Date>,
    limit: i64,
    max_sib_age_diff: Option<i64>,
    max_age_prob_alive: Option<i64>,
    avg_generation_gap: Option<i64>,
) -> Result<Alive, AliveError> {
    let range = probably_alive_range(
        person,
        db,
        max_sib_age_diff,
        max_age_prob_alive,
        avg_generation_gap,
    )?;
    let current_date = match current_date {
        Some(d) if d.is_valid() => d.clone(),
        _ => today(),
    };
    let (Some(birth), Some(death)) = (&range.birth, &range.death) else {
        let range = AliveRange {
            explain: tr("no evidence"),
            ..AliveRange::default()
        };
        return Ok(Alive { alive: true, range });
    };
    let death = if limit != 0 {
        death.add(limit, 0, 0)
    } else {
        death.clone()
    };
    let alive = current_date.match_date(birth, Comparison::Ge)
        && current_date.match_date(&death, Comparison::Lt);
    let range = AliveRange {
        death: Some(death),
        ..range
    };
    Ok(Alive { alive, range })
}
