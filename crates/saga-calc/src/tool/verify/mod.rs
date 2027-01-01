//! Port of gramps/plugins/tool/verify.py
//!
//! "Verify the Data": the research tool, which checks people and families against the user's limits (ages, spans, orders of events). `Verify.run_the_tool` gives the results, `add_results_cli` the line Gramps prints for one of them; the windows, the list of results and the file of ignored warnings (`VerifyResults`) are left to the interface.
//!
//! Gramps keeps `VerifyPerson` and `VerifyFamily` objects in LRU caches; they only memoize what the database holds, so Saga reads every person and family once, before the rules run. In Gramps `TooManyChildren` never fires (it compares the method `get_gender`, not its value, with a gender); here it does. Kept from Gramps (`port/notes.md`, M6): the checks `if not family` and `mother and father` are always true (the `Verify*` objects are always truthy).

use saga_model::person::Gender;
use std::collections::{HashMap, HashSet};

use saga_db::DbError;
use saga_model::baseobj::Handle;
use saga_model::childreftype::ChildRefType;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::familyreltype::FamilyRelType;
use saga_model::nametype::NameType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;

use super::{ToolError, tr};
use crate::dbread::ReadDb;
use crate::utils_db::family_name;

/// `Rule.ERROR`.
pub const ERROR: i64 = 1;
/// `Rule.WARNING`.
pub const WARNING: i64 = 2;

/// `VerifyOptions.options_dict`: the limits, in years unless said otherwise. `lngwdw` is in Gramps' options but no rule reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct VerifyOptions {
    pub oldage: i64,
    pub hwdif: i64,
    pub cspace: i64,
    pub cbspan: i64,
    pub yngmar: i64,
    pub oldmar: i64,
    pub oldmom: i64,
    pub yngmom: i64,
    pub yngdad: i64,
    pub olddad: i64,
    /// The number of spouses.
    pub wedder: i64,
    /// The number of children.
    pub mxchildmom: i64,
    /// The number of children.
    pub mxchilddad: i64,
    pub lngwdw: i64,
    pub oldunm: i64,
    /// Use the estimated dates (the sort value of any date) rather than the exact ones.
    pub estimate_age: bool,
    /// Report invalid birth and death dates.
    pub invdate: bool,
}

impl Default for VerifyOptions {
    fn default() -> Self {
        VerifyOptions {
            oldage: 90,
            hwdif: 30,
            cspace: 8,
            cbspan: 25,
            yngmar: 17,
            oldmar: 50,
            oldmom: 48,
            yngmom: 17,
            yngdad: 18,
            olddad: 65,
            wedder: 3,
            mxchildmom: 12,
            mxchilddad: 15,
            lngwdw: 30,
            oldunm: 99,
            estimate_age: false,
            invdate: true,
        }
    }
}

/// The values `show=<option>` lists: a text, or a list, numbered or not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HelpValues {
    Text(&'static str),
    List(&'static [&'static str], bool),
    /// `oldunm`, whose help Gramps writes as two strings only (a comma is missing): `show=oldunm` stops Gramps with an `IndexError`.
    Missing,
}

/// `VerifyOptions.options_help`, in the order of `options_dict`: the option, its form, its description and its values. Untranslated, as in Gramps.
pub const OPTIONS_HELP: [(&str, &str, &str, HelpValues); 17] = [
    (
        "oldage",
        "=num",
        "Maximum age",
        HelpValues::Text("Age in years"),
    ),
    (
        "hwdif",
        "=num",
        "Maximum husband-wife age difference",
        HelpValues::Text("Age difference in years"),
    ),
    (
        "cspace",
        "=num",
        "Maximum number of years between children",
        HelpValues::Text("Number of years"),
    ),
    (
        "cbspan",
        "=num",
        "Maximum span of years for all children",
        HelpValues::Text("Span in years"),
    ),
    (
        "yngmar",
        "=num",
        "Minimum age to marry",
        HelpValues::Text("Age in years"),
    ),
    (
        "oldmar",
        "=num",
        "Maximum age to marry",
        HelpValues::Text("Age in years"),
    ),
    (
        "oldmom",
        "=num",
        "Maximum age to bear a child",
        HelpValues::Text("Age in years"),
    ),
    (
        "yngmom",
        "=num",
        "Minimum age to bear a child",
        HelpValues::Text("Age in years"),
    ),
    (
        "yngdad",
        "=num",
        "Minimum age to father a child",
        HelpValues::Text("Age in years"),
    ),
    (
        "olddad",
        "=num",
        "Maximum age to father a child",
        HelpValues::Text("Age in years"),
    ),
    (
        "wedder",
        "=num",
        "Maximum number of spouses for a person",
        HelpValues::Text("Number of spouses"),
    ),
    (
        "mxchildmom",
        "=num",
        "Maximum number of children for a woman",
        HelpValues::Text("Number of children"),
    ),
    (
        "mxchilddad",
        "=num",
        "Maximum  number of children for a man",
        HelpValues::Text("Number of chidlren"),
    ),
    (
        "lngwdw",
        "=num",
        "Maximum number of consecutive years of widowhood before next marriage",
        HelpValues::Text("Number of years"),
    ),
    (
        "oldunm",
        "=num",
        "Maximum age for an unmarried personNumber of years",
        HelpValues::Missing,
    ),
    (
        "estimate_age",
        "=0/1",
        "Whether to estimate missing or inexact dates",
        HelpValues::List(&["Do not estimate", "Estimate dates"], true),
    ),
    (
        "invdate",
        "=0/1",
        "Whether to check for invalid datesDo not identify invalid dates",
        HelpValues::Text("Identify invalid dates"),
    ),
];

impl VerifyOptions {
    /// `options_dict[key]`, the booleans as 0 or 1.
    pub fn get(&self, key: &str) -> Option<i64> {
        Some(match key {
            "oldage" => self.oldage,
            "hwdif" => self.hwdif,
            "cspace" => self.cspace,
            "cbspan" => self.cbspan,
            "yngmar" => self.yngmar,
            "oldmar" => self.oldmar,
            "oldmom" => self.oldmom,
            "yngmom" => self.yngmom,
            "yngdad" => self.yngdad,
            "olddad" => self.olddad,
            "wedder" => self.wedder,
            "mxchildmom" => self.mxchildmom,
            "mxchilddad" => self.mxchilddad,
            "lngwdw" => self.lngwdw,
            "oldunm" => self.oldunm,
            "estimate_age" => i64::from(self.estimate_age),
            "invdate" => i64::from(self.invdate),
            _ => return None,
        })
    }

    /// `options_dict[key] = value`; `false` for an unknown option. Gramps indexes the pair of dates with `estimate_age`: any value but 0 estimates.
    pub fn set(&mut self, key: &str, value: i64) -> bool {
        let field = match key {
            "oldage" => &mut self.oldage,
            "hwdif" => &mut self.hwdif,
            "cspace" => &mut self.cspace,
            "cbspan" => &mut self.cbspan,
            "yngmar" => &mut self.yngmar,
            "oldmar" => &mut self.oldmar,
            "oldmom" => &mut self.oldmom,
            "yngmom" => &mut self.yngmom,
            "yngdad" => &mut self.yngdad,
            "olddad" => &mut self.olddad,
            "wedder" => &mut self.wedder,
            "mxchildmom" => &mut self.mxchildmom,
            "mxchilddad" => &mut self.mxchilddad,
            "lngwdw" => &mut self.lngwdw,
            "oldunm" => &mut self.oldunm,
            "estimate_age" => {
                self.estimate_age = value != 0;
                return true;
            }
            "invdate" => {
                self.invdate = value != 0;
                return true;
            }
            _ => return false,
        };
        *field = value;
        true
    }
}

/// What `Rule.report_itself` returns: the message, the object's Gramps ID, name, type (`"Person"` or `"Family"`), the rule's ID and parameters, the severity and the object's handle.
#[derive(Debug, Clone, PartialEq)]
pub struct VerifyResult {
    pub msg: String,
    pub saga_id: String,
    pub name: String,
    pub the_type: &'static str,
    pub rule_id: (i64, Vec<i64>),
    pub severity: i64,
    pub handle: Handle,
}

impl VerifyResult {
    /// `add_results_cli`: the line Gramps prints.
    pub fn cli_line(&self) -> String {
        let severity = match self.severity {
            WARNING => "W",
            ERROR => "E",
            _ => "S",
        };
        tr("%(severity)s: %(msg)s, %(type)s: %(gid)s, %(name)s")
            .replace("%(severity)s", severity)
            .replace("%(msg)s", &self.msg)
            .replace("%(type)s", self.the_type)
            .replace("%(gid)s", &self.saga_id)
            .replace("%(name)s", &self.name)
    }
}

/// `VerifyPerson`: what the rules read of a person. `Default` is `VerifyPerson(None, None)`.
#[derive(Debug, Clone)]
pub struct VerifyPerson {
    handle: Handle,
    /// `[exact, estimate]` sort values; an exact date needs a day and a month.
    birth_date: [i64; 2],
    death_date: [i64; 2],
    bapt_date: [i64; 2],
    bury_date: [i64; 2],
    death: bool,
    birth_date_invalid: bool,
    death_date_invalid: bool,
    events_of_type_unknown: bool,
    name: String,
    surname: String,
    name_type: i32,
    saga_id: String,
    gender: Gender,
    family_handle_list: Vec<Handle>,
    parent_family_handle_list: Vec<Handle>,
    events_in_wrong_order: bool,
}

impl Default for VerifyPerson {
    fn default() -> Self {
        VerifyPerson {
            handle: Handle::new(),
            birth_date: [0, 0],
            death_date: [0, 0],
            bapt_date: [0, 0],
            bury_date: [0, 0],
            death: false,
            birth_date_invalid: false,
            death_date_invalid: false,
            events_of_type_unknown: false,
            name: String::new(),
            surname: String::new(),
            name_type: NameType::UNKNOWN,
            saga_id: String::new(),
            gender: Person::UNKNOWN,
            family_handle_list: Vec::new(),
            parent_family_handle_list: Vec::new(),
            events_in_wrong_order: false,
        }
    }
}

/// The part of `VerifyPerson.__init__` and `VerifyFamily.__init__` that flags events in the wrong order: among the events with a day and a month, one before the previous one.
fn wrong_order(prev_date: &mut i64, date: &saga_date::date::Date) -> bool {
    let mut wrong = false;
    if date.get_day() != 0 && date.get_month() != 0 {
        let sort_value = date.get_sort_value();
        if *prev_date > sort_value && sort_value > 0 {
            wrong = true;
        }
        *prev_date = sort_value;
    }
    wrong
}

fn event_of(db: &dyn ReadDb, event_ref: &EventRef) -> Result<saga_model::event::Event, DbError> {
    db.get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())
}

impl VerifyPerson {
    /// `VerifyPerson(db, person)`.
    pub fn new(db: &dyn ReadDb, person: &Person) -> Result<Self, ToolError> {
        let primary_name = person.get_primary_name();
        let mut this = VerifyPerson {
            handle: person.handle.clone().unwrap_or_default(),
            name: primary_name.get_name(),
            surname: primary_name.get_surname(),
            saga_id: person.saga_id.clone().unwrap_or_default(),
            gender: person.gender,
            family_handle_list: person.family_list.clone(),
            parent_family_handle_list: person.parent_family_list.clone(),
            death: person.get_death_ref().is_some(),
            name_type: primary_name.get_type().value(),
            ..VerifyPerson::default()
        };
        let mut prev_date = 0;
        for event_ref in &person.event_ref_list {
            let event = event_of(db, event_ref)?;
            let date_obj = &event.date;
            if wrong_order(&mut prev_date, date_obj) {
                this.events_in_wrong_order = true;
            }
            let role = event_ref.get_role().value();
            if role == EventRoleType::UNKNOWN {
                this.events_of_type_unknown = true;
                continue;
            }
            if role == EventRoleType::PRIMARY {
                let etype = event.r#type.value();
                let exact_date = if date_obj.get_day() == 0 || date_obj.get_month() == 0 {
                    0
                } else {
                    date_obj.get_sort_value()
                };
                let pair = [exact_date, date_obj.get_sort_value()];
                if etype == EventType::BAPTISM
                    || (etype == EventType::CHRISTEN && this.bapt_date[1] == 0)
                {
                    this.bapt_date = pair;
                } else if etype == EventType::BURIAL {
                    this.bury_date = pair;
                } else if etype == EventType::BIRTH {
                    if !date_obj.get_valid() {
                        this.birth_date_invalid = true;
                    }
                    this.birth_date = pair;
                } else if etype == EventType::DEATH {
                    if !date_obj.get_valid() {
                        this.death_date_invalid = true;
                    }
                    this.death_date = pair;
                }
            }
        }
        Ok(this)
    }

    fn get_birth_date(&self, estimate: bool) -> i64 {
        self.birth_date[usize::from(estimate)]
    }

    fn get_death_date(&self, estimate: bool) -> i64 {
        self.death_date[usize::from(estimate)]
    }

    fn get_bapt_date(&self, estimate: bool) -> i64 {
        self.bapt_date[usize::from(estimate)]
    }

    fn get_bury_date(&self, estimate: bool) -> i64 {
        self.bury_date[usize::from(estimate)]
    }
}

/// `VerifyFamily`: what the rules read of a family.
#[derive(Debug, Clone, Default)]
pub struct VerifyFamily {
    handle: Handle,
    marr_date: i64,
    divo_date: i64,
    events_in_wrong_order: bool,
    events_of_type_unknown: bool,
    name: String,
    mother_handle: Option<Handle>,
    father_handle: Option<Handle>,
    saga_id: String,
    child_ref_list: Vec<saga_model::childref::ChildRef>,
    relationship: i32,
}

impl VerifyFamily {
    /// `VerifyFamily(db, family)`.
    pub fn new(db: &dyn ReadDb, family: &saga_model::family::Family) -> Result<Self, ToolError> {
        let mut this = VerifyFamily {
            handle: family.handle.clone().unwrap_or_default(),
            name: family_name(family, db, None)?,
            mother_handle: family.mother_handle.clone(),
            father_handle: family.father_handle.clone(),
            saga_id: family.saga_id.clone().unwrap_or_default(),
            child_ref_list: family.child_ref_list.clone(),
            relationship: family.get_relationship().value(),
            ..VerifyFamily::default()
        };
        let mut prev_date = 0;
        for event_ref in &family.event_ref_list {
            let event = event_of(db, event_ref)?;
            if wrong_order(&mut prev_date, &event.date) {
                this.events_in_wrong_order = true;
            }
            let role = event_ref.get_role().value();
            if role == EventRoleType::UNKNOWN {
                this.events_of_type_unknown = true;
                continue;
            }
            if role == EventRoleType::FAMILY || role == EventRoleType::PRIMARY {
                let etype = event.r#type.value();
                if etype == EventType::MARRIAGE {
                    this.marr_date = event.date.get_sort_value();
                } else if etype == EventType::DIVORCE {
                    this.divo_date = event.date.get_sort_value();
                }
            }
        }
        Ok(this)
    }
}

/// `statistics.median`.
fn median(values: &[i64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let n = sorted.len();
    if n % 2 == 1 {
        sorted[n / 2] as f64
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) as f64 / 2.0
    }
}

/// `x / 365`, in years.
fn years(days: i64) -> f64 {
    days as f64 / 365.0
}

/// The tool: the people and families read once, and the options.
pub struct Verify {
    options: VerifyOptions,
    persons: HashMap<Handle, VerifyPerson>,
    families: HashMap<Handle, VerifyFamily>,
    today: i64,
    nobody: VerifyPerson,
    results: Vec<VerifyResult>,
}

impl Verify {
    /// `run_the_tool`: run the family rules on each family of each person (once per family), then the person rules on the person, in the order of the person table; then the family rules on the families no person has as spouse, in handle order (Gramps walks a Python `set`, whose order changes from run to run).
    pub fn run_the_tool(
        db: &dyn ReadDb,
        options: VerifyOptions,
    ) -> Result<Vec<VerifyResult>, ToolError> {
        let mut persons = HashMap::new();
        let mut people = Vec::new();
        for person in db.iter_people() {
            let person = person?;
            let verify_person = VerifyPerson::new(db, &person)?;
            people.push(verify_person.handle.clone());
            persons.insert(verify_person.handle.clone(), verify_person);
        }
        let mut families = HashMap::new();
        for family in db.iter_families() {
            let family = family?;
            let verify_family = VerifyFamily::new(db, &family)?;
            families.insert(verify_family.handle.clone(), verify_family);
        }
        let mut tool = Verify {
            options,
            persons,
            families,
            today: crate::alive::today().get_sort_value(),
            nobody: VerifyPerson::default(),
            results: Vec::new(),
        };
        let mut family_handles: Vec<Handle> = db.get_family_handles();
        family_handles.sort();
        for handle in &people {
            let person = tool.find_person(handle)?.clone();
            for family_handle in &person.family_handle_list {
                if let Some(at) = family_handles.iter().position(|h| h == family_handle) {
                    let family = tool.find_family(family_handle)?.clone();
                    tool.process_family(&family)?;
                    family_handles.remove(at);
                }
            }
            tool.process_person(&person)?;
        }
        for family_handle in &family_handles {
            let family = tool.find_family(family_handle)?.clone();
            tool.process_family(&family)?;
        }
        Ok(tool.results)
    }

    /// `find_person`.
    fn find_person(&self, handle: &str) -> Result<&VerifyPerson, ToolError> {
        match self.persons.get(handle) {
            Some(person) => Ok(person),
            None => Err(DbError::Handle(format!("Handle {handle} not found")).into()),
        }
    }

    /// `find_family`.
    fn find_family(&self, handle: &str) -> Result<&VerifyFamily, ToolError> {
        match self.families.get(handle) {
            Some(family) => Ok(family),
            None => Err(DbError::Handle(format!("Handle {handle} not found")).into()),
        }
    }

    fn parent(&self, handle: &Option<Handle>) -> Result<&VerifyPerson, ToolError> {
        match handle.as_deref() {
            Some(h) if !h.is_empty() => self.find_person(h),
            _ => Ok(&self.nobody),
        }
    }

    fn child(
        &self,
        child_ref: &saga_model::childref::ChildRef,
    ) -> Result<&VerifyPerson, ToolError> {
        self.find_person(child_ref.r#ref.as_deref().unwrap_or_default())
    }

    /// `get_child_birth_dates`.
    fn child_birth_dates(&self, family: &VerifyFamily, est: bool) -> Result<Vec<i64>, ToolError> {
        let mut dates = Vec::new();
        for child_ref in &family.child_ref_list {
            let date = self.child(child_ref)?.get_birth_date(est);
            if date > 0 {
                dates.push(date);
            }
        }
        Ok(dates)
    }

    /// `get_n_children`, each child once, even in two unions.
    fn n_children(&self, person: &VerifyPerson) -> Result<usize, ToolError> {
        let mut children = HashSet::new();
        for family_handle in &person.family_handle_list {
            let refs = &self.find_family(family_handle)?.child_ref_list;
            children.extend(refs.iter().filter_map(|r| r.r#ref.clone()));
        }
        Ok(children.len())
    }

    /// `report_itself` of each broken rule `(message, ID, parameters, severity)`, for an object.
    fn report(
        &mut self,
        broken: Vec<(&str, i64, Vec<i64>, i64)>,
        the_type: &'static str,
        object: (&str, &str, &str),
    ) {
        let (handle, saga_id, name) = object;
        for (msg, id, params, severity) in broken {
            self.results.push(VerifyResult {
                msg: tr(msg),
                saga_id: saga_id.to_owned(),
                name: name.to_owned(),
                the_type,
                rule_id: (id, params),
                severity,
                handle: handle.to_owned(),
            });
        }
    }

    /// `process_family`: the family rules, in Gramps' order.
    fn process_family(&mut self, f: &VerifyFamily) -> Result<(), ToolError> {
        let o = self.options.clone();
        let est = o.estimate_age;
        let e = i64::from(est);
        let mother = self.parent(&f.mother_handle)?.clone();
        let father = self.parent(&f.father_handle)?.clone();
        let mut broken: Vec<(&str, i64, Vec<i64>, i64)> = Vec::new();

        // SameSexFamily
        if mother.gender == father.gender && mother.gender != Person::UNKNOWN {
            broken.push(("Same sex marriage", 13, vec![], WARNING));
        }
        // FemaleHusband
        if father.gender == Person::FEMALE {
            broken.push(("Female husband", 14, vec![], WARNING));
        }
        // MaleWife
        if mother.gender == Person::MALE {
            broken.push(("Male wife", 15, vec![], WARNING));
        }
        // SameSurnameFamily
        if mother.name_type == NameType::BIRTH
            && father.name_type == NameType::BIRTH
            && !mother.surname.is_empty()
            && !father.surname.is_empty()
            && mother.surname == father.surname
        {
            broken.push((
                "Husband and wife with the same surname",
                16,
                vec![],
                WARNING,
            ));
        }
        let mother_birth = mother.get_birth_date(est);
        let father_birth = father.get_birth_date(est);
        let marr_date = f.marr_date;
        // LargeAgeGapFamily
        if mother_birth > 0
            && father_birth > 0
            && years((father_birth - mother_birth).abs()) > o.hwdif as f64
        {
            broken.push((
                "Large age difference between spouses",
                17,
                vec![o.hwdif, e],
                WARNING,
            ));
        }
        // MarriageBeforeBirth
        if (father_birth > 0 && marr_date > 0 && father_birth > marr_date)
            || (mother_birth > 0 && marr_date > 0 && mother_birth > marr_date)
        {
            broken.push(("Marriage before birth", 18, vec![e], ERROR));
        }
        // MarriageAfterDeath
        let mother_death = mother.get_death_date(est);
        let father_death = father.get_death_date(est);
        if (father_death > 0 && marr_date > 0 && father_death < marr_date)
            || (mother_death > 0 && marr_date > 0 && mother_death < marr_date)
        {
            broken.push(("Marriage after death", 19, vec![e], ERROR));
        }
        // EarlyMarriage
        let early = |birth: i64| {
            birth > 0
                && marr_date > 0
                && birth < marr_date
                && years(marr_date - birth) < o.yngmar as f64
        };
        if early(father_birth) || early(mother_birth) {
            broken.push(("Early marriage", 20, vec![o.yngmar, e], WARNING));
        }
        // LateMarriage
        let late =
            |birth: i64| birth > 0 && marr_date > 0 && years(marr_date - birth) > o.oldmar as f64;
        if late(father_birth) || late(mother_birth) {
            broken.push(("Late marriage", 21, vec![o.oldmar, e], WARNING));
        }
        // OldParent, YoungParent, UnbornParent, DeadParent: the first child that breaks the rule, father first.
        let mut children = Vec::new();
        for child_ref in &f.child_ref_list {
            children.push((child_ref, self.child(child_ref)?.get_birth_date(est)));
        }
        let first_parent = |father_test: &dyn Fn(i64, &saga_model::childref::ChildRef) -> bool,
                            mother_test: &dyn Fn(i64, &saga_model::childref::ChildRef) -> bool|
         -> Option<bool> {
            for (child_ref, child_birth) in &children {
                if *child_birth <= 0 {
                    continue;
                }
                if father_test(*child_birth, child_ref) {
                    return Some(true);
                }
                if mother_test(*child_birth, child_ref) {
                    return Some(false);
                }
            }
            None
        };
        let pick = |which: Option<bool>, father_msg, mother_msg| {
            which.map(|is_father| if is_father { father_msg } else { mother_msg })
        };
        if let Some(msg) = pick(
            first_parent(
                &|child, _| father_birth > 0 && years(child - father_birth) > o.olddad as f64,
                &|child, _| mother_birth > 0 && years(child - mother_birth) > o.oldmom as f64,
            ),
            "Old father",
            "Old mother",
        ) {
            broken.push((msg, 22, vec![o.oldmom, o.olddad, e], WARNING));
        }
        if let Some(msg) = pick(
            first_parent(
                &|child, _| father_birth > 0 && years(child - father_birth) < o.yngdad as f64,
                &|child, _| mother_birth > 0 && years(child - mother_birth) < o.yngmom as f64,
            ),
            "Young father",
            "Young mother",
        ) {
            broken.push((msg, 23, vec![o.yngmom, o.yngdad, e], WARNING));
        }
        if let Some(msg) = pick(
            first_parent(
                &|child, _| father_birth > 0 && father_birth > child,
                &|child, _| mother_birth > 0 && mother_birth > child,
            ),
            "Unborn father",
            "Unborn mother",
        ) {
            broken.push((msg, 24, vec![e], ERROR));
        }
        if let Some(msg) = pick(
            first_parent(
                &|child, r| {
                    r.frel.value() == ChildRefType::BIRTH
                        && father_death > 0
                        && father_death + 294 < child
                },
                &|child, r| {
                    r.mrel.value() == ChildRefType::BIRTH
                        && mother_death > 0
                        && mother_death < child
                },
            ),
            "Dead father",
            "Dead mother",
        ) {
            broken.push((msg, 25, vec![e], ERROR));
        }
        // LargeChildrenSpan
        let mut dates = self.child_birth_dates(f, est)?;
        let unsorted = dates.clone();
        dates.sort_unstable();
        if let (Some(first), Some(last)) = (dates.first(), dates.last())
            && years(last - first) > o.cbspan as f64
        {
            broken.push((
                "Large year span for all children",
                26,
                vec![o.cbspan, e],
                WARNING,
            ));
        }
        // LargeChildrenAgeDiff: the differences between children in the family's order.
        if let Some(max) = unsorted.windows(2).map(|w| w[1] - w[0]).max()
            && years(max) > o.cspace as f64
        {
            broken.push((
                "Large age differences between children",
                27,
                vec![o.cspace, e],
                WARNING,
            ));
        }
        // MarriedRelation
        let married = f.relationship == FamilyRelType::MARRIED
            || f.relationship == FamilyRelType::CIVIL_UNION;
        if !married && marr_date > 0 {
            broken.push(("Marriage date but not married", 31, vec![], WARNING));
        }
        // ChildrenOrderIncorrect
        if f.child_ref_list.len() > 1 {
            let mut prev_birth_date = 0;
            for (child_ref, birth_date) in &children {
                if child_ref.mrel.value() == ChildRefType::BIRTH {
                    if *birth_date > 0 && *birth_date < prev_birth_date {
                        broken.push((
                            "Children are not in chronological order",
                            38,
                            vec![e],
                            ERROR,
                        ));
                        break;
                    }
                    prev_birth_date = *birth_date;
                }
            }
        }
        // FamilyHasEventsOfTypeUnknown
        if f.events_of_type_unknown {
            broken.push(("Family has events with role Unknown", 40, vec![], ERROR));
        }
        // FamilyHasEventsInWrongOrder
        if f.events_in_wrong_order {
            broken.push((
                "Family events are not in chronological order",
                42,
                vec![],
                ERROR,
            ));
        }
        self.report(broken, "Family", (&f.handle, &f.saga_id, &f.name));
        Ok(())
    }

    /// `process_person`: the person rules, in Gramps' order.
    fn process_person(&mut self, p: &VerifyPerson) -> Result<(), ToolError> {
        let o = self.options.clone();
        let est = o.estimate_age;
        let e = i64::from(est);
        let mut broken: Vec<(&str, i64, Vec<i64>, i64)> = Vec::new();
        let birth = p.get_birth_date(false);
        let death = p.get_death_date(false);
        let bapt = p.get_bapt_date(false);
        let bury = p.get_bury_date(false);
        let after = |a: i64, b: i64| a > 0 && b > 0 && a > b;
        if after(birth, bapt) {
            broken.push(("Baptism before birth", 1, vec![], ERROR));
        }
        if after(bapt, death) {
            broken.push(("Death before baptism", 2, vec![], ERROR));
        }
        if after(birth, bury) {
            broken.push(("Burial before birth", 3, vec![], ERROR));
        }
        if after(death, bury) {
            broken.push(("Burial before death", 4, vec![], ERROR));
        }
        if after(birth, death) {
            broken.push(("Death before birth", 5, vec![], ERROR));
        }
        if after(bapt, bury) {
            broken.push(("Burial before baptism", 6, vec![], ERROR));
        }
        // OldAge
        let (birth_est, death_est) = (p.get_birth_date(est), p.get_death_date(est));
        let age_at_death = if birth_est > 0 && death_est > 0 {
            death_est - birth_est
        } else {
            0
        };
        if years(age_at_death) > o.oldage as f64 {
            broken.push(("Old age at death", 7, vec![o.oldage, e], WARNING));
        }
        // OldAgeButNoDeath
        if !(p.death || p.get_death_date(true) != 0 || birth_est == 0)
            && years(self.today - birth_est) > o.oldage as f64
        {
            broken.push(("Old age but no death", 32, vec![o.oldage, e], WARNING));
        }
        // UnknownGender
        if p.gender == Person::UNKNOWN {
            broken.push(("Unknown gender", 8, vec![], WARNING));
        }
        // MultipleParents
        if p.parent_family_handle_list.len() > 1 {
            broken.push(("Multiple parents", 9, vec![], WARNING));
        }
        // MarriedOften
        if p.family_handle_list.len() as i64 > o.wedder {
            broken.push(("Married often", 10, vec![o.wedder], WARNING));
        }
        // OldUnmarried
        if years(age_at_death) > o.oldunm as f64 && p.family_handle_list.is_empty() {
            broken.push(("Old and unmarried", 11, vec![o.oldunm, e], WARNING));
        }
        // TooManyChildren: the children of all the unions. A person of another gender, or of none, has no limit.
        let limit = match p.gender {
            Person::MALE => Some(o.mxchilddad),
            Person::FEMALE => Some(o.mxchildmom),
            _ => None,
        };
        if let Some(limit) = limit
            && self.n_children(p)? as i64 > limit
        {
            broken.push((
                "Too many children",
                12,
                vec![o.mxchilddad, o.mxchildmom],
                WARNING,
            ));
        }
        // Disconnected
        if p.parent_family_handle_list.is_empty() && p.family_handle_list.is_empty() {
            broken.push(("Disconnected individual", 28, vec![], WARNING));
        }
        // InvalidBirthDate, InvalidDeathDate
        if o.invdate && p.birth_date_invalid {
            broken.push(("Invalid birth date", 29, vec![], ERROR));
        }
        if o.invdate && p.death_date_invalid {
            broken.push(("Invalid death date", 30, vec![], ERROR));
        }
        // BirthEqualsDeath
        if birth > 0 && death > 0 && birth == death {
            broken.push(("Birth date equals death date", 33, vec![], WARNING));
        }
        // BirthEqualsMarriage, DeathEqualsMarriage: the first family only.
        if let Some(fhandle) = p.family_handle_list.first() {
            let marr_date = self.find_family(fhandle)?.marr_date;
            if marr_date > 0 && birth > 0 && birth == marr_date {
                broken.push(("Birth date equals marriage date", 34, vec![], ERROR));
            }
            if marr_date > 0 && death > 0 && death == marr_date {
                broken.push(("Death date equals marriage date", 35, vec![], WARNING));
            }
        }
        // BaptTooLate
        if self.bapt_too_late(p)? {
            broken.push((
                "Baptism too late according to family tradition",
                36,
                vec![],
                WARNING,
            ));
        }
        // BuryTooLate
        if death > 0 && bury > 0 && bury >= death && bury - death > 14 {
            broken.push(("Burial too late", 37, vec![], WARNING));
        }
        // FamilyOrderIncorrect
        if self.family_order_incorrect(p, est)? {
            broken.push((
                "Families are not in chronological order",
                39,
                vec![e],
                WARNING,
            ));
        }
        if p.events_of_type_unknown {
            broken.push(("Person has events with role Unknown", 41, vec![], ERROR));
        }
        if p.events_in_wrong_order {
            broken.push((
                "Person events are not in chronological order",
                43,
                vec![],
                ERROR,
            ));
        }
        self.report(broken, "Person", (&p.handle, &p.saga_id, &p.name));
        Ok(())
    }

    /// `BaptTooLate.broken`: baptised more than 120 days later than the median of the siblings born to the same mother.
    fn bapt_too_late(&self, p: &VerifyPerson) -> Result<bool, ToolError> {
        let [parent] = p.parent_family_handle_list.as_slice() else {
            return Ok(false);
        };
        let family = self.find_family(parent)?;
        if family.child_ref_list.len() <= 1 {
            return Ok(false);
        }
        let birth = p.get_birth_date(false);
        let bapt = p.get_bapt_date(false);
        if birth <= 0 || bapt <= 0 || bapt < birth {
            return Ok(false);
        }
        let mut distances = Vec::new();
        for child_ref in &family.child_ref_list {
            if child_ref.mrel.value() == ChildRefType::BIRTH {
                let child = self.child(child_ref)?;
                if p.saga_id == child.saga_id {
                    continue;
                }
                let (birth, bapt) = (child.get_birth_date(false), child.get_bapt_date(false));
                if birth > 0 && bapt > 0 && bapt >= birth {
                    distances.push(bapt - birth);
                }
            }
        }
        if distances.is_empty() {
            return Ok(false);
        }
        Ok((bapt - birth) as f64 > median(&distances) + 120.0)
    }

    /// `FamilyOrderIncorrect.broken`: a family whose marriage, divorce or first birth comes before the previous family's. Kept from Gramps: `birth_ok and birth_date < compare_date or compare_date == 0` reads as `(birth_ok and …) or compare_date == 0`.
    fn family_order_incorrect(&self, p: &VerifyPerson, est: bool) -> Result<bool, ToolError> {
        if p.family_handle_list.len() < 2 {
            return Ok(false);
        }
        let mut prev_compare_date = 0;
        for fhandle in &p.family_handle_list {
            let family = self.find_family(fhandle)?;
            let mut compare_date = 0;
            if family.marr_date > 0 {
                compare_date = family.marr_date;
            } else if family.divo_date > 0 {
                compare_date = family.divo_date;
            } else {
                for child_ref in &family.child_ref_list {
                    if child_ref.mrel.value() == ChildRefType::BIRTH {
                        let birth_date = self.child(child_ref)?.get_birth_date(est);
                        if (birth_date > 0 && birth_date < compare_date) || compare_date == 0 {
                            compare_date = birth_date;
                        }
                    }
                }
            }
            if compare_date != 0 && compare_date < prev_compare_date {
                return Ok(true);
            }
            prev_compare_date = compare_date;
        }
        Ok(false)
    }
}
