//! Port of gramps/plugins/importer/importgeneweb.py.
//!
//! Gramps' `parse_geneweb_file` never reaches its `end` branch nor its unknown-token warning: the condition `fields[0] == "pages-ext" or "wizard-note"` before them is always true. So `read_fevent_line`, `read_pevent_line`, `new_gwplus_fevent` and `new_gwplus_pevent`, which nothing calls, are not ported. The `LOG` messages are not either: they are debugging output, not data.
//!
//! Where Gramps raises a Python exception it does not catch (a line that is not UTF-8, a missing field), the import stops and its batch transaction is rolled back: Saga returns [`GwError::Exception`] and rolls the transaction back.

use std::sync::LazyLock;

use indexmap::IndexMap;
use regex::Regex;
use saga_date::date::{Calendar, Date, DateVal, Modifier, Quality, SetArgs};
use saga_db::{DbError, DbGeneric, DbTxn};
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::childref::ChildRef;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::person::Person;
use saga_model::personref::PersonRef;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::privacybase::PrivacyBase;
use saga_model::refbase::RefBase;
use saga_model::sagatype::{SagaType, is_python_space};
use saga_model::src::Source;
use saga_model::surnamebase::SurnameBase;

use crate::htmlentities::NAME2CODEPOINT;
use crate::libformatting::ImportInfo;
use crate::tr;

/// Why the import stopped.
#[derive(Debug)]
pub enum GwError {
    Db(DbError),
    /// A Python exception Gramps does not catch, by its name.
    Exception(String),
}

impl From<DbError> for GwError {
    fn from(err: DbError) -> Self {
        GwError::Db(err)
    }
}

type GwResult<T = ()> = Result<T, GwError>;

fn exception<T>(name: &str) -> GwResult<T> {
    Err(GwError::Exception(name.to_owned()))
}

/// `_date_parse`.
static DATE_PARSE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([kmes~?<>]+)?([0-9/]+)([J|H|F])?(\.\.)?([0-9/]+)?([J|H|F])?").expect("regex")
});
/// `_text_parse`.
static TEXT_PARSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^0\((.*)\)").expect("regex"));
static MARIAGE_DATA_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[+#-0-9].*$").expect("regex"));
static NO_SURNAME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[({\[~><?0-9#].*$").expect("regex"));
static PERSON_DATA_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[kmes0-9<>~#\[({!].*$").expect("regex"));
static DATE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[kmes0-9~<>?]+.*$").expect("regex"));
static LINE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^- ([^:]+): (.*)$").expect("regex"));
static CHARREF_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(&#)(x?)([0-9a-zA-Z]+)(;)").expect("regex"));
static ENTREF_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(&)([a-zA-Z]+)(;)").expect("regex"));

/// Python's `.` in a regular expression matches anything but a newline; the lines here have none.
/// `_mod_map`.
fn mod_map(key: Option<&str>) -> Modifier {
    match key {
        Some(">") => Modifier::After,
        Some("<") => Modifier::Before,
        Some("~") => Modifier::About,
        _ => Modifier::None,
    }
}

/// `_cal_map`.
fn cal_map(key: Option<&str>) -> Calendar {
    match key {
        Some("J") => Calendar::Julian,
        Some("H") => Calendar::Hebrew,
        Some("F") => Calendar::French,
        _ => Calendar::Gregorian,
    }
}

/// Python's `str.strip()`.
fn py_strip(text: &str) -> &str {
    text.trim_matches(is_python_space)
}

/// Python's `int(text)` for the digits of a date.
fn py_int(text: &str) -> GwResult<i64> {
    crate::pyconv::py_int(text).ok_or_else(|| GwError::Exception("ValueError".to_owned()))
}

/// `text[1:-1]`.
fn inner(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 2 {
        return String::new();
    }
    chars[1..chars.len() - 1].iter().collect()
}

/// `GeneWebParser.decode`: underscores to spaces, then character and entity references.
pub fn decode(s: &str) -> GwResult<String> {
    let mut s = s.replace('_', " ");
    let original = s.clone();
    for caps in CHARREF_RE.captures_iter(&original) {
        let digits = &caps[3];
        let code = if caps[2].is_empty() {
            py_int(digits)?
        } else {
            i64::from_str_radix(digits, 16).map_err(|_| GwError::Exception("ValueError".into()))?
        };
        let nchar = u32::try_from(code)
            .ok()
            .and_then(char::from_u32)
            .ok_or_else(|| GwError::Exception("ValueError".into()))?;
        s = s.replace(&caps[0], &nchar.to_string());
    }
    let original = s.clone();
    // Gramps keeps the character of the previous known entity for an unknown one, and fails when there is none.
    let mut nchar: Option<char> = None;
    for caps in ENTREF_RE.captures_iter(&original) {
        if let Some((_, code)) = NAME2CODEPOINT.iter().find(|(name, _)| *name == &caps[2]) {
            nchar = char::from_u32(*code);
        }
        let Some(c) = nchar else {
            return exception("UnboundLocalError");
        };
        s = s.replace(&caps[0], &c.to_string());
    }
    Ok(s)
}

/// `GeneWebParser.sub_date`.
fn sub_date(data: &str) -> GwResult<(i64, i64, i64)> {
    let vals: Vec<&str> = data.split('/').collect();
    match vals.len() {
        1 => Ok((0, 0, py_int(vals[0])?)),
        2 => Ok((0, py_int(vals[0])?, py_int(vals[1])?)),
        _ => Ok((py_int(vals[0])?, py_int(vals[1])?, py_int(vals[2])?)),
    }
}

/// `GeneWebParser.parse_date`.
pub fn parse_date(field: &str) -> GwResult<Option<Date>> {
    if field == "0" {
        return Ok(None);
    }
    let mut date = Date::new();
    if let Some(caps) = TEXT_PARSE.captures(field) {
        date.set_as_text(caps[1].to_owned());
        date.set_modifier(Modifier::TextOnly);
        return Ok(Some(date));
    }
    let Some(caps) = DATE_PARSE.captures(field) else {
        return Ok(None);
    };
    let g = |i: usize| caps.get(i).map(|m| m.as_str());
    let mut mod_ = mod_map(g(1));
    let (cal1, sub1, sub2);
    if g(4) == Some("..") {
        if g(5) == Some("0") {
            mod_ = Modifier::From;
            cal1 = cal_map(g(3));
            sub1 = sub_date(g(2).unwrap_or(""))?;
            sub2 = (0, 0, 0);
        } else if g(2) == Some("0") {
            mod_ = Modifier::To;
            cal1 = cal_map(g(6));
            // Gramps reads `groups[4]` even when it did not match, and fails on `None.split`.
            let Some(text) = g(5) else {
                return exception("AttributeError");
            };
            sub1 = sub_date(text)?;
            sub2 = (0, 0, 0);
        } else {
            mod_ = Modifier::Span;
            cal1 = cal_map(g(3));
            sub1 = sub_date(g(2).unwrap_or(""))?;
            let Some(text) = g(5) else {
                return exception("AttributeError");
            };
            sub2 = sub_date(text)?;
        }
    } else {
        cal1 = cal_map(g(3));
        sub1 = sub_date(g(2).unwrap_or(""))?;
        sub2 = (0, 0, 0);
    }
    let value = DateVal::compound(sub1.0, sub1.1, sub1.2, false, sub2.0, sub2.1, sub2.2, false);
    let args = SetArgs {
        quality: Some(Quality::None),
        modifier: Some(mod_),
        calendar: Some(cal1),
        value: Some(value),
        ..SetArgs::default()
    };
    if date.set(args).is_err() {
        let args = SetArgs {
            modifier: Some(Modifier::TextOnly),
            text: Some(field.to_owned()),
            ..SetArgs::default()
        };
        // Gramps does not catch a second failure; a text-only date does not fail.
        let _ = date.set(args);
    }
    Ok(Some(date))
}

/// `GeneWebParser`.
pub struct GeneWebParser<'db> {
    pub db: &'db mut DbGeneric,
    trans: DbTxn,
    lines: Vec<Vec<u8>>,
    pos: usize,
    lineno: usize,
    pub encoding: String,
    pub gwplus: bool,
    fkeys: Vec<String>,
    ikeys: IndexMap<String, String>,
    pkeys: IndexMap<String, String>,
    skeys: IndexMap<String, String>,
    current_mode: Option<&'static str>,
    current_family: Option<Family>,
    current_husband_handle: Option<String>,
    current_child_birthplace_handle: Option<String>,
    current_child_source_handle: Option<String>,
    current_relationship_person_handle: Option<String>,
}

/// Python's `file.readline()` on a binary file: the lines with their `\n`.
fn split_lines(data: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, b) in data.iter().enumerate() {
        if *b == b'\n' {
            out.push(data[start..=i].to_vec());
            start = i + 1;
        }
    }
    if start < data.len() {
        out.push(data[start..].to_vec());
    }
    out
}

impl<'db> GeneWebParser<'db> {
    pub fn new(db: &'db mut DbGeneric, data: &[u8]) -> Self {
        GeneWebParser {
            db,
            trans: DbTxn::new(&tr("GeneWeb import"), true),
            lines: split_lines(data),
            pos: 0,
            lineno: 0,
            encoding: "iso-8859-1".to_owned(),
            gwplus: false,
            fkeys: Vec::new(),
            ikeys: IndexMap::new(),
            pkeys: IndexMap::new(),
            skeys: IndexMap::new(),
            current_mode: None,
            current_family: None,
            current_husband_handle: None,
            current_child_birthplace_handle: None,
            current_child_source_handle: None,
            current_relationship_person_handle: None,
        }
    }

    /// `get_next_line`: the next line, stripped; `None` at the end of the file.
    fn get_next_line(&mut self) -> GwResult<Option<String>> {
        self.lineno += 1;
        let Some(raw) = self.lines.get(self.pos) else {
            return Ok(None);
        };
        self.pos += 1;
        let Ok(line) = std::str::from_utf8(raw) else {
            return exception("UnicodeDecodeError");
        };
        Ok(Some(py_strip(line).to_owned()))
    }

    /// `parse_geneweb_file`.
    pub fn parse_geneweb_file(&mut self) -> GwResult {
        while let Some(line) = self.get_next_line()? {
            if line.is_empty() {
                continue;
            }
            let fields: Vec<String> = line.split(' ').map(str::to_owned).collect();
            match fields[0].as_str() {
                "gwplus" => {
                    self.gwplus = true;
                    self.encoding = "utf-8".to_owned();
                }
                "encoding:" => match fields.get(1) {
                    Some(enc) => self.encoding = enc.clone(),
                    None => return exception("IndexError"),
                },
                "fam" => {
                    self.current_mode = Some("fam");
                    self.read_family_line(&fields)?;
                }
                "rel" => {
                    self.current_mode = Some("rel");
                    self.read_relationship_person(&fields)?;
                }
                "src" => self.read_source_line(&fields)?,
                "wit" | "wit:" => self.read_witness_line(&fields)?,
                "cbp" => self.read_children_birthplace_line(&fields)?,
                "csrc" => self.read_children_source_line(&fields)?,
                "beg" if self.current_mode == Some("fam") => self.read_children_lines()?,
                "beg" if self.current_mode == Some("rel") => self.read_relation_lines()?,
                "comm" => self.read_family_comment(&line)?,
                "notes" => self.read_person_notes_lines(&fields)?,
                "notes-db" => {
                    self.read_notes_lines(&fields[0])?;
                }
                // Gramps' `elif fields[0] == "pages-ext" or "wizard-note"` is always true.
                _ => {}
            }
        }
        Ok(())
    }

    fn field(fields: &[String], idx: usize) -> GwResult<&str> {
        match fields.get(idx) {
            Some(f) => Ok(f.as_str()),
            None => exception("IndexError"),
        }
    }

    /// `read_family_line`.
    fn read_family_line(&mut self, fields: &[String]) -> GwResult {
        self.current_husband_handle = None;
        self.current_child_birthplace_handle = None;
        self.current_child_source_handle = None;
        let mut family = Family::default();
        self.db.add_family(&mut family, &mut self.trans, true)?;
        self.fkeys.push(family.handle.clone().unwrap_or_default());
        self.current_family = Some(family);
        let (idx, husband) = self.parse_person(fields, 1, Some(Person::MALE), None)?;
        let mut husband = husband;
        let family_handle = self.family_handle();
        self.current_husband_handle = husband.handle.clone();
        self.current_family_mut()
            .set_father_handle(husband.handle.clone());
        self.commit_current_family()?;
        husband.add_family_handle(family_handle.clone());
        self.db.commit_person(&mut husband, &mut self.trans, None);
        let idx = self.parse_marriage(fields, idx)?;
        let (_, mut wife) = self.parse_person(fields, idx, Some(Person::FEMALE), None)?;
        self.current_family_mut()
            .set_mother_handle(wife.handle.clone());
        self.commit_current_family()?;
        wife.add_family_handle(family_handle);
        self.db.commit_person(&mut wife, &mut self.trans, None);
        Ok(())
    }

    fn family_handle(&self) -> String {
        self.current_family
            .as_ref()
            .and_then(|f| f.handle.clone())
            .unwrap_or_default()
    }

    fn current_family_mut(&mut self) -> &mut Family {
        self.current_family.as_mut().expect("current family")
    }

    fn commit_current_family(&mut self) -> GwResult {
        if let Some(family) = self.current_family.as_mut() {
            self.db.commit_family(family, &mut self.trans, None);
        }
        Ok(())
    }

    /// `read_relationship_person`.
    fn read_relationship_person(&mut self, fields: &[String]) -> GwResult {
        let (_, person) = self.parse_person(fields, 1, Some(Person::UNKNOWN), None)?;
        self.current_relationship_person_handle = person.handle;
        Ok(())
    }

    /// `read_relation_lines`.
    fn read_relation_lines(&mut self) -> GwResult {
        let Some(handle) = self.current_relationship_person_handle.clone() else {
            return Ok(());
        };
        let mut rel_person: Person = self.db.get_from_handle(&handle)?;
        while let Some(line) = self.get_next_line()? {
            if line == "end" {
                break;
            }
            if line.is_empty() {
                continue;
            }
            let Some(caps) = LINE_RE.captures(&line) else {
                break;
            };
            let fields: Vec<String> = caps[2].split(' ').map(str::to_owned).collect();
            let (_, asso_p) = self.parse_person(&fields, 0, Some(Person::UNKNOWN), None)?;
            let mut pref = PersonRef::default();
            pref.set_relation(caps[1].to_owned());
            pref.set_reference_handle(asso_p.handle.clone());
            rel_person.add_person_ref(pref);
            self.db
                .commit_person(&mut rel_person, &mut self.trans, None);
        }
        self.current_mode = None;
        Ok(())
    }

    /// `read_source_line`.
    fn read_source_line(&mut self, fields: &[String]) -> GwResult {
        if self.current_family.is_none() {
            return Ok(());
        }
        let name = decode(Self::field(fields, 1)?)?;
        let source = self.get_or_create_source(&name)?;
        let handle = source.handle.clone().unwrap_or_default();
        self.current_family_mut().add_citation(handle);
        self.commit_current_family()
    }

    /// `read_witness_line`.
    fn read_witness_line(&mut self, fields: &[String]) -> GwResult {
        let (_, mut wit_p) = match Self::field(fields, 1)? {
            "m:" => self.parse_person(fields, 2, Some(Person::MALE), None)?,
            "f:" => self.parse_person(fields, 2, Some(Person::FEMALE), None)?,
            _ => self.parse_person(fields, 1, None, None)?,
        };
        let Some(family) = self.current_family.as_ref() else {
            return exception("AttributeError");
        };
        let mut mev: Option<String> = None;
        for evr in &family.event_ref_list {
            let ev: Event = self
                .db
                .get_from_handle(evr.r#ref.as_deref().unwrap_or_default())?;
            if ev.r#type.value() == EventType::MARRIAGE {
                mev = ev.handle.clone();
            }
        }
        let mev = match mev {
            Some(handle) => handle,
            None => {
                let ev = self.create_event(
                    EventType::from_value(EventType::MARRIAGE),
                    None,
                    None,
                    None,
                    None,
                )?;
                let handle = ev.handle.clone().unwrap_or_default();
                let mut mar_ref = EventRef::default();
                mar_ref.set_reference_handle(Some(handle.clone()));
                self.current_family_mut().add_event_ref(mar_ref);
                handle
            }
        };
        let mut wit_ref = EventRef::default();
        wit_ref.set_role(EventRoleType::from_value(EventRoleType::WITNESS));
        wit_ref.set_reference_handle(Some(mev));
        wit_p.add_event_ref(wit_ref);
        self.db.commit_person(&mut wit_p, &mut self.trans, None);
        Ok(())
    }

    /// `read_children_lines`.
    fn read_children_lines(&mut self) -> GwResult {
        let Some(husb_handle) = self.current_husband_handle.clone() else {
            return Ok(());
        };
        let husb: Person = self.db.get_from_handle(&husb_handle)?;
        let father_surname = husb.primary_name.get_surname();
        if self.current_family.is_none() {
            return Ok(());
        }
        while let Some(line) = self.get_next_line()? {
            if line.is_empty() {
                continue;
            }
            let fields: Vec<String> = line.split(' ').map(str::to_owned).collect();
            if fields[0] != "-" {
                break;
            }
            let (_, mut child) = match Self::field(&fields, 1)? {
                "h" => self.parse_person(&fields, 2, Some(Person::MALE), Some(&father_surname))?,
                "f" => {
                    self.parse_person(&fields, 2, Some(Person::FEMALE), Some(&father_surname))?
                }
                _ => self.parse_person(&fields, 1, Some(Person::UNKNOWN), Some(&father_surname))?,
            };
            let mut childref = ChildRef::default();
            childref.set_reference_handle(child.handle.clone());
            self.current_family_mut().add_child_ref(childref);
            self.commit_current_family()?;
            child.add_parent_family_handle(self.family_handle());
            if let Some(place_handle) = self.current_child_birthplace_handle.clone() {
                let mut birth: Option<Event> = None;
                if let Some(birth_ref) = child.get_birth_ref() {
                    birth = self
                        .db
                        .get_from_handle(birth_ref.r#ref.as_deref().unwrap_or_default())
                        .ok();
                }
                let mut birth = match birth {
                    Some(birth) => birth,
                    None => {
                        let birth = self.create_event(
                            EventType::from_value(EventType::BIRTH),
                            None,
                            None,
                            None,
                            None,
                        )?;
                        let mut birth_ref = EventRef::default();
                        birth_ref.set_reference_handle(birth.handle.clone());
                        child.set_birth_ref(Some(birth_ref));
                        birth
                    }
                };
                birth.place = place_handle;
                self.db.commit_event(&mut birth, &mut self.trans, None);
            }
            if let Some(source) = self.current_child_source_handle.clone() {
                child.add_citation(source);
            }
            self.db.commit_person(&mut child, &mut self.trans, None);
        }
        self.current_mode = None;
        Ok(())
    }

    /// `read_children_birthplace_line`.
    fn read_children_birthplace_line(&mut self, fields: &[String]) -> GwResult {
        let name = decode(Self::field(fields, 1)?)?;
        let cbp = self.get_or_create_place(&name)?;
        self.current_child_birthplace_handle = cbp.handle;
        Ok(())
    }

    /// `read_children_source_line`.
    fn read_children_source_line(&mut self, fields: &[String]) -> GwResult {
        let name = decode(Self::field(fields, 1)?)?;
        let csrc = self.get_or_create_source(&name)?;
        self.current_child_source_handle = csrc.handle;
        Ok(())
    }

    /// `read_family_comment`.
    fn read_family_comment(&mut self, line: &str) -> GwResult {
        if self.current_family.is_none() {
            return Ok(());
        }
        let mut n = Note::default();
        n.set(line);
        self.db.add_note(&mut n, &mut self.trans, true)?;
        self.current_family_mut()
            .add_note(n.handle.clone().unwrap_or_default());
        self.commit_current_family()
    }

    /// `_read_notes_lines`.
    fn read_notes_lines(&mut self, note_tag: &str) -> GwResult<Option<String>> {
        let mut note_txt = String::new();
        while let Some(line) = self.get_next_line()? {
            let fields: Vec<&str> = line.split(' ').collect();
            if fields[0] == "end" {
                let Some(tag) = fields.get(1) else {
                    return exception("IndexError");
                };
                if *tag == note_tag {
                    break;
                }
            }
            if fields[0] == "beg" {
                continue;
            } else if !note_txt.is_empty() {
                note_txt = format!("{note_txt}\n{line}");
            } else {
                note_txt += &line;
            }
        }
        if note_txt.is_empty() {
            return Ok(None);
        }
        let mut n = Note::default();
        n.set(&note_txt);
        self.db.add_note(&mut n, &mut self.trans, true)?;
        Ok(n.handle)
    }

    /// `read_person_notes_lines`.
    fn read_person_notes_lines(&mut self, fields: &[String]) -> GwResult {
        let (_, mut person) = self.parse_person(fields, 1, None, None)?;
        if let Some(note_handle) = self.read_notes_lines(&fields[0])? {
            person.add_note(note_handle);
            self.db.commit_person(&mut person, &mut self.trans, None);
        }
        Ok(())
    }

    /// `parse_marriage`.
    fn parse_marriage(&mut self, fields: &[String], mut idx: usize) -> GwResult<usize> {
        let mut mar_date = None;
        let mut mar_place = None;
        let mut mar_source = None;
        let mut sep_date = None;
        let mut div_date = None;
        let mut married = true;
        let mut engaged = false;
        while idx < fields.len() && !fields[idx].starts_with('+') {
            idx += 1;
        }
        while idx < fields.len() && MARIAGE_DATA_RE.is_match(&fields[idx]) {
            let field = fields[idx].clone();
            idx += 1;
            if let Some(rest) = field.strip_prefix('+') {
                mar_date = parse_date(&decode(rest)?)?;
            } else if let Some(rest) = field.strip_prefix('-') {
                div_date = parse_date(&decode(rest)?)?;
            } else if field == "#mp" && idx < fields.len() {
                mar_place = Some(self.get_or_create_place(&decode(&fields[idx])?)?);
                idx += 1;
            } else if field == "#ms" && idx < fields.len() {
                mar_source = Some(self.get_or_create_source(&decode(&fields[idx])?)?);
                idx += 1;
            } else if field == "#sep" && idx < fields.len() {
                sep_date = parse_date(&decode(&fields[idx])?)?;
                idx += 1;
            } else if field == "#nm" {
                married = false;
            } else if field == "#eng" {
                engaged = true;
            }
        }
        if mar_date.is_some() || mar_place.is_some() || mar_source.is_some() {
            let mar = self.create_event(
                EventType::from_value(EventType::MARRIAGE),
                None,
                mar_date,
                mar_place.as_ref(),
                mar_source.as_ref(),
            )?;
            self.add_family_event(&mar)?;
            self.current_family_mut().r#type = FamilyRelType::from_value(FamilyRelType::MARRIED);
        }
        if div_date.is_some() {
            let div = self.create_event(
                EventType::from_value(EventType::DIVORCE),
                None,
                div_date,
                None,
                None,
            )?;
            self.add_family_event(&div)?;
        }
        if sep_date.is_some() || engaged {
            let sep = self.create_event(
                EventType::from_value(EventType::ENGAGEMENT),
                None,
                sep_date,
                None,
                None,
            )?;
            self.add_family_event(&sep)?;
        }
        if !married {
            self.current_family_mut().r#type = FamilyRelType::from_value(FamilyRelType::UNMARRIED);
        }
        self.commit_current_family()?;
        Ok(idx)
    }

    fn add_family_event(&mut self, event: &Event) -> GwResult {
        let mut r = EventRef::default();
        r.set_reference_handle(event.handle.clone());
        r.set_role(EventRoleType::from_value(EventRoleType::FAMILY));
        self.current_family_mut().add_event_ref(r);
        Ok(())
    }

    /// A name of the given type, first name and surname.
    fn make_name(kind: i32, first: &str, surname: &str) -> Name {
        let mut name = Name {
            r#type: NameType::from_value(kind),
            first_name: first.to_owned(),
            ..Name::default()
        };
        name.get_primary_surname().set_surname(surname);
        name
    }

    /// `parse_person`.
    fn parse_person(
        &mut self,
        fields: &[String],
        mut idx: usize,
        gender: Option<i64>,
        father_surname: Option<&str>,
    ) -> GwResult<(usize, Person)> {
        let father_surname = father_surname.filter(|s| !s.is_empty());
        let mut surname = match father_surname {
            None => {
                let surname = match fields.get(idx) {
                    Some(f) => decode(f)?,
                    None => String::new(),
                };
                idx += 1;
                surname
            }
            Some(s) => s.to_owned(),
        };
        let firstname = match fields.get(idx) {
            Some(f) => decode(f)?,
            None => String::new(),
        };
        idx += 1;
        if father_surname.is_some()
            && let Some(f) = fields.get(idx)
            && !NO_SURNAME_RE.is_match(f)
        {
            surname = decode(f)?;
            idx += 1;
        }
        let mut person = self.get_or_create_person(&firstname, &surname)?;
        person.set_primary_name(Self::make_name(NameType::BIRTH, &firstname, &surname));
        if person.gender == Person::UNKNOWN
            && let Some(gender) = gender
        {
            let _ = person.set_gender(gender);
        }
        self.db.commit_person(&mut person, &mut self.trans, None);

        let mut source = None;
        let mut birth_parsed = false;
        let (mut birth_date, mut birth_place, mut birth_source) = (None, None, None);
        let (mut bapt_date, mut bapt_place, mut bapt_source) = (None, None, None);
        let (mut death_date, mut death_place, mut death_source) = (None, None, None);
        let mut death_cause: Option<&str> = None;
        let mut crem_date = None;
        let (mut bur_date, mut bur_place, mut bur_source) = (None, None, None);
        let mut public_name: Option<String> = None;
        let mut firstname_aliases = Vec::new();
        let mut nick_names = Vec::new();
        let mut name_aliases = Vec::new();
        let mut surname_aliases = Vec::new();
        while idx < fields.len() && PERSON_DATA_RE.is_match(&fields[idx]) {
            let field = fields[idx].clone();
            idx += 1;
            let has_next = idx < fields.len();
            if field.starts_with('(') {
                public_name = Some(decode(&inner(&field))?);
            } else if field.starts_with('{') {
                firstname_aliases.push(decode(&inner(&field))?);
            } else if field.starts_with('[') {
                let decoded = decode(&inner(&field))?;
                let titleparts: Vec<&str> = decoded.split(':').collect();
                let tname = titleparts[0];
                let mut ttitle: Option<String> = None;
                let mut tplace = None;
                let mut tstart = None;
                let mut tnth: Option<&str> = None;
                // Gramps stops at the first missing part (`IndexError`).
                if let Some(t) = titleparts.get(1) {
                    ttitle = Some((*t).to_owned());
                    if let Some(p) = titleparts.get(2) {
                        if !p.is_empty() {
                            tplace = Some(self.get_or_create_place(p)?);
                        }
                        if let Some(s) = titleparts.get(3) {
                            tstart = parse_date(s)?;
                            if let Some(e) = titleparts.get(4) {
                                let _tend = parse_date(e)?;
                                tnth = titleparts.get(5).copied();
                            }
                        }
                    }
                }
                if let Some(nth) = tnth.filter(|n| !n.is_empty()) {
                    match ttitle.as_mut() {
                        Some(t) => *t = format!("{t}, {nth}"),
                        None => return exception("TypeError"),
                    }
                }
                let mut title = self.create_event(
                    EventType::from_value(EventType::NOB_TITLE),
                    ttitle.as_deref(),
                    tstart,
                    tplace.as_ref(),
                    None,
                )?;
                if !tname.is_empty() && tname != "*" {
                    let mut n = Note::default();
                    n.set(tname);
                    self.db.add_note(&mut n, &mut self.trans, true)?;
                    // Gramps adds the note to the event object it does not commit again.
                    title.add_note(n.handle.clone().unwrap_or_default());
                }
                let mut title_ref = EventRef::default();
                title_ref.set_reference_handle(title.handle.clone());
                person.add_event_ref(title_ref);
            } else if field == "#nick" && has_next {
                nick_names.push(decode(&fields[idx])?);
                idx += 1;
            } else if field == "#occu" && has_next {
                let desc = decode(&fields[idx])?;
                let occu = self.create_event(
                    EventType::from_value(EventType::OCCUPATION),
                    Some(&desc),
                    None,
                    None,
                    None,
                )?;
                let mut occu_ref = EventRef::default();
                occu_ref.set_reference_handle(occu.handle.clone());
                person.add_event_ref(occu_ref);
                idx += 1;
            } else if field == "#alias" && has_next {
                name_aliases.push(decode(&fields[idx])?);
                idx += 1;
            } else if field == "#salias" && has_next {
                surname_aliases.push(decode(&fields[idx])?);
                idx += 1;
            } else if field == "#image" && has_next {
                idx += 1;
            } else if field == "#src" && has_next {
                source = Some(self.get_or_create_source(&decode(&fields[idx])?)?);
                idx += 1;
            } else if field == "#bs" && has_next {
                birth_source = Some(self.get_or_create_source(&decode(&fields[idx])?)?);
                idx += 1;
            } else if let Some(rest) = field.strip_prefix('!') {
                bapt_date = parse_date(&decode(rest)?)?;
            } else if field == "#bp" && has_next {
                birth_place = Some(self.get_or_create_place(&decode(&fields[idx])?)?);
                idx += 1;
            } else if field == "#pp" && has_next {
                bapt_place = Some(self.get_or_create_place(&decode(&fields[idx])?)?);
                idx += 1;
            } else if field == "#ps" && has_next {
                bapt_source = Some(self.get_or_create_source(&decode(&fields[idx])?)?);
                idx += 1;
            } else if field == "#dp" && has_next {
                death_place = Some(self.get_or_create_place(&decode(&fields[idx])?)?);
                idx += 1;
            } else if field == "#ds" && has_next {
                death_source = Some(self.get_or_create_source(&decode(&fields[idx])?)?);
                idx += 1;
            } else if field == "#buri" && has_next {
                match fields[idx].chars().next() {
                    None => return exception("IndexError"),
                    Some('#') => {}
                    Some(_) => {
                        bur_date = parse_date(&decode(&fields[idx])?)?;
                        idx += 1;
                    }
                }
            } else if field == "#crem" && has_next {
                crem_date = parse_date(&decode(&fields[idx])?)?;
                idx += 1;
            } else if field == "#rp" && has_next {
                bur_place = Some(self.get_or_create_place(&decode(&fields[idx])?)?);
                idx += 1;
            } else if field == "#rs" && has_next {
                bur_source = Some(self.get_or_create_source(&decode(&fields[idx])?)?);
                idx += 1;
            } else if field == "#apubl" {
            } else if field == "#apriv" || field == "#h" {
                person.set_privacy(true);
            } else if DATE_RE.is_match(&field) {
                if !birth_parsed {
                    birth_date = parse_date(&decode(&field)?)?;
                    birth_parsed = true;
                } else {
                    death_date = parse_date(&decode(&field)?)?;
                    if field == "mj" {
                        death_cause = Some("Died joung");
                    } else if field.starts_with('k') {
                        death_cause = Some("Killed");
                    } else if field.starts_with('m') {
                        death_cause = Some("Murdered");
                    } else if field.starts_with('e') {
                        death_cause = Some("Executed");
                    } else if field.starts_with('d') {
                        death_cause = Some("Disappeared");
                    }
                }
            }
        }
        if let Some(public) = public_name.as_deref().filter(|p| !p.is_empty()) {
            let mut name = person.primary_name.clone();
            name.r#type = NameType::from_value(NameType::BIRTH);
            person.add_alternate_name(name);
            person.set_primary_name(Self::make_name(NameType::AKA, public, &surname));
        }
        for aka in nick_names {
            person.attribute_list.push(Attribute {
                r#type: AttributeType::from_value(AttributeType::NICKNAME),
                value: aka,
                ..Attribute::default()
            });
        }
        for aka in firstname_aliases.iter().chain(&name_aliases) {
            person.add_alternate_name(Self::make_name(NameType::AKA, aka, &surname));
        }
        for aka in surname_aliases {
            let first = match public_name.as_deref().filter(|p| !p.is_empty()) {
                Some(public) => public.to_owned(),
                None => firstname.clone(),
            };
            person.add_alternate_name(Self::make_name(NameType::AKA, &first, &aka));
        }
        if let Some(source) = &source {
            person.add_citation(source.handle.clone().unwrap_or_default());
        }
        if birth_date.is_some() || birth_place.is_some() || birth_source.is_some() {
            let birth = self.create_event(
                EventType::from_value(EventType::BIRTH),
                None,
                birth_date,
                birth_place.as_ref(),
                birth_source.as_ref(),
            )?;
            let mut r = EventRef::default();
            r.set_reference_handle(birth.handle.clone());
            person.set_birth_ref(Some(r));
        }
        if bapt_date.is_some() || bapt_place.is_some() || bapt_source.is_some() {
            let babt = self.create_event(
                EventType::from_value(EventType::BAPTISM),
                None,
                bapt_date,
                bapt_place.as_ref(),
                bapt_source.as_ref(),
            )?;
            let mut r = EventRef::default();
            r.set_reference_handle(babt.handle.clone());
            person.add_event_ref(r);
        }
        if death_date.is_some()
            || death_place.is_some()
            || death_source.is_some()
            || death_cause.is_some()
        {
            let mut death = self.create_event(
                EventType::from_value(EventType::DEATH),
                None,
                death_date,
                death_place.as_ref(),
                death_source.as_ref(),
            )?;
            if let Some(cause) = death_cause {
                death.description = cause.to_owned();
                self.db.commit_event(&mut death, &mut self.trans, None);
            }
            let mut r = EventRef::default();
            r.set_reference_handle(death.handle.clone());
            person.set_death_ref(Some(r));
        }
        if bur_date.is_some() {
            let bur = self.create_event(
                EventType::from_value(EventType::BURIAL),
                None,
                bur_date,
                bur_place.as_ref(),
                bur_source.as_ref(),
            )?;
            let mut r = EventRef::default();
            r.set_reference_handle(bur.handle.clone());
            person.add_event_ref(r);
        }
        if crem_date.is_some() {
            let crem = self.create_event(
                EventType::from_value(EventType::CREMATION),
                None,
                crem_date,
                bur_place.as_ref(),
                bur_source.as_ref(),
            )?;
            let mut r = EventRef::default();
            r.set_reference_handle(crem.handle.clone());
            person.add_event_ref(r);
        }
        self.db.commit_person(&mut person, &mut self.trans, None);
        Ok((idx, person))
    }

    /// `create_event`.
    fn create_event(
        &mut self,
        kind: EventType,
        desc: Option<&str>,
        date: Option<Date>,
        place: Option<&Place>,
        source: Option<&Citation>,
    ) -> GwResult<Event> {
        let mut event = Event {
            r#type: kind,
            ..Event::default()
        };
        if let Some(desc) = desc.filter(|d| !d.is_empty()) {
            event.description = desc.to_owned();
        }
        if let Some(date) = date {
            event.date = date;
        }
        if let Some(place) = place {
            event.place = place.handle.clone().unwrap_or_default();
        }
        if let Some(source) = source {
            event.add_citation(source.handle.clone().unwrap_or_default());
        }
        self.db.add_event(&mut event, &mut self.trans, true)?;
        self.db.commit_event(&mut event, &mut self.trans, None);
        Ok(event)
    }

    /// `get_or_create_person`.
    fn get_or_create_person(&mut self, firstname: &str, lastname: &str) -> GwResult<Person> {
        let mykey = format!("{firstname}{lastname}");
        if let Some(handle) = self.ikeys.get(&mykey)
            && firstname != "?"
            && lastname != "?"
        {
            return Ok(self.db.get_from_handle(handle)?);
        }
        let mut person = Person::default();
        self.db.add_person(&mut person, &mut self.trans, true)?;
        self.db.commit_person(&mut person, &mut self.trans, None);
        self.ikeys
            .insert(mykey, person.handle.clone().unwrap_or_default());
        Ok(person)
    }

    /// `get_or_create_place`.
    fn get_or_create_place(&mut self, place_name: &str) -> GwResult<Place> {
        if let Some(handle) = self.pkeys.get(place_name) {
            return Ok(self.db.get_from_handle(handle)?);
        }
        let mut place = Place::default();
        let mut name = PlaceName::default();
        name.set_value(place_name.to_owned());
        place.name = name;
        place.title = place_name.to_owned();
        self.db.add_place(&mut place, &mut self.trans, true)?;
        self.db.commit_place(&mut place, &mut self.trans, None);
        self.pkeys.insert(
            place_name.to_owned(),
            place.handle.clone().unwrap_or_default(),
        );
        Ok(place)
    }

    /// `get_or_create_source`: a new citation of the source of that name.
    fn get_or_create_source(&mut self, source_name: &str) -> GwResult<Citation> {
        let source_handle = match self.skeys.get(source_name) {
            Some(handle) => {
                let source: Source = self.db.get_from_handle(handle)?;
                source.handle.unwrap_or_default()
            }
            None => {
                let mut source = Source {
                    title: source_name.to_owned(),
                    ..Source::default()
                };
                self.db.add_source(&mut source, &mut self.trans, true)?;
                self.db.commit_source(&mut source, &mut self.trans, None);
                let handle = source.handle.clone().unwrap_or_default();
                self.skeys.insert(source_name.to_owned(), handle.clone());
                handle
            }
        };
        let mut citation = Citation::default();
        citation.set_reference_handle(Some(source_handle));
        self.db.add_citation(&mut citation, &mut self.trans, true)?;
        self.db
            .commit_citation(&mut citation, &mut self.trans, None);
        Ok(citation)
    }
}

/// What `importData` returns and what it tells the user.
#[derive(Debug, Default)]
pub struct GwOutcome {
    pub info: Option<ImportInfo>,
    pub notify_error: Vec<(String, String)>,
    /// The Python exception Gramps lets out, by its name.
    pub exception: Option<String>,
}

/// `importData(database, filename, user)`.
pub fn import_data(database: &mut DbGeneric, filename: &str) -> GwOutcome {
    let mut outcome = GwOutcome::default();
    let data = match std::fs::read(filename) {
        Ok(data) => data,
        Err(err) => {
            outcome.notify_error.push((
                tr("%s could not be opened\n").replacen("%s", filename, 1),
                err.to_string(),
            ));
            return outcome;
        }
    };
    let mut txn = database.transaction_begin(&tr("GeneWeb import"), true);
    let mut parser = GeneWebParser::new(database, &data);
    let result = parser.parse_geneweb_file();
    drop(parser);
    let result = match result {
        Ok(()) => database.transaction_commit(&mut txn).map_err(GwError::Db),
        Err(err) => {
            // The batch transaction is rolled back.
            database.transaction_abort(&mut txn);
            Err(err)
        }
    };
    match result {
        Ok(()) => {
            let mut info = IndexMap::new();
            info.insert(tr("Results"), tr("done"));
            outcome.info = Some(ImportInfo::new(Some(info)));
        }
        Err(err) => {
            outcome.exception = Some(match err {
                GwError::Exception(name) => name,
                GwError::Db(err) => err.to_string(),
            });
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    // ParseDateTest of gramps/plugins/importer/test/importgeneweb_test.py.
    #[test]
    fn test_regular_date_parsed_dmy() {
        let d = parse_date("28/2/1876").unwrap().unwrap();
        assert_eq!(d.get_ymd(), (1876, 2, 28));
    }

    #[test]
    fn test_invalid_date_stays_verbatim_text() {
        let text = "29/2/1875";
        let d = parse_date(text).unwrap().unwrap();
        assert_eq!(d.get_modifier(), Modifier::TextOnly);
        assert_eq!(d.get_text(), text);
    }

    #[test]
    fn decode_as_gramps() {
        assert_eq!(decode("a_b&#233;&#xe9;&eacute;").unwrap(), "a bééé");
        assert!(matches!(decode("&zzz;"), Err(GwError::Exception(_))));
        assert_eq!(decode("&eacute;&zzz;").unwrap(), "éé");
    }
}
