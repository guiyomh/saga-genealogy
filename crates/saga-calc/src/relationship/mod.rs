//! Port of gramps/gen/relationship.py
//!
//! `RelationshipCalculator` finds how two people are related: it maps the ancestors of the first person, walks up from the second until it meets them, keeps the shortest paths to each common ancestor, merges the paths that reach the two parents of one family, and names the relationship. The search is the same in every language; the words are not. [`Language`] holds the four functions a language gives (`get_single_relationship_string`, `get_plural_relationship_string`, `get_sibling_relationship_string`, `get_partner_relationship_string`); [`English`] is Gramps' base class, and the modules of `gramps/plugins/rel/` are the other languages.
//!
//! Deviations (`port/notes.md`, M6): the database signals that keep a stored map up to date (`connect_db_signals` and its callbacks) are not ported, so no map is stored between calls; an error inside the ancestor search ends that branch as Gramps' bare `except` does, without the printed traceback; `_get_nonbirth_parent_list` skips a family that does not list the person as a child, where Gramps raises `IndexError`; `collapse_relations` works on copies of the family paths, where Gramps' `a.append(b)` also changes a list other paths may share; `get_relationship_calculator` does not log the warning that no calculator speaks the language, Saga having no logger yet; `_get_spouse_type` is split into `get_spouse_types` (`all_rel=True`) and `get_spouse_type`, and `get_one_relationship` always returns the distances of `extra_info`; the test functions (`_test`, `_testsibling`, `_test_spouse`, `_test_plural`, `test`), which print random cases, are replaced by `port/tools/oracle/relationship_fixture.py` and `relationship_lang_fixture.py`. An exception Gramps' Python raises in a language module is [`Raise`].

pub mod rel;
pub mod relplugins;
pub mod tables;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use saga_db::DbError;
use saga_i18n::Translation;
use saga_model::baseobj::Handle;
use saga_model::childreftype::ChildRefType;
use saga_model::eventtype::EventType;
use saga_model::familyreltype::FamilyRelType;
use saga_model::grampstype::GrampsType;
use saga_model::person::Person;

use crate::dbread::ReadDb;
use crate::grampslocale::{GrampsLocale, gramps_locale};
pub use relplugins::{RelPlugin, relcalc_plugins};
use tables::*;

pub const MALE: i64 = Person::MALE;
pub const FEMALE: i64 = Person::FEMALE;
pub const UNKNOWN: i64 = Person::UNKNOWN;

/// Going up to mother.
pub const REL_MOTHER: char = 'm';
/// Going up to father.
pub const REL_FATHER: char = 'f';
/// Going up to mother, not birth relation.
pub const REL_MOTHER_NOTBIRTH: char = 'M';
/// Going up to father, not birth relation.
pub const REL_FATHER_NOTBIRTH: char = 'F';
/// Going sideways to sibling (no parents).
pub const REL_SIBLING: char = 's';
/// Going up to family (mother and father).
pub const REL_FAM_BIRTH: char = 'a';
/// Going up to family, not birth relation.
pub const REL_FAM_NONBIRTH: char = 'A';
/// Going up to family, only birth relation to the mother.
pub const REL_FAM_BIRTH_MOTH_ONLY: char = 'b';
/// Going up to family, only birth relation to the father.
pub const REL_FAM_BIRTH_FATH_ONLY: char = 'c';
/// Going to the partner.
pub const REL_FAM_INLAW_PREFIX: char = 'L';

/// Same birth parents.
pub const NORM_SIB: i64 = 0;
/// Same mother, father known to be different.
pub const HALF_SIB_MOTHER: i64 = 1;
/// Same father, mother known to be different.
pub const HALF_SIB_FATHER: i64 = 2;
/// Birth parents known to be different.
pub const STEP_SIB: i64 = 3;
/// Insufficient data to draw a conclusion.
pub const UNKNOWN_SIB: i64 = 4;

pub const STEP: &str = "step";
pub const HALF: &str = "half-";
pub const INLAW: &str = "-in-law";

pub const PARTNER_MARRIED: i64 = 1;
pub const PARTNER_UNMARRIED: i64 = 2;
pub const PARTNER_CIVIL_UNION: i64 = 3;
pub const PARTNER_UNKNOWN_REL: i64 = 4;
pub const PARTNER_EX_MARRIED: i64 = 5;
pub const PARTNER_EX_UNMARRIED: i64 = 6;
pub const PARTNER_EX_CIVIL_UNION: i64 = 7;
pub const PARTNER_EX_UNKNOWN_REL: i64 = 8;

/// An element of a family path: the number of the family of a parent, the numbers of several, or Python's `None` that `collapse_relations` leaves where Gramps appends the result of `list.append`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fam {
    N(i64),
    L(Vec<Fam>),
    None,
}

/// A path to a common ancestor as `get_relationship_distance_new` gives it: `(rank, person handle, firstRel_str, firstRel_fam, secondRel_str, secondRel_fam)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relation {
    /// Generations from the common ancestor to the two people; `-1` if none was found.
    pub rank: i64,
    /// The common ancestor.
    pub handle: Option<Handle>,
    pub rel_a: String,
    pub fam_a: Vec<Fam>,
    pub rel_b: String,
    pub fam_b: Vec<Fam>,
}

impl Relation {
    fn none() -> Self {
        Relation {
            rank: -1,
            handle: None,
            rel_a: String::new(),
            fam_a: Vec::new(),
            rel_b: String::new(),
            fam_b: Vec::new(),
        }
    }
}

/// A relation of `collapse_relations`: the common ancestors of one family together; none for siblings through a family without parents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collapsed {
    pub rank: i64,
    pub handles: Vec<Handle>,
    pub rel_a: String,
    pub fam_a: Vec<Fam>,
    pub rel_b: String,
    pub fam_b: Vec<Fam>,
}

/// `%(step)s` and `%(inlaw)s` of a level string.
pub(crate) fn fill(template: &str, step: &str, inlaw: &str) -> String {
    template
        .replace("%(step)s", step)
        .replace("%(inlaw)s", inlaw)
}

/// An exception a calculator raises, where Gramps' Python code fails: the name of its class, as `NameError` or `IndexError`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Raise(pub &'static str);

impl std::fmt::Display for Raise {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for Raise {}

/// The errors of the calculator: a database error, or an exception of the language.
#[derive(Debug)]
pub enum RelationshipError {
    Db(DbError),
    Raise(Raise),
}

impl std::fmt::Display for RelationshipError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RelationshipError::Db(err) => write!(f, "{err}"),
            RelationshipError::Raise(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for RelationshipError {}

impl From<DbError> for RelationshipError {
    fn from(err: DbError) -> Self {
        RelationshipError::Db(err)
    }
}

impl From<Raise> for RelationshipError {
    fn from(err: Raise) -> Self {
        RelationshipError::Raise(err)
    }
}

/// What a language gives to the calculator: the words of a relationship. The default methods are Gramps' English base class. A method returns `Raise` where the Gramps module raises an exception.
pub trait Language: Send + Sync {
    /// `get_plural_relationship_string`: the relationship of a person to a group of people, as "grandparents".
    #[allow(clippy::too_many_arguments)]
    fn get_plural_relationship_string(
        &self,
        ga: i64,
        gb: i64,
        reltocommon_a: &str,
        reltocommon_b: &str,
        only_birth: bool,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let _ = (reltocommon_a, reltocommon_b, only_birth, in_law_a);
        Ok(english_plural(ga, gb, in_law_b))
    }

    /// `get_single_relationship_string`: the relationship of person b to person a, as "grandfather".
    #[allow(clippy::too_many_arguments)]
    fn get_single_relationship_string(
        &self,
        ga: i64,
        gb: i64,
        gender_a: i64,
        gender_b: i64,
        reltocommon_a: &str,
        reltocommon_b: &str,
        only_birth: bool,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let _ = (gender_a, reltocommon_a, reltocommon_b);
        Ok(english_single(
            ga, gb, gender_b, only_birth, in_law_a, in_law_b,
        ))
    }

    /// `get_sibling_relationship_string`: the sibling of a type.
    fn get_sibling_relationship_string(
        &self,
        sib_type: i64,
        gender_a: i64,
        gender_b: i64,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let _ = gender_a;
        Ok(english_sibling(sib_type, gender_b, in_law_a, in_law_b))
    }

    /// `get_partner_relationship_string`: the partner of a type, translated with `trans`.
    fn get_partner_relationship_string(
        &self,
        spouse_type: i64,
        gender_a: i64,
        gender_b: i64,
        trans: &dyn Translation,
    ) -> Result<String, Raise> {
        let _ = gender_a;
        Ok(partner_string(spouse_type, gender_b, trans))
    }
}

/// Gramps' base `RelationshipCalculator`, in English.
#[derive(Debug, Default, Clone, Copy)]
pub struct English;

impl Language for English {}

/// `_get_father`.
pub fn get_father(level: i64, step: &str, inlaw: &str) -> String {
    match FATHER_LEVEL.get(level as usize) {
        Some(t) if level >= 0 => fill(t, step, inlaw),
        _ => format!("distant {step}ancestor{inlaw} ({level} generations)"),
    }
}

/// `_get_son`.
pub fn get_son(level: i64, step: &str, inlaw: &str) -> String {
    match SON_LEVEL.get(level as usize) {
        Some(t) if level >= 0 => fill(t, step, inlaw),
        _ => format!("distant {step}descendant{inlaw} ({level} generations)"),
    }
}

/// `_get_mother`.
pub fn get_mother(level: i64, step: &str, inlaw: &str) -> String {
    match MOTHER_LEVEL.get(level as usize) {
        Some(t) if level >= 0 => fill(t, step, inlaw),
        _ => format!("distant {step}ancestor{inlaw} ({level} generations)"),
    }
}

/// `_get_daughter`.
pub fn get_daughter(level: i64, step: &str, inlaw: &str) -> String {
    match DAUGHTER_LEVEL.get(level as usize) {
        Some(t) if level >= 0 => fill(t, step, inlaw),
        _ => format!("distant {step}descendant{inlaw} ({level} generations)"),
    }
}

/// `_get_parent_unknown`.
pub fn get_parent_unknown(level: i64, step: &str, inlaw: &str) -> String {
    if (0..LEVEL_NAME.len() as i64).contains(&level) {
        format!("{} {step}ancestor{inlaw}", LEVEL_NAME[level as usize])
    } else {
        format!("distant {step}ancestor{inlaw} ({level} generations)")
    }
}

/// `_get_child_unknown`.
pub fn get_child_unknown(level: i64, step: &str, inlaw: &str) -> String {
    if (0..LEVEL_NAME.len() as i64).contains(&level) {
        format!("{} {step}descendant{inlaw}", LEVEL_NAME[level as usize])
    } else {
        format!("distant {step}descendant ({level} generations)")
    }
}

/// `_get_aunt`.
pub fn get_aunt(level: i64, step: &str, inlaw: &str) -> String {
    match SISTER_LEVEL.get(level as usize) {
        Some(t) if level >= 0 => fill(t, step, inlaw),
        _ => format!("distant {step}aunt{inlaw}"),
    }
}

/// `_get_uncle`.
pub fn get_uncle(level: i64, step: &str, inlaw: &str) -> String {
    match BROTHER_LEVEL.get(level as usize) {
        Some(t) if level >= 0 => fill(t, step, inlaw),
        _ => format!("distant {step}uncle{inlaw}"),
    }
}

/// `_get_nephew`.
pub fn get_nephew(level: i64, step: &str, inlaw: &str) -> String {
    match NEPHEW_LEVEL.get(level as usize) {
        Some(t) if level >= 0 => fill(t, step, inlaw),
        _ => format!("distant {step}nephew{inlaw}"),
    }
}

/// `_get_niece`.
pub fn get_niece(level: i64, step: &str, inlaw: &str) -> String {
    match NIECE_LEVEL.get(level as usize) {
        Some(t) if level >= 0 => fill(t, step, inlaw),
        _ => format!("distant {step}niece{inlaw}"),
    }
}

/// `_get_cousin`.
pub fn get_cousin(level: i64, removed: i64, dir: &str, step: &str, inlaw: &str) -> String {
    let level_ok = (0..LEVEL_NAME.len() as i64).contains(&level);
    if removed == 0 && level_ok {
        format!("{} {step}cousin{inlaw}", LEVEL_NAME[level as usize])
    } else if removed > REMOVED_LEVEL.len() as i64 - 1 || level > LEVEL_NAME.len() as i64 - 1 {
        format!("distant {step}relative{inlaw}")
    } else {
        format!(
            "{} {step}cousin{inlaw}{}{dir}",
            py_index(&LEVEL_NAME, level),
            py_index(&REMOVED_LEVEL, removed)
        )
    }
}

/// `_get_sibling`.
pub fn get_sibling(level: i64, step: &str, inlaw: &str) -> String {
    match SIBLING_LEVEL.get(level as usize) {
        Some(t) if level >= 0 => fill(t, step, inlaw),
        _ => format!("distant {step}uncle/aunt{inlaw}"),
    }
}

/// A Python index into a table: negative counts from the end.
fn py_index<'t>(table: &[&'t str], index: i64) -> &'t str {
    let len = table.len() as i64;
    let i = if index < 0 { index + len } else { index };
    table.get(i as usize).copied().unwrap_or("")
}

/// The English `get_plural_relationship_string`.
pub fn english_plural(ga: i64, gb: i64, in_law_b: bool) -> String {
    let level_len = LEVEL_NAME.len() as i64;
    let removed_len = REMOVED_LEVEL.len() as i64;
    let mut rel_str = "distant relatives".to_owned();
    if ga == 0 {
        rel_str = if gb < CHILDREN_LEVEL.len() as i64 {
            py_index(&CHILDREN_LEVEL, gb).to_owned()
        } else {
            "distant descendants".to_owned()
        };
    } else if gb == 0 {
        rel_str = if ga < PARENTS_LEVEL.len() as i64 {
            py_index(&PARENTS_LEVEL, ga).to_owned()
        } else {
            "distant ancestors".to_owned()
        };
    } else if gb == 1 {
        rel_str = if ga < SIBLINGS_LEVEL.len() as i64 {
            py_index(&SIBLINGS_LEVEL, ga).to_owned()
        } else {
            "distant uncles/aunts".to_owned()
        };
    } else if ga == 1 {
        rel_str = if gb < NEPHEWS_NIECES_LEVEL.len() as i64 {
            py_index(&NEPHEWS_NIECES_LEVEL, gb).to_owned()
        } else {
            "distant nephews/nieces".to_owned()
        };
    } else if ga > 1 && ga == gb {
        rel_str = if ga <= level_len {
            format!("{} cousins", py_index(&LEVEL_NAME, ga - 1))
        } else {
            "distant cousins".to_owned()
        };
    } else if ga > 1 && ga > gb {
        rel_str = if gb <= level_len && (ga - gb) < removed_len {
            format!(
                "{} cousins{} (up)",
                py_index(&LEVEL_NAME, gb - 1),
                py_index(&REMOVED_LEVEL, ga - gb)
            )
        } else {
            "distant cousins".to_owned()
        };
    } else if gb > 1 && gb > ga {
        rel_str = if ga <= level_len && (gb - ga) < removed_len {
            format!(
                "{} cousins{} (down)",
                py_index(&LEVEL_NAME, ga - 1),
                py_index(&REMOVED_LEVEL, gb - ga)
            )
        } else {
            "distant cousins".to_owned()
        };
    }
    if in_law_b {
        rel_str = format!("spouses of {rel_str}");
    }
    rel_str
}

/// The English `get_single_relationship_string`.
pub fn english_single(
    ga: i64,
    gb: i64,
    gender_b: i64,
    only_birth: bool,
    in_law_a: bool,
    in_law_b: bool,
) -> String {
    let step = if only_birth { "" } else { STEP };
    let inlaw = if in_law_a || in_law_b { INLAW } else { "" };
    let mut rel_str = format!("distant {step}relative{inlaw}");
    if ga == 0 {
        rel_str = if gb == 0 {
            "same person".to_owned()
        } else if gender_b == MALE {
            get_son(gb, step, inlaw)
        } else if gender_b == FEMALE {
            get_daughter(gb, step, inlaw)
        } else {
            get_child_unknown(gb, step, inlaw)
        };
    } else if gb == 0 {
        rel_str = if gender_b == MALE {
            get_father(ga, step, inlaw)
        } else if gender_b == FEMALE {
            get_mother(ga, step, inlaw)
        } else {
            get_parent_unknown(ga, step, inlaw)
        };
    } else if gb == 1 {
        rel_str = if gender_b == MALE {
            get_uncle(ga, step, inlaw)
        } else if gender_b == FEMALE {
            get_aunt(ga, step, inlaw)
        } else {
            get_sibling(ga, step, inlaw)
        };
    } else if ga == 1 {
        rel_str = if gender_b == MALE {
            get_nephew(gb - 1, step, inlaw)
        } else if gender_b == FEMALE {
            get_niece(gb - 1, step, inlaw)
        } else if gb < NIECE_LEVEL.len() as i64 && gb < NEPHEW_LEVEL.len() as i64 {
            format!(
                "{} or {}",
                get_nephew(gb - 1, step, inlaw),
                get_niece(gb - 1, step, inlaw)
            )
        } else {
            format!("distant {step}nephews/nieces{inlaw}")
        };
    } else if ga == gb {
        rel_str = get_cousin(ga - 1, 0, "", step, inlaw);
    } else if ga > gb {
        rel_str = get_cousin(gb - 1, ga - gb, " (up)", step, inlaw);
    } else if gb > ga {
        rel_str = get_cousin(ga - 1, gb - ga, " (down)", step, inlaw);
    }
    rel_str
}

/// The English `get_sibling_relationship_string`.
pub fn english_sibling(sib_type: i64, gender_b: i64, in_law_a: bool, in_law_b: bool) -> String {
    let typestr = match sib_type {
        HALF_SIB_MOTHER | HALF_SIB_FATHER => HALF,
        STEP_SIB => STEP,
        _ => "",
    };
    let inlaw = if in_law_a || in_law_b { INLAW } else { "" };
    if gender_b == MALE {
        get_uncle(1, typestr, inlaw)
    } else if gender_b == FEMALE {
        get_aunt(1, typestr, inlaw)
    } else {
        get_sibling(1, typestr, inlaw)
    }
}

/// The base `get_partner_relationship_string`, translated.
pub fn partner_string(spouse_type: i64, gender: i64, trans: &dyn Translation) -> String {
    if spouse_type == 0 {
        return String::new();
    }
    let t = |msgid: &str, context: &str| trans.sgettext(msgid, context);
    let by_gender = |male: (&str, &str), female: (&str, &str), unknown: (&str, &str)| {
        if gender == MALE {
            t(male.0, male.1)
        } else if gender == FEMALE {
            t(female.0, female.1)
        } else {
            t(unknown.0, unknown.1)
        }
    };
    match spouse_type {
        PARTNER_MARRIED => by_gender(("husband", ""), ("wife", ""), ("spouse", "gender unknown")),
        PARTNER_EX_MARRIED => by_gender(
            ("ex-husband", ""),
            ("ex-wife", ""),
            ("ex-spouse", "gender unknown"),
        ),
        PARTNER_UNMARRIED => by_gender(
            ("partner", "male,unmarried"),
            ("partner", "female,unmarried"),
            ("partner", "gender unknown,unmarried"),
        ),
        PARTNER_EX_UNMARRIED => by_gender(
            ("ex-partner", "male,unmarried"),
            ("ex-partner", "female,unmarried"),
            ("ex-partner", "gender unknown,unmarried"),
        ),
        PARTNER_CIVIL_UNION => by_gender(
            ("partner", "male,civil union"),
            ("partner", "female,civil union"),
            ("partner", "gender unknown,civil union"),
        ),
        PARTNER_EX_CIVIL_UNION => by_gender(
            ("former partner", "male,civil union"),
            ("former partner", "female,civil union"),
            ("former partner", "gender unknown,civil union"),
        ),
        PARTNER_UNKNOWN_REL => by_gender(
            ("partner", "male,unknown relation"),
            ("partner", "female,unknown relation"),
            ("partner", "gender unknown,unknown relation"),
        ),
        _ => by_gender(
            ("former partner", "male,unknown relation"),
            ("former partner", "female,unknown relation"),
            ("former partner", "gender unknown,unknown relation"),
        ),
    }
}

/// A Python `dict` from handles to the paths that reach them: the order of first insertion is kept.
#[derive(Debug, Default, Clone)]
struct PathMap {
    order: Vec<Handle>,
    entries: HashMap<Handle, (Vec<String>, Vec<Vec<Fam>>)>,
}

impl PathMap {
    fn contains(&self, handle: &str) -> bool {
        self.entries.contains_key(handle)
    }

    fn get_mut(&mut self, handle: &str) -> Option<&mut (Vec<String>, Vec<Vec<Fam>>)> {
        self.entries.get_mut(handle)
    }

    fn insert(&mut self, handle: Handle, value: (Vec<String>, Vec<Vec<Fam>>)) {
        if !self.entries.contains_key(&handle) {
            self.order.push(handle.clone());
        }
        self.entries.insert(handle, value);
    }
}

/// The state the recursive search shares, the private attributes of Gramps' class.
#[derive(Debug, Default)]
struct Search {
    max_depth_reached: bool,
    loop_detected: bool,
    max_depth: i64,
    all_families: bool,
    all_dist: bool,
    only_birth: bool,
    crosslinks: bool,
    msg: Vec<String>,
}

/// `RelationshipCalculator`.
pub struct RelationshipCalculator {
    /// The words of the relationships.
    pub language: Box<dyn Language>,
    depth: i64,
    /// `self._locale`: the translation of the partner strings, set by `get_one_relationship`.
    locale: Option<Arc<dyn Translation>>,
    search: Search,
}

impl Default for RelationshipCalculator {
    fn default() -> Self {
        Self::new(Box::new(English))
    }
}

/// `_` of this module.
fn tr(msgid: &str) -> String {
    saga_i18n::glocale().sgettext(msgid, "")
}

impl RelationshipCalculator {
    /// `RelationshipCalculator()`: the depth of the search is `behavior.generation-depth`.
    pub fn new(language: Box<dyn Language>) -> Self {
        let mut calc = RelationshipCalculator {
            language,
            depth: 15,
            locale: None,
            search: Search::default(),
        };
        if let Some(depth) = crate::config::config()
            .get("behavior.generation-depth")
            .ok()
            .and_then(|v| v.as_int())
        {
            calc.set_depth(depth);
        }
        calc
    }

    /// `set_depth`: how many generations the search goes up.
    pub fn set_depth(&mut self, depth: i64) {
        self.depth = depth;
    }

    /// `get_depth`.
    pub fn get_depth(&self) -> i64 {
        self.depth
    }

    /// `get_sibling_type`: the type of two people known to be siblings.
    pub fn get_sibling_type(
        &self,
        db: &dyn ReadDb,
        orig: &Person,
        other: &Person,
    ) -> Result<i64, DbError> {
        let (motherorig, fatherorig) = self.get_birth_parents(db, orig)?;
        let (motherother, fatherother) = self.get_birth_parents(db, other)?;
        if let (Some(fo), Some(mo), Some(fx), Some(mx)) =
            (&fatherorig, &motherorig, &fatherother, &motherother)
        {
            return Ok(if fx == fo && mx == mo {
                NORM_SIB
            } else if fx == fo {
                HALF_SIB_FATHER
            } else if mx == mo {
                HALF_SIB_MOTHER
            } else {
                STEP_SIB
            });
        }
        let orig_nb_par = self.get_nonbirth_parent_list(db, orig)?;
        if let Some(fx) = &fatherother
            && orig_nb_par.contains(fx)
        {
            return Ok(if motherother.is_some() && motherother == motherorig {
                HALF_SIB_MOTHER
            } else {
                STEP_SIB
            });
        }
        if let Some(mx) = &motherother
            && orig_nb_par.contains(mx)
        {
            return Ok(if fatherother.is_some() && fatherother == fatherorig {
                HALF_SIB_FATHER
            } else {
                STEP_SIB
            });
        }
        let other_nb_par = self.get_nonbirth_parent_list(db, other)?;
        if let Some(fo) = &fatherorig
            && other_nb_par.contains(fo)
        {
            return Ok(if motherorig.is_some() && motherother == motherorig {
                HALF_SIB_MOTHER
            } else {
                STEP_SIB
            });
        }
        if let Some(mo) = &motherorig
            && other_nb_par.contains(mo)
        {
            return Ok(if fatherother.is_some() && fatherother == fatherorig {
                HALF_SIB_FATHER
            } else {
                STEP_SIB
            });
        }
        Ok(UNKNOWN_SIB)
    }

    /// `get_birth_parents`: `(mother, father)` by birth.
    pub fn get_birth_parents(
        &self,
        db: &dyn ReadDb,
        person: &Person,
    ) -> Result<(Option<Handle>, Option<Handle>), DbError> {
        let mut birthfather = None;
        let mut birthmother = None;
        for fam in &person.parent_family_list {
            let family = db.get_family_from_handle(fam)?;
            let Some(childrel) = family
                .child_ref_list
                .iter()
                .find(|r| r.r#ref == person.handle)
            else {
                continue;
            };
            if birthmother.is_none() && childrel.mrel.value() == ChildRefType::BIRTH {
                birthmother = non_empty(&family.mother_handle);
            }
            if birthfather.is_none() && childrel.frel.value() == ChildRefType::BIRTH {
                birthfather = non_empty(&family.father_handle);
            }
            if birthmother.is_some() && birthfather.is_some() {
                break;
            }
        }
        Ok((birthmother, birthfather))
    }

    /// `_get_nonbirth_parent_list`: the parents known not to be birth parents.
    fn get_nonbirth_parent_list(
        &self,
        db: &dyn ReadDb,
        person: &Person,
    ) -> Result<HashSet<Handle>, DbError> {
        let mut nb_parents = HashSet::new();
        for fam in &person.parent_family_list {
            let family = db.get_family_from_handle(fam)?;
            let Some(childrel) = family
                .child_ref_list
                .iter()
                .find(|r| r.r#ref == person.handle)
            else {
                continue;
            };
            let not_birth = |rel: &ChildRefType| {
                rel.value() != ChildRefType::BIRTH && rel.value() != ChildRefType::UNKNOWN
            };
            if not_birth(&childrel.mrel)
                && let Some(h) = non_empty(&family.mother_handle)
            {
                nb_parents.insert(h);
            }
            if not_birth(&childrel.frel)
                && let Some(h) = non_empty(&family.father_handle)
            {
                nb_parents.insert(h);
            }
        }
        Ok(nb_parents)
    }

    /// `_get_spouse_type`: the partner types of the families of `orig` with `other`, in family order.
    pub fn get_spouse_types(
        &self,
        db: &dyn ReadDb,
        orig: &Person,
        other: &Person,
    ) -> Result<Vec<i64>, DbError> {
        let mut val = Vec::new();
        for family_handle in &orig.family_list {
            let family = db.get_family_from_handle(family_handle)?;
            let Some(other_handle) = other.handle.as_ref() else {
                continue;
            };
            if family.father_handle.as_ref() != Some(other_handle)
                && family.mother_handle.as_ref() != Some(other_handle)
            {
                continue;
            }
            let family_rel = family.r#type.value();
            let mut ex = false;
            for eventref in &family.event_ref_list {
                let event =
                    db.get_event_from_handle(eventref.r#ref.as_deref().unwrap_or_default())?;
                let kind = event.r#type.value();
                if kind == EventType::DIVORCE || kind == EventType::ANNULMENT {
                    ex = true;
                    break;
                }
            }
            val.push(match (family_rel, ex) {
                (FamilyRelType::MARRIED, true) => PARTNER_EX_MARRIED,
                (FamilyRelType::MARRIED, false) => PARTNER_MARRIED,
                (FamilyRelType::UNMARRIED, true) => PARTNER_EX_UNMARRIED,
                (FamilyRelType::UNMARRIED, false) => PARTNER_UNMARRIED,
                (FamilyRelType::CIVIL_UNION, true) => PARTNER_EX_CIVIL_UNION,
                (FamilyRelType::CIVIL_UNION, false) => PARTNER_CIVIL_UNION,
                (_, true) => PARTNER_EX_UNKNOWN_REL,
                (_, false) => PARTNER_UNKNOWN_REL,
            });
        }
        Ok(val)
    }

    /// `_get_spouse_type` with `all_rel=False`: the last partner type, the definitive one.
    pub fn get_spouse_type(
        &self,
        db: &dyn ReadDb,
        orig: &Person,
        other: &Person,
    ) -> Result<Option<i64>, DbError> {
        Ok(self.get_spouse_types(db, orig, other)?.last().copied())
    }

    fn translation(&self) -> Arc<dyn Translation> {
        self.locale.clone().unwrap_or_else(saga_i18n::glocale)
    }

    /// `is_spouse`: the partner string of `other` for `orig`, if they are partners.
    pub fn is_spouse(
        &self,
        db: &dyn ReadDb,
        orig: &Person,
        other: &Person,
    ) -> Result<Option<String>, RelationshipError> {
        match self.get_spouse_type(db, orig, other)? {
            Some(spouse_type) if spouse_type != 0 => {
                Ok(Some(self.language.get_partner_relationship_string(
                    spouse_type,
                    orig.gender,
                    other.gender,
                    &*self.translation(),
                )?))
            }
            _ => Ok(None),
        }
    }

    /// `get_relationship_distance_new`: the paths from the two people to their common ancestors, shortest first, and the messages of the search. With `all_dist` false, only the first path (or the "none found" one).
    pub fn get_relationship_distance_new(
        &mut self,
        db: &dyn ReadDb,
        orig_person: &Person,
        other_person: &Person,
        all_families: bool,
        all_dist: bool,
        only_birth: bool,
    ) -> (Vec<Relation>, Vec<String>) {
        self.search = Search {
            max_depth: self.get_depth(),
            all_families,
            all_dist,
            only_birth,
            ..Search::default()
        };
        let mut first_map = PathMap::default();
        let mut second_map = PathMap::default();
        self.apply_filter(db, Some(orig_person), "", &[], &mut first_map, 1, None);
        self.apply_filter(
            db,
            Some(other_person),
            "",
            &[],
            &mut second_map,
            1,
            Some(&first_map),
        );

        let mut common: Vec<Relation> = Vec::new();
        for person_handle in &second_map.order {
            let Some(first) = first_map.entries.get(person_handle) else {
                continue;
            };
            let second = &second_map.entries[person_handle];
            let mut com = Vec::new();
            for (rel1, fam1) in first.0.iter().zip(&first.1) {
                for (rel2, fam2) in second.0.iter().zip(&second.1) {
                    com.push(Relation {
                        rank: (rel1.chars().count() + rel2.chars().count()) as i64,
                        handle: Some(person_handle.clone()),
                        rel_a: rel1.clone(),
                        fam_a: fam1.clone(),
                        rel_b: rel2.clone(),
                        fam_b: fam2.clone(),
                    });
                }
            }
            // `pos` is not reset for each new path, as in Gramps.
            let mut pos = 0usize;
            for new in com {
                let mut insert = true;
                for old in &common {
                    if new.rank < old.rank {
                        break;
                    }
                    if new.rel_a.starts_with(&old.rel_a) && new.rel_b.starts_with(&old.rel_b) {
                        insert = false;
                        break;
                    }
                    pos += 1;
                }
                if insert {
                    let (rel_a, rel_b) = (new.rel_a.clone(), new.rel_b.clone());
                    if common.is_empty() {
                        common = vec![new];
                    } else {
                        common.insert(pos.min(common.len()), new);
                    }
                    // Drop the longer paths through the new one.
                    let deletelist: Vec<usize> = common
                        .iter()
                        .enumerate()
                        .skip(pos + 1)
                        .filter(|(_, old)| {
                            old.rel_a.starts_with(&rel_a) && old.rel_b.starts_with(&rel_b)
                        })
                        .map(|(index, _)| index)
                        .collect();
                    for index in deletelist.into_iter().rev() {
                        common.remove(index);
                    }
                }
            }
        }
        if self.search.max_depth_reached {
            self.search.msg.push(
                tr("Family Tree reaches back more than the maximum %d generations searched.\nIt is possible that relationships have been missed")
                    .replacen("%d", &self.search.max_depth.to_string(), 1),
            );
        }
        let msg = self.search.msg.clone();
        if !common.is_empty() && !self.search.all_dist {
            common.truncate(1);
            return (common, msg);
        }
        if !common.is_empty() {
            return (common, msg);
        }
        (vec![Relation::none()], msg)
    }

    /// `__apply_filter`: map the ancestors of `person`, or, with `stoprecursemap`, walk up until a person of that map.
    #[allow(clippy::too_many_arguments)]
    fn apply_filter(
        &mut self,
        db: &dyn ReadDb,
        person: Option<&Person>,
        rel_str: &str,
        rel_fam: &[Fam],
        pmap: &mut PathMap,
        depth: i64,
        stoprecursemap: Option<&PathMap>,
    ) {
        let Some(person) = person else { return };
        let Some(handle) = person.handle.clone().filter(|h| !h.is_empty()) else {
            return;
        };
        if depth > self.search.max_depth {
            self.search.max_depth_reached = true;
            return;
        }
        let depth = depth + 1;

        let mut commonancestor = false;
        let mut store = true;
        // `if stoprecursemap:` is false for an empty map.
        let stop = stoprecursemap.filter(|m| !m.entries.is_empty());
        if let Some(stop) = stop {
            store = false;
            if stop.contains(&handle) {
                commonancestor = true;
                store = true;
            }
        }

        if let Some(entry) = pmap.get_mut(&handle) {
            if stop.is_none() {
                self.search.crosslinks = true;
            }
            entry.0.push(rel_str.to_owned());
            entry.1.push(rel_fam.to_vec());
            let rels = entry.0.clone();
            for rel1 in &rels {
                for rel2 in &rels {
                    if rel1.len() < rel2.len() && rel2.starts_with(rel1.as_str()) {
                        self.search.loop_detected = true;
                        self.search.msg.push(format!(
                            "{} {}",
                            tr("Relationship loop detected:"),
                            tr("Person %(person)s connects to himself via %(relation)s")
                                .replace("%(person)s", &person.primary_name.get_name())
                                .replace("%(relation)s", &rel2[rel1.len()..])
                        ));
                        return;
                    }
                }
            }
        } else if store {
            pmap.insert(
                handle.clone(),
                (vec![rel_str.to_owned()], vec![rel_fam.to_vec()]),
            );
        }

        if commonancestor && !self.search.crosslinks {
            return;
        }

        let mut family_handles: Vec<Handle> = Vec::new();
        if let Some(main) = person
            .get_main_parents_family_handle()
            .filter(|h| !h.is_empty())
        {
            family_handles = vec![main.clone()];
        }
        if self.search.all_families {
            family_handles = person.parent_family_list.clone();
        }

        // Gramps runs this part in a bare `try`: any error ends this branch.
        let Ok(parentstodo) = self.parents_to_do(
            db,
            &handle,
            rel_str,
            rel_fam,
            &family_handles,
            pmap,
            stoprecursemap.is_none(),
        ) else {
            return;
        };
        for (_, (persontodo, rel, fam)) in parentstodo {
            self.apply_filter(
                db,
                Some(&persontodo),
                &rel,
                &fam,
                pmap,
                depth,
                stoprecursemap,
            );
        }
    }

    /// The parents `__apply_filter` goes on with, in order; the siblings through a family without parents go into the map of the first person.
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn parents_to_do(
        &self,
        db: &dyn ReadDb,
        handle: &str,
        rel_str: &str,
        rel_fam: &[Fam],
        family_handles: &[Handle],
        pmap: &mut PathMap,
        first_map: bool,
    ) -> Result<Vec<(Handle, (Person, String, Vec<Fam>))>, DbError> {
        let mut parentstodo: Vec<(Handle, (Person, String, Vec<Fam>))> = Vec::new();
        let mut fam = 0i64;
        for family_handle in family_handles {
            let mut rel_fam_new = rel_fam.to_vec();
            rel_fam_new.push(Fam::N(fam));
            let family = db.get_family_from_handle(family_handle)?;
            let Some(childrel) = family
                .child_ref_list
                .iter()
                .find(|r| r.r#ref.as_deref() == Some(handle))
            else {
                continue;
            };
            let fhandle = non_empty(&family.father_handle);
            let mhandle = non_empty(&family.mother_handle);
            for (parent, rel_birth, rel_notbirth, childrel) in [
                (&fhandle, REL_FATHER, REL_FATHER_NOTBIRTH, &childrel.frel),
                (&mhandle, REL_MOTHER, REL_MOTHER_NOTBIRTH, &childrel.mrel),
            ] {
                let Some(parent) = parent else { continue };
                match parentstodo.iter_mut().find(|(h, _)| h == parent) {
                    None => {
                        let persontodo = db.get_person_from_handle(parent)?;
                        let addstr = if childrel.value() == ChildRefType::BIRTH {
                            Some(rel_birth)
                        } else if !self.search.only_birth {
                            Some(rel_notbirth)
                        } else {
                            None
                        };
                        if let Some(addstr) = addstr {
                            parentstodo.push((
                                parent.clone(),
                                (
                                    persontodo,
                                    format!("{rel_str}{addstr}"),
                                    rel_fam_new.clone(),
                                ),
                            ));
                        }
                    }
                    Some((_, scheduled)) => {
                        // Already scheduled: update its family list.
                        let mut famlist = scheduled.2.clone();
                        let last = famlist.last().cloned();
                        if let Some(Fam::N(n)) = last
                            && n != fam
                        {
                            famlist.pop();
                            famlist.push(Fam::L(vec![Fam::N(n)]));
                        }
                        if let Some(Fam::L(list)) = famlist.last().cloned()
                            && !list.contains(&Fam::N(fam))
                        {
                            let mut list = list;
                            list.push(Fam::N(fam));
                            famlist.pop();
                            famlist.push(Fam::L(list));
                            scheduled.2 = famlist;
                        }
                    }
                }
            }
            if fhandle.is_none() && mhandle.is_none() && first_map {
                // A family without parents: its other children are siblings of the first person.
                for chandle in family
                    .child_ref_list
                    .iter()
                    .filter_map(|r| r.r#ref.clone())
                    .filter(|h| h != handle)
                {
                    let path = format!("{rel_str}{REL_SIBLING}");
                    match pmap.get_mut(&chandle) {
                        Some(entry) => {
                            entry.0.push(path);
                            entry.1.push(rel_fam_new.clone());
                        }
                        None => pmap.insert(chandle, (vec![path], vec![rel_fam_new.clone()])),
                    }
                }
            }
            fam += 1;
        }
        Ok(parentstodo)
    }

    /// `collapse_relations`: the paths to the two parents of one family become one path to the family.
    pub fn collapse_relations(&self, relations: &[Relation]) -> Vec<Collapsed> {
        let as_collapsed = |r: &Relation| Collapsed {
            rank: r.rank,
            handles: r.handle.iter().cloned().collect(),
            rel_a: r.rel_a.clone(),
            fam_a: r.fam_a.clone(),
            rel_b: r.rel_b.clone(),
            fam_b: r.fam_b.clone(),
        };
        if relations.first().is_none_or(|r| r.rank == -1) {
            return relations.iter().map(as_collapsed).collect();
        }
        type FamilyPath = (Option<String>, Option<String>, Vec<Fam>, Vec<Fam>);
        let mut commonnew: Vec<Collapsed> = Vec::new();
        let mut existing_path: Vec<FamilyPath> = Vec::new();
        let drop_last = |s: &str| -> String {
            let mut chars: Vec<char> = s.chars().collect();
            chars.pop();
            chars.into_iter().collect()
        };
        for relation in relations {
            let relstrfirst = (!relation.rel_a.is_empty()).then(|| drop_last(&relation.rel_a));
            let mut commonhandle: Vec<Handle> = relation.handle.iter().cloned().collect();
            let mut relstrsec = (!relation.rel_b.is_empty()).then(|| drop_last(&relation.rel_b));
            let relfamfirst = relation.fam_a.clone();
            let mut relfamsec = relation.fam_b.clone();
            let mut rela2 = relation.rel_a.clone();
            let mut rela4 = relation.rel_b.clone();
            if relation.rel_a.ends_with(REL_SIBLING) {
                rela2 = format!("{}{REL_FAM_BIRTH}", drop_last(&relation.rel_a));
                rela4 = format!("{}{REL_FAM_BIRTH}", relation.rel_b);
                if let Some(last) = relfamfirst.last() {
                    relfamsec.push(last.clone());
                }
                relstrsec = Some(drop_last(&relation.rel_b));
                commonhandle = Vec::new();
            }

            let mut familypaths: Vec<FamilyPath> = Vec::new();
            let with_last = |path: &[Fam], val: &Fam| {
                let mut p = path[..path.len() - 1].to_vec();
                p.push(val.clone());
                p
            };
            match (relfamfirst.last(), relfamsec.last()) {
                (Some(Fam::L(firsts)), Some(Fam::L(secs))) => {
                    for val1 in firsts {
                        for val2 in secs {
                            familypaths.push((
                                relstrfirst.clone(),
                                relstrsec.clone(),
                                with_last(&relfamfirst, val1),
                                with_last(&relfamsec, val2),
                            ));
                        }
                    }
                }
                (Some(Fam::L(firsts)), _) => {
                    for val1 in firsts {
                        familypaths.push((
                            relstrfirst.clone(),
                            relstrsec.clone(),
                            with_last(&relfamfirst, val1),
                            relfamsec.clone(),
                        ));
                    }
                }
                (_, Some(Fam::L(secs))) => {
                    for val2 in secs {
                        familypaths.push((
                            relstrfirst.clone(),
                            relstrsec.clone(),
                            relfamfirst.clone(),
                            with_last(&relfamsec, val2),
                        ));
                    }
                }
                _ => familypaths.push((
                    relstrfirst.clone(),
                    relstrsec.clone(),
                    relfamfirst.clone(),
                    relfamsec.clone(),
                )),
            }
            for familypath in familypaths {
                let posfam = existing_path.iter().position(|p| *p == familypath);
                match posfam {
                    Some(posfam) if relstrfirst.is_some() && relstrsec.is_some() => {
                        let tmp = commonnew[posfam].clone();
                        let last = |s: &str| s.chars().last().unwrap_or_default();
                        let newcomstra = famrel_from_persrel(last(&rela2), last(&tmp.rel_a));
                        let newcomstrb = famrel_from_persrel(last(&rela4), last(&tmp.rel_b));
                        let mut handles = tmp.handles.clone();
                        handles.extend(commonhandle.iter().cloned());
                        commonnew[posfam] = Collapsed {
                            rank: tmp.rank,
                            handles,
                            rel_a: format!("{}{newcomstra}", drop_last(&rela2)),
                            fam_a: tmp.fam_a.clone(),
                            rel_b: format!("{}{newcomstrb}", drop_last(&rela4)),
                            fam_b: tmp.fam_b.clone(),
                        };
                    }
                    _ => {
                        existing_path.push(familypath.clone());
                        commonnew.push(Collapsed {
                            rank: relation.rank,
                            handles: commonhandle.clone(),
                            rel_a: rela2.clone(),
                            fam_a: familypath.2,
                            rel_b: rela4.clone(),
                            fam_b: familypath.3,
                        });
                    }
                }
            }
        }
        // Collapse the families again where all else is equal.
        let mut collapsed: Vec<Collapsed> = commonnew.iter().take(1).cloned().collect();
        for rel in commonnew.iter().skip(1) {
            let mut found = false;
            for newrel in collapsed.iter_mut() {
                if newrel.rank == rel.rank
                    && newrel.handles == rel.handles
                    && newrel.rel_a == rel.rel_a
                    && newrel.rel_b == rel.rel_b
                {
                    newrel.fam_a = merge_paths(&newrel.fam_a, &rel.fam_a);
                    newrel.fam_b = merge_paths(&newrel.fam_b, &rel.fam_b);
                    found = true;
                    break;
                }
            }
            if !found {
                collapsed.push(rel.clone());
            }
        }
        collapsed
    }

    /// `only_birth`: whether a path has only birth relations.
    pub fn only_birth(&self, path: &str) -> bool {
        only_birth(path)
    }

    /// The relationship of one pair, given the paths to the common ancestor.
    #[allow(clippy::too_many_arguments)]
    fn relationship_string(
        &self,
        db: &dyn ReadDb,
        orig_person: &Person,
        other_person: &Person,
        rel_a: &str,
        rel_b: &str,
        dist_orig: i64,
        dist_other: i64,
    ) -> Result<String, RelationshipError> {
        let birth = only_birth(rel_a) && only_birth(rel_b);
        Ok(if dist_orig == 1 && dist_other == 1 {
            self.language.get_sibling_relationship_string(
                self.get_sibling_type(db, orig_person, other_person)?,
                orig_person.gender,
                other_person.gender,
                false,
                false,
            )?
        } else {
            self.language.get_single_relationship_string(
                dist_orig,
                dist_other,
                orig_person.gender,
                other_person.gender,
                rel_a,
                rel_b,
                birth,
                false,
                false,
            )?
        })
    }

    /// `get_one_relationship`: the most relevant relationship of `other_person` to `orig_person`, with the distances of both to the common ancestor (`extra_info`). `olocale` gives the language of the partner strings.
    pub fn get_one_relationship(
        &mut self,
        db: &dyn ReadDb,
        orig_person: Option<&Person>,
        other_person: &Person,
        olocale: Option<&GrampsLocale>,
    ) -> Result<(String, i64, i64), RelationshipError> {
        self.locale = Some(
            olocale
                .unwrap_or_else(|| gramps_locale())
                .translation
                .clone(),
        );
        let Some(orig_person) = orig_person else {
            return Ok((tr("undefined"), -1, -1));
        };
        if orig_person.handle == other_person.handle {
            return Ok((String::new(), -1, -1));
        }
        if let Some(is_spouse) = self.is_spouse(db, orig_person, other_person)?
            && !is_spouse.is_empty()
        {
            return Ok((is_spouse, -1, -1));
        }
        let (data, _msg) =
            self.get_relationship_distance_new(db, orig_person, other_person, true, true, false);
        if data[0].rank == -1 {
            return Ok((String::new(), -1, -1));
        }
        let data = self.collapse_relations(&data);

        // The most relevant is a birth family relation of lowest rank; Gramps' list starts with the first relation twice.
        let rankbest = data[0].rank;
        let mut databest = vec![&data[0]];
        databest.extend(data.iter().filter(|r| r.rank == rankbest));
        let mut rel = databest[0];
        if databest.len() == 1 {
            let (dist_orig, dist_other) = (
                rel.rel_a.chars().count() as i64,
                rel.rel_b.chars().count() as i64,
            );
            let rel_str = self.relationship_string(
                db,
                orig_person,
                other_person,
                &rel.rel_a,
                &rel.rel_b,
                dist_orig,
                dist_other,
            )?;
            return Ok((rel_str, dist_orig, dist_other));
        }
        let order = [
            REL_FAM_BIRTH,
            REL_FAM_BIRTH_MOTH_ONLY,
            REL_FAM_BIRTH_FATH_ONLY,
            REL_MOTHER,
            REL_FATHER,
            REL_SIBLING,
            REL_FAM_NONBIRTH,
            REL_MOTHER_NOTBIRTH,
            REL_FATHER_NOTBIRTH,
        ];
        let index = |s: &str| {
            let c = s.chars().last().unwrap_or_default();
            order.iter().position(|o| *o == c).unwrap_or(order.len())
        };
        let orderbest = 3; // order.index(REL_MOTHER)
        for relother in &databest {
            let relbirth = only_birth(&rel.rel_a) && only_birth(&rel.rel_b);
            if relother.rel_a.is_empty() || relother.rel_b.is_empty() {
                rel = relother;
                break;
            }
            if !relbirth && only_birth(&relother.rel_a) && only_birth(&relother.rel_b) {
                rel = relother;
                continue;
            }
            if index(&relother.rel_a) < index(&rel.rel_a) && index(&relother.rel_a) < orderbest {
                rel = relother;
                continue;
            }
            if index(&relother.rel_b) < index(&rel.rel_b) && index(&relother.rel_b) < orderbest {
                rel = relother;
                continue;
            }
            if index(&rel.rel_a) < orderbest || index(&rel.rel_b) < orderbest {
                continue;
            }
            if index(&relother.rel_a) < index(&rel.rel_a) {
                rel = relother;
                continue;
            }
            if index(&relother.rel_a) == index(&rel.rel_a)
                && index(&relother.rel_b) < index(&rel.rel_b)
            {
                rel = relother;
                continue;
            }
        }
        let dist_orig = rel.rel_a.chars().count() as i64;
        let dist_other = rel.rel_b.chars().count() as i64;
        let rel_str = self.relationship_string(
            db,
            orig_person,
            other_person,
            &rel.rel_a,
            &rel.rel_b,
            dist_orig,
            dist_other,
        )?;
        Ok((rel_str, dist_orig, dist_other))
    }

    /// `get_all_relationships`: every relationship of `other_person` to `orig_person`, each with the common ancestors that give it.
    pub fn get_all_relationships(
        &mut self,
        db: &dyn ReadDb,
        orig_person: Option<&Person>,
        other_person: &Person,
    ) -> Result<(Vec<String>, Vec<Vec<Handle>>), RelationshipError> {
        let Some(orig_person) = orig_person else {
            return Ok((Vec::new(), Vec::new()));
        };
        if orig_person.handle == other_person.handle {
            return Ok((Vec::new(), Vec::new()));
        }
        let mut relstrings: Vec<String> = Vec::new();
        let mut commons: HashMap<String, Vec<Handle>> = HashMap::new();
        if let Some(is_spouse) = self.is_spouse(db, orig_person, other_person)?
            && !is_spouse.is_empty()
        {
            relstrings.push(is_spouse.clone());
            commons.insert(is_spouse, Vec::new());
        }
        let (data, _msg) =
            self.get_relationship_distance_new(db, orig_person, other_person, true, true, false);
        if data[0].rank != -1 {
            for rel in self.collapse_relations(&data) {
                let mut rel2 = rel.rel_a.clone();
                let mut rel4 = rel.rel_b.clone();
                let mut rel1 = rel.handles.clone();
                let dist_orig = rel.rel_a.chars().count() as i64;
                let mut dist_other = rel.rel_b.chars().count() as i64;
                if rel.rel_a.ends_with(REL_SIBLING) {
                    rel2.pop();
                    rel2.push(REL_FAM_BIRTH);
                    dist_other += 1;
                    rel4.push(REL_FAM_BIRTH);
                    rel1 = Vec::new();
                }
                let rel_str = self.relationship_string(
                    db,
                    orig_person,
                    other_person,
                    &rel2,
                    &rel4,
                    dist_orig,
                    dist_other,
                )?;
                if !relstrings.contains(&rel_str) {
                    relstrings.push(rel_str.clone());
                    commons.insert(rel_str, rel1);
                } else if let Some(list) = commons.get_mut(&rel_str) {
                    list.extend(rel1);
                }
            }
        }
        let common_list = relstrings
            .iter()
            .map(|r| commons.get(r).cloned().unwrap_or_default())
            .collect();
        Ok((relstrings, common_list))
    }
}

/// `only_birth`.
pub fn only_birth(path: &str) -> bool {
    !path
        .chars()
        .any(|c| [REL_FAM_NONBIRTH, REL_FATHER_NOTBIRTH, REL_MOTHER_NOTBIRTH].contains(&c))
}

/// `_famrel_from_persrel`: the family relation of two person relations, as `f` and `m` give `a`.
pub fn famrel_from_persrel(persrela: char, persrelb: char) -> char {
    if persrela == persrelb {
        return persrela;
    }
    let pair =
        |a: char, b: char| (persrela == a && persrelb == b) || (persrelb == a && persrela == b);
    if pair(REL_MOTHER, REL_FATHER) {
        return REL_FAM_BIRTH;
    }
    if pair(REL_MOTHER, REL_FATHER_NOTBIRTH) {
        return REL_FAM_BIRTH_MOTH_ONLY;
    }
    if pair(REL_FATHER, REL_MOTHER_NOTBIRTH) {
        return REL_FAM_BIRTH_FATH_ONLY;
    }
    let fam = [
        REL_FAM_BIRTH,
        REL_FAM_BIRTH_FATH_ONLY,
        REL_FAM_BIRTH_MOTH_ONLY,
        REL_FAM_NONBIRTH,
    ];
    if fam.contains(&persrela) {
        return persrela;
    }
    if fam.contains(&persrelb) {
        return persrelb;
    }
    REL_FAM_NONBIRTH
}

/// The merge of two family paths of `collapse_relations`: equal elements stay, a list gets Python's `None` (Gramps appends the result of `list.append`), two values become a list.
fn merge_paths(first: &[Fam], second: &[Fam]) -> Vec<Fam> {
    first
        .iter()
        .zip(second)
        .map(|(a, b)| {
            if a == b {
                a.clone()
            } else if matches!(a, Fam::L(_)) {
                Fam::None
            } else {
                Fam::L(vec![a.clone(), b.clone()])
            }
        })
        .collect()
}

fn non_empty(handle: &Option<Handle>) -> Option<Handle> {
    handle.clone().filter(|h| !h.is_empty())
}

/// `__RELCALC_CLASS`: the language chosen at the first call, kept until `reinit`.
static RELCALC_CLASS: Mutex<Option<Option<&'static str>>> = Mutex::new(None);

/// `get_relationship_calculator`: the calculator of the language of `clocale`, the process locale by default. As in Gramps, the language is chosen at the first call and kept until `reinit`.
pub fn get_relationship_calculator(
    reinit: bool,
    clocale: Option<&GrampsLocale>,
) -> RelationshipCalculator {
    let mut class = RELCALC_CLASS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let make = |id: Option<&str>| -> RelationshipCalculator {
        let language = id
            .and_then(|id| relcalc_plugins().into_iter().find(|p| p.id == id))
            .map_or_else(|| Box::new(English) as Box<dyn Language>, |p| (p.make)());
        RelationshipCalculator::new(language)
    };
    if class.is_none() || reinit {
        let clocale = clocale.unwrap_or_else(|| gramps_locale());
        let lang = clocale.language.first().cloned().unwrap_or_default();
        *class = Some(None);
        if lang.starts_with("en") || lang == "C" {
            return make(None);
        }
        if let Some(plugin) = relcalc_plugins()
            .into_iter()
            .find(|p| p.lang_list.contains(&lang.as_str()))
        {
            *class = Some(Some(plugin.id));
        }
    }
    make(class.flatten())
}
