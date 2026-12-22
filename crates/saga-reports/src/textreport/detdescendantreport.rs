//! Port of gramps/plugins/textreport/detdescendantreport.py: the Detailed Descendant Report, the descendants of a person told in sentences, by generation or by lineage, numbered by the Henry, Modified Henry, d'Aboville or Record (Modified Register) system, with their spouses, children, events, notes, attributes, addresses and endnotes.
//!
//! Deviations (`port/notes.md`, M8): `CacheProxyDb` is left out (a cache that changes nothing a report sees); the warning of a photograph whose file does not exist (`user.warn`) is dropped, the photograph being left out as in Gramps; where Gramps raises (`AttributeError` for an unknown numbering or structure, `IndexError` past the 35th child in Henry numbering), Saga returns a `ReportError`.

use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};

use saga_calc::alive::probably_alive;
use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::display_place::displayer as place_displayer;
use saga_calc::pyvalue::PyValue;
use saga_db::file::{FileEnv, expand_media_path, isabs, join};
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::grampstype::GrampsType;
use saga_model::notetype::NoteType;
use saga_model::person::Person;

use super::{non_empty, preferences_name_format, value_of};
use crate::docgen::paragraphstyle::ParaSet;
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{
    FONT_SANS_SERIF, FONT_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet,
};
use crate::drawreport::ancestortree::report_error;
use crate::libs::libnarrate::{Narrator, NarratorOptions, percent_format};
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
/// `HENRY`.
const HENRY: &str = "123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

/// The report's `endnotes(obj)`: the citation numbers of an object as `<super>` text, "" without an object or when sources are not included.
type Endnotes<'a> = &'a dyn Fn(Option<&dyn CitationBase>) -> Result<String, ReportError>;

/// `media_path_full(database, filename)` of gramps/gen/utils/file.py on the report's database: the full name of a media file, unchanged when it is a URL or absolute, else under the tree's media path expanded in `env`.
fn media_path_full(database: &dyn ReadDb, filename: &str, env: &FileEnv) -> String {
    if filename.starts_with("http://") || filename.starts_with("https://") || isabs(filename) {
        return filename.to_owned();
    }
    let base =
        expand_media_path(database.get_mediapath().as_deref(), None, env).unwrap_or_default();
    join(&[&base, filename])
}

/// A date of the report: the full date, or the year (Python's `0` is false, here "").
fn date_text(locale: &ReportLocale, fulldate: bool, date: &saga_date::date::Date) -> String {
    if fulldate {
        locale.get_date(date)
    } else {
        match date.get_year() {
            0 => String::new(),
            year => year.to_string(),
        }
    }
}

/// `DetDescendantReport`.
struct DetDescendantReport<'a> {
    db: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    narrator: Narrator<'a>,
    endnotes: Endnotes<'a>,
    env: &'a FileEnv,

    max_generations: i64,
    pgbrk: bool,
    fulldate: bool,
    showgender: bool,
    listchildren: bool,
    list_children_spouses: bool,
    inc_notes: bool,
    calcageflag: bool,
    verbose: bool,
    numbering: String,
    childref: bool,
    addimages: bool,
    structure: String,
    inc_names: bool,
    inc_events: bool,
    inc_addr: bool,
    inc_mates: bool,
    inc_attrs: bool,
    inc_paths: bool,
    inc_ssign: bool,
    inc_materef: bool,
    want_ids: bool,
    place_format: i64,

    center_person: Person,
    map: BTreeMap<i64, String>,
    gen_handles: HashMap<String, i64>,
    prev_gen_handles: HashMap<String, i64>,
    gen_keys: Vec<Vec<i64>>,
    dnumber: HashMap<String, String>,
    dmates: HashMap<String, String>,
    numbers_printed: Vec<String>,
}

impl DetDescendantReport<'_> {
    /// `self._(msgid)`.
    fn tr(&self, msgid: &str) -> String {
        self.locale.tr(msgid)
    }

    /// `self._(msgid) % {...}`.
    fn trf(&self, msgid: &str, values: &[(&str, &str)]) -> Result<String, ReportError> {
        percent_format(&self.tr(msgid), values)
    }

    fn person(&self, handle: &str) -> Result<Person, ReportError> {
        self.db.get_person_from_handle(handle).map_err(report_error)
    }

    fn family(&self, handle: &str) -> Result<Family, ReportError> {
        self.db.get_family_from_handle(handle).map_err(report_error)
    }

    /// `self._name_display.display(person)`, "Unknown" when empty.
    fn display_or_unknown(&self, person: &Person) -> Result<String, ReportError> {
        let name = self
            .locale
            .name_display
            .display(person)
            .map_err(report_error)?;
        Ok(if name.is_empty() {
            self.tr("Unknown")
        } else {
            name
        })
    }

    /// `self._name_display.display_name(person.get_primary_name())`.
    fn display_name(&self, person: &Person) -> Result<String, ReportError> {
        self.locale
            .name_display
            .display_name(Some(person.get_primary_name()))
            .map_err(report_error)
    }

    fn endnotes(&self, obj: &dyn CitationBase) -> Result<String, ReportError> {
        (self.endnotes)(Some(obj))
    }

    /// The children of a person's families, in order.
    fn children_of(&self, person: &Person) -> Result<Vec<String>, ReportError> {
        let mut children = Vec::new();
        for family_handle in person.get_family_handle_list() {
            let family = self.family(family_handle)?;
            for child_ref in family.get_child_ref_list() {
                children.push(child_ref.r#ref.clone().unwrap_or_default());
            }
        }
        Ok(children)
    }

    /// `max(self.map)`.
    fn max_key(&self) -> i64 {
        self.map.keys().next_back().copied().unwrap_or(0)
    }

    /// The part common to the filters: `self.map[index]` and `self.gen_keys`.
    fn add_to_generation(&mut self, person_handle: &str, index: i64, cur_gen: i64) {
        self.map.insert(index, person_handle.to_owned());
        if (self.gen_keys.len() as i64) < cur_gen {
            self.gen_keys.push(vec![index]);
        } else {
            self.gen_keys[(cur_gen - 1) as usize].push(index);
        }
    }

    /// `apply_henry_filter`: filter for Henry numbering.
    fn apply_henry_filter(
        &mut self,
        person_handle: &str,
        index: i64,
        pid: &str,
        cur_gen: i64,
    ) -> Result<(), ReportError> {
        if person_handle.is_empty() || cur_gen > self.max_generations {
            return Ok(());
        }
        match self.dnumber.get_mut(person_handle) {
            Some(number) => {
                if number.as_str() > pid {
                    *number = pid.to_owned();
                }
            }
            None => {
                self.dnumber
                    .insert(person_handle.to_owned(), pid.to_owned());
            }
        }
        self.add_to_generation(person_handle, index, cur_gen);

        let person = self.person(person_handle)?;
        for (index, child) in self.children_of(&person)?.into_iter().enumerate() {
            let ix = self.max_key();
            // Gramps raises `IndexError` past the last character.
            let letter = HENRY
                .get(index..index + 1)
                .ok_or_else(|| ReportError::new("string index out of range", ""))?;
            self.apply_henry_filter(&child, ix + 1, &format!("{pid}{letter}"), cur_gen + 1)?;
        }
        Ok(())
    }

    /// `apply_mhenry_filter`: filter for Modified Henry numbering. As in Gramps, the children are numbered by `apply_henry_filter`.
    fn apply_mhenry_filter(
        &mut self,
        person_handle: &str,
        index: i64,
        pid: &str,
        cur_gen: i64,
    ) -> Result<(), ReportError> {
        if person_handle.is_empty() || cur_gen > self.max_generations {
            return Ok(());
        }
        self.dnumber
            .insert(person_handle.to_owned(), pid.to_owned());
        self.add_to_generation(person_handle, index, cur_gen);

        let person = self.person(person_handle)?;
        for (index, child) in (1_i64..).zip(self.children_of(&person)?) {
            let ix = self.max_key();
            // `mhenry()`
            let mhenry = if index < 10 {
                index.to_string()
            } else {
                format!("({index})")
            };
            self.apply_henry_filter(&child, ix + 1, &format!("{pid}{mhenry}"), cur_gen + 1)?;
        }
        Ok(())
    }

    /// `apply_daboville_filter`: filter for d'Aboville numbering.
    fn apply_daboville_filter(
        &mut self,
        person_handle: &str,
        index: i64,
        pid: &str,
        cur_gen: i64,
    ) -> Result<(), ReportError> {
        if person_handle.is_empty() || cur_gen > self.max_generations {
            return Ok(());
        }
        self.dnumber
            .insert(person_handle.to_owned(), pid.to_owned());
        self.add_to_generation(person_handle, index, cur_gen);

        let person = self.person(person_handle)?;
        for (index, child) in (1_i64..).zip(self.children_of(&person)?) {
            let ix = self.max_key();
            self.apply_daboville_filter(&child, ix + 1, &format!("{pid}.{index}"), cur_gen + 1)?;
        }
        Ok(())
    }

    /// `apply_mod_reg_filter_aux`: filter for Record-style (Modified Register) numbering.
    fn apply_mod_reg_filter_aux(
        &mut self,
        person_handle: &str,
        index: i64,
        cur_gen: i64,
    ) -> Result<(), ReportError> {
        if person_handle.is_empty() || cur_gen > self.max_generations {
            return Ok(());
        }
        self.add_to_generation(person_handle, index, cur_gen);

        let person = self.person(person_handle)?;
        for child in self.children_of(&person)? {
            let ix = self.max_key();
            self.apply_mod_reg_filter_aux(&child, ix + 1, cur_gen + 1)?;
        }
        Ok(())
    }

    /// `apply_mod_reg_filter`: entry filter for Record-style (Modified Register) numbering.
    fn apply_mod_reg_filter(&mut self, person_handle: &str) -> Result<(), ReportError> {
        self.apply_mod_reg_filter_aux(person_handle, 1, 1)?;
        let mut mod_reg_number = 1_i64;
        for keys in self.gen_keys.clone() {
            for key in keys {
                let person_handle = self.map[&key].clone();
                if let Entry::Vacant(entry) = self.dnumber.entry(person_handle) {
                    entry.insert(mod_reg_number.to_string());
                    mod_reg_number += 1;
                }
            }
        }
        Ok(())
    }

    /// `write_report`, up to the endnotes.
    fn write_report(&mut self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let center = self.center_person.handle.clone().unwrap_or_default();
        match self.numbering.as_str() {
            "Henry" => self.apply_henry_filter(&center, 1, "1", 1)?,
            "Modified Henry" => self.apply_mhenry_filter(&center, 1, "1", 1)?,
            "d'Aboville" => self.apply_daboville_filter(&center, 1, "1", 1)?,
            "Record (Modified Register)" => self.apply_mod_reg_filter(&center)?,
            // Gramps raises `AttributeError`.
            other => {
                return Err(ReportError::new(
                    &format!("no such numbering: '{other}'"),
                    "",
                ));
            }
        }

        let mut name = self.display_name(&self.center_person)?;
        if name.is_empty() {
            name = self.tr("Unknown");
        }

        doc.start_paragraph("DDR-Title", None);

        // feature request 2356: avoid genitive form
        let title = self.trf(
            "Descendant Report for %(person_name)s",
            &[("person_name", &name)],
        )?;
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        doc.write_text(&title, Some(&mark), false);
        doc.end_paragraph();

        self.numbers_printed = Vec::new();

        match self.structure.as_str() {
            "by generation" => {
                for (generation, gen_keys) in self.gen_keys.clone().into_iter().enumerate() {
                    if self.pgbrk && generation > 0 {
                        doc.page_break();
                    }
                    doc.start_paragraph("DDR-Generation", None);
                    let text =
                        self.tr("Generation %d")
                            .replacen("%d", &(generation + 1).to_string(), 1);
                    let mark = IndexMark::new(&text, INDEX_TYPE_TOC, 2);
                    doc.write_text(&text, Some(&mark), false);
                    doc.end_paragraph();
                    if self.childref {
                        self.prev_gen_handles = self.gen_handles.clone();
                        self.gen_handles.clear();
                    }
                    for key in gen_keys {
                        let person_handle = self.map[&key].clone();
                        self.gen_handles.insert(person_handle, key);
                        self.write_person(doc, key)?;
                    }
                }
            }
            "by lineage" => {
                let keys: Vec<i64> = self.map.keys().copied().collect();
                for key in keys {
                    self.write_person(doc, key)?;
                }
            }
            // Gramps raises `AttributeError`.
            other => {
                return Err(ReportError::new(
                    &format!("no such structure: '{other}'"),
                    "",
                ));
            }
        }
        Ok(())
    }

    /// `write_path`: determine the path of the person.
    fn write_path(&self, doc: &mut dyn TextDoc, person: &Person) -> Result<(), ReportError> {
        let mut path = Vec::new();
        let mut person = person.clone();
        // person changes in the loop
        while let Some(family_handle) = person
            .get_main_parents_family_handle()
            .filter(|h| !h.is_empty())
            .cloned()
        {
            let family = self.family(&family_handle)?;
            let mother_handle = non_empty(&family.mother_handle).cloned();
            let father_handle = non_empty(&family.father_handle).cloned();
            match (mother_handle, father_handle) {
                (Some(mother), _) if self.dnumber.contains_key(&mother) => {
                    person = self.person(&mother)?;
                    path.push(self.display_name(&person)?);
                }
                (_, Some(father)) if self.dnumber.contains_key(&father) => {
                    person = self.person(&father)?;
                    path.push(self.display_name(&person)?);
                }
                _ => break,
            }
        }

        let mut index = path.len();

        if index > 0 {
            doc.write_text("(", None, false);
        }

        for name in &path {
            if index == 1 {
                doc.write_text(&format!("{name}-{index}) "), None, false);
            } else {
                // Translators: needed for Arabic, ignore otherwise
                doc.write_text(&format!("{name}-{index}{}", self.tr("; ")), None, false);
            }
            index -= 1;
        }
        Ok(())
    }

    /// `write_person`: output birth, death, parentage, marriage and notes information.
    fn write_person(&mut self, doc: &mut dyn TextDoc, key: i64) -> Result<(), ReportError> {
        let person_handle = self.map[&key].clone();
        let person = self.person(&person_handle)?;

        let val = self.dnumber[&person_handle].clone();

        if self.numbers_printed.contains(&val) {
            return Ok(());
        }
        self.numbers_printed.push(val.clone());

        doc.start_paragraph("DDR-First-Entry", Some(&format!("{val}.")));

        let name = self.display_or_unknown(&person)?;
        let mark = get_person_mark(self.db, Some(&person)).map_err(report_error)?;

        doc.start_bold();
        if self.showgender {
            doc.write_text(&format!("{} ", get_gender_symbol(&person)), None, false);
        }
        doc.write_text(&name, mark.as_ref(), false);
        if name.ends_with('.') {
            doc.write_text_citation(&format!("{} ", self.endnotes(&person)?), None, false);
        } else if !name.is_empty() {
            doc.write_text_citation(&format!("{}. ", self.endnotes(&person)?), None, false);
        }
        doc.end_bold();
        if self.want_ids {
            doc.write_text(
                &format!("({})", person.gramps_id.as_deref().unwrap_or("")),
                None,
                false,
            );
        }

        if self.inc_paths {
            self.write_path(doc, &person)?;
        }

        doc.end_paragraph();

        self.write_person_info(doc, &person)?;

        if self.inc_mates
            || self.listchildren
            || self.inc_notes
            || self.inc_events
            || self.inc_attrs
        {
            for family_handle in person.get_family_handle_list() {
                let family = self.family(family_handle)?;
                if self.inc_mates {
                    self.write_mate(doc, &person, &family)?;
                }
                if self.listchildren {
                    self.write_children(doc, &family)?;
                }
                if self.inc_notes {
                    self.write_family_notes(doc, &family)?;
                }
                let mut first = true;
                if self.inc_events {
                    first = self.write_family_events(doc, &family)?;
                }
                if self.inc_attrs {
                    self.write_family_attrs(doc, &family, first)?;
                }
            }
        }
        Ok(())
    }

    /// `write_event`: write out the details of an event.
    fn write_event(&self, doc: &mut dyn TextDoc, event_ref: &EventRef) -> Result<(), ReportError> {
        let mut text = String::new();
        let event: Event = self
            .db
            .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
            .map_err(report_error)?;

        let date = date_text(self.locale, self.fulldate, event.get_date_object());

        let place = place_displayer()
            .display_event(self.db, Some(&event), self.place_format)
            .map_err(report_error)?;

        doc.start_paragraph("DDR-MoreDetails", None);
        let event_name = event.get_type().xml_str();
        if !date.is_empty() && !place.is_empty() {
            // Translators: needed for Arabic, ignore otherwise
            text += &self.trf("%(str1)s, %(str2)s", &[("str1", &date), ("str2", &place)])?;
        } else if !date.is_empty() {
            text += &date;
        } else if !place.is_empty() {
            text += &self.tr(&place);
        }

        if !event.description.is_empty() {
            if !text.is_empty() {
                text += ". ";
            }
            text += &event.description;
        }

        text += &self.endnotes(&event)?;

        if !text.is_empty() {
            text += ". ";
        }

        // Translators: needed for French, ignore otherwise
        let text = self.trf(
            "%(str1)s: %(str2)s",
            &[("str1", &self.tr(&event_name)), ("str2", &text)],
        )?;

        doc.write_text_citation(&text, None, false);

        if self.inc_attrs {
            let mut text = String::new();
            // we don't want to modify cached original
            for attr in event.attribute_list.iter().chain(&event_ref.attribute_list) {
                if !text.is_empty() {
                    // Translators: needed for Arabic, ignore otherwise
                    text += &self.tr("; ");
                }
                let attr_name = attr.r#type.type2base().unwrap_or_default();
                // Translators: needed for French, ignore otherwise
                text += &self.trf(
                    "%(type)s: %(value)s%(endnotes)s",
                    &[
                        ("type", &self.tr(&attr_name)),
                        ("value", &attr.value),
                        ("endnotes", &self.endnotes(attr)?),
                    ],
                )?;
            }
            let text = format!(" {text}");
            doc.write_text_citation(&text, None, false);
        }

        doc.end_paragraph();

        if self.inc_notes {
            // if the event or event reference has a note attached to it, get the text and format it correctly
            for notehandle in event.note_list.iter().chain(&event_ref.note_list) {
                let note = self
                    .db
                    .get_note_from_handle(notehandle)
                    .map_err(report_error)?;
                doc.write_styled_note(
                    note.get_styledtext(),
                    note.format,
                    "DDR-MoreDetails",
                    note.r#type.value() == NoteType::HTML_CODE,
                    false,
                );
            }
        }
        Ok(())
    }

    /// `__write_parents`: write out the main parents of a person.
    fn write_parents(&mut self, doc: &mut dyn TextDoc, person: &Person) -> Result<(), ReportError> {
        let Some(family_handle) = person
            .get_main_parents_family_handle()
            .filter(|h| !h.is_empty())
            .cloned()
        else {
            return Ok(());
        };
        let family = self.family(&family_handle)?;
        let (mother_name, mother_mark) = match non_empty(&family.mother_handle) {
            Some(handle) => {
                let mother = self.person(handle)?;
                (
                    self.display_name(&mother)?,
                    get_person_mark(self.db, Some(&mother)).map_err(report_error)?,
                )
            }
            None => (String::new(), None),
        };
        let (father_name, father_mark) = match non_empty(&family.father_handle) {
            Some(handle) => {
                let father = self.person(handle)?;
                (
                    self.display_name(&father)?,
                    get_person_mark(self.db, Some(&father)).map_err(report_error)?,
                )
            }
            None => (String::new(), None),
        };
        let text = self.narrator.get_child_string(&father_name, &mother_name)?;
        if !text.is_empty() {
            doc.write_text(&text, None, false);
            if let Some(mark) = &father_mark {
                doc.write_text("", Some(mark), false);
            }
            if let Some(mark) = &mother_mark {
                doc.write_text("", Some(mark), false);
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
            let spouse_mark = match find_spouse(person, Some(&family)) {
                Some(spouse_handle) => {
                    let spouse = self.person(&spouse_handle)?;
                    get_person_mark(self.db, Some(&spouse)).map_err(report_error)?
                }
                None => None,
            };

            let text = self.narrator.get_married_string(
                &family,
                is_first,
                Some(&self.locale.name_display),
            )?;
            if !text.is_empty() {
                doc.write_text_citation(&text, spouse_mark.as_ref(), false);
                if self.want_ids {
                    doc.write_text(
                        &format!("({})", family.gramps_id.as_deref().unwrap_or("")),
                        None,
                        false,
                    );
                }
                is_first = false;
            }
        }
        Ok(())
    }

    /// `__write_mate`: write information about the person's spouse/mate.
    fn write_mate(
        &mut self,
        doc: &mut dyn TextDoc,
        person: &Person,
        family: &Family,
    ) -> Result<(), ReportError> {
        let mate_handle = if person.get_gender() == Person::MALE {
            non_empty(&family.mother_handle).cloned()
        } else {
            non_empty(&family.father_handle).cloned()
        };

        let Some(mate_handle) = mate_handle else {
            return Ok(());
        };
        let mate = self.person(&mate_handle)?;

        doc.start_paragraph("DDR-MoreHeader", None);
        let mut name = self.display_or_unknown(&mate)?;
        if self.showgender {
            name = format!("{} {name}", get_gender_symbol(&mate));
        }
        let mark = get_person_mark(self.db, Some(&mate)).map_err(report_error)?;
        let label = if family.get_relationship().value() == FamilyRelType::MARRIED {
            self.tr("Spouse: %s")
        } else {
            self.tr("Relationship with: %s")
        };
        doc.write_text(&label.replacen("%s", &name, 1), mark.as_ref(), false);
        if !name.ends_with('.') {
            doc.write_text(".", None, false);
        }
        doc.write_text_citation(&self.endnotes(&mate)?, None, false);
        if self.want_ids {
            doc.write_text(
                &format!(" ({})", mate.gramps_id.as_deref().unwrap_or("")),
                None,
                false,
            );
        }
        doc.end_paragraph();

        if !self.inc_materef {
            // Don't want to just print reference
            self.write_person_info(doc, &mate)?;
        } else if let Some(number) = self.dnumber.get(&mate_handle) {
            // Check to see if we've married a cousin
            doc.start_paragraph("DDR-MoreDetails", None);
            let text = self.trf(
                "Ref: %(number)s. %(name)s",
                &[("number", number), ("name", &name)],
            )?;
            doc.write_text_citation(&text, None, false);
            doc.end_paragraph();
        } else {
            self.dmates
                .insert(mate_handle, person.handle.clone().unwrap_or_default());
            self.write_person_info(doc, &mate)?;
        }
        Ok(())
    }

    /// `__get_mate_names`: the names of the parents in a family, mother first.
    fn get_mate_names(&self, family: &Family) -> Result<(String, String), ReportError> {
        let mother_name = match non_empty(&family.mother_handle) {
            Some(handle) => self.display_or_unknown(&self.person(handle)?)?,
            None => self.tr("Unknown"),
        };
        let father_name = match non_empty(&family.father_handle) {
            Some(handle) => self.display_or_unknown(&self.person(handle)?)?,
            None => self.tr("Unknown"),
        };
        Ok((mother_name, father_name))
    }

    /// `__write_children`: list the children for the given family.
    fn write_children(
        &mut self,
        doc: &mut dyn TextDoc,
        family: &Family,
    ) -> Result<(), ReportError> {
        if family.get_child_ref_list().is_empty() {
            return Ok(());
        }

        let (mother_name, father_name) = self.get_mate_names(family)?;

        doc.start_paragraph("DDR-ChildTitle", None);
        doc.write_text(
            &self.trf(
                "Children of %(mother_name)s and %(father_name)s",
                &[("father_name", &father_name), ("mother_name", &mother_name)],
            )?,
            None,
            false,
        );
        doc.end_paragraph();

        for (cnt, child_ref) in (1_i64..).zip(family.get_child_ref_list()) {
            let child_handle = child_ref.r#ref.clone().unwrap_or_default();
            let child = self.person(&child_handle)?;
            let mut child_name = self.display_or_unknown(&child)?;
            if self.showgender {
                child_name = format!("{} {child_name}", get_gender_symbol(&child));
            }
            let child_mark = get_person_mark(self.db, Some(&child)).map_err(report_error)?;

            if self.childref
                && let Some(value) = self.prev_gen_handles.get(&child_handle)
            {
                child_name += &format!(" [{value}]");
            }

            let prefix = if self.inc_ssign {
                let mut prefix = " ";
                for family_handle in child.get_family_handle_list() {
                    let family = self.family(family_handle)?;
                    if !family.get_child_ref_list().is_empty() {
                        prefix = "+ ";
                        break;
                    }
                }
                prefix
            } else {
                ""
            };

            let numeral = roman(cnt).to_lowercase();
            match self.dnumber.get(&child_handle) {
                Some(number) => doc.start_paragraph(
                    "DDR-ChildList",
                    Some(&format!("{prefix}{number} {numeral}.")),
                ),
                None => doc.start_paragraph("DDR-ChildList", Some(&format!("{prefix}{numeral}."))),
            }

            doc.write_text(&format!("{child_name}. "), child_mark.as_ref(), false);
            if self.want_ids {
                doc.write_text(
                    &format!("({}) ", child.gramps_id.as_deref().unwrap_or("")),
                    None,
                    false,
                );
            }
            self.narrator.set_subject(&child);
            let mut text = self.narrator.get_born_string()?;
            if text.is_empty() {
                text = self.narrator.get_christened_string()?;
            }
            if text.is_empty() {
                text = self.narrator.get_baptised_string()?;
            }
            doc.write_text_citation(&text, None, false);
            // Write Death and/or Burial text only if not probably alive
            if !self.probably_alive(&child)? {
                let mut text = self.narrator.get_died_string(false)?;
                if text.is_empty() {
                    text = self.narrator.get_buried_string()?;
                }
                doc.write_text_citation(&text, None, false);
            }
            // if the list_children_spouses option is selected:
            if self.list_children_spouses {
                // get the family of the child that contains the spouse of the child. There may be more than one spouse for each child. For the first spouse, this is true. For subsequent spouses, make it false
                let mut is_first_family = true;
                for family_handle in child.get_family_handle_list() {
                    let child_family = self.family(family_handle)?;
                    let text = self.narrator.get_married_string(
                        &child_family,
                        is_first_family,
                        Some(&self.locale.name_display),
                    )?;
                    doc.write_text_citation(&text, None, false);
                    is_first_family = false;
                }
            }
            doc.end_paragraph();
        }
        Ok(())
    }

    /// `probably_alive(person, self.database)`.
    fn probably_alive(&self, person: &Person) -> Result<bool, ReportError> {
        Ok(probably_alive(person, self.db, None, 0, None, None, None)
            .map_err(report_error)?
            .alive)
    }

    /// `__write_family_notes`: write the notes for the given family.
    fn write_family_notes(
        &self,
        doc: &mut dyn TextDoc,
        family: &Family,
    ) -> Result<(), ReportError> {
        if family.note_list.is_empty() {
            return Ok(());
        }
        let (mother_name, father_name) = self.get_mate_names(family)?;

        doc.start_paragraph("DDR-NoteHeader", None);
        doc.write_text(
            &self.trf(
                "Notes for %(mother_name)s and %(father_name)s:",
                &[("mother_name", &mother_name), ("father_name", &father_name)],
            )?,
            None,
            false,
        );
        doc.end_paragraph();
        for notehandle in &family.note_list {
            let note = self
                .db
                .get_note_from_handle(notehandle)
                .map_err(report_error)?;
            doc.write_styled_note(
                note.get_styledtext(),
                note.format,
                "DDR-Entry",
                false,
                false,
            );
        }
        Ok(())
    }

    /// `__write_family_events`: list the events for the given family. `false` for a family without events, where Gramps returns `None`.
    fn write_family_events(
        &self,
        doc: &mut dyn TextDoc,
        family: &Family,
    ) -> Result<bool, ReportError> {
        if family.event_ref_list.is_empty() {
            return Ok(false);
        }

        let (mother_name, father_name) = self.get_mate_names(family)?;

        let mut first = true;
        for event_ref in &family.event_ref_list {
            if first {
                doc.start_paragraph("DDR-MoreHeader", None);
                doc.write_text(
                    &self.trf(
                        "More about %(mother_name)s and %(father_name)s:",
                        &[("mother_name", &mother_name), ("father_name", &father_name)],
                    )?,
                    None,
                    false,
                );
                doc.end_paragraph();
                first = false;
            }
            self.write_event(doc, event_ref)?;
        }
        Ok(first)
    }

    /// `__write_family_attrs`: list the attributes for the given family.
    fn write_family_attrs(
        &self,
        doc: &mut dyn TextDoc,
        family: &Family,
        first: bool,
    ) -> Result<(), ReportError> {
        let attrs = &family.attribute_list;

        if first && !attrs.is_empty() {
            let (mother_name, father_name) = self.get_mate_names(family)?;

            doc.start_paragraph("DDR-MoreHeader", None);
            doc.write_text(
                &self.trf(
                    "More about %(mother_name)s and %(father_name)s:",
                    &[("mother_name", &mother_name), ("father_name", &father_name)],
                )?,
                None,
                false,
            );
            doc.end_paragraph();
        }

        for attr in attrs {
            doc.start_paragraph("DDR-MoreDetails", None);
            let attr_name = attr.r#type.xml_str();
            let text = self.trf(
                "%(type)s: %(value)s%(endnotes)s",
                &[
                    ("type", &self.tr(&attr_name)),
                    ("value", &attr.value),
                    ("endnotes", &self.endnotes(attr)?),
                ],
            )?;
            doc.write_text_citation(&text, None, false);
            doc.end_paragraph();

            if self.inc_notes {
                // if the attr or attr reference has a note attached to it, get the text and format it correctly
                for notehandle in &attr.note_list {
                    let note = self
                        .db
                        .get_note_from_handle(notehandle)
                        .map_err(report_error)?;
                    doc.write_styled_note(
                        note.get_styledtext(),
                        note.format,
                        "DDR-MoreDetails",
                        false,
                        false,
                    );
                }
            }
        }
        Ok(())
    }

    /// The "More about" header, written before the first detail of a person.
    fn more_about(
        &self,
        doc: &mut dyn TextDoc,
        first: &mut bool,
        name: &str,
    ) -> Result<(), ReportError> {
        if *first {
            doc.start_paragraph("DDR-MoreHeader", None);
            doc.write_text(
                &self.trf("More about %(person_name)s:", &[("person_name", name)])?,
                None,
                false,
            );
            doc.end_paragraph();
            *first = false;
        }
        Ok(())
    }

    /// `write_person_info`: write out all the person's information.
    fn write_person_info(
        &mut self,
        doc: &mut dyn TextDoc,
        person: &Person,
    ) -> Result<(), ReportError> {
        let name = self.display_or_unknown(person)?;
        self.narrator.set_subject(person);

        if self.addimages
            && let Some(photo) = person.media_list.first()
        {
            let media = self
                .db
                .get_media_from_handle(photo.r#ref.as_deref().unwrap_or(""))
                .map_err(report_error)?;
            let filename = media_path_full(self.db, media.get_path(), self.env);
            // Gramps warns the user when the file does not exist (`user.warn`); Saga leaves the photograph out silently.
            insert_image(self.db, doc, photo, &filename, 4.0, 4.0, "", None, "right")
                .map_err(report_error)?;
        }

        doc.start_paragraph("DDR-Entry", None);

        if !self.verbose {
            self.write_parents(doc, person)?;
        }

        let text = self.narrator.get_born_string()?;
        if !text.is_empty() {
            doc.write_text_citation(&text, None, false);
        }

        let text = self.narrator.get_baptised_string()?;
        if !text.is_empty() {
            doc.write_text_citation(&text, None, false);
        }

        let text = self.narrator.get_christened_string()?;
        if !text.is_empty() {
            doc.write_text_citation(&text, None, false);
        }

        // Write Death and/or Burial text only if not probably alive
        if !self.probably_alive(person)? {
            let text = self.narrator.get_died_string(self.calcageflag)?;
            if !text.is_empty() {
                doc.write_text_citation(&text, None, false);
            }

            let text = self.narrator.get_buried_string()?;
            if !text.is_empty() {
                doc.write_text_citation(&text, None, false);
            }
        }

        if self.verbose {
            self.write_parents(doc, person)?;
        }
        self.write_marriage(doc, person)?;
        doc.end_paragraph();

        if !person.note_list.is_empty() && self.inc_notes {
            doc.start_paragraph("DDR-NoteHeader", None);
            // feature request 2356: avoid genitive form
            doc.write_text(
                &self.tr("Notes for %s").replacen("%s", &name, 1),
                None,
                false,
            );
            doc.end_paragraph();
            for notehandle in &person.note_list {
                let note = self
                    .db
                    .get_note_from_handle(notehandle)
                    .map_err(report_error)?;
                doc.write_styled_note(
                    note.get_styledtext(),
                    note.format,
                    "DDR-Entry",
                    note.r#type.value() == NoteType::HTML_CODE,
                    false,
                );
            }
        }

        let mut first = true;
        if self.inc_names {
            for alt_name in person.get_alternate_names() {
                self.more_about(doc, &mut first, &name)?;
                doc.start_paragraph("DDR-MoreDetails", None);
                let atype = alt_name.get_type().xml_str();
                let aname = alt_name.get_regular_name();
                doc.write_text_citation(
                    &self.trf(
                        "%(type)s: %(value)s%(endnotes)s",
                        &[
                            ("type", &self.tr(&atype)),
                            ("value", &aname),
                            ("endnotes", &self.endnotes(alt_name)?),
                        ],
                    )?,
                    None,
                    false,
                );
                doc.end_paragraph();
            }
        }

        if self.inc_events {
            let primary = EventRoleType::from_value(EventRoleType::PRIMARY);
            for event_ref in person.get_primary_event_ref_list(&primary) {
                self.more_about(doc, &mut first, &name)?;
                self.write_event(doc, event_ref)?;
            }
        }

        if self.inc_addr {
            for addr in &person.address_list {
                self.more_about(doc, &mut first, &name)?;
                doc.start_paragraph("DDR-MoreDetails", None);

                let text = get_address_str(addr);

                let date = date_text(self.locale, self.fulldate, addr.get_date_object());

                doc.write_text(&self.tr("Address: "), None, false);
                if !date.is_empty() {
                    // Translators: needed for Arabic, ignore otherwise
                    doc.write_text(&self.tr("%s, ").replacen("%s", &date, 1), None, false);
                }
                doc.write_text(&text, None, false);
                doc.write_text_citation(&self.endnotes(addr)?, None, false);
                doc.end_paragraph();
            }
        }

        if self.inc_attrs {
            let attrs = &person.attribute_list;
            if !attrs.is_empty() {
                self.more_about(doc, &mut first, &name)?;
            }

            for attr in attrs {
                doc.start_paragraph("DDR-MoreDetails", None);
                let attr_name = attr.r#type.type2base().unwrap_or_default();
                // Translators: needed for French, ignore otherwise
                let text = self.trf(
                    "%(type)s: %(value)s%(endnotes)s",
                    &[
                        ("type", &self.tr(&attr_name)),
                        ("value", &attr.value),
                        ("endnotes", &self.endnotes(attr)?),
                    ],
                )?;
                doc.write_text_citation(&text, None, false);
                doc.end_paragraph();
            }
        }
        Ok(())
    }
}

/// `DetDescendantReport(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats. Photographs are found under the tree's media path as this process' environment expands it.
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    write_report_in(database, menu, name_formats, doc, &FileEnv::from_process())
}

/// [`write_report`] with the photographs' media path expanded in `env`.
pub fn write_report_in(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
    env: &FileEnv,
) -> Result<(), ReportError> {
    let get_value = |name: &str| value_of(menu, name);
    let trans = get_value("trans").py_str();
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

        let max_generations = get_value("gen").as_int().unwrap_or(0);
        let pgbrk = get_value("pagebbg").truth();
        let pgbrkenotes = get_value("pageben").truth();
        let fulldate = get_value("fulldates").truth();
        let use_call = get_value("usecall").truth();
        let blankplace = get_value("repplace").truth();
        let blankdate = get_value("repdate").truth();
        let verbose = get_value("verbose").truth();
        let inc_sources = get_value("incsources").truth();
        let inc_srcnotes = get_value("incsrcnotes").truth();

        let pid = get_value("pid").py_str();
        let center_person = db
            .get_person_from_gramps_id(&pid)
            .map_err(report_error)?
            .ok_or_else(|| {
                ReportError::new(
                    &tr("Person %s is not in the Database").replacen("%s", &pid, 1),
                    "",
                )
            })?;

        let empty_date = if blankdate { EMPTY_ENTRY } else { "" };
        let empty_place = if blankplace { EMPTY_ENTRY } else { "" };

        stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");

        let place_format = get_value("place_format").as_int().unwrap_or(-1);

        let bibli = RefCell::new(Bibliography::new(
            Bibliography::MODE_DATE | Bibliography::MODE_PAGE,
        ));
        // `endnotes(obj)`.
        let endnotes = |obj: Option<&dyn CitationBase>| -> Result<String, ReportError> {
            let Some(obj) = obj else {
                return Ok(String::new());
            };
            if !inc_sources {
                return Ok(String::new());
            }
            let txt = endnotes::cite_source(&mut bibli.borrow_mut(), db, obj, locale)?;
            Ok(if txt.is_empty() {
                txt
            } else {
                format!("<super>{txt}</super>")
            })
        };
        // The narrator's `get_endnote_numbers` returns a string: an error of the database is kept and returned after the report.
        let cite_error: RefCell<Option<ReportError>> = RefCell::new(None);
        let narrator_endnotes = |event: Option<&Event>| -> String {
            endnotes(event.map(|e| e as &dyn CitationBase)).unwrap_or_else(|err| {
                cite_error.borrow_mut().get_or_insert(err);
                String::new()
            })
        };

        let narrator = Narrator::new(
            db,
            locale,
            NarratorOptions {
                verbose,
                use_call_name: use_call,
                use_fulldate: fulldate,
                empty_date: empty_date.to_owned(),
                empty_place: empty_place.to_owned(),
                place_format,
                get_endnote_numbers: Some(&narrator_endnotes),
            },
        );

        let mut report = DetDescendantReport {
            db,
            locale,
            narrator,
            endnotes: &endnotes,
            env,
            max_generations,
            pgbrk,
            fulldate,
            showgender: get_value("showgender").truth(),
            listchildren: get_value("listc").truth(),
            list_children_spouses: get_value("listc_spouses").truth(),
            inc_notes: get_value("incnotes").truth(),
            calcageflag: get_value("computeage").truth(),
            verbose,
            numbering: get_value("numbering").py_str(),
            childref: get_value("desref").truth(),
            addimages: get_value("incphotos").truth(),
            structure: get_value("structure").py_str(),
            inc_names: get_value("incnames").truth(),
            inc_events: get_value("incevents").truth(),
            inc_addr: get_value("incaddresses").truth(),
            inc_mates: get_value("incmates").truth(),
            inc_attrs: get_value("incattrs").truth(),
            inc_paths: get_value("incpaths").truth(),
            inc_ssign: get_value("incssign").truth(),
            inc_materef: get_value("incmateref").truth(),
            want_ids: get_value("inc_id").truth(),
            place_format,
            center_person,
            map: BTreeMap::new(),
            gen_handles: HashMap::new(),
            prev_gen_handles: HashMap::new(),
            gen_keys: Vec::new(),
            dnumber: HashMap::new(),
            dmates: HashMap::new(),
            numbers_printed: Vec::new(),
        };
        report.write_report(doc)?;
        if let Some(err) = cite_error.borrow_mut().take() {
            return Err(err);
        }

        if inc_sources {
            if pgbrkenotes {
                doc.page_break();
            }
            // it ignores language set for Note type (use locale)
            endnotes::write_endnotes(&bibli.borrow(), db, doc, inc_srcnotes, false, locale)?;
        }
        Ok(())
    })
}

/// `DetDescendantOptions`.
#[derive(Debug, Clone, Default)]
pub struct DetDescendantOptions;

/// A boolean option with its help, translated.
fn add_boolean(menu: &mut Menu, category: &str, name: &str, label: &str, value: bool, help: &str) {
    let mut option = MenuOption::boolean(&tr(label), value);
    option.set_help(&tr(help));
    menu.add_option(category, name, option);
}

impl OptionsClass for DetDescendantOptions {
    /// Add options to the menu for the detailed descendant report.
    fn add_menu_options(&self, menu: &mut Menu) {
        // Report Options
        let category = tr("Report Options");

        let mut pid = MenuOption::person(&tr("Center Person"));
        pid.set_help(&tr("The center person for the report"));
        menu.add_option(&category, "pid", pid);

        let mut numbering =
            MenuOption::enumerated_list(&tr("Numbering system"), PyValue::Str("Henry".into()));
        numbering.set_items(
            [
                ("Henry", "Henry numbering"),
                ("Modified Henry", "Modified Henry numbering"),
                ("d'Aboville", "d'Aboville numbering"),
                (
                    "Record (Modified Register)",
                    "Record (Modified Register) numbering",
                ),
            ]
            .into_iter()
            .map(|(value, description)| (PyValue::Str(value.into()), tr(description)))
            .collect(),
            false,
        );
        numbering.set_help(&tr("The numbering system to be used"));
        menu.add_option(&category, "numbering", numbering);

        let mut structure = MenuOption::enumerated_list(
            &tr("Report structure"),
            PyValue::Str("by generation".into()),
        );
        structure.set_items(
            [
                ("by generation", "show people by generations"),
                ("by lineage", "show people by lineage"),
            ]
            .into_iter()
            .map(|(value, description)| (PyValue::Str(value.into()), tr(description)))
            .collect(),
            false,
        );
        structure.set_help(&tr("How people are organized in the report"));
        menu.add_option(&category, "structure", structure);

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

        add_boolean(
            menu,
            &category,
            "pagebbg",
            "Page break between generations",
            false,
            "Whether to start a new page after each generation.",
        );
        add_boolean(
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

        // Content

        let category = tr("Content");
        for (name, label, value, help) in [
            (
                "verbose",
                "Use complete sentences",
                true,
                "Whether to use complete sentences or succinct language.",
            ),
            (
                "fulldates",
                "Use full dates instead of only the year",
                true,
                "Whether to use full dates instead of just year.",
            ),
            (
                "computeage",
                "Compute death age",
                true,
                "Whether to compute a person's age at death.",
            ),
            (
                "usecall",
                "Use callname for common name",
                false,
                "Whether to use the call name as the first name.",
            ),
        ] {
            add_boolean(menu, &category, name, label, value, help);
        }

        // What to include

        let category = tr("Include");
        for (name, label, value, help) in [
            (
                "showgender",
                "Show gender symbol in front of name",
                true,
                "Whether to show gender symbol in front of name.",
            ),
            (
                "listc",
                "Include children",
                true,
                "Whether to list children.",
            ),
            (
                "listc_spouses",
                "Include spouses of children",
                false,
                "Whether to list the spouses of the children.",
            ),
            (
                "incmates",
                "Include spouses",
                false,
                "Whether to include detailed spouse information.",
            ),
            (
                "incmateref",
                "Include spouse reference",
                false,
                "Whether to include reference to spouse.",
            ),
            (
                "incevents",
                "Include events",
                false,
                "Whether to include events.",
            ),
            (
                "desref",
                "Include descendant reference in child list",
                true,
                "Whether to add descendant references in child list.",
            ),
            (
                "incphotos",
                "Include Photo/Images from Gallery",
                false,
                "Whether to include images.",
            ),
        ] {
            add_boolean(menu, &category, name, label, value, help);
        }

        let category = tr("Include (2)");
        for (name, label, value, help) in [
            (
                "incnotes",
                "Include notes",
                true,
                "Whether to include notes.",
            ),
            (
                "incsources",
                "Include sources",
                false,
                "Whether to include source references.",
            ),
            (
                "incsrcnotes",
                "Include sources notes",
                false,
                "Whether to include source notes in the Endnotes section. Only works if Include sources is selected.",
            ),
            (
                "incattrs",
                "Include attributes",
                false,
                "Whether to include attributes.",
            ),
            (
                "incaddresses",
                "Include addresses",
                false,
                "Whether to include addresses.",
            ),
            (
                "incnames",
                "Include alternative names",
                false,
                "Whether to include other names.",
            ),
            (
                "incssign",
                "Include sign of succession ('+') in child-list",
                true,
                "Whether to include a sign ('+') before the descendant number in the child-list to indicate a child has succession.",
            ),
            (
                "incpaths",
                "Include path to start-person",
                false,
                "Whether to include the path of descendancy from the start-person to each descendant.",
            ),
        ] {
            add_boolean(menu, &category, name, label, value, help);
        }

        // How to handle missing information
        let category = tr("Missing information");
        add_boolean(
            menu,
            &category,
            "repplace",
            "Replace missing places with ______",
            false,
            "Whether to replace missing Places with blanks.",
        );
        add_boolean(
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
        default_style.add_paragraph_style("DDR-Title", &para);

        let mut font = FontStyle::new();
        font.set(Some(FONT_SANS_SERIF), Some(14.0), Some(1), None, None, None);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_header_level(2);
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for the generation header."));
        default_style.add_paragraph_style("DDR-Generation", &para);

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
        para.set_left_margin(1.5); // in centimeters
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for the children list title."));
        default_style.add_paragraph_style("DDR-ChildTitle", &para);

        let mut font = FontStyle::new();
        font.set(None, Some(10.0), None, None, None, None);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set(ParaSet {
            first_indent: Some(-0.75),
            lmargin: Some(2.25),
            ..ParaSet::default()
        });
        para.set_top_margin(0.125);
        para.set_bottom_margin(0.125);
        para.set_description(&tr("The style used for the text related to the children."));
        default_style.add_paragraph_style("DDR-ChildList", &para);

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
            lmargin: Some(1.5),
            ..ParaSet::default()
        });
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for the note header."));
        default_style.add_paragraph_style("DDR-NoteHeader", &para);

        let mut para = ParagraphStyle::new();
        para.set(ParaSet {
            lmargin: Some(1.5),
            ..ParaSet::default()
        });
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The basic style used for the text display."));
        default_style.add_paragraph_style("DDR-Entry", &para);

        let mut para = ParagraphStyle::new();
        para.set(ParaSet {
            first_indent: Some(-1.5),
            lmargin: Some(1.5),
            ..ParaSet::default()
        });
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for first level headings."));
        default_style.add_paragraph_style("DDR-First-Entry", &para);

        let mut font = FontStyle::new();
        font.set(Some(FONT_SANS_SERIF), Some(10.0), None, Some(1), None, None);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set(ParaSet {
            first_indent: Some(0.0),
            lmargin: Some(1.5),
            ..ParaSet::default()
        });
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for second level headings."));
        default_style.add_paragraph_style("DDR-MoreHeader", &para);

        let mut font = FontStyle::new();
        font.set(Some(FONT_SERIF), Some(10.0), None, None, None, None);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set(ParaSet {
            first_indent: Some(0.0),
            lmargin: Some(1.5),
            ..ParaSet::default()
        });
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for details."));
        default_style.add_paragraph_style("DDR-MoreDetails", &para);

        endnotes::add_endnote_styles(default_style);
    }
}
