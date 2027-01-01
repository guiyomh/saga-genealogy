//! Port of gramps/plugins/tool/verify.py
//!
//! "Verify the Data": the research tool, which checks people and families against the user's limits (ages, spans, orders of events). `Verify.run_the_tool` gives the results, `add_results_cli` the line Gramps prints for one of them; the windows, the list of results and the file of ignored warnings (`VerifyResults`) are left to the interface.
//!
//! Gramps keeps `VerifyPerson` and `VerifyFamily` objects in LRU caches; they only memoize what the database holds, so Saga reads every person and family once, before the rules run. In Gramps `TooManyChildren` never fires (it compares the method `get_gender`, not its value, with a gender); here it does. Kept from Gramps (`port/notes.md`, M6): the checks `if not family` and `mother and father` are always true (the `Verify*` objects are always truthy).

mod family_rules;
mod person_rules;
mod records;

use std::collections::{BTreeSet, HashMap};

use indexmap::IndexMap;
use saga_db::DbError;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;

use records::{Day, VerifyFamily, VerifyPerson};

use super::{ToolError, tr};
use crate::dbread::ReadDb;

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

/// A rule that an object breaks.
struct Broken {
    id: i64,
    message: &'static str,
    /// The limits it was judged with.
    params: Vec<i64>,
    severity: i64,
}

/// The ID of a rule, its message, and the limits it judges with.
type Rule<'a> = (i64, &'static str, &'a [i64]);

/// What cannot be.
fn error((id, message, params): Rule) -> Broken {
    Broken {
        id,
        message,
        params: params.to_vec(),
        severity: ERROR,
    }
}

/// What is unlikely.
fn warning(rule: Rule) -> Broken {
    Broken {
        severity: WARNING,
        ..error(rule)
    }
}

fn error_if(broken: bool, rule: Rule) -> Option<Broken> {
    broken.then(|| error(rule))
}

fn warning_if(broken: bool, rule: Rule) -> Option<Broken> {
    broken.then(|| warning(rule))
}

/// Whether an age in days is over a limit in years of 365 days.
fn exceeds(days: i64, limit: i64) -> bool {
    days as f64 / 365.0 > limit as f64
}

/// Whether an age in days is under a limit in years of 365 days.
fn falls_short(days: i64, limit: i64) -> bool {
    (days as f64 / 365.0) < limit as f64
}

/// The tool: the people and families read once, and the options.
pub struct Verify {
    options: VerifyOptions,
    persons: IndexMap<Handle, VerifyPerson>,
    families: HashMap<Handle, VerifyFamily>,
    today: Day,
    /// Stands for a parent the family does not have.
    nobody: VerifyPerson,
}

impl Verify {
    fn new(db: &dyn ReadDb, options: VerifyOptions) -> Result<Self, ToolError> {
        let mut persons = IndexMap::new();
        for person in db.iter_people() {
            let person = VerifyPerson::new(db, &person?)?;
            persons.insert(person.handle.clone(), person);
        }
        let mut families = HashMap::new();
        for family in db.iter_families() {
            let family = VerifyFamily::new(db, &family?)?;
            families.insert(family.handle.clone(), family);
        }
        Ok(Verify {
            options,
            persons,
            families,
            today: crate::alive::today().get_sort_value(),
            nobody: VerifyPerson::default(),
        })
    }

    /// `run_the_tool`: run the family rules on each family of each person (once per family), then the person rules on the person, in the order of the person table; then the family rules on the families no person has as spouse, in handle order (Gramps walks a Python `set`, whose order changes from run to run).
    pub fn run_the_tool(
        db: &dyn ReadDb,
        options: VerifyOptions,
    ) -> Result<Vec<VerifyResult>, ToolError> {
        let tool = Verify::new(db, options)?;
        let mut families_left: BTreeSet<Handle> = db.get_family_handles().into_iter().collect();
        let mut results = Vec::new();
        for person in tool.persons.values() {
            for handle in &person.families {
                if families_left.remove(handle) {
                    results.extend(tool.check_family(tool.find_family(handle)?)?);
                }
            }
            results.extend(tool.check_person(person)?);
        }
        for handle in &families_left {
            results.extend(tool.check_family(tool.find_family(handle)?)?);
        }
        Ok(results)
    }

    /// `process_family`: what the family rules find.
    fn check_family(&self, family: &VerifyFamily) -> Result<Vec<VerifyResult>, ToolError> {
        let mother = self.parent(family.mother.as_deref())?;
        let father = self.parent(family.father.as_deref())?;
        let mut children = Vec::new();
        for child_ref in &family.children {
            let birth = self.child(child_ref)?.birth.day(self.options.estimate_age);
            children.push((child_ref, birth));
        }
        let broken = family_rules::broken_rules(&self.options, family, father, mother, &children);
        let result = |rule| {
            report(
                rule,
                "Family",
                &family.handle,
                &family.saga_id,
                &family.name,
            )
        };
        Ok(broken.into_iter().map(result).collect())
    }

    /// `process_person`: what the person rules find.
    fn check_person(&self, person: &VerifyPerson) -> Result<Vec<VerifyResult>, ToolError> {
        let broken = person_rules::broken_rules(self, person)?;
        let result = |rule| {
            report(
                rule,
                "Person",
                &person.handle,
                &person.saga_id,
                &person.name,
            )
        };
        Ok(broken.into_iter().map(result).collect())
    }

    /// `find_person`.
    fn find_person(&self, handle: &str) -> Result<&VerifyPerson, ToolError> {
        self.persons.get(handle).ok_or_else(|| not_found(handle))
    }

    /// `find_family`.
    fn find_family(&self, handle: &str) -> Result<&VerifyFamily, ToolError> {
        self.families.get(handle).ok_or_else(|| not_found(handle))
    }

    fn parent(&self, handle: Option<&str>) -> Result<&VerifyPerson, ToolError> {
        match handle {
            Some(handle) if !handle.is_empty() => self.find_person(handle),
            _ => Ok(&self.nobody),
        }
    }

    fn child(&self, child_ref: &ChildRef) -> Result<&VerifyPerson, ToolError> {
        self.find_person(child_ref.r#ref.as_deref().unwrap_or_default())
    }
}

/// `Rule.report_itself`.
fn report(
    rule: Broken,
    the_type: &'static str,
    handle: &str,
    saga_id: &str,
    name: &str,
) -> VerifyResult {
    VerifyResult {
        msg: tr(rule.message),
        saga_id: saga_id.to_owned(),
        name: name.to_owned(),
        the_type,
        rule_id: (rule.id, rule.params),
        severity: rule.severity,
        handle: handle.to_owned(),
    }
}

fn not_found(handle: &str) -> ToolError {
    DbError::Handle(format!("Handle {handle} not found")).into()
}
