//! Port of gramps/plugins/textreport/detancestralreport.py: the ancestors of a person, generation by generation, each told in sentences by the narrator (`libs::libnarrate`), with their children, events, notes, addresses, attributes and sources.
//!
//! Deviations (`port/notes.md`, M8): Gramps' `utils.insert_image` reads the media file through `media_path_full(database, path)` and warns through the report's `User`; Saga's report takes both from its caller ([`MediaFiles`]), and [`write_report`] gives the media path of the tree expanded in the process's environment, the warnings on the standard error. `CacheProxyDb` only caches reads and is not ported: the bibliography compares references by date and page, never by identity, so the cache changes nothing the report writes.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use saga_calc::alive::probably_alive;
use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::pyvalue::PyValue;
use saga_calc::utils_db::get_participant_from_event;
use saga_model::attribute::Attribute;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::grampstype::GrampsType;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;
use saga_model::person::Person;

use super::{preferences_name_format, value_of};
use crate::docgen::paragraphstyle::ParaSet;
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{
    FONT_SANS_SERIF, FONT_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet,
};
use crate::drawreport::ancestortree::report_error;
use crate::libs::libnarrate::{Narrator, NarratorOptions};
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::bibliography::Bibliography;
use crate::report::endnotes;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{
    find_spouse, get_address_str, get_gender_symbol, get_person_mark, insert_image, roman,
};
use crate::tr;

/// `EMPTY_ENTRY`.
const EMPTY_ENTRY: &str = "_____________";

/// What the report needs to put a person's first image in the document: `media_path_full(database, path)`, the full name of a media file from its path as stored, and `user.warn(title, warning)`, where a missing file is reported.
pub struct MediaFiles<'a> {
    pub path_full: &'a dyn Fn(&dyn ReadDb, &str) -> String,
    pub warn: &'a dyn Fn(&str, &str),
}

/// `media_path_full(database, filename)` in the process's environment: a URL or an absolute path unchanged, else the file under the tree's media path. Saga's `ReadDb` does not give the database's directory, so a relative media path is taken from the user's home, as Gramps does for a database without one.
fn process_media_path_full(db: &dyn ReadDb, filename: &str) -> String {
    use saga_db::file::{FileEnv, expand_media_path};
    if filename.starts_with("http://")
        || filename.starts_with("https://")
        || std::path::Path::new(filename).is_absolute()
    {
        return filename.to_owned();
    }
    match expand_media_path(
        db.get_mediapath().as_deref(),
        None,
        &FileEnv::from_process(),
    ) {
        Ok(base) => std::path::Path::new(&base)
            .join(filename)
            .to_string_lossy()
            .into_owned(),
        Err(_) => filename.to_owned(),
    }
}

/// The command line's `User.warn`: the title and the warning, each on its line.
fn stderr_warn(title: &str, warning: &str) {
    eprintln!("{title}\n{warning}");
}

/// The options the report reads in `__init__`.
struct Settings {
    max_generations: i64,
    pgbrk: bool,
    pgbrkenotes: bool,
    fulldate: bool,
    showgender: bool,
    listchildren: bool,
    list_children_spouses: bool,
    includenotes: bool,
    calcageflag: bool,
    dupperson: bool,
    verbose: bool,
    childref: bool,
    addimages: bool,
    inc_names: bool,
    inc_events: bool,
    inc_addr: bool,
    inc_sources: bool,
    inc_srcnotes: bool,
    inc_attrs: bool,
    initial_sosa: i64,
    want_ids: bool,
    other_events: bool,
    place_format: i64,
}

/// `endnotes(obj)`: cite the endnotes for the object, as superscript; "" without an object or without sources.
fn cite(
    bibli: &RefCell<Bibliography>,
    db: &dyn ReadDb,
    locale: &ReportLocale,
    inc_sources: bool,
    obj: Option<&dyn CitationBase>,
) -> Result<String, ReportError> {
    let Some(obj) = obj else {
        return Ok(String::new());
    };
    if !inc_sources {
        return Ok(String::new());
    }
    let txt = endnotes::cite_source(&mut bibli.borrow_mut(), db, obj, locale)?;
    if txt.is_empty() {
        Ok(txt)
    } else {
        Ok(format!("<super>{txt}</super>"))
    }
}

/// `DetAncestorReport`.
struct DetAncestorReport<'a> {
    db: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    s: Settings,
    narrator: Narrator<'a>,
    bibli: &'a RefCell<Bibliography>,
    /// The first error of a citation the narrator asked for, which its callback cannot return.
    cite_error: &'a RefCell<Option<ReportError>>,
    media: &'a MediaFiles<'a>,
    map: BTreeMap<u128, String>,
    gen_handles: HashMap<String, u128>,
    prev_gen_handles: HashMap<String, u128>,
}

impl DetAncestorReport<'_> {
    fn tr(&self, msgid: &str) -> String {
        self.locale.tr(msgid)
    }

    fn endnotes(&self, obj: Option<&dyn CitationBase>) -> Result<String, ReportError> {
        cite(self.bibli, self.db, self.locale, self.s.inc_sources, obj)
    }

    /// A sentence of the narrator, with the error of a citation it made.
    fn narrated(&self, text: Result<String, ReportError>) -> Result<String, ReportError> {
        let text = text?;
        if let Some(err) = self.cite_error.borrow_mut().take() {
            return Err(err);
        }
        Ok(text)
    }

    fn person(&self, handle: &str) -> Result<Person, ReportError> {
        self.db.get_person_from_handle(handle).map_err(report_error)
    }

    fn family(&self, handle: &str) -> Result<Family, ReportError> {
        self.db.get_family_from_handle(handle).map_err(report_error)
    }

    fn display(&self, person: &Person) -> Result<String, ReportError> {
        self.locale
            .name_display
            .display(person)
            .map_err(report_error)
    }

    fn display_name(&self, person: &Person) -> Result<String, ReportError> {
        self.locale
            .name_display
            .display_name(Some(person.get_primary_name()))
            .map_err(report_error)
    }

    fn mark(&self, person: &Person) -> Result<Option<IndexMark>, ReportError> {
        get_person_mark(self.db, Some(person)).map_err(report_error)
    }

    fn alive(&self, person: &Person) -> Result<bool, ReportError> {
        Ok(probably_alive(person, self.db, None, 0, None, None, None)
            .map_err(report_error)?
            .alive)
    }

    /// `_get_date(date)` with full dates, else the year, as Python writes it with `"%s"`; "" for what Python tests as false (an empty string, the year 0).
    fn date_text(&self, date: &saga_date::date::Date) -> String {
        if self.s.fulldate {
            self.locale.get_date(date)
        } else {
            match date.get_year() {
                0 => String::new(),
                year => year.to_string(),
            }
        }
    }

    /// `utils.insert_image(self._db, self.doc, photo, self._user)`.
    fn insert_image(&self, doc: &mut dyn TextDoc, photo: &MediaRef) -> Result<(), ReportError> {
        let media = self
            .db
            .get_media_from_handle(photo.r#ref.as_deref().unwrap_or(""))
            .map_err(report_error)?;
        let filename = (self.media.path_full)(self.db, media.get_path());
        if let Some((title, warning)) =
            insert_image(self.db, doc, photo, &filename, 4.0, 4.0, "", None, "right")
                .map_err(report_error)?
        {
            (self.media.warn)(&title, &warning);
        }
        Ok(())
    }

    /// `apply_filter`: recurse up through the generations.
    fn apply_filter(
        &mut self,
        person_handle: Option<&str>,
        index: u128,
    ) -> Result<(), ReportError> {
        let Some(person_handle) = person_handle.filter(|h| !h.is_empty()) else {
            return Ok(());
        };
        if index >= 2_u128.pow(self.s.max_generations.clamp(0, 127) as u32) {
            return Ok(());
        }
        self.map.insert(index, person_handle.to_owned());

        let person = self.person(person_handle)?;
        if let Some(family_handle) = person.get_main_parents_family_handle() {
            let family = self.family(family_handle)?;
            self.apply_filter(family.get_father_handle().map(String::as_str), index * 2)?;
            self.apply_filter(
                family.get_mother_handle().map(String::as_str),
                index * 2 + 1,
            )?;
        }
        Ok(())
    }

    fn write_report(
        &mut self,
        doc: &mut dyn TextDoc,
        center_person: &Person,
    ) -> Result<(), ReportError> {
        self.apply_filter(center_person.handle.as_deref(), 1)?;

        let mut name = self.display_name(center_person)?;
        if name.is_empty() {
            name = self.tr("Unknown");
        }
        doc.start_paragraph("DAR-Title", None);
        // feature request 2356: avoid genitive form
        let title = self.tr("Ancestral Report for %s").replacen("%s", &name, 1);
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        doc.write_text(&title, Some(&mark), false);
        doc.end_paragraph();

        let mut generation: u32 = 0;

        let keys: Vec<u128> = self.map.keys().copied().collect();
        for key in keys {
            if generation == 0 || key >= 2_u128.pow(generation) {
                if self.s.pgbrk && generation > 0 {
                    doc.page_break();
                }
                doc.start_paragraph("DAR-Generation", None);
                let text =
                    self.tr("Generation %d")
                        .replacen("%d", &(generation + 1).to_string(), 1);
                let mark = IndexMark::new(&text, INDEX_TYPE_TOC, 2);
                doc.write_text(&text, Some(&mark), false);
                doc.end_paragraph();
                generation += 1;
                if self.s.childref {
                    self.prev_gen_handles = self.gen_handles.clone();
                    self.gen_handles.clear();
                }
            }

            let person_handle = self.map[&key].clone();
            let person = self.person(&person_handle)?;
            self.gen_handles.insert(person_handle, key);
            let dupperson = self.write_person(doc, key)?;
            if !dupperson && (self.s.listchildren || self.s.inc_events) {
                for family_handle in person.get_family_handle_list() {
                    let family = self.family(family_handle)?;
                    let mother_handle = family.get_mother_handle();
                    if mother_handle.is_none()
                        || !self.map.values().any(|h| Some(h) == mother_handle)
                        || person.get_gender() == Person::FEMALE
                    {
                        // The second test above also covers the 1. person's mate, which is not an ancestor and as such is not included in the self.map dictionary
                        if self.s.listchildren {
                            self.write_children(doc, &family)?;
                        }
                        if self.s.inc_events {
                            self.write_family_events(doc, &family)?;
                        }
                    }
                }
            }
        }

        if self.s.inc_sources {
            if self.s.pgbrkenotes {
                doc.page_break();
            }
            // it ignores language set for Note type (use locale)
            endnotes::write_endnotes(
                &self.bibli.borrow(),
                self.db,
                doc,
                self.s.inc_srcnotes,
                false,
                self.locale,
            )?;
        }
        Ok(())
    }

    /// `_get_s_s`: returns Sosa-Stradonitz (a.k.a. Kekule or Ahnentafel) number.
    fn get_s_s(&self, key: u128) -> u128 {
        // `int(math.floor(math.log(key, 2)))`, in floating point as Python computes it.
        let generation = ((key as f64).ln() / 2_f64.ln()).floor() as u32;
        let gen_start = 2_u128.pow(generation);
        let new_gen_start = self.s.initial_sosa as u128 * gen_start;
        new_gen_start + (key - gen_start)
    }

    /// `write_more_header`: convenience function.
    fn write_more_header(&self, doc: &mut dyn TextDoc, first: bool, name: &str) -> bool {
        if first {
            doc.start_paragraph("DAR-MoreHeader", None);
            doc.write_text(
                &self
                    .tr("More about %(person_name)s:")
                    .replace("%(person_name)s", name),
                None,
                false,
            );
            doc.end_paragraph();
        }
        false
    }

    /// `%(type)s: %(value)s%(endnotes)s` of an attribute.
    fn attribute_text(&self, attr: &Attribute) -> Result<String, ReportError> {
        // Gramps reads `_BASEMAP[value + 1]` and raises `IndexError` out of the table.
        let attr_name = attr
            .r#type
            .type2base()
            .ok_or_else(|| ReportError::new("list index out of range", ""))?;
        // Translators: needed for French, ignore otherwise
        Ok(self
            .tr("%(type)s: %(value)s%(endnotes)s")
            .replace("%(type)s", &self.tr(&attr_name))
            .replace("%(value)s", &attr.value)
            .replace("%(endnotes)s", &self.endnotes(Some(attr))?))
    }

    /// `write_person`: output birth, death, parentage, marriage and notes information. Returns whether the person is a duplicate.
    fn write_person(&mut self, doc: &mut dyn TextDoc, key: u128) -> Result<bool, ReportError> {
        let person_handle = self.map[&key].clone();
        let person = self.person(&person_handle)?;
        let plist = person.get_media_list();
        self.narrator.set_subject(&person);

        if self.s.addimages && !plist.is_empty() {
            let photo = &plist[0];
            self.insert_image(doc, photo)?;
        }

        doc.start_paragraph("DAR-First-Entry", Some(&format!("{}.", self.get_s_s(key))));

        let mut name = self.display(&person)?;
        if name.is_empty() {
            name = self.tr("Unknown");
        }
        let mark = self.mark(&person)?;

        doc.start_bold();
        if self.s.showgender {
            doc.write_text(&format!("{} ", get_gender_symbol(&person)), None, false);
        }
        doc.write_text(&name, mark.as_ref(), false);
        if name.ends_with('.') {
            doc.write_text_citation(&format!("{} ", self.endnotes(Some(&person))?), None, false);
        } else if !name.is_empty() {
            doc.write_text_citation(&format!("{}. ", self.endnotes(Some(&person))?), None, false);
        }
        doc.end_bold();
        if self.s.want_ids {
            doc.write_text(
                &format!("({}) ", person.gramps_id.as_deref().unwrap_or("")),
                None,
                false,
            );
        }

        if self.s.dupperson {
            // Check for duplicate record (result of distant cousins marrying)
            for (dkey, handle) in &self.map {
                if *dkey >= key {
                    break;
                }
                if self.map[&key] == *handle {
                    doc.write_text(
                        &self
                            .tr("%(name)s is the same person as [%(id_str)s].")
                            .replace("%(name)s", "")
                            .replace("%(id_str)s", &dkey.to_string()),
                        None,
                        false,
                    );
                    doc.end_paragraph();
                    return Ok(true); // Duplicate person
                }
            }
        }

        if !self.s.verbose {
            self.write_parents(doc, &person)?;
        }

        let text = self.narrator.get_born_string();
        let text = self.narrated(text)?;
        if !text.is_empty() {
            doc.write_text_citation(&text, None, false);
        }

        let text = self.narrator.get_baptised_string();
        let text = self.narrated(text)?;
        if !text.is_empty() {
            doc.write_text_citation(&text, None, false);
        }

        let text = self.narrator.get_christened_string();
        let text = self.narrated(text)?;
        if !text.is_empty() {
            doc.write_text_citation(&text, None, false);
        }

        // Write Death and/or Burial text only if not probably alive
        if !self.alive(&person)? {
            let text = self.narrator.get_died_string(self.s.calcageflag);
            let text = self.narrated(text)?;
            if !text.is_empty() {
                doc.write_text_citation(&text, None, false);
            }

            let text = self.narrator.get_buried_string();
            let text = self.narrated(text)?;
            if !text.is_empty() {
                doc.write_text_citation(&text, None, false);
            }
        }

        if self.s.verbose {
            self.write_parents(doc, &person)?;
        }

        if key % 2 == 0 || key == 1 {
            self.write_marriage(doc, &person)?;
        }
        doc.end_paragraph();

        if key == 1 {
            self.write_mate(doc, &person)?;
        }

        let notelist = person.get_note_list();
        if !notelist.is_empty() && self.s.includenotes {
            doc.start_paragraph("DAR-NoteHeader", None);
            // feature request 2356: avoid genitive form
            doc.write_text(
                &self.tr("Notes for %s").replacen("%s", &name, 1),
                None,
                false,
            );
            doc.end_paragraph();
            for notehandle in notelist {
                self.write_note(doc, notehandle, "DAR-Entry")?;
            }
        }

        let mut first = true;
        if self.s.inc_names {
            for alt_name in person.get_alternate_names() {
                first = self.write_more_header(doc, first, &name);
                doc.start_paragraph("DAR-MoreDetails", None);
                let atype = alt_name.get_type().xml_str();
                let text = self
                    .tr("%(type)s: %(value)s%(endnotes)s")
                    .replace("%(type)s", &self.tr(&atype))
                    .replace("%(value)s", &alt_name.get_regular_name())
                    .replace("%(endnotes)s", &self.endnotes(Some(alt_name))?);
                doc.write_text_citation(&text, None, false);
                doc.end_paragraph();
            }
        }

        if self.s.inc_events {
            // The birth and death references are objects of the list: Gramps compares them by identity.
            let birth_index = person.birth_ref_index;
            let death_index = person.death_ref_index;
            for (index, event_ref) in person.get_event_ref_list().iter().enumerate() {
                if event_ref.get_role().value() != EventRoleType::PRIMARY {
                    continue;
                }
                if index as i64 == birth_index || index as i64 == death_index {
                    continue;
                }
                first = self.write_more_header(doc, first, &name);
                self.write_event(doc, event_ref)?;
            }
        }

        if self.s.other_events {
            for event_ref in person.get_event_ref_list() {
                let role = event_ref.get_role().value();
                if role == EventRoleType::PRIMARY || role == EventRoleType::FAMILY {
                    continue;
                }
                first = self.write_more_header(doc, first, &name);
                self.write_event(doc, event_ref)?;
            }
        }

        if self.s.inc_addr {
            for addr in &person.address_list {
                first = self.write_more_header(doc, first, &name);
                doc.start_paragraph("DAR-MoreDetails", None);

                let text = get_address_str(addr);
                doc.write_text(&self.tr("Address: "), None, false);

                let date = self.date_text(addr.get_date_object());

                if !date.is_empty() {
                    // Translators: needed for Arabic, ignore otherwise
                    doc.write_text(&self.tr("%s, ").replacen("%s", &date, 1), None, false);
                }
                doc.write_text(&text, None, false);
                doc.write_text_citation(&self.endnotes(Some(addr))?, None, false);
                doc.end_paragraph();
            }
        }

        if self.s.inc_attrs {
            let attrs = &person.attribute_list;
            if !attrs.is_empty() {
                self.write_more_header(doc, first, &name);
            }
            for attr in attrs {
                doc.start_paragraph("DAR-MoreDetails", None);
                let text = self.attribute_text(attr)?;
                doc.write_text_citation(&text, None, false);
                doc.end_paragraph();
            }
        }

        Ok(false) // Not duplicate person
    }

    /// A note, as `write_styled_note(note.get_styledtext(), note.get_format(), style, contains_html=...)`.
    fn write_note(
        &self,
        doc: &mut dyn TextDoc,
        notehandle: &str,
        style: &str,
    ) -> Result<(), ReportError> {
        let note = self
            .db
            .get_note_from_handle(notehandle)
            .map_err(report_error)?;
        doc.write_styled_note(
            note.get_styledtext(),
            note.format,
            style,
            note.r#type.value() == NoteType::HTML_CODE,
            false,
        );
        Ok(())
    }

    /// `write_event`: write out the event.
    fn write_event(&self, doc: &mut dyn TextDoc, event_ref: &EventRef) -> Result<(), ReportError> {
        let mut text = String::new();
        let event_handle = event_ref.r#ref.as_deref().unwrap_or("");
        let event: Event = self
            .db
            .get_event_from_handle(event_handle)
            .map_err(report_error)?;

        let date = self.date_text(event.get_date_object());

        let place = saga_calc::display_place::displayer()
            .display_event(self.db, Some(&event), self.s.place_format)
            .map_err(report_error)?;

        doc.start_paragraph("DAR-MoreDetails", None);
        if !date.is_empty() && !place.is_empty() {
            // Translators: needed for Arabic, ignore otherwise
            text += &self
                .tr("%(str1)s, %(str2)s")
                .replace("%(str1)s", &date)
                .replace("%(str2)s", &place);
        } else if !date.is_empty() {
            text += &date;
        } else if !place.is_empty() {
            text += &self.tr(&place);
        }

        if !event.get_description().is_empty() {
            if !text.is_empty() {
                text += ". ";
            }
            text += event.get_description();
        }

        text += &self.endnotes(Some(&event))?;

        if !text.is_empty() {
            text += ". ";
        }

        let event_name = self.tr(&event.get_type().xml_str());
        let role = event_ref.get_role();
        let text =
            if role.value() == EventRoleType::PRIMARY || role.value() == EventRoleType::FAMILY {
                // Translators: needed for French, ignore otherwise
                self.tr("%(str1)s: %(str2)s")
                    .replace("%(str1)s", &event_name)
                    .replace("%(str2)s", &text)
            } else {
                let primaries = get_participant_from_event(self.db, event_handle, false)
                    .map_err(report_error)?;
                self.tr("%(event_role)s at %(event_name)s of %(primary_person)s: %(event_text)s")
                    .replace("%(event_role)s", &self.tr(&role.xml_str()))
                    .replace("%(event_name)s", &event_name)
                    .replace("%(primary_person)s", &primaries)
                    .replace("%(event_text)s", &text)
            };

        doc.write_text_citation(&text, None, false);

        if self.s.inc_attrs {
            let mut text = String::new();
            for attr in event.attribute_list.iter().chain(&event_ref.attribute_list) {
                if !text.is_empty() {
                    // Translators: needed for Arabic, ignore otherwise
                    text += &self.tr("; ");
                }
                text += &self.attribute_text(attr)?;
            }
            let text = format!(" {text}");
            doc.write_text_citation(&text, None, false);
        }

        doc.end_paragraph();

        if self.s.includenotes {
            // if the event or event reference has a note attached to it, get the text and format it correctly
            for notehandle in event
                .get_note_list()
                .iter()
                .chain(event_ref.get_note_list())
            {
                self.write_note(doc, notehandle, "DAR-MoreDetails")?;
            }
        }
        Ok(())
    }

    /// `write_parents`: write the parents.
    fn write_parents(&mut self, doc: &mut dyn TextDoc, person: &Person) -> Result<(), ReportError> {
        let Some(family_handle) = person.get_main_parents_family_handle() else {
            return Ok(());
        };
        let family = self.family(family_handle)?;
        let (mother_name, mother_mark) = match super::non_empty(&family.mother_handle) {
            Some(handle) => {
                let mother = self.person(handle)?;
                (self.display_name(&mother)?, self.mark(&mother)?)
            }
            None => (String::new(), None),
        };
        let (father_name, father_mark) = match super::non_empty(&family.father_handle) {
            Some(handle) => {
                let father = self.person(handle)?;
                (self.display_name(&father)?, self.mark(&father)?)
            }
            None => (String::new(), None),
        };

        let text = self.narrator.get_child_string(&father_name, &mother_name);
        let text = self.narrated(text)?;
        if !text.is_empty() {
            doc.write_text(&text, None, false);
            if let Some(father_mark) = &father_mark {
                doc.write_text("", Some(father_mark), false);
            }
            if let Some(mother_mark) = &mother_mark {
                doc.write_text("", Some(mother_mark), false);
            }
        }
        Ok(())
    }

    /// `write_marriage`: output marriage sentence.
    fn write_marriage(
        &mut self,
        doc: &mut dyn TextDoc,
        person: &Person,
    ) -> Result<(), ReportError> {
        let mut is_first = true;
        for family_handle in person.get_family_handle_list() {
            let family = self.family(family_handle)?;
            let spouse_mark = match find_spouse(person, Some(&family)).filter(|h| !h.is_empty()) {
                Some(spouse_handle) => {
                    let spouse = self.person(&spouse_handle)?;
                    self.mark(&spouse)?
                }
                None => None,
            };

            let text = self.narrator.get_married_string(
                &family,
                is_first,
                Some(&self.locale.name_display),
            );
            let text = self.narrated(text)?;
            if !text.is_empty() {
                doc.write_text_citation(&text, spouse_mark.as_ref(), false);
                if self.s.want_ids {
                    doc.write_text(
                        &format!(" ({})", family.gramps_id.as_deref().unwrap_or("")),
                        None,
                        false,
                    );
                }
                is_first = false;
            }
        }
        Ok(())
    }

    /// The name of a parent of a family for its titles: "Unknown" without one.
    fn parent_name(&self, handle: &Option<String>) -> Result<String, ReportError> {
        let name = match super::non_empty(handle) {
            Some(handle) => self.display(&self.person(handle)?)?,
            None => String::new(),
        };
        Ok(if name.is_empty() {
            self.tr("Unknown")
        } else {
            name
        })
    }

    /// `write_children`: list children.
    fn write_children(
        &mut self,
        doc: &mut dyn TextDoc,
        family: &Family,
    ) -> Result<(), ReportError> {
        if family.get_child_ref_list().is_empty() {
            return Ok(());
        }

        let mother_name = self.parent_name(&family.mother_handle)?;
        let father_name = self.parent_name(&family.father_handle)?;

        doc.start_paragraph("DAR-ChildTitle", None);
        doc.write_text(
            &self
                .tr("Children of %(mother_name)s and %(father_name)s")
                .replace("%(father_name)s", &father_name)
                .replace("%(mother_name)s", &mother_name),
            None,
            false,
        );
        doc.end_paragraph();

        for (cnt, child_ref) in (1_i64..).zip(family.get_child_ref_list()) {
            let child_handle = child_ref.r#ref.clone().unwrap_or_default();
            let child = self.person(&child_handle)?;
            let mut child_name = self.display(&child)?;
            if child_name.is_empty() {
                child_name = self.tr("Unknown");
            }
            if self.s.showgender {
                child_name = format!("{} {child_name}", get_gender_symbol(&child));
            }
            let child_mark = self.mark(&child)?;

            if self.s.childref {
                if let Some(&value) = self.prev_gen_handles.get(&child_handle) {
                    child_name += &format!(" [{}]", self.get_s_s(value));
                }
            }

            doc.start_paragraph("DAR-ChildList", Some(&(roman(cnt).to_lowercase() + ".")));

            self.narrator.set_subject(&child);
            if !child_name.is_empty() {
                doc.write_text(&format!("{child_name}. "), child_mark.as_ref(), false);
                if self.s.want_ids {
                    doc.write_text(
                        &format!("({}) ", child.gramps_id.as_deref().unwrap_or("")),
                        None,
                        false,
                    );
                }
            }
            // `get_born_string() or get_christened_string() or get_baptised_string()`: each asked only when the one before is empty.
            let t = self.narrator.get_born_string();
            let mut text = self.narrated(t)?;
            if text.is_empty() {
                let t = self.narrator.get_christened_string();
                text = self.narrated(t)?;
            }
            if text.is_empty() {
                let t = self.narrator.get_baptised_string();
                text = self.narrated(t)?;
            }
            doc.write_text_citation(&text, None, false);
            // Write Death and/or Burial text only if not probably alive
            if !self.alive(&child)? {
                let t = self.narrator.get_died_string(false);
                let mut text = self.narrated(t)?;
                if text.is_empty() {
                    let t = self.narrator.get_buried_string();
                    text = self.narrated(t)?;
                }
                doc.write_text_citation(&text, None, false);
            }
            // if the list_children_spouses option is selected:
            if self.s.list_children_spouses {
                // get the family of the child that contains the spouse of the child.  There may be more than one spouse for each child
                // for the first spouse, this is true. For subsequent spouses, make it false
                let mut is_first_family = true;
                for family_handle in child.get_family_handle_list() {
                    let child_family = self.family(family_handle)?;
                    let t = self.narrator.get_married_string(
                        &child_family,
                        is_first_family,
                        Some(&self.locale.name_display),
                    );
                    let text = self.narrated(t)?;
                    doc.write_text_citation(&text, None, false);
                    is_first_family = false;
                }
            }
            doc.end_paragraph();
        }
        Ok(())
    }

    /// `write_family_events`: write the family events.
    fn write_family_events(
        &mut self,
        doc: &mut dyn TextDoc,
        family: &Family,
    ) -> Result<(), ReportError> {
        if family.get_event_ref_list().is_empty() {
            return Ok(());
        }

        let mother_name = self.parent_name(&family.mother_handle)?;
        let father_name = self.parent_name(&family.father_handle)?;

        let mut first = true;
        for event_ref in family.get_event_ref_list() {
            if first {
                doc.start_paragraph("DAR-MoreHeader", None);
                doc.write_text(
                    &self
                        .tr("More about %(mother_name)s and %(father_name)s:")
                        .replace("%(mother_name)s", &mother_name)
                        .replace("%(father_name)s", &father_name),
                    None,
                    false,
                );
                doc.end_paragraph();
                first = false;
            }
            self.write_event(doc, event_ref)?;
        }
        Ok(())
    }

    /// `write_mate`: output birth, death, parentage, marriage and notes information of the center person's mates.
    ///
    /// As in Gramps, `ind` and `has_info` are kept from one family to the next, and a mate known only by their parents stops the loop before being written.
    fn write_mate(&mut self, doc: &mut dyn TextDoc, person: &Person) -> Result<(), ReportError> {
        let mut ind: Option<Person> = None;
        let mut has_info = false;

        for family_handle in person.get_family_handle_list() {
            let family = self.family(family_handle)?;
            let ind_handle = if person.get_gender() == Person::MALE {
                family.mother_handle.clone()
            } else {
                family.father_handle.clone()
            };
            if let Some(ind_handle) = ind_handle.filter(|h| !h.is_empty()) {
                let mate = self.person(&ind_handle)?;
                for event_ref in mate.get_primary_event_ref_list(&EventRoleType::default()) {
                    let event = self
                        .db
                        .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
                        .map_err(report_error)?;
                    let etype = event.get_type().value();
                    if etype == EventType::BAPTISM
                        || etype == EventType::BURIAL
                        || etype == EventType::BIRTH
                        || etype == EventType::DEATH
                    {
                        has_info = true;
                        break;
                    }
                }
                let mut stop = false;
                if !has_info {
                    if let Some(family_handle) = mate.get_main_parents_family_handle() {
                        let fam = self.family(family_handle)?;
                        if super::non_empty(&fam.mother_handle).is_some()
                            || super::non_empty(&fam.father_handle).is_some()
                        {
                            has_info = true;
                            stop = true;
                        }
                    }
                }
                ind = Some(mate);
                if stop {
                    break;
                }
            }

            if has_info {
                let ind = ind.as_ref().expect("has_info is set with ind");
                doc.start_paragraph("DAR-MoreHeader", None);

                let plist = ind.get_media_list();

                if self.s.addimages && !plist.is_empty() {
                    let photo = &plist[0];
                    self.insert_image(doc, photo)?;
                }

                let mut name = self.display(ind)?;
                if name.is_empty() {
                    name = self.tr("Unknown");
                }
                let mark = self.mark(ind)?;

                if self.s.showgender {
                    name = format!("{} {name}", get_gender_symbol(ind));
                }
                if family.get_relationship().value() == FamilyRelType::MARRIED {
                    doc.write_text(
                        &self.tr("Spouse: %s").replacen("%s", &name, 1),
                        mark.as_ref(),
                        false,
                    );
                } else {
                    doc.write_text(
                        &self.tr("Relationship with: %s").replacen("%s", &name, 1),
                        mark.as_ref(),
                        false,
                    );
                }
                if !name.ends_with('.') {
                    doc.write_text(".", None, false);
                }
                if self.s.want_ids {
                    doc.write_text(
                        &format!(" ({})", ind.gramps_id.as_deref().unwrap_or("")),
                        None,
                        false,
                    );
                }
                doc.write_text_citation(&self.endnotes(Some(ind))?, None, false);
                doc.end_paragraph();

                doc.start_paragraph("DAR-Entry", None);

                self.narrator.set_subject(ind);

                let text = self.narrator.get_born_string();
                let text = self.narrated(text)?;
                if !text.is_empty() {
                    doc.write_text_citation(&text, None, false);
                }

                let text = self.narrator.get_baptised_string();
                let text = self.narrated(text)?;
                if !text.is_empty() {
                    doc.write_text_citation(&text, None, false);
                }

                let text = self.narrator.get_christened_string();
                let text = self.narrated(text)?;
                if !text.is_empty() {
                    doc.write_text_citation(&text, None, false);
                }

                // Write Death and/or Burial text only if not probably alive
                if !self.alive(ind)? {
                    let text = self.narrator.get_died_string(self.s.calcageflag);
                    let text = self.narrated(text)?;
                    if !text.is_empty() {
                        doc.write_text_citation(&text, None, false);
                    }

                    let text = self.narrator.get_buried_string();
                    let text = self.narrated(text)?;
                    if !text.is_empty() {
                        doc.write_text_citation(&text, None, false);
                    }
                }

                let ind = ind.clone();
                self.write_parents(doc, &ind)?;

                doc.end_paragraph();
            }
        }
        Ok(())
    }
}

/// `DetAncestorReport(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats. Images are read from the tree's media path in the process's environment; see [`write_report_with_media`].
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    let media = MediaFiles {
        path_full: &process_media_path_full,
        warn: &stderr_warn,
    };
    write_report_with_media(database, menu, name_formats, doc, &media)
}

/// [`write_report`], with the media files and the warnings of `media`.
pub fn write_report_with_media(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
    media: &MediaFiles,
) -> Result<(), ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = preferences_name_format();
    // `set_locale`, `run_date_format_option`, then the proxies (the living one takes the report's locale), then `run_name_format_option`.
    let llocale = report_locale(&trans, name_formats, name_format).locale;
    stdoptions::with_report_database(database, menu, Some(&llocale), &mut |db| {
        let mut base = ReportBase {
            database: db,
            standalone: false,
            locale: Some(report_locale(&trans, name_formats, name_format)),
        };
        stdoptions::run_date_format_option(&mut base, menu);

        let int = |name: &str| value_of(menu, name).as_int().unwrap_or(0);
        let flag = |name: &str| value_of(menu, name).truth();
        let s = Settings {
            max_generations: int("gen"),
            pgbrk: flag("pagebbg"),
            pgbrkenotes: flag("pageben"),
            fulldate: flag("fulldates"),
            showgender: flag("showgender"),
            listchildren: flag("listc"),
            list_children_spouses: flag("listc_spouses"),
            includenotes: flag("incnotes"),
            calcageflag: flag("computeage"),
            dupperson: flag("omitda"),
            verbose: flag("verbose"),
            childref: flag("desref"),
            addimages: flag("incphotos"),
            inc_names: flag("incnames"),
            inc_events: flag("incevents"),
            inc_addr: flag("incaddresses"),
            inc_sources: flag("incsources"),
            inc_srcnotes: flag("incsrcnotes"),
            inc_attrs: flag("incattrs"),
            initial_sosa: int("initial_sosa"),
            want_ids: flag("inc_id"),
            other_events: flag("incotherevents"),
            place_format: value_of(menu, "place_format").as_int().unwrap_or(-1),
        };
        let use_call = flag("usecall");
        let blankplace = flag("repplace");
        let blankdate = flag("repdate");
        let pid = value_of(menu, "pid").py_str();

        let center_person = db
            .get_person_from_gramps_id(&pid)
            .map_err(report_error)?
            .ok_or_else(|| {
                ReportError::new(
                    &tr("Person %s is not in the Database").replacen("%s", &pid, 1),
                    "",
                )
            })?;

        stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");

        let empty_date = if blankdate { EMPTY_ENTRY } else { "" };
        let empty_place = if blankplace { EMPTY_ENTRY } else { "" };

        let bibli = RefCell::new(Bibliography::new(
            Bibliography::MODE_DATE | Bibliography::MODE_PAGE,
        ));
        let cite_error: RefCell<Option<ReportError>> = RefCell::new(None);
        let inc_sources = s.inc_sources;
        let get_endnote_numbers = |event: Option<&Event>| match cite(
            &bibli,
            db,
            locale,
            inc_sources,
            event.map(|e| e as &dyn CitationBase),
        ) {
            Ok(text) => text,
            Err(err) => {
                cite_error.borrow_mut().get_or_insert(err);
                String::new()
            }
        };

        let narrator = Narrator::new(
            db,
            locale,
            NarratorOptions {
                verbose: s.verbose,
                use_call_name: use_call,
                use_fulldate: s.fulldate,
                empty_date: empty_date.to_owned(),
                empty_place: empty_place.to_owned(),
                place_format: s.place_format,
                get_endnote_numbers: Some(&get_endnote_numbers),
            },
        );

        let mut report = DetAncestorReport {
            db,
            locale,
            s,
            narrator,
            bibli: &bibli,
            cite_error: &cite_error,
            media,
            map: BTreeMap::new(),
            gen_handles: HashMap::new(),
            prev_gen_handles: HashMap::new(),
        };
        report.write_report(doc, &center_person)
    })
}

/// `DetAncestorOptions`.
#[derive(Debug, Clone, Default)]
pub struct DetAncestorOptions;

/// A `BooleanOption` with its help, added to `category`.
fn add_bool(menu: &mut Menu, category: &str, name: &str, label: &str, value: bool, help: &str) {
    let mut option = MenuOption::boolean(&tr(label), value);
    option.set_help(&tr(help));
    menu.add_option(category, name, option);
}

impl OptionsClass for DetAncestorOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        // Report Options
        let category = tr("Report Options");

        let mut pid = MenuOption::person(&tr("Center Person"));
        pid.set_help(&tr("The center person for the report"));
        menu.add_option(&category, "pid", pid);

        let mut start_number = MenuOption::number(
            &tr("Sosa-Stradonitz number"),
            PyValue::Int(1),
            PyValue::Int(1),
            PyValue::Int(16384),
            PyValue::Int(1),
        );
        start_number.set_help(&tr("The Sosa-Stradonitz number of the central person."));
        menu.add_option(&category, "initial_sosa", start_number);

        let mut generations = MenuOption::number(
            &tr("Generations"),
            PyValue::Int(10),
            PyValue::Int(1),
            PyValue::Int(100),
            PyValue::Int(1),
        );
        generations.set_help(&tr("The number of generations to include in the report"));
        menu.add_option(&category, "gen", generations);

        stdoptions::add_gramps_id_option(menu, &category, false);

        add_bool(
            menu,
            &category,
            "pagebbg",
            "Page break between generations",
            false,
            "Whether to start a new page after each generation.",
        );
        add_bool(
            menu,
            &category,
            "pageben",
            "Page break before end notes",
            false,
            "Whether to start a new page before the end notes.",
        );

        let category = tr("Report Options (2)");

        stdoptions::add_name_format_option(menu, &category);
        stdoptions::add_place_format_option(menu, &category);
        stdoptions::add_private_data_option(menu, &category, true);
        stdoptions::add_living_people_option(
            menu,
            &category,
            saga_calc::proxy::living::LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            true,
        );
        stdoptions::add_localization_option(menu, &category);
        stdoptions::add_date_format_option(menu, &category, "trans");

        // Content options
        let category = tr("Content");
        add_bool(
            menu,
            &category,
            "verbose",
            "Use complete sentences",
            true,
            "Whether to use complete sentences or succinct language.",
        );
        add_bool(
            menu,
            &category,
            "fulldates",
            "Use full dates instead of only the year",
            true,
            "Whether to use full dates instead of just year.",
        );
        add_bool(
            menu,
            &category,
            "computeage",
            "Compute death age",
            true,
            "Whether to compute a person's age at death.",
        );
        add_bool(
            menu,
            &category,
            "omitda",
            "Omit duplicate ancestors",
            true,
            "Whether to omit duplicate ancestors.",
        );
        add_bool(
            menu,
            &category,
            "usecall",
            "Use callname for common name",
            false,
            "Whether to use the call name as the first name.",
        );

        // What to include
        let category = tr("Include");
        add_bool(
            menu,
            &category,
            "showgender",
            "Show gender symbol in front of name",
            true,
            "Whether to show gender symbol in front of name.",
        );
        add_bool(
            menu,
            &category,
            "listc",
            "Include children",
            true,
            "Whether to list children.",
        );
        add_bool(
            menu,
            &category,
            "listc_spouses",
            "Include spouses of children",
            false,
            "Whether to list the spouses of the children.",
        );
        add_bool(
            menu,
            &category,
            "incevents",
            "Include events",
            false,
            "Whether to include events.",
        );
        add_bool(
            menu,
            &category,
            "incotherevents",
            "Include other events",
            false,
            "Whether to include other events people participated in.",
        );
        add_bool(
            menu,
            &category,
            "desref",
            "Include descendant reference in child list",
            true,
            "Whether to add descendant references in child list.",
        );
        add_bool(
            menu,
            &category,
            "incphotos",
            "Include Photo/Images from Gallery",
            false,
            "Whether to include images.",
        );

        let category = tr("Include (2)");
        add_bool(
            menu,
            &category,
            "incnotes",
            "Include notes",
            true,
            "Whether to include notes.",
        );
        add_bool(
            menu,
            &category,
            "incsources",
            "Include sources",
            false,
            "Whether to include source references.",
        );
        add_bool(
            menu,
            &category,
            "incsrcnotes",
            "Include sources notes",
            false,
            "Whether to include source notes in the Endnotes section. Only works if Include sources is selected.",
        );
        add_bool(
            menu,
            &category,
            "incattrs",
            "Include attributes",
            false,
            "Whether to include attributes.",
        );
        add_bool(
            menu,
            &category,
            "incaddresses",
            "Include addresses",
            false,
            "Whether to include addresses.",
        );
        add_bool(
            menu,
            &category,
            "incnames",
            "Include alternative names",
            false,
            "Whether to include other names.",
        );

        // How to handle missing information
        let category = tr("Missing information");
        add_bool(
            menu,
            &category,
            "repplace",
            "Replace missing places with ______",
            false,
            "Whether to replace missing Places with blanks.",
        );
        add_bool(
            menu,
            &category,
            "repdate",
            "Replace missing dates with ______",
            false,
            "Whether to replace missing Dates with blanks.",
        );
    }

    /// Make the default output style for the Detailed Ancestral Report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        let mut font = FontStyle::new();
        font.set(Some(FONT_SANS_SERIF), Some(16.0), None, Some(1), None, None);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_header_level(1);
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("DAR-Title", &para);

        let mut font = FontStyle::new();
        font.set(Some(FONT_SANS_SERIF), Some(14.0), Some(1), None, None, None);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_header_level(2);
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for the generation header."));
        default_style.add_paragraph_style("DAR-Generation", &para);

        let mut font = FontStyle::new();
        font.set(
            Some(FONT_SANS_SERIF),
            Some(10.0),
            Some(0),
            Some(1),
            None,
            None,
        );
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_left_margin(1.0); // in centimeters
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for the children list title."));
        default_style.add_paragraph_style("DAR-ChildTitle", &para);

        let mut font = FontStyle::new();
        font.set(None, Some(10.0), None, None, None, None);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set(ParaSet {
            first_indent: Some(-0.75),
            lmargin: Some(1.75),
            ..ParaSet::default()
        });
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for the text related to the children."));
        default_style.add_paragraph_style("DAR-ChildList", &para);

        let mut font = FontStyle::new();
        font.set(
            Some(FONT_SANS_SERIF),
            Some(10.0),
            Some(0),
            Some(1),
            None,
            None,
        );
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set(ParaSet {
            first_indent: Some(0.0),
            lmargin: Some(1.0),
            ..ParaSet::default()
        });
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for the note header."));
        default_style.add_paragraph_style("DAR-NoteHeader", &para);

        let mut para = ParagraphStyle::new();
        para.set(ParaSet {
            lmargin: Some(1.0),
            ..ParaSet::default()
        });
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The basic style used for the text display."));
        default_style.add_paragraph_style("DAR-Entry", &para);

        let mut para = ParagraphStyle::new();
        para.set(ParaSet {
            first_indent: Some(-1.0),
            lmargin: Some(1.0),
            ..ParaSet::default()
        });
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for first level headings."));
        default_style.add_paragraph_style("DAR-First-Entry", &para);

        let mut font = FontStyle::new();
        font.set(Some(FONT_SANS_SERIF), Some(10.0), None, Some(1), None, None);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set(ParaSet {
            first_indent: Some(0.0),
            lmargin: Some(1.0),
            ..ParaSet::default()
        });
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for second level headings."));
        default_style.add_paragraph_style("DAR-MoreHeader", &para);

        let mut font = FontStyle::new();
        font.set(Some(FONT_SERIF), Some(10.0), None, None, None, None);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set(ParaSet {
            first_indent: Some(0.0),
            lmargin: Some(1.0),
            ..ParaSet::default()
        });
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for details."));
        default_style.add_paragraph_style("DAR-MoreDetails", &para);

        endnotes::add_endnote_styles(default_style);
    }
}
