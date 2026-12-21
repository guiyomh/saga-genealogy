//! Port of gramps/gen/utils/alive.py: a best guess of whether a person is alive, from the dates of their events and of their family's.
//!
//! Deviations (`port/notes.md`, M6): the four preferences are read when a [`ProbablyAlive`] is made, where Gramps caches them at import and `update_constants` refreshes them; `Today()` is the date of `saga_db::clock`, which tests fix as the oracle fixes Gramps' clock; Gramps turns Python's `RuntimeError` (the recursion limit) in the descendant or ancestor scan into a `DatabaseError`, Saga stops at a depth of [`MAX_DEPTH`] generations; the message of that error names the person with the process name displayer, so it must not be called while that displayer is locked; nothing is logged; proxies are not unwrapped (`probably_alive_range` reads the database it is given).

use std::collections::BTreeSet;

use saga_date::date::{Comparison, Date, DateVal, Modifier, SetArgs};
use saga_db::DbError;
use saga_i18n::glocale;
use saga_model::baseobj::Handle;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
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

impl AliveRange {
    fn new(birth: Date, death: Date, explain: String, relative: Option<Person>) -> Self {
        Self {
            birth: Some(birth),
            death: Some(death),
            explain,
            relative,
        }
    }
}

/// What `get_person_bd` returns: the recorded birth and death dates, whether a death is known, and where the dates come from.
#[derive(Debug, Clone, Default)]
struct PersonBd {
    birth: Option<Date>,
    death: Option<Date>,
    death_found: bool,
    explain_birth: String,
    explain_death: String,
}

/// A step of `recurse_descendants`: birth and death years of the closest generation with any, that generation, and the person.
#[derive(Debug, Clone, Default)]
struct Descendants {
    bmin: Option<i64>,
    bmax: Option<i64>,
    dmin: Option<i64>,
    dmax: Option<i64>,
    ngens: Option<i64>,
    who: Option<Person>,
}

/// Python's truth of an optional year: `None` and `0` are false.
fn truthy(year: Option<i64>) -> bool {
    matches!(year, Some(y) if y != 0)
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

fn primary_refs(person: &Person) -> impl Iterator<Item = &EventRef> {
    person
        .get_event_ref_list()
        .iter()
        .filter(|r| r.get_role().is_primary())
}

fn referenced(event_ref: &EventRef) -> &str {
    event_ref.r#ref.as_deref().unwrap_or_default()
}

fn handle_of(handle: &Option<Handle>) -> Option<&str> {
    handle.as_deref().filter(|h| !h.is_empty())
}

/// `ProbablyAlive`.
pub struct ProbablyAlive<'a> {
    db: &'a dyn ReadDb,
    pub max_sib_age_diff: i64,
    pub max_age_prob_alive: i64,
    pub avg_generation_gap: i64,
    pub min_generation_years: i64,
    pset: BTreeSet<Handle>,
}

impl<'a> ProbablyAlive<'a> {
    /// `ProbablyAlive(db, ...)`: a `None` takes the preference.
    pub fn new(
        db: &'a dyn ReadDb,
        max_sib_age_diff: Option<i64>,
        max_age_prob_alive: Option<i64>,
        avg_generation_gap: Option<i64>,
        min_generation_years: Option<i64>,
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
            min_generation_years: min_generation_years
                .unwrap_or_else(|| pref("behavior.min-generation-years", 13)),
            pset: BTreeSet::new(),
        }
    }

    /// `get_person_bd` of a person given by handle; empty for no handle.
    fn person_bd_of(&self, handle: Option<&str>) -> Result<PersonBd, DbError> {
        match handle {
            Some(h) => self.person_bd(&self.db.get_person_from_handle(h)?),
            None => Ok(PersonBd::default()),
        }
    }

    /// `get_person_bd`: the recorded birth and death dates, with fallbacks; only valid dates.
    fn person_bd(&self, thisperson: &Person) -> Result<PersonBd, DbError> {
        let mut bd = PersonBd::default();
        if let Some(death_ref) = thisperson.get_death_ref() {
            if death_ref.get_role().is_primary() {
                let evnt = self.db.get_event_from_handle(referenced(death_ref))?;
                bd.death_found = true;
                if evnt.date.is_valid() {
                    bd.death = Some(evnt.date);
                    bd.explain_death = tr("date");
                }
            }
        }
        if bd.death.is_none() {
            for ev_ref in primary_refs(thisperson) {
                let evnt = self.db.get_event_from_handle(referenced(ev_ref))?;
                if evnt.r#type.is_death_fallback() {
                    let mut death_date_fb = evnt.date;
                    bd.death_found = true;
                    if death_date_fb.is_valid() {
                        if death_date_fb.get_modifier() == Modifier::None {
                            death_date_fb.set_modifier(Modifier::Before);
                        }
                        bd.death = Some(death_date_fb);
                        bd.explain_death = tr("date fallback");
                        break;
                    }
                }
            }
        }
        if let Some(birth_ref) = thisperson.get_birth_ref() {
            if birth_ref.get_role().is_primary() {
                let evnt = self.db.get_event_from_handle(referenced(birth_ref))?;
                if evnt.date.is_valid() {
                    bd.birth = Some(evnt.date);
                    bd.explain_birth = tr("date");
                }
            }
        }
        if bd.birth.is_none() {
            for ev_ref in primary_refs(thisperson) {
                let evnt = self.db.get_event_from_handle(referenced(ev_ref))?;
                if evnt.r#type.is_birth_fallback() && evnt.date.is_valid() {
                    bd.birth = Some(evnt.date);
                    bd.explain_birth = tr("date fallback");
                    break;
                }
            }
        }
        Ok(bd)
    }

    /// The years of the birth events, or else of the birth fallbacks, of a sibling, into the range `(min, max)`.
    fn sibling_years(
        &self,
        child: &Person,
        range: &mut (Option<i64>, Option<i64>),
    ) -> Result<(), DbError> {
        let mut add = |year: i64| {
            if range.0.is_none_or(|m| year < m) {
                range.0 = Some(year);
            }
            if range.1.is_none_or(|m| year > m) {
                range.1 = Some(year);
            }
        };
        let mut need_birth_fallback = true;
        for ev_ref in primary_refs(child) {
            let evnt = self.db.get_event_from_handle(referenced(ev_ref))?;
            if evnt.r#type.is_birth() && evnt.date.get_year_valid() {
                need_birth_fallback = false;
                add(evnt.date.get_year());
            }
        }
        if need_birth_fallback {
            for ev_ref in primary_refs(child) {
                let evnt = self.db.get_event_from_handle(referenced(ev_ref))?;
                if evnt.r#type.is_birth_fallback() && evnt.date.get_year_valid() {
                    add(evnt.date.get_year());
                }
            }
        }
        Ok(())
    }

    /// `probably_alive_range`: likely birth and death dates, from the person's events or else estimated from their family's.
    pub fn probably_alive_range(
        &mut self,
        person: Option<&Person>,
        is_spouse: bool,
        immediate_fam_only: bool,
    ) -> Result<AliveRange, AliveError> {
        let Some(person) = person else {
            return Ok(AliveRange::default());
        };
        self.pset.clear();
        let mut min_birth_year: Option<i64> = None;
        let mut max_birth_year: Option<i64> = None;
        let mut min_birth_year_from_death: Option<i64> = None;
        let mut max_birth_year_from_death: Option<i64> = None;
        let mut sib_birth: (Option<i64>, Option<i64>) = (None, None);
        let mut explain_birth_max = String::new();

        let bd = self.person_bd(person)?;
        let (mut birth_date, mut death_date, known_to_be_dead) =
            (bd.birth, bd.death, bd.death_found);
        let mut explain_birth_min = bd.explain_birth;
        let mut explain_death = bd.explain_death;
        let direct =
            tr("Direct evidence for this person - birth: {birth_min_src}, death: {death_src}");

        let birth_evidence_direct = birth_date.is_some();
        if let (Some(birth), Some(death)) = (&birth_date, &death_date) {
            let explanation = format(
                &direct,
                &[
                    ("birth_min_src", &explain_birth_min),
                    ("death_src", &explain_death),
                ],
            );
            return Ok(AliveRange::new(
                birth.clone(),
                death.clone(),
                explanation,
                Some(person.clone()),
            ));
        }

        let parenth_p1 = person
            .get_main_parents_family_handle()
            .filter(|h| !h.is_empty())
            .cloned();
        if birth_date.is_none() {
            if let Some(death) = &death_date {
                if death.get_year_valid() {
                    max_birth_year_from_death = Some(death.get_year());
                    min_birth_year_from_death = Some(death.get_year() - self.max_age_prob_alive);
                }
            }
            let (mut m_birth, mut m_death, mut f_birth, mut f_death) = (None, None, None, None);
            if let Some(p1) = &parenth_p1 {
                let parents = self.db.get_family_from_handle(p1)?;
                let m = self.person_bd_of(handle_of(&parents.mother_handle))?;
                (m_birth, m_death) = (m.birth, m.death);
                let f = self.person_bd_of(handle_of(&parents.father_handle))?;
                (f_birth, f_death) = (f.birth, f.death);
            }
            for family_handle in person.get_parent_family_handle_list() {
                let family = self.db.get_family_from_handle(family_handle)?;
                if parenth_p1.as_ref().is_some_and(|p1| family_handle != p1) {
                    continue;
                }
                for child_ref in &family.child_ref_list {
                    let child = self
                        .db
                        .get_person_from_handle(referenced_child(child_ref))?;
                    if child.handle == person.handle {
                        continue;
                    }
                    self.sibling_years(&child, &mut sib_birth)?;
                }
            }
            if let Some(m) = &m_birth {
                min_birth_year = Some(m.get_year() + self.min_generation_years);
                explain_birth_min = tr("mother's age");
            }
            if let Some(f) = &f_birth {
                let min_from_f = f.get_year() + self.min_generation_years;
                if min_birth_year.is_none_or(|m| min_from_f > m) {
                    min_birth_year = Some(min_from_f);
                    explain_birth_min = tr("father's age");
                }
            }
            if truthy(min_birth_year_from_death) {
                let from_death = min_birth_year_from_death.unwrap_or_default();
                if min_birth_year.is_none_or(|m| from_death > m) {
                    min_birth_year = Some(from_death);
                    explain_birth_min = tr("from death date");
                }
            }
            if let Some(m) = &m_death {
                max_birth_year = Some(m.get_year());
                explain_birth_max = tr("mother's death");
            }
            if let Some(f) = &f_death {
                let max_from_f = f.get_year() + 1;
                if max_birth_year.is_none_or(|m| max_from_f < m) {
                    max_birth_year = Some(max_from_f);
                    explain_birth_max = tr("father's death");
                }
            }
            if truthy(max_birth_year_from_death) {
                let from_death = max_birth_year_from_death.unwrap_or_default();
                if max_birth_year.is_none_or(|m| from_death < m) {
                    max_birth_year = Some(from_death);
                    explain_birth_max = tr("person's death");
                }
            }
            if truthy(sib_birth.1) {
                let min_from_sib = sib_birth.1.unwrap_or_default() - self.max_sib_age_diff;
                if min_birth_year.is_none_or(|m| min_from_sib > m) {
                    min_birth_year = Some(min_from_sib);
                    explain_birth_min = tr("oldest sibling's age");
                }
                let max_from_sib = sib_birth.0.unwrap_or_default() + self.max_sib_age_diff;
                if max_birth_year.is_none_or(|m| max_from_sib < m) {
                    max_birth_year = Some(max_from_sib);
                    explain_birth_max = tr("youngest sibling's age");
                }
            }
        }

        let birth = match birth_date.take() {
            Some(b) if b.is_valid() => b,
            _ => {
                let mut b = Date::new();
                if truthy(min_birth_year) && truthy(max_birth_year) {
                    let value = DateVal::compound(
                        0,
                        0,
                        min_birth_year.unwrap_or_default(),
                        false,
                        0,
                        0,
                        max_birth_year.unwrap_or_default(),
                        false,
                    );
                    let _ = b.set(SetArgs {
                        modifier: Some(Modifier::Range),
                        value: Some(value),
                        ..SetArgs::default()
                    });
                } else if truthy(min_birth_year) {
                    let _ = b.set_yr_mon_day(min_birth_year.unwrap_or_default(), 1, 1, None);
                    b.set_modifier(Modifier::After);
                } else if truthy(max_birth_year) {
                    let _ = b.set_yr_mon_day(max_birth_year.unwrap_or_default(), 12, 31, None);
                    b.set_modifier(Modifier::Before);
                }
                b.recalc_sort_value();
                b
            }
        };

        let death = match death_date.take() {
            Some(d) => d,
            None if birth.is_valid() => {
                let mut death = birth.clone();
                let mut max_death_date = birth.copy_offset_ymd(self.max_age_prob_alive, 0, 0);
                if known_to_be_dead {
                    let now = today();
                    if max_death_date.match_date(&now, Comparison::Ge) {
                        max_death_date = now;
                        max_death_date.set_yr_mon_day_offset(0, 0, -1);
                    }
                    death.set_modifier(Modifier::Range);
                    death.set_text_value("");
                    let _ = death.set2_yr_mon_day(
                        max_death_date.get_year(),
                        max_death_date.get_month(),
                        max_death_date.get_day(),
                    );
                    explain_death = tr("birth date and known to be dead");
                } else {
                    death.set_yr_mon_day_offset(self.max_age_prob_alive, 0, 0);
                    explain_death = tr("offset from birth date");
                }
                death.recalc_sort_value();
                death
            }
            None => Date::new(),
        };

        let explanation = if birth_evidence_direct {
            format(
                &direct,
                &[
                    ("birth_min_src", &explain_birth_min),
                    ("death_src", &explain_death),
                ],
            )
        } else if explain_birth_max.is_empty() {
            format(
                &tr(
                    "inferred from parents and siblings - birth: {birth_min_src}, death: {death_src}",
                ),
                &[
                    ("birth_min_src", &explain_birth_min),
                    ("death_src", &explain_death),
                ],
            )
        } else {
            format(
                &tr(
                    "inferred from parents and siblings - birth: {birth_min_src} (earliest) to {birth_max_src} (latest), death: {death_src}",
                ),
                &[
                    ("birth_min_src", &explain_birth_min),
                    ("birth_max_src", &explain_birth_max),
                    ("death_src", &explain_death),
                ],
            )
        };
        if birth.is_valid() && death.is_valid() {
            return Ok(AliveRange::new(
                birth,
                death,
                explanation,
                Some(person.clone()),
            ));
        }

        if !is_spouse {
            let found = self.spouse_test(person, true)?;
            if found.birth.is_some() && found.death.is_some() {
                return Ok(found);
            }
        } else if immediate_fam_only {
            return Ok(AliveRange::default());
        }

        let found = self.estimate_bd_range_from_descendants(person)?;
        if found.birth.is_some() && found.death.is_some() {
            return Ok(found);
        }
        self.pset.clear();

        if parenth_p1.is_some() {
            let (found, _) =
                self.estimate_bd_range_from_ancestors(person, self.avg_generation_gap, 1)?;
            if found.birth.is_some() && found.death.is_some() {
                return Ok(found);
            }
        }

        if !is_spouse {
            let found = self.spouse_test(person, false)?;
            if found.birth.is_some() && found.death.is_some() {
                return Ok(found);
            }
        }
        Ok(AliveRange::default())
    }

    /// `spouse_test`: an estimate from a spouse's dates, or from the family's events.
    fn spouse_test(
        &mut self,
        person: &Person,
        only_immediate_family: bool,
    ) -> Result<AliveRange, AliveError> {
        for family_handle in person.get_family_handle_list() {
            let family = self.db.get_family_from_handle(family_handle)?;
            let (Some(mother_handle), Some(father_handle)) = (
                handle_of(&family.mother_handle),
                handle_of(&family.father_handle),
            ) else {
                continue;
            };
            let person_handle = person.handle.as_deref();
            let spouse = if person_handle == Some(mother_handle) {
                Some(self.db.get_person_from_handle(father_handle)?)
            } else if person_handle == Some(father_handle) {
                Some(self.db.get_person_from_handle(mother_handle)?)
            } else {
                None
            };
            if let Some(spouse) = spouse {
                let found =
                    self.probably_alive_range(Some(&spouse), true, only_immediate_family)?;
                if let Some(date1) = found.birth.as_ref().filter(|d| d.get_year() != 0) {
                    let mut birth_date = date1.copy_offset_ymd(-self.avg_generation_gap, 0, 0);
                    if birth_date.is_compound() {
                        let _ =
                            birth_date.set2_yr_mon_day_offset(2 * self.avg_generation_gap, 0, 0);
                    } else {
                        birth_date.set_modifier(Modifier::Range);
                        birth_date.set_text_value("");
                        let _ = birth_date.set2_yr_mon_day(
                            date1.get_year(),
                            date1.get_month(),
                            date1.get_day(),
                        );
                        let _ = birth_date.set2_yr_mon_day_offset(self.avg_generation_gap, 0, 0);
                    }
                    let death_date = birth_date.copy_offset_ymd(self.max_age_prob_alive, 0, 0);
                    let explain = tr("a spouse's birth-related date, ") + &found.explain;
                    return Ok(AliveRange::new(
                        birth_date,
                        death_date,
                        explain,
                        found.relative,
                    ));
                }
                if let Some(date2) = found.death.as_ref().filter(|d| d.get_year() != 0) {
                    let year = date2.get_year() + self.avg_generation_gap;
                    let birth = year_date(year - self.max_age_prob_alive);
                    let explain = tr("a spouse's death-related date, ") + &found.explain;
                    return Ok(AliveRange::new(
                        birth,
                        year_date(year),
                        explain,
                        found.relative,
                    ));
                }
            }
            for event_ref in family.get_event_ref_list() {
                let event = self.db.get_event_from_handle(referenced(event_ref))?;
                let year = event.date.get_year();
                if year != 0 {
                    let other = if person_handle == Some(mother_handle) {
                        Some(self.db.get_person_from_handle(father_handle)?)
                    } else if person_handle == Some(father_handle) {
                        Some(self.db.get_person_from_handle(mother_handle)?)
                    } else {
                        None
                    };
                    return Ok(AliveRange::new(
                        year_date(year - self.avg_generation_gap),
                        year_date(year - self.avg_generation_gap + self.max_age_prob_alive),
                        tr("event with spouse"),
                        other,
                    ));
                }
            }
        }
        Ok(AliveRange::default())
    }

    /// `recurse_descendants`: the birth and death years of the closest generation of descendants that has any.
    fn recurse_descendants(
        &mut self,
        person: &Person,
        generation: i64,
    ) -> Result<Descendants, AliveError> {
        let handle = person.handle.clone().unwrap_or_default();
        if self.pset.contains(&handle) {
            return Ok(Descendants::default());
        }
        if generation > MAX_DEPTH {
            return Err(AliveError::Loop(
                tr("Database error: loop in descendants of %s.").replacen(
                    "%s",
                    &crate::display_name::displayer()
                        .display(person)
                        .unwrap_or_default(),
                    1,
                ),
            ));
        }
        self.pset.insert(handle);
        let mut child_result: Vec<String> = Vec::new();
        let mut found = Descendants::default();
        for family_handle in person.get_family_handle_list() {
            let family = self.db.get_family_from_handle(family_handle)?;
            for child_ref in &family.child_ref_list {
                let child_handle = referenced_child(child_ref).to_owned();
                let bd = self.person_bd_of(
                    Some(&child_handle)
                        .filter(|h| !h.is_empty())
                        .map(String::as_str),
                )?;
                child_result.push(child_handle);
                if let Some(b) = &bd.birth {
                    let byear = b.get_year();
                    if found.bmin.is_none_or(|m| byear < m) {
                        found.bmin = Some(byear);
                    }
                    if found.bmax.is_none_or(|m| byear > m) {
                        found.bmax = Some(byear);
                    }
                }
                if let Some(d) = &bd.death {
                    let dyear = d.get_year();
                    if found.dmin.is_none_or(|m| dyear < m) {
                        found.dmin = Some(dyear);
                    }
                    if found.dmax.is_none_or(|m| dyear > m) {
                        found.dmax = Some(dyear);
                    }
                }
            }
        }
        if found.bmin.is_some() || found.dmin.is_some() {
            found.ngens = Some(generation);
            found.who = Some(person.clone());
            return Ok(found);
        }
        let mut nextgen: Vec<Descendants> = Vec::new();
        let mut mingen: Option<i64> = None;
        for child_handle in child_result {
            let child = self.db.get_person_from_handle(&child_handle)?;
            let result = self.recurse_descendants(&child, 1 + generation)?;
            if let Some(ngens) = result.ngens {
                if mingen.is_none_or(|m| ngens < m) {
                    mingen = Some(ngens);
                }
                nextgen.push(result);
            }
        }
        let Some(mingen) = mingen else {
            return Ok(Descendants::default());
        };
        let mut gen_found = Descendants::default();
        let (mut retb_who, mut retd_who) = (None, None);
        for ngd in nextgen {
            if ngd.ngens.is_some_and(|n| n > mingen) {
                continue;
            }
            if let Some(bmin) = ngd.bmin {
                if gen_found.bmin.is_none_or(|m| bmin < m) {
                    gen_found.bmin = Some(bmin);
                    retb_who = ngd.who.clone();
                }
                let bmax = ngd.bmax.unwrap_or_default();
                if gen_found.bmax.is_none_or(|m| bmax > m) {
                    gen_found.bmax = Some(bmax);
                }
            }
            if let Some(dmin) = ngd.dmin {
                if gen_found.dmin.is_none_or(|m| dmin < m) {
                    gen_found.dmin = Some(dmin);
                }
                let dmax = ngd.dmax.unwrap_or_default();
                if gen_found.dmax.is_none_or(|m| dmax > m) {
                    gen_found.dmax = Some(dmax);
                    retd_who = ngd.who.clone();
                }
            }
        }
        if gen_found.bmin.is_some() || gen_found.dmin.is_some() {
            gen_found.ngens = Some(mingen);
            gen_found.who = if retb_who.is_none() {
                retd_who
            } else {
                retb_who
            };
            return Ok(gen_found);
        }
        Ok(Descendants::default())
    }

    /// `estimate_bd_range_from_descendants`.
    fn estimate_bd_range_from_descendants(
        &mut self,
        person: &Person,
    ) -> Result<AliveRange, AliveError> {
        let found = self.recurse_descendants(person, 1)?;
        let ngens = found.ngens.unwrap_or_default();
        if let (Some(bmin), Some(bmax)) = (found.bmin, found.bmax) {
            let meanbirth = (bmin + bmax) as f64 / 2.0;
            // `int()` truncates towards zero.
            let birth_year = (meanbirth - (ngens * self.avg_generation_gap) as f64) as i64;
            let mut date1 = Date::new();
            let _ = date1.set_yr_mon_day(birth_year, 1, 1, None);
            date1.set_modifier(Modifier::About);
            let date2 = date1.copy_offset_ymd(self.max_age_prob_alive, 0, 0);
            let explain = glocale()
                .ngettext(
                    "descendant birth: {number_of} generation ",
                    "descendant birth: {number_of} generations ",
                    ngens,
                )
                .replace("{number_of}", &ngens.to_string());
            return Ok(AliveRange::new(date1, date2, explain, found.who));
        }
        if let (Some(dmin), Some(dmax)) = (found.dmin, found.dmax) {
            let mut upper_birth_year = dmin - ngens * self.min_generation_years;
            let mut lower_birth_year =
                dmax - (ngens * self.avg_generation_gap + self.max_age_prob_alive);
            if lower_birth_year > upper_birth_year {
                std::mem::swap(&mut upper_birth_year, &mut lower_birth_year);
            }
            let mut date1 = Date::new();
            let _ = date1.set_yr_mon_day(lower_birth_year, 1, 1, None);
            date1.set_modifier(Modifier::Range);
            let _ = date1.set2_yr_mon_day(upper_birth_year, 1, 1);
            let date2 = date1.copy_offset_ymd(self.max_age_prob_alive, 0, 0);
            let explain = glocale()
                .ngettext(
                    "descendant death: {number_of} generation ",
                    "descendant death: {number_of} generations ",
                    ngens,
                )
                .replace("{number_of}", &ngens.to_string());
            return Ok(AliveRange::new(date1, date2, explain, found.who));
        }
        Ok(AliveRange::default())
    }

    /// `estimate_bd_range_from_ancestors`: an estimate from the closest ancestor with a date; `year` is the years between them, `generation` the depth. The generation is returned with the range, `None` when none was found.
    fn estimate_bd_range_from_ancestors(
        &mut self,
        person: &Person,
        year: i64,
        generation: i64,
    ) -> Result<(AliveRange, Option<i64>), AliveError> {
        let not_found = (AliveRange::default(), None);
        let handle = person.handle.clone().unwrap_or_default();
        if self.pset.contains(&handle) {
            return Ok(not_found);
        }
        if generation > MAX_DEPTH {
            return Err(AliveError::Loop(
                tr("Database error: loop in ancestors of %s.").replacen(
                    "%s",
                    &crate::display_name::displayer()
                        .display(person)
                        .unwrap_or_default(),
                    1,
                ),
            ));
        }
        self.pset.insert(handle);
        let Some(family_handle) = person
            .get_main_parents_family_handle()
            .filter(|h| !h.is_empty())
        else {
            return Ok(not_found);
        };
        let family = self.db.get_family_from_handle(family_handle)?;
        let mother_handle = handle_of(&family.mother_handle).map(str::to_owned);
        let father_handle = handle_of(&family.father_handle).map(str::to_owned);
        let mother = self.person_bd_of(mother_handle.as_deref())?;
        let father = self.person_bd_of(father_handle.as_deref())?;

        let mut parent_birth = mother.birth.clone();
        let mut explan = tr("mother birth ") + &mother.explain_birth;
        let mut parenth = mother_handle.clone();
        match (&mother.birth, &father.birth) {
            (None, _) => {
                parent_birth = father.birth.clone();
                explan = tr("father birth ") + &father.explain_birth;
                parenth = father_handle.clone();
            }
            (Some(mb), Some(fb)) if fb.match_date(mb, Comparison::Gt) => {
                parent_birth = father.birth.clone();
                explan = tr("father birth ") + &father.explain_birth;
                parenth = father_handle.clone();
            }
            _ => {}
        }
        if let Some(parent_birth) = parent_birth {
            let person_birth = parent_birth.copy_offset_ymd(year, 0, 0);
            let person_death = person_birth.copy_offset_ymd(self.max_age_prob_alive, 0, 0);
            let other = self.person_or_none(parenth.as_deref())?;
            return Ok((
                AliveRange::new(person_birth, person_death, tr("ancestor ") + &explan, other),
                Some(generation),
            ));
        }

        let mut first_parent_death = mother.death.clone();
        let mut parent_death = mother.death.clone();
        explan = tr("mother death ") + &mother.explain_death;
        parenth = mother_handle.clone();
        match (&mother.death, &father.death) {
            (None, _) => {
                first_parent_death = father.death.clone();
                parent_death = father.death.clone();
                explan = tr("father death ") + &father.explain_death;
                parenth = father_handle.clone();
            }
            (Some(md), Some(fd)) if fd.match_date(md, Comparison::Gt) => {
                parent_death = father.death.clone();
                // Gramps explains with the father's birth here.
                explan = tr("father death ") + &father.explain_birth;
                parenth = father_handle.clone();
                first_parent_death = mother.death.clone();
            }
            _ => {}
        }
        if let (Some(parent_death), Some(first_parent_death)) = (parent_death, first_parent_death) {
            let mut person_birth =
                parent_death.copy_offset_ymd(year - self.max_age_prob_alive, 0, 0);
            person_birth.set_modifier(Modifier::Range);
            let _ = person_birth.set2_yr_mon_day(year + first_parent_death.get_year(), 1, 1);
            let person_death = person_birth.copy_offset_ymd(self.max_age_prob_alive, 0, 0);
            let other = self.person_or_none(parenth.as_deref())?;
            return Ok((
                AliveRange::new(person_birth, person_death, tr("ancestor ") + &explan, other),
                Some(generation),
            ));
        }

        let (mut side_m, mut side_f) = (not_found.clone(), not_found.clone());
        if let Some(h) = &mother_handle {
            let mother_person = self.db.get_person_from_handle(h)?;
            side_m = self.estimate_bd_range_from_ancestors(
                &mother_person,
                year + self.avg_generation_gap,
                generation + 1,
            )?;
        }
        if let Some(h) = &father_handle {
            let father_person = self.db.get_person_from_handle(h)?;
            side_f = self.estimate_bd_range_from_ancestors(
                &father_person,
                year + self.avg_generation_gap,
                generation + 1,
            )?;
        }
        let side = match (side_m.1, side_f.1) {
            (Some(gen_m), Some(gen_f)) => Some(if gen_f < gen_m { side_f } else { side_m }),
            (Some(_), None) => Some(side_m),
            (None, Some(_)) => Some(side_f),
            (None, None) => None,
        };
        if let Some(side) = side {
            if side.0.birth.is_some() && side.0.death.is_some() {
                return Ok(side);
            }
        }
        Ok(not_found)
    }

    fn person_or_none(&self, handle: Option<&str>) -> Result<Option<Person>, DbError> {
        match handle {
            Some(h) => Ok(Some(self.db.get_person_from_handle(h)?)),
            None => Ok(None),
        }
    }
}

fn referenced_child(child_ref: &saga_model::childref::ChildRef) -> &str {
    child_ref.r#ref.as_deref().unwrap_or_default()
}

/// `Date().copy_ymd(year)`.
fn year_date(year: i64) -> Date {
    Date::new().copy_ymd(year, 0, 0, None).unwrap_or_default()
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
    let mut pbac = ProbablyAlive::new(
        crate::proxy::basedb(db),
        max_sib_age_diff,
        max_age_prob_alive,
        avg_generation_gap,
        None,
    );
    pbac.probably_alive_range(Some(person), false, false)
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
