//! Port of gramps/plugins/export/exportgedcom.py.
//!
//! The writer has no option box here: Gramps' command line exports the whole database without filters, as `export_data(database, filename, user)` does without one; the GUI applies the option box's proxies before (`saga_usecases::exchange`). Progress goes to the user's `callback` through an `UpdateCallback` ([`export_data_with_user`]), as in Gramps.

use std::fmt::Write as _;

use saga_calc::dbread::{ReadDb, ReadObject};
use saga_date::date::{Date, Modifier};
use saga_db::updatecallback::UpdateCallback;
use saga_db::user::{NoUser, User};
use saga_db::{DbError, clock};
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::childreftype::ChildRefType;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::ldsord::LdsOrd;
use saga_model::locationbase::LocationBase;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::sagatype::{SagaType, is_python_space};
use saga_model::src::Source;
use saga_model::urltype::UrlType;

use crate::displayplace::PlaceDisplay;
use crate::libgedcom::dates::to_phrase;
use crate::libgedcom::stageone::make_gedcom_date;
use crate::libgedcom::tables::{
    FAMILYCONSTANTATTRIBUTES, FAMILYCONSTANTEVENTS, MONTH, PERSONALCONSTANTATTRIBUTES,
    PERSONALCONSTANTEVENTS,
};
use crate::mimetypes::splitext;
use crate::options::GedcomOptions;
use crate::place::conv_lat_lon;
use crate::tr;
use saga_db::file::{FileEnv, expand_media_path_full};

/// `gramps.version.VERSION`.
pub const VERSION: &str = "6.0.8";

/// `NEEDS_PARAMETER`.
const NEEDS_PARAMETER: &[&str] = &[
    "CAST", "DSCR", "EDUC", "IDNO", "NATI", "NCHI", "NMR", "OCCU", "PROP", "RELI", "SSN", "TITL",
];

/// `LDS_ORD_NAME`.
fn lds_ord_name(kind: i64) -> &'static str {
    match kind {
        LdsOrd::BAPTISM => "BAPL",
        LdsOrd::ENDOWMENT => "ENDL",
        LdsOrd::SEAL_TO_PARENTS => "SLGC",
        LdsOrd::SEAL_TO_SPOUSE => "SLGS",
        LdsOrd::CONFIRMATION => "CONL",
        _ => "INIL",
    }
}

/// `LDS_STATUS`.
fn lds_status(status: i64) -> &'static str {
    match status {
        LdsOrd::STATUS_BIC => "BIC",
        LdsOrd::STATUS_CANCELED => "CANCELED",
        LdsOrd::STATUS_CHILD => "CHILD",
        LdsOrd::STATUS_CLEARED => "CLEARED",
        LdsOrd::STATUS_COMPLETED => "COMPLETED",
        LdsOrd::STATUS_DNS => "DNS",
        LdsOrd::STATUS_INFANT => "INFANT",
        LdsOrd::STATUS_PRE_1970 => "PRE-1970",
        LdsOrd::STATUS_QUALIFIED => "QUALIFIED",
        LdsOrd::STATUS_DNS_CAN => "DNS/CAN",
        LdsOrd::STATUS_STILLBORN => "STILLBORN",
        LdsOrd::STATUS_SUBMITTED => "SUBMITTED",
        _ => "UNCLEARED",
    }
}

/// `LANGUAGES`.
const LANGUAGES: &[(&str, &str)] = &[
    ("cs", "Czech"),
    ("da", "Danish"),
    ("nl", "Dutch"),
    ("en", "English"),
    ("eo", "Esperanto"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("de", "German"),
    ("hu", "Hungarian"),
    ("it", "Italian"),
    ("lt", "Lithuanian"),
    ("lv", "Latvian"),
    ("no", "Norwegian"),
    ("po", "Polish"),
    ("pt", "Portuguese"),
    ("ro", "Romanian"),
    ("sk", "Slovak"),
    ("es", "Spanish"),
    ("sv", "Swedish"),
    ("ru", "Russian"),
];

/// `QUALITY_MAP`.
fn quality(conf: i64) -> &'static str {
    match conf {
        Citation::CONF_VERY_HIGH => "3",
        Citation::CONF_HIGH => "2",
        Citation::CONF_LOW => "1",
        _ => "0",
    }
}

/// `PEDIGREE_TYPES`.
fn pedigree_type(rel: &ChildRefType) -> String {
    match rel.value() {
        ChildRefType::BIRTH => "birth".to_owned(),
        ChildRefType::STEPCHILD => "Step".to_owned(),
        ChildRefType::ADOPTED => "Adopted".to_owned(),
        ChildRefType::FOSTER => "Foster".to_owned(),
        _ => rel.xml_str(),
    }
}

fn lookup(table: &[(i32, &'static str)], key: i32) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// Gramps `SagaType.__eq__` between two values of one type.
fn same_type<T: SagaType>(a: &T, b: &T) -> bool {
    a.value() == b.value() && (!a.is_custom() || a.string() == b.string())
}

use saga_model::sagatype::py_strip;

/// `time.localtime(secs)[0:6]`, in UTC as the oracle runs.
pub fn localtime(secs: i64) -> (i64, i64, i64, i64, i64, i64) {
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day, rem / 3600, rem % 3600 / 60, rem % 60)
}

/// `sort_handles_by_id`: (ID, handle) pairs, sorted.
fn sort_handles_by_id<T: ReadObject>(db: &dyn ReadDb) -> Vec<(String, String)> {
    let mut list: Vec<(String, String)> = T::handles(db)
        .into_iter()
        .filter_map(|handle| Some((db.get_saga_id(T::KEY, &handle)?, handle)))
        .collect();
    list.sort();
    list
}

/// `breakup`: the text cut in pieces of at most `limit` characters, never next to a space when it can help it.
pub fn breakup(txt: &str, limit: usize) -> Vec<String> {
    assert!(limit >= 1, "breakup: unexpected limit: {limit}");
    let mut data = Vec::new();
    let mut txt: Vec<char> = txt.chars().collect();
    while txt.len() > limit {
        let mut idx = limit;
        while idx > 0 && (is_python_space(txt[idx - 1]) || is_python_space(txt[idx])) {
            idx -= 1;
        }
        if idx == 0 {
            idx = limit;
        }
        data.push(txt[..idx].iter().collect());
        txt = txt[idx..].to_vec();
    }
    if !txt.is_empty() {
        data.push(txt.into_iter().collect());
    }
    data
}

/// `event_has_subordinate_data`.
fn event_has_subordinate_data(event: Option<&Event>, event_ref: &EventRef) -> bool {
    let Some(event) = event else {
        return false;
    };
    !py_strip(&event.description).is_empty()
        || !event.date.is_empty()
        || !event.place.is_empty()
        || !event.attribute_list.is_empty()
        || !event_ref.attribute_list.is_empty()
        || !event.note_list.is_empty()
        || !event.citation_list.is_empty()
        || !event.media_list.is_empty()
}

/// `NOTES_PER_PERSON`: the notes counted as one step of the progress.
const NOTES_PER_PERSON: usize = 104;

/// `GedcomWriter`.
pub struct GedcomWriter<'a> {
    dbase: &'a dyn ReadDb,
    /// `UpdateCallback.__init__(self, user.callback)`.
    progress: UpdateCallback<'a>,
    out: String,
    datewritten: bool,
    adop_written: bool,
    pd: PlaceDisplay,
    /// `glocale.language[0]`: Gramps' interface language.
    pub language: String,
    /// Saga: write the witnesses of each event (`GedcomOptions::witnesses`). `false` behaves as Gramps.
    pub witnesses: bool,
    /// Saga: name Saga in the header (`GedcomOptions::names_saga`). `false` behaves as Gramps.
    pub names_saga: bool,
    /// Saga: say what is private (`GedcomOptions::private_marks`). `false` behaves as Gramps.
    pub private_marks: bool,
}

impl<'a> GedcomWriter<'a> {
    pub fn new(database: &'a dyn ReadDb) -> Self {
        GedcomWriter {
            dbase: database,
            progress: UpdateCallback::default(),
            out: String::new(),
            datewritten: false,
            adop_written: false,
            pd: PlaceDisplay::default(),
            language: "en".to_owned(),
            witnesses: false,
            names_saga: false,
            private_marks: false,
        }
    }

    fn get<T: ReadObject>(&self, handle: &str) -> Option<T> {
        T::from_handle(self.dbase, handle).ok()
    }

    fn gid<T: ReadObject>(&self, handle: &str) -> Option<String> {
        self.dbase.get_saga_id(T::KEY, handle)
    }

    /// The `user` of `GedcomWriter(database, user, option_box)`, who gets the progress.
    pub fn set_user(&mut self, user: Box<dyn User + 'a>) {
        self.progress = UpdateCallback::new(user);
    }

    /// `write_gedcom_file`: the GEDCOM text, which the caller writes to `filename`.
    pub fn write_gedcom_file(&mut self, filename: &str) -> Result<String, DbError> {
        let person_len = self.dbase.get_number_of_people();
        let family_len = self.dbase.get_number_of_families();
        let source_len = self.dbase.get_number_of_sources();
        let repo_len = self.dbase.get_number_of_repositories();
        let note_len = self.dbase.get_number_of_notes() as f64 / NOTES_PER_PERSON as f64;
        self.progress
            .set_total((person_len + family_len + source_len + repo_len) as f64 + note_len);
        self.header(filename);
        self.submitter();
        self.individuals()?;
        self.families()?;
        self.sources()?;
        self.repos()?;
        self.notes()?;
        self.all_media()?;
        self.writeln(0, "TRLR", "", 72);
        Ok(std::mem::take(&mut self.out))
    }

    /// `_writeln`.
    fn writeln(&mut self, level: usize, token: &str, textlines: &str, limit: usize) {
        assert!(!token.is_empty());
        if textlines.is_empty() {
            let _ = writeln!(self.out, "{level} {token}");
            return;
        }
        let mut textlines = textlines.replace("\n\r", "\n").replace('\r', "\n");
        if !textlines.starts_with('@') && !textlines.contains("@#") {
            textlines = textlines.replace('@', "@@");
        }
        let mut token_level = level;
        let mut token = token.to_owned();
        for text in textlines.split('\n') {
            let txt = if limit > 0 {
                breakup(text, limit).join(&format!("\n{} CONC ", level + 1))
            } else {
                text.to_owned()
            };
            let _ = writeln!(self.out, "{token_level} {token} {txt}");
            token_level = level + 1;
            token = "CONT".to_owned();
        }
    }

    fn w(&mut self, level: usize, token: &str, text: &str) {
        self.writeln(level, token, text, 72);
    }

    /// Saga: a person, a family or an event that is private, in the standard's words.
    fn confidential(&mut self, level: usize, private: bool) {
        if private && self.private_marks {
            self.w(level, "RESN", "confidential");
        }
    }

    /// Saga: anything else that is private. The standard has no word for it.
    fn private(&mut self, level: usize, private: bool) {
        if private && self.private_marks {
            self.w(level, "_PRIV", "Y");
        }
    }

    /// `_header`.
    fn header(&mut self, filename: &str) {
        let (year, mon, day, hour, minutes, sec) = localtime(clock::time() as i64);
        let date_str = format!("{day} {} {year}", MONTH[mon as usize]);
        let time_str = format!("{hour:02}:{minutes:02}:{sec:02}");
        let rname = self.dbase.get_researcher().get_name().to_owned();
        self.w(0, "HEAD", "");
        let (name, version) = if self.names_saga {
            ("Saga", env!("CARGO_PKG_VERSION"))
        } else {
            ("Gramps", VERSION)
        };
        self.w(1, "SOUR", name);
        self.w(2, "VERS", version);
        self.w(2, "NAME", name);
        self.w(1, "DATE", &date_str);
        self.w(2, "TIME", &time_str);
        self.w(1, "SUBM", "@SUBM@");
        self.writeln(1, "FILE", filename, 255);
        self.w(1, "COPR", &format!("Copyright (c) {year} {rname}."));
        self.w(1, "GEDC", "");
        self.w(2, "VERS", "5.5.1");
        self.w(2, "FORM", "LINEAGE-LINKED");
        self.w(1, "CHAR", "UTF-8");
        let lang = self.language.clone();
        if lang.chars().count() >= 2 {
            let code: String = lang.chars().take(2).collect();
            if let Some(name) = lookup_str(LANGUAGES, &code) {
                self.w(1, "LANG", name);
            }
        }
    }

    /// `_submitter`. Gramps sets the street of the database's own researcher to its address; Saga changes a copy.
    fn submitter(&mut self) {
        let mut owner = self.dbase.get_researcher();
        let name = owner.get_name().to_owned();
        let phon = owner.get_phone().to_owned();
        let mail = owner.get_email().to_owned();
        self.w(0, "@SUBM@", "SUBM");
        self.w(1, "NAME", &name);
        let addr = owner.get_address().to_owned();
        owner.set_street(addr);
        self.write_addr(1, &owner);
        if !phon.is_empty() {
            self.w(1, "PHON", &phon);
        }
        if !mail.is_empty() {
            self.w(1, "EMAIL", &mail);
        }
    }

    /// `_individuals`.
    fn individuals(&mut self) -> Result<(), DbError> {
        self.progress.set_text(&tr("Writing individuals"));
        for (_, handle) in sort_handles_by_id::<Person>(self.dbase) {
            self.progress.update(None);
            if let Some(person) = self.get::<Person>(&handle) {
                self.person(&person)?;
            }
        }
        Ok(())
    }

    /// `_person`.
    fn person(&mut self, person: &Person) -> Result<(), DbError> {
        let gid = person
            .get_saga_id()
            .map(String::as_str)
            .unwrap_or_default()
            .to_owned();
        self.w(0, &format!("@{gid}@"), "INDI");
        self.confidential(1, person.private);
        self.names(person);
        self.gender(person);
        self.person_event_ref("BIRT", person.get_birth_ref())?;
        self.person_event_ref("DEAT", person.get_death_ref())?;
        self.remaining_events(person)?;
        self.attributes(person);
        self.lds_ords(&person.lds_ord_list, 1)?;
        self.child_families(person);
        self.parent_families(person);
        self.assoc(person, 1);
        self.source_references(&person.citation_list, 1);
        self.addresses(person);
        self.photos(&person.media_list, 1);
        self.url_list(&person.urls, 1);
        self.note_references(&person.note_list, 1);
        self.change(person.change, 1);
        Ok(())
    }

    /// `_assoc`.
    fn assoc(&mut self, person: &Person, level: usize) {
        for r in &person.person_ref_list {
            let Some(handle) = &r.r#ref else { continue };
            if let Some(gid) = self.gid::<Person>(handle) {
                self.w(level, "ASSO", &format!("@{gid}@"));
                self.w(level + 1, "RELA", &r.rel);
                self.private(level + 1, r.private);
                self.note_references(&r.note_list, level + 1);
                self.source_references(&r.citation_list, level + 1);
            }
        }
    }

    /// `_note_references`.
    fn note_references(&mut self, notelist: &[String], level: usize) {
        for handle in notelist {
            if let Some(gid) = self.gid::<Note>(handle) {
                self.w(level, "NOTE", &format!("@{gid}@"));
            }
        }
    }

    /// A nickname goes in the name, but one that is not as private as the name: the name would make it public, or hide it.
    fn goes_with_name(&self, person: &Person, attr: &Attribute) -> bool {
        attr.r#type.value() == AttributeType::NICKNAME
            && !attr.private
            && !(self.private_marks && person.primary_name.private)
    }

    /// `_names`.
    fn names(&mut self, person: &Person) {
        let nickname = person
            .attribute_list
            .iter()
            .find(|attr| self.goes_with_name(person, attr))
            .map(|attr| attr.value.clone())
            .unwrap_or_default();
        self.person_name(&person.primary_name, &nickname);
        for name in &person.alternate_names {
            self.person_name(name, "");
        }
    }

    /// `_gender`.
    fn gender(&mut self, person: &Person) {
        match person.gender {
            Person::MALE => self.w(1, "SEX", "M"),
            Person::FEMALE => self.w(1, "SEX", "F"),
            Person::OTHER => self.w(1, "SEX", "X"),
            _ => {}
        }
    }

    /// `_lds_ords`.
    fn lds_ords(&mut self, list: &[LdsOrd], level: usize) -> Result<(), DbError> {
        for lds_ord in list {
            self.write_ord(lds_ord, level)?;
        }
        Ok(())
    }

    /// `_remaining_events`.
    fn remaining_events(&mut self, person: &Person) -> Result<(), DbError> {
        self.adop_written = false;
        for event_ref in &person.event_ref_list {
            let Some(event) = event_ref
                .r#ref
                .as_deref()
                .and_then(|h| self.get::<Event>(h))
            else {
                continue;
            };
            self.process_person_event(person, &event, event_ref)?;
        }
        if !self.adop_written {
            self.adoption_records(person, false);
        }
        Ok(())
    }

    /// `_process_person_event`.
    fn process_person_event(
        &mut self,
        person: &Person,
        event: &Event,
        event_ref: &EventRef,
    ) -> Result<(), DbError> {
        let etype = event.r#type.value();
        if etype == EventType::BIRTH || etype == EventType::DEATH {
            return Ok(());
        }
        if event_ref.role.value() != EventRoleType::PRIMARY {
            return Ok(());
        }
        let val = lookup(PERSONALCONSTANTEVENTS, etype).unwrap_or("").trim();
        if !val.is_empty() {
            if NEEDS_PARAMETER.contains(&val) {
                if !py_strip(&event.description).is_empty() {
                    self.w(1, val, &event.description);
                } else {
                    self.w(1, val, "");
                }
            } else {
                if event_has_subordinate_data(Some(event), event_ref) {
                    self.w(1, val, "");
                } else {
                    self.w(1, val, "Y");
                }
                if !py_strip(&event.description).is_empty() {
                    self.w(2, "TYPE", &event.description);
                }
            }
        } else {
            self.w(1, "EVEN", &event.description);
            self.w(2, "TYPE", &event.r#type.xml_str());
        }
        self.dump_event_stats(event, event_ref)?;
        if etype == EventType::ADOPT && !self.adop_written {
            self.adop_written = true;
            self.adoption_records(person, true);
        }
        Ok(())
    }

    /// `_adoption_records`.
    fn adoption_records(&mut self, person: &Person, adop_written: bool) {
        let mut adoptions = Vec::new();
        for fh in &person.parent_family_list {
            let Some(family) = self.get::<Family>(fh) else {
                continue;
            };
            for child_ref in &family.child_ref_list {
                if child_ref.r#ref != person.handle {
                    continue;
                }
                if child_ref.mrel.value() == ChildRefType::ADOPTED
                    || child_ref.frel.value() == ChildRefType::ADOPTED
                {
                    adoptions.push((
                        family
                            .get_saga_id()
                            .map(String::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        child_ref.frel.clone(),
                        child_ref.mrel.clone(),
                        child_ref.private,
                    ));
                }
            }
        }
        for (gid, frel, mrel, private) in adoptions {
            if !adop_written {
                self.w(1, "ADOP", "Y");
                self.confidential(2, private);
            }
            self.w(2, "FAMC", &format!("@{gid}@"));
            if same_type(&mrel, &frel) {
                self.w(3, "ADOP", "BOTH");
            } else if mrel.value() == ChildRefType::ADOPTED {
                self.w(3, "ADOP", "WIFE");
            } else {
                self.w(3, "ADOP", "HUSB");
            }
        }
    }

    /// `_attributes`.
    fn attributes(&mut self, person: &Person) {
        for attr in &person.attribute_list {
            if self.goes_with_name(person, attr) {
                continue;
            }
            let name = lookup(PERSONALCONSTANTATTRIBUTES, attr.r#type.value());
            let key = attr.r#type.xml_str();
            let value = py_strip(&attr.value).replace('\r', " ");
            if ["AFN", "RFN", "REFN", "_UID", "_FSFTID"].contains(&key.as_str()) {
                self.w(1, &key, &value);
                self.private(2, attr.private);
                continue;
            }
            if key == "Occupation" {
                self.w(1, "OCCU", &value);
                self.private(2, attr.private);
                continue;
            }
            if key == "RESN" {
                self.w(1, "RESN", "");
                continue;
            }
            if let Some(name) = name.filter(|n| !n.trim().is_empty()) {
                self.w(1, name, &value);
            } else if !value.is_empty() {
                self.w(1, "FACT", &value);
                self.w(2, "TYPE", &key);
            } else {
                continue;
            }
            self.private(2, attr.private);
            self.note_references(&attr.note_list, 2);
            self.source_references(&attr.citation_list, 2);
        }
    }

    /// `_source_references`.
    fn source_references(&mut self, citation_list: &[String], level: usize) {
        for handle in citation_list {
            self.source_ref_record(level, handle);
        }
    }

    /// `_addresses`.
    fn addresses(&mut self, person: &Person) {
        for addr in &person.address_list {
            self.w(1, "RESI", "");
            self.confidential(2, addr.private);
            self.date(2, &addr.date);
            self.write_addr(2, addr);
            if !addr.phone.is_empty() {
                self.w(2, "PHON", &addr.phone);
            }
            self.note_references(&addr.note_list, 2);
            self.source_references(&addr.citation_list, 2);
        }
    }

    /// `_photos`.
    fn photos(&mut self, media_list: &[MediaRef], level: usize) {
        for photo in media_list {
            let Some(handle) = &photo.r#ref else { continue };
            if let Some(gid) = self.gid::<Media>(handle) {
                self.w(level, &format!("OBJE @{gid}@"), "");
                self.private(level + 1, photo.private);
            }
        }
    }

    /// `_child_families`.
    fn child_families(&mut self, person: &Person) {
        for fh in &person.parent_family_list {
            let Some(family) = self.get::<Family>(fh) else {
                continue;
            };
            self.w(
                1,
                "FAMC",
                &format!(
                    "@{}@",
                    family.get_saga_id().map(String::as_str).unwrap_or_default()
                ),
            );
            for child in &family.child_ref_list {
                if child.r#ref != person.handle {
                    continue;
                }
                let (f, m) = (child.frel.value(), child.mrel.value());
                if f == ChildRefType::ADOPTED && m == ChildRefType::ADOPTED {
                    self.w(2, "PEDI adopted", "");
                } else if f == ChildRefType::BIRTH && m == ChildRefType::BIRTH {
                    self.w(2, "PEDI birth", "");
                } else if f == ChildRefType::STEPCHILD && m == ChildRefType::STEPCHILD {
                    self.w(2, "PEDI stepchild", "");
                } else if f == ChildRefType::FOSTER && m == ChildRefType::FOSTER {
                    self.w(2, "PEDI foster", "");
                } else if same_type(&child.frel, &child.mrel) {
                    self.w(2, &format!("PEDI {}", child.frel.xml_str()), "");
                } else {
                    self.w(2, &format!("_FREL {}", pedigree_type(&child.frel)), "");
                    self.w(2, &format!("_MREL {}", pedigree_type(&child.mrel)), "");
                }
                self.private(2, child.private);
            }
        }
    }

    /// `_parent_families`.
    fn parent_families(&mut self, person: &Person) {
        for fh in &person.family_list {
            if let Some(gid) = self.gid::<Family>(fh) {
                self.w(1, "FAMS", &format!("@{gid}@"));
            }
        }
    }

    /// `_url_list`.
    fn url_list(&mut self, urls: &[saga_model::url::Url], level: usize) {
        for url in urls {
            if url.r#type.value() == UrlType::EMAIL {
                self.w(level, "EMAIL", &url.path);
            } else if url.r#type.value() == UrlType::WEB_HOME {
                self.w(level, "WWW", &url.path);
            } else if url.r#type.eq_str(&tr("Phone")) {
                self.w(level, "PHON", &url.path);
            } else if url.r#type.eq_str(&tr("FAX")) {
                self.w(level, "FAX", &url.path);
            } else {
                self.w(level, "OBJE", "");
                self.w(level + 1, "FORM", "URL");
                if !url.desc.is_empty() {
                    self.w(level + 1, "TITL", &url.desc);
                }
                if !url.path.is_empty() {
                    self.writeln(level + 1, "FILE", &url.path, 255);
                }
            }
            self.private(level + 1, url.private);
        }
    }

    /// `_families`.
    fn families(&mut self) -> Result<(), DbError> {
        self.progress.set_text(&tr("Writing families"));
        for (_, handle) in sort_handles_by_id::<Family>(self.dbase) {
            self.progress.update(None);
            if let Some(family) = self.get::<Family>(&handle) {
                self.family(&family)?;
            }
        }
        Ok(())
    }

    /// `_family`.
    fn family(&mut self, family: &Family) -> Result<(), DbError> {
        let gid = family
            .get_saga_id()
            .map(String::as_str)
            .unwrap_or_default()
            .to_owned();
        self.w(0, &format!("@{gid}@"), "FAM");
        self.confidential(1, family.private);
        self.family_reference("HUSB", family.father_handle.as_deref());
        self.family_reference("WIFE", family.mother_handle.as_deref());
        self.lds_ords(&family.lds_ord_list, 1)?;
        self.family_events(family)?;
        self.family_attributes(&family.attribute_list, 1);
        for cref in &family.child_ref_list {
            let Some(handle) = &cref.r#ref else { continue };
            if let Some(gid) = self.gid::<Person>(handle) {
                self.w(1, "CHIL", &format!("@{gid}@"));
            }
        }
        self.source_references(&family.citation_list, 1);
        self.photos(&family.media_list, 1);
        self.note_references(&family.note_list, 1);
        self.change(family.change, 1);
        Ok(())
    }

    /// `_family_reference`.
    fn family_reference(&mut self, token: &str, person_handle: Option<&str>) {
        if let Some(handle) = person_handle.filter(|h| !h.is_empty())
            && let Some(gid) = self.gid::<Person>(handle)
        {
            self.w(1, token, &format!("@{gid}@"));
        }
    }

    /// `_family_events`.
    fn family_events(&mut self, family: &Family) -> Result<(), DbError> {
        for event_ref in &family.event_ref_list {
            let Some(event) = event_ref
                .r#ref
                .as_deref()
                .and_then(|h| self.get::<Event>(h))
            else {
                continue;
            };
            self.process_family_event(&event, event_ref);
            self.dump_event_stats(&event, event_ref)?;
        }
        Ok(())
    }

    /// `_process_family_event`.
    fn process_family_event(&mut self, event: &Event, event_ref: &EventRef) {
        let etype = event.r#type.value();
        if let Some(val) = lookup(FAMILYCONSTANTEVENTS, etype) {
            if event_has_subordinate_data(Some(event), event_ref) {
                self.w(1, val, "");
            } else {
                self.w(1, val, "Y");
            }
            if etype == EventType::MARRIAGE {
                self.family_event_attrs(&event.attribute_list, 2);
            }
            if !py_strip(&event.description).is_empty() {
                self.w(2, "TYPE", &event.description);
            }
        } else {
            self.w(1, "EVEN", &event.description);
            self.w(2, "TYPE", &event.r#type.xml_str());
        }
    }

    /// `_family_event_attrs`.
    fn family_event_attrs(&mut self, attr_list: &[Attribute], level: usize) {
        for attr in attr_list {
            if attr.r#type.value() == AttributeType::FATHER_AGE {
                self.w(level, "HUSB", "");
                self.w(level + 1, "AGE", &attr.value);
                self.private(level + 2, attr.private);
            } else if attr.r#type.value() == AttributeType::MOTHER_AGE {
                self.w(level, "WIFE", "");
                self.w(level + 1, "AGE", &attr.value);
                self.private(level + 2, attr.private);
            }
        }
    }

    /// `_family_attributes`.
    fn family_attributes(&mut self, attr_list: &[Attribute], level: usize) {
        for attr in attr_list {
            let name = lookup(FAMILYCONSTANTATTRIBUTES, attr.r#type.value());
            let key = attr.r#type.xml_str();
            let value = attr.value.replace('\r', " ");
            if ["AFN", "RFN", "REFN", "_UID"].contains(&key.as_str()) {
                self.w(1, &key, &value);
                self.private(2, attr.private);
                continue;
            }
            if let Some(name) = name.filter(|n| !n.trim().is_empty()) {
                self.w(1, name, &value);
                self.private(2, attr.private);
                continue;
            }
            self.w(1, "FACT", &value);
            self.w(2, "TYPE", &key);
            self.private(2, attr.private);
            self.note_references(&attr.note_list, level + 1);
            self.source_references(&attr.citation_list, level + 1);
        }
    }

    /// `_sources`.
    fn sources(&mut self) -> Result<(), DbError> {
        self.progress.set_text(&tr("Writing sources"));
        for (source_id, handle) in sort_handles_by_id::<Source>(self.dbase) {
            self.progress.update(None);
            let Some(source) = self.get::<Source>(&handle) else {
                continue;
            };
            self.w(0, &format!("@{source_id}@"), "SOUR");
            self.private(1, source.private);
            if !source.title.is_empty() {
                self.w(1, "TITL", &source.title);
            }
            if !source.author.is_empty() {
                self.w(1, "AUTH", &source.author);
            }
            if !source.pubinfo.is_empty() {
                self.w(1, "PUBL", &source.pubinfo);
            }
            if !source.abbrev.is_empty() {
                self.w(1, "ABBR", &source.abbrev);
            }
            self.photos(&source.media_list, 1);
            for reporef in &source.reporef_list {
                self.reporef(reporef, 1);
            }
            self.note_references(&source.note_list, 1);
            self.change(source.change, 1);
            if let Some(attr) = source
                .attribute_list
                .iter()
                .find(|a| a.r#type.string() == "_APID")
            {
                self.w(1, "_APID", &attr.value);
            }
        }
        Ok(())
    }

    /// `_notes`.
    fn notes(&mut self) -> Result<(), DbError> {
        self.progress.set_text(&tr("Writing notes"));
        for (note_cnt, (_, handle)) in sort_handles_by_id::<Note>(self.dbase)
            .into_iter()
            .enumerate()
        {
            // The progress bar moves once every `NOTES_PER_PERSON` notes.
            if note_cnt % NOTES_PER_PERSON == 0 {
                self.progress.update(None);
            }
            if let Some(note) = self.get::<Note>(&handle) {
                let gid = note
                    .get_saga_id()
                    .map(String::as_str)
                    .unwrap_or_default()
                    .to_owned();
                self.w(0, &format!("@{gid}@"), &format!("NOTE {}", note.get()));
                self.private(1, note.private);
            }
        }
        Ok(())
    }

    /// `_repos`.
    fn repos(&mut self) -> Result<(), DbError> {
        self.progress.set_text(&tr("Writing repositories"));
        for (repo_id, handle) in sort_handles_by_id::<Repository>(self.dbase) {
            self.progress.update(None);
            let Some(repo) = self.get::<Repository>(&handle) else {
                continue;
            };
            self.w(0, &format!("@{repo_id}@"), "REPO");
            self.private(1, repo.private);
            if !repo.name.is_empty() {
                self.w(1, "NAME", &repo.name);
            }
            for addr in &repo.address_list {
                // A telephone number belongs to the address above it.
                if addr.get_address_lines().is_empty() && !addr.phone.is_empty() {
                    self.w(1, "ADDR", "");
                }
                self.write_addr(1, addr);
                let written = !addr.get_address_lines().is_empty() || !addr.phone.is_empty();
                self.private(2, addr.private && written);
                if !addr.phone.is_empty() {
                    self.w(1, "PHON", &addr.phone);
                }
            }
            for url in &repo.urls {
                if url.r#type.value() == UrlType::EMAIL {
                    self.w(1, "EMAIL", &url.path);
                } else if url.r#type.value() == UrlType::WEB_HOME {
                    self.w(1, "WWW", &url.path);
                } else if url.r#type.eq_str(&tr("FAX")) {
                    self.w(1, "FAX", &url.path);
                } else {
                    continue;
                }
                self.private(2, url.private);
            }
            self.note_references(&repo.note_list, 1);
        }
        Ok(())
    }

    /// `_reporef`.
    fn reporef(&mut self, reporef: &RepoRef, level: usize) {
        let Some(handle) = &reporef.r#ref else { return };
        let Some(repo_id) = self.gid::<Repository>(handle) else {
            return;
        };
        self.w(level, "REPO", &format!("@{repo_id}@"));
        self.private(level + 1, reporef.private);
        self.note_references(&reporef.note_list, level + 1);
        if !reporef.call_number.is_empty() {
            self.w(level + 1, "CALN", &reporef.call_number);
            self.w(level + 2, "MEDI", &reporef.media_type.xml_str());
        }
    }

    /// `_person_event_ref`.
    fn person_event_ref(&mut self, key: &str, event_ref: Option<&EventRef>) -> Result<(), DbError> {
        let Some(event_ref) = event_ref else {
            return Ok(());
        };
        let event = event_ref
            .r#ref
            .as_deref()
            .and_then(|h| self.get::<Event>(h));
        if event_has_subordinate_data(event.as_ref(), event_ref) {
            self.w(1, key, "");
        } else {
            self.w(1, key, "Y");
        }
        let Some(event) = event else {
            return Ok(());
        };
        if !py_strip(&event.description).is_empty() {
            self.w(2, "TYPE", &event.description);
        }
        self.dump_event_stats(&event, event_ref)
    }

    /// `_change`.
    fn change(&mut self, timeval: i64, level: usize) {
        self.w(level, "CHAN", "");
        let (year, mon, day, hour, minutes, sec) = localtime(timeval);
        self.w(
            level + 1,
            "DATE",
            &format!("{day} {} {year}", MONTH[mon as usize]),
        );
        self.w(
            level + 2,
            "TIME",
            &format!("{hour:02}:{minutes:02}:{sec:02}"),
        );
    }

    /// `_dump_event_stats`.
    fn dump_event_stats(&mut self, event: &Event, event_ref: &EventRef) -> Result<(), DbError> {
        let dateobj = &event.date;
        self.confidential(2, event.private || event_ref.private);
        self.date(2, dateobj);
        if self.datewritten
            && let Some(attr) = event
                .attribute_list
                .iter()
                .find(|a| a.r#type.value() == AttributeType::TIME)
        {
            self.w(3, "TIME", &attr.value);
            self.private(4, attr.private);
        }
        let mut place = None;
        if !event.place.is_empty() {
            place = self.get::<Place>(&event.place);
            self.place(place.as_ref(), dateobj, 2)?;
        }
        for attr in &event.attribute_list {
            let t = &attr.r#type;
            if t.value() == AttributeType::CAUSE && !t.is_custom() {
                self.w(2, "CAUS", &attr.value);
            } else if t.value() == AttributeType::AGENCY && !t.is_custom() {
                self.w(2, "AGNC", &attr.value);
            } else if t.eq_str(&tr("Phone")) {
                self.w(2, "PHON", &attr.value);
            } else if t.eq_str(&tr("FAX")) {
                self.w(2, "FAX", &attr.value);
            } else if t.eq_str(&tr("EMAIL")) {
                self.w(2, "EMAIL", &attr.value);
            } else if t.eq_str(&tr("WWW")) {
                self.w(2, "WWW", &attr.value);
            } else {
                continue;
            }
            self.private(3, attr.private);
        }
        for attr in &event_ref.attribute_list {
            let t = attr.r#type.value();
            if t == AttributeType::AGE {
                self.w(2, "AGE", &attr.value);
                self.private(3, attr.private);
            } else if t == AttributeType::FATHER_AGE {
                self.w(2, "HUSB", "");
                self.w(3, "AGE", &attr.value);
                self.private(4, attr.private);
            } else if t == AttributeType::MOTHER_AGE {
                self.w(2, "WIFE", "");
                self.w(3, "AGE", &attr.value);
                self.private(4, attr.private);
            }
        }
        self.note_references(&event.note_list, 2);
        self.note_references(&event_ref.note_list, 2);
        self.source_references(&event.citation_list, 2);
        self.source_references(&event_ref.citation_list, 2);
        self.photos(&event.media_list, 2);
        if let Some(place) = place {
            self.photos(&place.media_list, 2);
        }
        if self.witnesses {
            self.event_witnesses(event);
        }
        Ok(())
    }

    /// Saga: the people with a role in the event other than its own (a witness, a godfather…), as `ASSO` under the event, with the role as `RELA`: what Geneanet writes and Saga reads back (`libgedcom/witnesses.rs`). Gramps writes no event of a non-primary role. A deviation recorded in `port/notes.md`, M4.
    fn event_witnesses(&mut self, event: &Event) {
        let Some(handle) = event.handle.as_deref() else {
            return;
        };
        for (_, person_handle) in self.dbase.find_backlink_handles(handle, Some(&["Person"])) {
            let Some(person) = self.get::<Person>(&person_handle) else {
                continue;
            };
            let Some(gid) = person.saga_id.clone() else {
                continue;
            };
            for event_ref in &person.event_ref_list {
                let role = event_ref.get_role();
                if event_ref.r#ref.as_deref() != Some(handle)
                    || role.value() == EventRoleType::PRIMARY
                    || role.value() == EventRoleType::FAMILY
                {
                    continue;
                }
                self.w(2, "ASSO", &format!("@{gid}@"));
                let rela = if role.is_custom() {
                    role.custom_string().to_owned()
                } else {
                    role.xml_str()
                };
                self.w(3, "RELA", &rela);
                self.private(3, event_ref.private);
            }
        }
    }

    /// `write_ord`.
    fn write_ord(&mut self, lds_ord: &LdsOrd, index: usize) -> Result<(), DbError> {
        self.w(index, lds_ord_name(lds_ord.r#type), "");
        self.private(index + 1, lds_ord.private);
        self.date(index + 1, &lds_ord.date);
        if let Some(fh) = lds_ord.famc.as_deref().filter(|h| !h.is_empty())
            && let Some(gid) = self.gid::<Family>(fh)
        {
            self.w(index + 1, "FAMC", &format!("@{gid}@"));
        }
        if !lds_ord.temple.is_empty() {
            self.w(index + 1, "TEMP", &lds_ord.temple);
        }
        if !lds_ord.place.is_empty() {
            let place = self.get::<Place>(&lds_ord.place);
            self.place(place.as_ref(), &lds_ord.date, 2)?;
        }
        if lds_ord.status != LdsOrd::STATUS_NONE {
            self.w(2, "STAT", lds_status(lds_ord.status));
        }
        self.note_references(&lds_ord.note_list, index + 1);
        self.source_references(&lds_ord.citation_list, index + 1);
        Ok(())
    }

    /// `_date`.
    fn date(&mut self, level: usize, date: &Date) {
        let text = gedcom_date(date);
        self.datewritten = text.is_some();
        if let Some(text) = text {
            self.w(level, "DATE", &text);
        }
    }

    /// `_person_name`.
    fn person_name(&mut self, name: &Name, attr_nick: &str) {
        let gedcom_name = name.get_gedcom_name();
        let firstname = py_strip(&name.first_name).to_owned();
        let surns: Vec<String> = name
            .surname_list
            .iter()
            .map(|surn| {
                let mut s = surn.surname.replace('/', "?");
                if !surn.connector.is_empty() {
                    s = format!("{s} {}", surn.connector);
                }
                s
            })
            .collect();
        let surname = surns.join(", ");
        let surprefix = name
            .surname_list
            .first()
            .map(|s| s.prefix.replace('/', "?"))
            .unwrap_or_default();
        let mut nick = name.nick.clone();
        if py_strip(&nick).is_empty() {
            nick = attr_nick.to_owned();
        }
        self.w(1, "NAME", &gedcom_name);
        self.private(2, name.private);
        match name.r#type.value() {
            NameType::BIRTH => self.w(2, "TYPE", "birth"),
            NameType::MARRIED => self.w(2, "TYPE", "married"),
            NameType::AKA => self.w(2, "TYPE", "aka"),
            _ => self.w(2, "TYPE", &name.r#type.xml_str()),
        }
        if !firstname.is_empty() {
            self.w(2, "GIVN", &firstname);
        }
        if !surprefix.is_empty() {
            self.w(2, "SPFX", &surprefix);
        }
        if !surname.is_empty() {
            self.w(2, "SURN", &surname);
        }
        if !name.call.is_empty() {
            self.w(2, "_RUFNAME", &name.call);
        }
        if !name.suffix.is_empty() {
            self.w(2, "NSFX", &name.suffix);
        }
        if !name.title.is_empty() {
            self.w(2, "NPFX", &name.title);
        }
        if !nick.is_empty() {
            self.w(2, "NICK", &nick);
        }
        self.source_references(&name.citation_list, 2);
        self.note_references(&name.note_list, 2);
    }

    /// `_source_ref_record`.
    fn source_ref_record(&mut self, level: usize, citation_handle: &str) {
        let Some(citation) = self.get::<Citation>(citation_handle) else {
            return;
        };
        let Some(src_handle) = &citation.source_handle else {
            return;
        };
        let Some(src_gid) = self.gid::<Source>(src_handle) else {
            return;
        };
        self.w(level, "SOUR", &format!("@{src_gid}@"));
        self.private(level + 1, citation.private);
        if !citation.page.is_empty() {
            let page: String = citation.page.chars().take(248).collect();
            self.writeln(level + 1, "PAGE", &page, 248);
        }
        let conf = citation.confidence.min(Citation::CONF_VERY_HIGH);
        if conf != Citation::CONF_NORMAL && conf != -1 {
            self.w(level + 1, "QUAY", quality(conf));
        }
        if !citation.date.is_empty() {
            self.w(level + 1, "DATA", "");
            self.date(level + 2, &citation.date);
        }
        if !citation.note_list.is_empty() {
            let notes: Vec<Option<Note>> = citation
                .note_list
                .iter()
                .map(|h| self.get::<Note>(h))
                .collect();
            let ref_text = notes
                .iter()
                .flatten()
                .find(|n| n.r#type.value() == NoteType::SOURCE_TEXT);
            let is_private = ref_text.is_some_and(|n| n.private);
            let ref_text = ref_text.map(|n| n.get()).unwrap_or_default();
            if !ref_text.is_empty() && citation.date.is_empty() {
                self.w(level + 1, "DATA", "");
            }
            if !ref_text.is_empty() {
                self.w(level + 2, "TEXT", &ref_text);
                self.private(level + 3, is_private);
            }
            let others: Vec<String> = notes
                .iter()
                .flatten()
                .filter(|n| n.r#type.value() != NoteType::SOURCE_TEXT)
                .filter_map(|n| n.handle.clone())
                .collect();
            self.note_references(&others, level + 1);
        }
        self.photos(&citation.media_list, level + 1);
        let even = citation
            .attribute_list
            .iter()
            .find(|a| a.r#type.string() == "EVEN")
            .map(|a| a.value.clone());
        if let Some(even) = &even {
            self.w(level + 1, "EVEN", even);
        }
        if even.is_some_and(|e| !e.is_empty())
            && let Some(role) = citation
                .attribute_list
                .iter()
                .find(|a| a.r#type.string() == "EVEN:ROLE")
        {
            self.w(level + 2, "ROLE", &role.value);
        }
        if let Some(apid) = citation
            .attribute_list
            .iter()
            .find(|a| a.r#type.string() == "_APID")
        {
            self.w(level + 1, "_APID", &apid.value);
        }
    }

    /// `_all_media`.
    fn all_media(&mut self) -> Result<(), DbError> {
        self.progress.set_text(&tr("Writing media"));
        for (_, handle) in sort_handles_by_id::<Media>(self.dbase) {
            self.progress.update(None);
            if let Some(media) = self.get::<Media>(&handle) {
                self.media(&media);
            }
        }
        Ok(())
    }

    /// `_media`.
    fn media(&mut self, media: &Media) {
        let gid = media
            .get_saga_id()
            .map(String::as_str)
            .unwrap_or_default()
            .to_owned();
        self.w(0, &format!("@{gid}@"), "OBJE");
        self.private(1, media.private);
        let ext = splitext(&media.path).1;
        let form: String = ext.chars().skip(1).collect();
        // An invalid variable in the media path raises in Gramps; Saga writes the path as stored.
        let path = expand_media_path_full(
            self.dbase.get_mediapath().as_deref(),
            &media.path,
            None,
            &FileEnv::from_process(),
        )
        .unwrap_or_else(|_| media.path.clone());
        self.writeln(1, "FILE", &path, 255);
        if !form.is_empty() {
            self.w(2, "FORM", &form);
        }
        self.w(2, "TITL", &media.desc);
        for attr in &media.attribute_list {
            let key = attr.r#type.string();
            let value = attr.value.replace('\r', " ");
            if ["RIN", "RFN", "REFN"].contains(&key.as_str()) {
                self.w(1, &key, &value);
            }
        }
        self.note_references(&media.note_list, 1);
        self.source_references(&media.citation_list, 1);
        self.change(media.change, 1);
    }

    /// `_place`.
    fn place(
        &mut self,
        place: Option<&Place>,
        dateobj: &Date,
        level: usize,
    ) -> Result<(), DbError> {
        let Some(place) = place else {
            return Ok(());
        };
        let place_name = self
            .pd
            .display(self.dbase, Some(place), Some(dateobj), None)?;
        self.writeln(level, "PLAC", &place_name.replace('\r', " "), 120);
        self.private(level + 1, place.private);
        let (mut latitude, mut longitude) = (Some(place.lat.clone()), Some(place.long.clone()));
        if !place.long.is_empty() && !place.lat.is_empty() {
            (latitude, longitude) = conv_lat_lon(&place.lat, &place.long, "GEDCOM")
                .map(|l| l.pair())
                .unwrap_or((None, None));
        }
        if let (Some(lat), Some(long)) = (&latitude, &longitude)
            && !lat.is_empty()
            && !long.is_empty()
        {
            self.w(level + 1, "MAP", "");
            self.w(level + 2, "LATI", lat);
            self.w(level + 2, "LONG", long);
        }
        self.note_references(&place.note_list, level + 1);
        Ok(())
    }

    /// `__write_addr`.
    fn write_addr<L: LocationBase>(&mut self, level: usize, addr: &L) {
        let addr_lines = addr.get_address_lines();
        let Some(first) = addr_lines.first() else {
            return;
        };
        self.w(level, "ADDR", first);
        for line in &addr_lines[1..] {
            self.w(level + 1, "CONT", line);
        }
        let fields: [(&str, &str); 6] = [
            ("ADR1", addr.get_street()),
            ("ADR2", addr.get_locality()),
            ("CITY", addr.get_city()),
            ("STAE", addr.get_state()),
            ("POST", addr.get_postal_code()),
            ("CTRY", addr.get_country()),
        ];
        for (token, value) in fields {
            if !value.is_empty() {
                let value = value.to_owned();
                self.w(level + 1, token, &value);
            }
        }
    }
}

fn lookup_str(table: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// What `export_data` returns and what it tells the user.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExportOutcome {
    pub ok: bool,
    /// What `user.notify_error` or `user.notify_db_error` received.
    pub errors: Vec<String>,
}

/// [`export_data_with`] with the default options, which write the witnesses Gramps leaves out and name Saga in the header.
pub fn export_data(database: &dyn ReadDb, filename: &str) -> ExportOutcome {
    export_data_with(database, filename, GedcomOptions::default())
}

/// `export_data(database, filename, user, option_box)`.
pub fn export_data_with(
    database: &dyn ReadDb,
    filename: &str,
    options: GedcomOptions,
) -> ExportOutcome {
    export_data_with_user(database, filename, options, &mut NoUser)
}

/// [`export_data_with`], reporting progress to `user`.
pub fn export_data_with_user(
    database: &dyn ReadDb,
    filename: &str,
    options: GedcomOptions,
    user: &mut dyn User,
) -> ExportOutcome {
    let mut writer = GedcomWriter::new(database);
    writer.set_user(Box::new(user));
    writer.witnesses = options.witnesses;
    writer.names_saga = options.names_saga;
    writer.private_marks = options.private_marks;
    match writer.write_gedcom_file(filename) {
        Ok(text) => match std::fs::write(filename, text) {
            Ok(()) => ExportOutcome {
                ok: true,
                errors: Vec::new(),
            },
            Err(err) => ExportOutcome {
                ok: false,
                errors: vec![format!(
                    "{}\n{err}",
                    tr("Could not create %s").replacen("%s", filename, 1)
                )],
            },
        },
        Err(err) => ExportOutcome {
            ok: false,
            errors: vec![format!("{}\n{err}", tr("GEDCOM Export failed"))],
        },
    }
}

/// A date as `_date` writes it in a GEDCOM file, "ABT 1879"; `None` for no date.
pub fn gedcom_date(date: &Date) -> Option<String> {
    let start = date.get_start_date();
    if start == Date::EMPTY {
        return Some(date.get_text().to_owned()).filter(|text| !text.is_empty());
    }
    if let Some(phrase) = to_phrase(date) {
        return Some(phrase);
    }
    let cal = date.get_calendar().code();
    let modifier = date.get_modifier();
    let quality = if modifier == Modifier::None {
        date.get_quality().code()
    } else {
        -1
    };
    let m = modifier.code();
    let half = |half, quality| make_gedcom_date(half, cal, m, quality);
    Some(match modifier {
        Modifier::Span => format!(
            "FROM {} TO {}",
            half(start, -1),
            half(date.get_stop_date(), -1)
        ),
        Modifier::Range => format!(
            "BET {} AND {}",
            half(start, -1),
            half(date.get_stop_date(), -1)
        ),
        _ => half(start, quality),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakup_as_gramps() {
        assert_eq!(breakup("abcdef", 3), ["abc", "def"]);
        assert_eq!(breakup("ab  cdef", 3), ["a", "b  ", "cde", "f"]);
        assert_eq!(breakup("ab", 3), ["ab"]);
        assert!(breakup("", 3).is_empty());
    }

    #[test]
    fn localtime_as_utc() {
        assert_eq!(localtime(1775692800), (2026, 4, 9, 0, 0, 0));
        assert_eq!(localtime(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(localtime(1198200926), (2007, 12, 21, 1, 35, 26));
    }
}
