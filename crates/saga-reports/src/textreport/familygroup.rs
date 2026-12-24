//! Port of gramps/plugins/textreport/familygroup.py: for each family the filter chooses, a table of each parent (events, parents, addresses, notes, attributes, alternate names), of their relationship, and of their children, down through the descendants' families when recursive.
//!
//! Deviations (`port/notes.md`, M8): the options read the database through a lookup of a family by Gramps ID ([`FamilyOfId`]), as `FamilyGroupOptions` keeps the database; a filter's matches come in handle order, where Gramps gives them in the order of a Python `set` (`GenericFilter.apply`). `CacheProxyDb` only caches reads and is not ported. Photographs of the parents and children are an option of Saga ([`PHOTOS`]).

use std::rc::Rc;

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::pyvalue::PyValue;
use saga_db::dbconst::ObjKey;
use saga_model::attribute::Attribute;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use super::{preferences_name_format, value_of};
use crate::docgen::paragraphstyle::ParaSet;
use crate::docgen::textdoc::{Crop, INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{
    FONT_SANS_SERIF, FONT_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet,
    TableCellStyle, TableStyle,
};
use crate::drawreport::ancestortree::report_error;
use crate::menu::{Menu, MenuOption, Signal};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{
    MediaFiles, get_address_str, get_family_filters, get_gender_symbol, get_person_mark,
};
use crate::tr;

/// The option that shows photographs: Saga's own, at the user's request (`port/notes.md`, M8).
pub const PHOTOS: &str = "incPhotos";

/// A family as `FamilyGroupOptions.__update_filters` reads it from its database (`self.__db`): its father, its mother and its Gramps ID.
#[derive(Debug, Clone, Default)]
pub struct FamilyParents {
    pub father: Option<Person>,
    pub mother: Option<Person>,
    pub saga_id: String,
}

/// What `FamilyGroupOptions` reads of its database: the family of a Gramps ID, `None` when there is none.
pub type FamilyOfId = Rc<dyn Fn(&str) -> Option<FamilyParents>>;

/// The options the report reads in `__init__`.
struct Settings {
    saga_ids: bool,
    recursive: bool,
    missing_info: bool,
    generations: bool,
    inc_fam_notes: bool,
    inc_par_events: bool,
    inc_par_addr: bool,
    inc_par_notes: bool,
    inc_par_names: bool,
    inc_par_mar: bool,
    inc_rel_dates: bool,
    inc_chi_mar: bool,
    include_attrs: bool,
    photos: bool,
    place_format: i64,
}

/// A photograph to put in the document: its file and the part of it to show.
type Photo = (String, Option<Crop>);

/// `FamilyGroup`.
struct FamilyGroup<'a> {
    db: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    media: &'a MediaFiles<'a>,
    s: Settings,
}

impl FamilyGroup<'_> {
    fn tr(&self, msgid: &str) -> String {
        self.locale.tr(msgid)
    }

    fn person(&self, handle: &str) -> Result<Person, ReportError> {
        self.db.get_person_from_handle(handle).map_err(report_error)
    }

    fn family(&self, handle: &str) -> Result<Family, ReportError> {
        self.db.get_family_from_handle(handle).map_err(report_error)
    }

    fn event(&self, event_ref: &EventRef) -> Result<Event, ReportError> {
        self.db
            .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
            .map_err(report_error)
    }

    fn display(&self, person: &Person) -> Result<String, ReportError> {
        self.locale
            .name_display
            .display(person)
            .map_err(report_error)
    }

    fn mark(&self, person: &Person) -> Result<Option<IndexMark>, ReportError> {
        get_person_mark(self.db, Some(person)).map_err(report_error)
    }

    /// The first image of a person's gallery whose file is there, when the report shows photographs. A missing file is reported, as `insert_image` does.
    fn photo(&self, person: &Person) -> Result<Option<Photo>, ReportError> {
        if !self.s.photos {
            return Ok(None);
        }
        for media_ref in &person.media_list {
            let handle = media_ref.r#ref.as_deref().unwrap_or("");
            let media = self
                .db
                .get_media_from_handle(handle)
                .map_err(report_error)?;
            if !media.get_mime_type().starts_with("image") {
                continue;
            }
            let filename = (self.media.path_full)(self.db, media.get_path());
            if std::path::Path::new(&filename).exists() {
                let crop = media_ref.get_rectangle().map(|r| r.map(i64::from));
                return Ok(Some((filename, crop)));
            }
            (self.media.warn)(
                &tr("Could not add photo to page"),
                &tr("%(str1)s: %(str2)s")
                    .replace("%(str1)s", &filename)
                    .replace("%(str2)s", &tr("File does not exist")),
            );
        }
        Ok(None)
    }

    /// A photograph within `w` by `h` centimetres.
    fn add_photo(doc: &mut dyn TextDoc, photo: Option<&Photo>, align: &str, w: f64, h: f64) {
        if let Some((filename, crop)) = photo {
            doc.add_media(filename, align, w, h, "", None, *crop);
        }
    }

    /// `self._(self._get_type(attr.get_type()))`.
    fn attr_type(&self, attr: &Attribute) -> String {
        self.tr(&attr.r#type.xml_str())
    }

    /// `_pd.display_event(self.db, event, self.place_format)`.
    fn display_event(&self, event: &Event) -> Result<String, ReportError> {
        saga_calc::display_place::displayer()
            .display_event(self.db, Some(event), self.s.place_format)
            .map_err(report_error)
    }

    /// A cell of one paragraph `FGR-Normal`.
    fn normal_cell(doc: &mut dyn TextDoc, style: &str, span: usize, text: &str) {
        doc.start_cell(style, span);
        doc.start_paragraph("FGR-Normal", None);
        doc.write_text(text, None, false);
        doc.end_paragraph();
        doc.end_cell();
    }

    /// A cell with an empty paragraph `FGR-Normal`.
    fn empty_cell(doc: &mut dyn TextDoc, style: &str) {
        doc.start_cell(style, 1);
        doc.start_paragraph("FGR-Normal", None);
        doc.end_paragraph();
        doc.end_cell();
    }

    /// `dump_parent_event`.
    fn dump_parent_event(
        &self,
        doc: &mut dyn TextDoc,
        name: &str,
        event: Option<&Event>,
    ) -> Result<(), ReportError> {
        let (date, place, descr) = self.event_texts(event)?;

        doc.start_row();
        Self::normal_cell(doc, "FGR-TextContents", 1, name);

        if !descr.is_empty() {
            Self::normal_cell(doc, "FGR-TextContentsEnd", 2, &descr);
            doc.end_row();

            if !date.is_empty() || !place.is_empty() {
                doc.start_row();
                Self::empty_cell(doc, "FGR-TextContents");
            }
        }

        if !date.is_empty() || !place.is_empty() || descr.is_empty() {
            Self::normal_cell(doc, "FGR-TextContents", 1, &date);
            Self::normal_cell(doc, "FGR-TextContentsEnd", 1, &place);
            doc.end_row();
        }
        Ok(())
    }

    /// What `dump_parent_event` writes of an event: its date, its place, its description with its attributes.
    fn event_texts(&self, event: Option<&Event>) -> Result<(String, String, String), ReportError> {
        let mut place = String::new();
        let mut date = String::new();
        let mut descr = String::new();
        if let Some(event) = event {
            date = self.locale.get_date(event.get_date_object());
            place = self.display_event(event)?;
            descr = event.description.clone();

            if self.s.include_attrs {
                for attr in &event.attribute_list {
                    if !descr.is_empty() {
                        // Translators: needed for Arabic, ignore otherwise
                        descr += &self.tr("; ");
                    }
                    // Translators: needed for French, ignore otherwise
                    descr += &self
                        .tr("%(str1)s: %(str2)s")
                        .replace("%(str1)s", &self.attr_type(attr))
                        .replace("%(str2)s", &attr.value);
                }
            }
        }

        Ok((date, place, descr))
    }

    /// The name of a relative (parent or spouse) with their Gramps ID and, with `incRelDates`, their birth and death dates.
    fn relative_name(&self, relative: &Person) -> Result<String, ReportError> {
        let mut name = self.display(relative)?;
        if self.s.saga_ids {
            if let Some(gid) = relative.saga_id.as_deref().filter(|g| !g.is_empty()) {
                name += &format!(" ({gid})");
            }
        }
        if self.s.inc_rel_dates {
            let birth_ref = relative.get_birth_ref();
            let mut birth = "  ".to_owned();
            if let Some(birth_ref) = birth_ref {
                birth = self
                    .locale
                    .get_date(self.event(birth_ref)?.get_date_object());
            }
            let death_ref = relative.get_death_ref();
            let mut death = "  ".to_owned();
            if let Some(death_ref) = death_ref {
                death = self
                    .locale
                    .get_date(self.event(death_ref)?.get_date_object());
            }
            if birth_ref.is_some() || death_ref.is_some() {
                name += &format!(" ({birth} - {death})");
            }
        }
        Ok(name)
    }

    /// The row of a parent's father or mother.
    fn parent_parent_row(
        &self,
        doc: &mut dyn TextDoc,
        label: &str,
        name: &str,
        relative: &Person,
    ) -> Result<(), ReportError> {
        doc.start_row();
        Self::normal_cell(doc, "FGR-TextContents", 1, &self.tr(label));
        doc.start_cell("FGR-TextContentsEnd", 2);
        doc.start_paragraph("FGR-Normal", None);
        let mark = self.mark(relative)?;
        doc.write_text(name, mark.as_ref(), false);
        doc.end_paragraph();
        doc.end_cell();
        doc.end_row();
        Ok(())
    }

    /// `dump_parent_parents`.
    fn dump_parent_parents(
        &self,
        doc: &mut dyn TextDoc,
        person: &Person,
    ) -> Result<(), ReportError> {
        let mut father = None;
        let mut mother = None;
        let mut father_name = String::new();
        let mut mother_name = String::new();
        if let Some(family_handle) = person
            .get_main_parents_family_handle()
            .filter(|h| !h.is_empty())
        {
            let family = self.family(family_handle)?;
            if let Some(father_handle) = family.get_father_handle().filter(|h| !h.is_empty()) {
                let person = self.person(father_handle)?;
                father_name = self.relative_name(&person)?;
                father = Some(person);
            }
            if let Some(mother_handle) = family.get_mother_handle().filter(|h| !h.is_empty()) {
                let person = self.person(mother_handle)?;
                mother_name = self.relative_name(&person)?;
                mother = Some(person);
            }
        }

        match father.as_ref().filter(|_| !father_name.is_empty()) {
            Some(father) => self.parent_parent_row(doc, "Father", &father_name, father)?,
            None if self.s.missing_info => self.dump_parent_line(doc, &self.tr("Father"), ""),
            None => {}
        }

        match mother.as_ref().filter(|_| !mother_name.is_empty()) {
            Some(mother) => self.parent_parent_row(doc, "Mother", &mother_name, mother)?,
            None if self.s.missing_info => self.dump_parent_line(doc, &self.tr("Mother"), ""),
            None => {}
        }
        Ok(())
    }

    /// `dump_parent_line`.
    fn dump_parent_line(&self, doc: &mut dyn TextDoc, name: &str, text: &str) {
        doc.start_row();
        Self::normal_cell(doc, "FGR-TextContents", 1, name);
        Self::normal_cell(doc, "FGR-TextContentsEnd", 2, text);
        doc.end_row();
    }

    /// `dump_parent_noteline`.
    fn dump_parent_noteline(
        &self,
        doc: &mut dyn TextDoc,
        name: &str,
        notehandle: &str,
    ) -> Result<(), ReportError> {
        let note = self
            .db
            .get_note_from_handle(notehandle)
            .map_err(report_error)?;
        doc.start_row();
        Self::normal_cell(doc, "FGR-TextContents", 1, name);
        doc.start_cell("FGR-TextContentsEnd", 2);
        doc.write_styled_note(
            note.get_styledtext(),
            note.format,
            "FGR-Note",
            note.r#type.value() == NoteType::HTML_CODE,
            false,
        );
        doc.end_cell();
        doc.end_row();
        Ok(())
    }

    /// `dump_parent`.
    fn dump_parent(
        &self,
        doc: &mut dyn TextDoc,
        table_name: &str,
        person_handle: Option<&String>,
    ) -> Result<(), ReportError> {
        let person = match person_handle.filter(|h| !h.is_empty()) {
            None if !self.s.missing_info => return Ok(()),
            None => Person::new(),
            Some(handle) => self.person(handle)?,
        };
        let name = self.display(&person)?;

        doc.start_table(table_name, "FGR-ParentTable");
        doc.start_row();
        doc.start_cell("FGR-ParentHead", 3);
        Self::add_photo(doc, self.photo(&person)?.as_ref(), "right", 3.0, 3.0);
        doc.start_paragraph("FGR-ParentName", None);
        let mark = self.mark(&person)?;
        doc.write_text(&name, mark.as_ref(), false);
        if self.s.saga_ids {
            if let Some(gid) = person.saga_id.as_deref().filter(|g| !g.is_empty()) {
                doc.write_text(&format!(" ({gid})"), None, false);
            }
        }
        doc.end_paragraph();
        doc.end_cell();
        doc.end_row();

        let birth_ref = person.get_birth_ref();
        let birth = birth_ref.map(|r| self.event(r)).transpose()?;
        if birth.is_some() || self.s.missing_info {
            self.dump_parent_event(doc, &self.tr("Birth"), birth.as_ref())?;
        }

        let death_ref = person.get_death_ref();
        let death = death_ref.map(|r| self.event(r)).transpose()?;
        if death.is_some() || self.s.missing_info {
            self.dump_parent_event(doc, &self.tr("Death"), death.as_ref())?;
        }

        self.dump_parent_parents(doc, &person)?;

        if self.s.inc_par_events {
            let primary = EventRoleType::from_value(EventRoleType::PRIMARY);
            for event_ref in person.get_primary_event_ref_list(&primary) {
                // Gramps compares the references by identity.
                let same =
                    |other: Option<&EventRef>| other.is_some_and(|o| std::ptr::eq(o, event_ref));
                if !same(birth_ref) && !same(death_ref) {
                    let event = self.event(event_ref)?;
                    let event_type = event.get_type().xml_str();
                    self.dump_parent_event(doc, &self.tr(&event_type), Some(&event))?;
                }
            }
        }

        if self.s.inc_par_addr {
            for addr in &person.address_list {
                let location = get_address_str(addr);
                let date = self.locale.get_date(addr.get_date_object());

                doc.start_row();
                Self::normal_cell(doc, "FGR-TextContents", 1, &self.tr("Address"));
                Self::normal_cell(doc, "FGR-TextContents", 1, &date);
                Self::normal_cell(doc, "FGR-TextContentsEnd", 1, &location);
                doc.end_row();
            }
        }

        if self.s.inc_par_notes {
            for notehandle in &person.note_list {
                self.dump_parent_noteline(doc, &self.tr("Note"), notehandle)?;
            }
        }

        if self.s.include_attrs {
            for attr in &person.attribute_list {
                self.dump_parent_line(doc, &self.attr_type(attr), &attr.value);
            }
        }

        if self.s.inc_par_names {
            for alt_name in person.get_alternate_names() {
                let name_type = alt_name.get_type().xml_str();
                let name = self
                    .locale
                    .name_display
                    .display_name(Some(alt_name))
                    .map_err(report_error)?;
                self.dump_parent_line(doc, &self.tr(&name_type), &name);
            }
        }

        doc.end_table();
        Ok(())
    }

    /// `dump_marriage`.
    fn dump_marriage(&self, doc: &mut dyn TextDoc, family: &Family) -> Result<(), ReportError> {
        let mut mrg = None;
        let family_list = &family.event_ref_list;
        for event_ref in family_list {
            let event = self.event(event_ref)?;
            let role = event_ref.get_role().value();
            if event.get_type().value() == EventType::MARRIAGE
                && (role == EventRoleType::FAMILY || role == EventRoleType::PRIMARY)
            {
                mrg = Some(event);
                break;
            }
        }

        if !family_list.is_empty() || self.s.missing_info || self.s.include_attrs {
            doc.start_table("MarriageInfo", "FGR-ParentTable");
            doc.start_row();
            doc.start_cell("FGR-ParentHead", 3);
            doc.start_paragraph("FGR-ParentName", None);
            let relationship_type = family.get_relationship().xml_str();
            let mut header =
                self.tr("Relationship: %s")
                    .replacen("%s", &self.tr(&relationship_type), 1);
            if self.s.saga_ids {
                header += &format!(" ({})", family.saga_id.as_deref().unwrap_or(""));
            }
            doc.write_text(&header, None, false);
            doc.end_paragraph();
            doc.end_cell();
            doc.end_row();

            self.dump_parent_event(doc, &self.tr("Marriage"), mrg.as_ref())?;

            for event_ref in family_list {
                let event = self.event(event_ref)?;
                if event.get_type().value() != EventType::MARRIAGE {
                    let event_type = event.get_type().xml_str();
                    self.dump_parent_event(doc, &self.tr(&event_type), Some(&event))?;
                }
            }

            if self.s.include_attrs {
                for attr in &family.attribute_list {
                    self.dump_parent_line(doc, &self.attr_type(attr), &attr.value);
                }
            }

            if self.s.inc_fam_notes {
                for notehandle in &family.note_list {
                    self.dump_parent_noteline(doc, &self.tr("Note"), notehandle)?;
                }
            }

            doc.end_table();
        }
        Ok(())
    }

    /// `dump_child_event`.
    fn dump_child_event(
        &self,
        doc: &mut dyn TextDoc,
        text: &str,
        name: &str,
        event: Option<&Event>,
    ) -> Result<(), ReportError> {
        let mut date = String::new();
        let mut place = String::new();
        if let Some(event) = event {
            date = self.locale.get_date(event.get_date_object());
            if !event.place.is_empty() {
                place = self.display_event(event)?;
            }
        }

        doc.start_row();
        Self::empty_cell(doc, text);
        Self::normal_cell(doc, "FGR-TextContents", 1, name);
        Self::normal_cell(doc, "FGR-TextContents", 1, &date);
        Self::normal_cell(doc, "FGR-TextContentsEnd", 1, &place);
        doc.end_row();
        Ok(())
    }

    /// The other parent of `family`, as `dump_child` finds them.
    fn spouse_of<'f>(person_handle: &str, family: &'f Family) -> Option<&'f String> {
        let spouse = if family.get_father_handle().map(String::as_str) == Some(person_handle) {
            family.get_mother_handle()
        } else {
            family.get_father_handle()
        };
        spouse.filter(|h| !h.is_empty())
    }

    /// `dump_child`.
    fn dump_child(
        &self,
        doc: &mut dyn TextDoc,
        index: usize,
        person_handle: &str,
    ) -> Result<(), ReportError> {
        let person = self.person(person_handle)?;
        let families = person.get_family_handle_list().len();
        let birth = person.get_birth_ref().map(|r| self.event(r)).transpose()?;
        let death = person.get_death_ref().map(|r| self.event(r)).transpose()?;

        let mut spouse_count = 0;
        if self.s.inc_chi_mar {
            for family_handle in person.get_family_handle_list() {
                let family = self.family(family_handle)?;
                if Self::spouse_of(person_handle, &family).is_some() {
                    spouse_count += 1;
                }
            }
        }

        doc.start_row();
        if spouse_count != 0 || self.s.missing_info || death.is_some() || birth.is_some() {
            doc.start_cell("FGR-TextChild1", 1);
        } else {
            doc.start_cell("FGR-TextChild2", 1);
        }
        doc.start_paragraph("FGR-ChildText", None);
        let index_str = index.to_string();
        let translation = &self.locale.translation;
        let text = match person.get_gender() {
            Person::MALE => index_str + &translation.sgettext("M", "acronym for male"),
            Person::FEMALE => index_str + &translation.sgettext("F", "acronym for female"),
            Person::OTHER => index_str + &translation.sgettext("X", "acronym for other"),
            _ => translation
                .sgettext("%dU", "acronym for unknown")
                .replacen("%d", &index_str, 1),
        };
        doc.write_text(&text, None, false);
        doc.end_paragraph();
        doc.end_cell();

        let name = self.display(&person)?;
        let mark = self.mark(&person)?;
        doc.start_cell("FGR-ChildName", 3);
        Self::add_photo(doc, self.photo(&person)?.as_ref(), "right", 2.0, 2.0);
        doc.start_paragraph("FGR-ChildText", None);
        doc.write_text(&name, mark.as_ref(), false);
        if self.s.saga_ids {
            doc.write_text(
                &format!(" ({})", person.saga_id.as_deref().unwrap_or("")),
                None,
                false,
            );
        }
        doc.end_paragraph();
        doc.end_cell();
        doc.end_row();

        if self.s.missing_info || birth.is_some() {
            let style = if spouse_count != 0 || self.s.missing_info || death.is_some() {
                "FGR-TextChild1"
            } else {
                "FGR-TextChild2"
            };
            self.dump_child_event(doc, style, &self.tr("Birth"), birth.as_ref())?;
        }

        if self.s.missing_info || death.is_some() {
            let style = if spouse_count == 0 || !self.s.inc_chi_mar {
                "FGR-TextChild2"
            } else {
                "FGR-TextChild1"
            };
            self.dump_child_event(doc, style, &self.tr("Death"), death.as_ref())?;
        }

        if self.s.inc_chi_mar {
            for (index, family_handle) in person.get_family_handle_list().iter().enumerate() {
                let index = index + 1;
                let family = self.family(family_handle)?;

                let mut mrg = None;
                for event_ref in &family.event_ref_list {
                    let event = self.event(event_ref)?;
                    if event.get_type().value() == EventType::MARRIAGE {
                        mrg = Some(event);
                        break;
                    }
                }

                if let Some(spouse_id) = Self::spouse_of(person_handle, &family) {
                    doc.start_row();
                    if mrg.is_some() || index != families {
                        Self::empty_cell(doc, "FGR-TextChild1");
                    } else {
                        Self::empty_cell(doc, "FGR-TextChild2");
                    }
                    Self::normal_cell(doc, "FGR-TextContents", 1, &self.tr("Spouse"));
                    doc.start_cell("FGR-TextContentsEnd", 2);
                    doc.start_paragraph("FGR-Normal", None);

                    let spouse = self.person(spouse_id)?;
                    let mut spouse_name = self.relative_name(&spouse)?;
                    if self.s.saga_ids {
                        if let Some(fid) = family.saga_id.as_deref().filter(|f| !f.is_empty()) {
                            spouse_name += &format!(" ({fid})");
                        }
                    }
                    let mark = self.mark(&spouse)?;
                    doc.write_text(&spouse_name, mark.as_ref(), false);
                    doc.end_paragraph();
                    doc.end_cell();
                    doc.end_row();
                }

                if let Some(mrg) = &mrg {
                    let style = if index == families {
                        "FGR-TextChild2"
                    } else {
                        "FGR-TextChild1"
                    };
                    self.dump_child_event(doc, style, &self.tr("Marriage"), Some(mrg))?;
                }
            }
        }
        Ok(())
    }

    /// `dump_family`.
    fn dump_family(
        &self,
        doc: &mut dyn TextDoc,
        family_handle: &str,
        generation: i64,
    ) -> Result<(), ReportError> {
        let family = self.family(family_handle)?;
        let family_toc_name =
            saga_calc::utils_db::family_name(&family, self.db, None).map_err(report_error)?;

        let title = if self.s.recursive && self.s.generations {
            self.tr("Family Group Report - Generation %d").replacen(
                "%d",
                &generation.to_string(),
                1,
            )
        } else {
            self.tr("Family Group Report")
        };
        let couple = self.couple_name(&family)?;
        doc.about("family", family_handle);
        doc.set_heading(&title, &couple, &super::foot(&|s: &str| self.tr(s)));
        doc.start_paragraph("FGR-Title", None);
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        doc.write_text(&title, Some(&mark), false);
        // Gramps' name for the table of contents is in the interface's language; Saga's is the title's, in the report's.
        let toc_name = if doc.has_saga_look() && !couple.is_empty() {
            &couple
        } else {
            &family_toc_name
        };
        let mark = IndexMark::new(toc_name, INDEX_TYPE_TOC, 2);
        doc.write_text("", Some(&mark), false);
        doc.end_paragraph();

        let children = family.get_child_ref_list();
        if doc.has_saga_look() {
            self.compose_family(doc, &family, &couple)?;
        } else {
            self.dump_tables(doc, &family)?;
        }

        if self.s.recursive {
            for child_ref in children {
                let child = self.person(child_ref.r#ref.as_deref().unwrap_or(""))?;
                for child_family_handle in child.get_family_handle_list() {
                    if child_family_handle != family_handle {
                        doc.page_break();
                        self.dump_family(doc, child_family_handle, generation + 1)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The tables of `dump_family`: the parents, their relationship, their children.
    fn dump_tables(&self, doc: &mut dyn TextDoc, family: &Family) -> Result<(), ReportError> {
        self.dump_parent(doc, "Parent1", family.get_father_handle())?;
        doc.start_paragraph("FGR-blank", None);
        doc.end_paragraph();

        if self.s.inc_par_mar {
            self.dump_marriage(doc, family)?;
            doc.start_paragraph("FGR-blank", None);
            doc.end_paragraph();
        }

        self.dump_parent(doc, "Parent2", family.get_mother_handle())?;

        let children = family.get_child_ref_list();
        if !children.is_empty() {
            doc.start_paragraph("FGR-blank", None);
            doc.end_paragraph();
            doc.start_table("FGR-Children", "FGR-ChildTable");
            doc.start_row();
            doc.start_cell("FGR-ParentHead", 4);
            doc.start_paragraph("FGR-ParentName", None);
            doc.write_text(&self.tr("Children"), None, false);
            doc.end_paragraph();
            doc.end_cell();
            doc.end_row();
            for (index, child_ref) in children.iter().enumerate() {
                self.dump_child(doc, index + 1, child_ref.r#ref.as_deref().unwrap_or(""))?;
            }
            doc.end_table();
        }
        Ok(())
    }
}

/// Gramps' word for a spouse of this gender, married or not.
fn spouse_msgid(gender: i64, married: bool) -> &'static str {
    match gender {
        Person::MALE if married => "Husband",
        Person::FEMALE if married => "Wife",
        _ => "Partner",
    }
}

/// A name and its mark in the index.
type NameAndMark = (String, Option<IndexMark>);

/// The sheet as Saga composes it for the documents with its look (`port/plans/text-reports.md`): what `dump_family` writes with the same options, with the spouses side by side and the children as a list.
impl FamilyGroup<'_> {
    /// The names of the couple; empty when nobody is known.
    fn couple_name(&self, family: &Family) -> Result<String, ReportError> {
        let mut names = Vec::new();
        for handle in [family.get_father_handle(), family.get_mother_handle()] {
            if let Some(handle) = handle.filter(|h| !h.is_empty()) {
                names.push(self.display(&self.person(handle)?)?);
            }
        }
        Ok(match names.as_slice() {
            [father, mother] => self
                .tr("%(father)s and %(mother)s")
                .replace("%(father)s", father)
                .replace("%(mother)s", mother),
            _ => names.concat(),
        })
    }

    fn line(doc: &mut dyn TextDoc, style: &str, text: &str, mark: Option<&IndexMark>) {
        doc.start_paragraph(style, None);
        doc.write_text(text, mark, false);
        doc.end_paragraph();
    }

    /// A cell of the lines that are not empty, each with its style.
    fn lines_cell(doc: &mut dyn TextDoc, span: usize, lines: &[(&str, &str)]) {
        doc.start_cell("Saga-Cell", span);
        for (style, text) in lines.iter().filter(|(_, text)| !text.is_empty()) {
            Self::line(doc, style, text, None);
        }
        doc.end_cell();
    }

    /// A row of a table of facts: what, when, where.
    fn fact(doc: &mut dyn TextDoc, label: &str, date: &str, place: &str, detail: &str) {
        doc.start_row();
        Self::lines_cell(doc, 1, &[("Saga-Label", label)]);
        Self::lines_cell(doc, 1, &[("Saga-Text", date)]);
        Self::lines_cell(doc, 1, &[("Saga-Text", place), ("Saga-Detail", detail)]);
        doc.end_row();
    }

    /// A name with its Gramps ID, when the report shows them.
    fn name_with_id(&self, name: String, saga_id: Option<&String>) -> String {
        match saga_id.filter(|g| self.s.saga_ids && !g.is_empty()) {
            Some(gid) => format!("{name} ({gid})"),
            None => name,
        }
    }

    /// What a spouse is for the other: "Husband" and "Wife" for a married couple, else "Partner". In French, the user's words (Gramps has "Mari" and "Femme").
    fn spouse_word(&self, person: &Person, family: &Family) -> String {
        let married = family.get_relationship().value() == FamilyRelType::MARRIED;
        let word = self.tr(spouse_msgid(person.get_gender(), married));
        match word.as_str() {
            "Mari" => "Époux".to_owned(),
            "Femme" => "Épouse".to_owned(),
            _ => word,
        }
    }

    /// The father and the mother of a person, each with their name and their mark in the index; none without a name.
    fn parents_of(&self, person: &Person) -> Result<[Option<NameAndMark>; 2], ReportError> {
        let mut parents = [None, None];
        if let Some(handle) = person
            .get_main_parents_family_handle()
            .filter(|h| !h.is_empty())
        {
            let family = self.family(handle)?;
            let handles = [family.get_father_handle(), family.get_mother_handle()];
            for (parent, handle) in parents.iter_mut().zip(handles) {
                if let Some(handle) = handle.filter(|h| !h.is_empty()) {
                    let relative = self.person(handle)?;
                    let name = self.relative_name(&relative)?;
                    *parent = Some((name, self.mark(&relative)?)).filter(|(n, _)| !n.is_empty());
                }
            }
        }
        Ok(parents)
    }

    /// The parents of a spouse in a sentence, "Son of %(father)s and %(mother)s": Gramps' table has a row for each.
    fn parentage(&self, doc: &mut dyn TextDoc, person: &Person) -> Result<(), ReportError> {
        let parents = self.parents_of(person)?;
        let of = match &parents {
            [None, None] => return Ok(()),
            [Some(_), Some(_)] => "%(father)s and %(mother)s",
            [Some(_), None] => "%(father)s",
            [None, Some(_)] => "%(mother)s",
        };
        let child = match person.get_gender() {
            Person::MALE => "Son",
            Person::FEMALE => "Daughter",
            _ => "Child",
        };
        let sentence = self.tr(&format!("{child} of {of}."));
        let mut sentence = sentence.strip_suffix('.').unwrap_or(&sentence).to_owned();
        doc.start_paragraph("Saga-Parents", None);
        for (key, parent) in ["%(father)s", "%(mother)s"].iter().zip(&parents) {
            if let Some((name, mark)) = parent {
                sentence = sentence.replace(key, name);
                doc.write_text("", mark.as_ref(), false);
            }
        }
        doc.write_text(&sentence, None, false);
        doc.end_paragraph();
        Ok(())
    }

    /// The facts of a spouse, each as its label, date, place and detail: those `dump_parent` writes, but the parents and the notes.
    fn spouse_facts(&self, person: &Person) -> Result<Vec<[String; 4]>, ReportError> {
        let mut facts = Vec::new();
        let mut push = |label: String, event: Option<&Event>| -> Result<(), ReportError> {
            let (date, place, detail) = self.event_texts(event)?;
            facts.push([label, date, place, detail]);
            Ok(())
        };
        let (birth_ref, death_ref) = (person.get_birth_ref(), person.get_death_ref());
        for (label, event_ref) in [("Birth", birth_ref), ("Death", death_ref)] {
            let event = event_ref.map(|r| self.event(r)).transpose()?;
            if event.is_some() || self.s.missing_info {
                push(self.tr(label), event.as_ref())?;
            }
        }
        if self.s.inc_par_events {
            let primary = EventRoleType::from_value(EventRoleType::PRIMARY);
            for event_ref in person.get_primary_event_ref_list(&primary) {
                let same =
                    |other: Option<&EventRef>| other.is_some_and(|o| std::ptr::eq(o, event_ref));
                if !same(birth_ref) && !same(death_ref) {
                    let event = self.event(event_ref)?;
                    push(self.tr(&event.get_type().xml_str()), Some(&event))?;
                }
            }
        }
        if self.s.inc_par_addr {
            for addr in &person.address_list {
                let date = self.locale.get_date(addr.get_date_object());
                let place = get_address_str(addr);
                facts.push([self.tr("Address"), date, place, String::new()]);
            }
        }
        let mut plain = |label: String, text: String| {
            facts.push([label, text, String::new(), String::new()]);
        };
        // The parents known are in the sentence under the facts.
        if self.s.missing_info {
            let [father, mother] = self.parents_of(person)?;
            for (label, parent) in [("Father", father), ("Mother", mother)] {
                if parent.is_none() {
                    plain(self.tr(label), String::new());
                }
            }
        }
        if self.s.include_attrs {
            for attr in &person.attribute_list {
                plain(self.attr_type(attr), attr.value.clone());
            }
        }
        if self.s.inc_par_names {
            for alt_name in person.get_alternate_names() {
                let name = self
                    .locale
                    .name_display
                    .display_name(Some(alt_name))
                    .map_err(report_error)?;
                plain(self.tr(&alt_name.get_type().xml_str()), name);
            }
        }
        Ok(facts)
    }

    /// A spouse: who they are for the other, their name, their facts, their parents.
    fn compose_spouse(
        &self,
        doc: &mut dyn TextDoc,
        family: &Family,
        person: &Person,
        facts: &[[String; 4]],
    ) -> Result<(), ReportError> {
        let photo = self.photo(person)?;
        if photo.is_some() {
            // The photograph beside who they are, their parents included; the facts under it.
            doc.start_table("Portrait", "Saga-Portrait");
            doc.start_row();
            doc.start_cell("Saga-Cell", 1);
            Self::add_photo(doc, photo.as_ref(), "left", 2.5, 3.2);
            doc.end_cell();
            Self::lines_cell(doc, 1, &[]);
            doc.start_cell("Saga-Cell", 1);
        }
        Self::line(doc, "Saga-Caption", &self.spouse_word(person, family), None);
        let name = self.name_with_id(self.display(person)?, person.saga_id.as_ref());
        Self::line(doc, "Saga-Name", &name, self.mark(person)?.as_ref());
        if photo.is_some() {
            self.parentage(doc, person)?;
            doc.end_cell();
            doc.end_row();
            doc.end_table();
            Self::line(doc, "Saga-Gap", "", None);
            Self::line(doc, "Saga-Gap", "", None);
        }
        if !facts.is_empty() {
            doc.start_table("Facts", "Saga-Spouse");
            for [label, date, place, detail] in facts {
                doc.start_row();
                Self::lines_cell(doc, 1, &[("Saga-Label", label)]);
                let lines = [
                    ("Saga-Text", date.as_str()),
                    ("Saga-Text", place),
                    ("Saga-Detail", detail),
                ];
                Self::lines_cell(doc, 1, &lines);
                doc.end_row();
            }
            doc.end_table();
        }
        if photo.is_some() {
            return Ok(());
        }
        self.parentage(doc, person)
    }

    /// The notes of `notes`, across the page, where they may run over several.
    fn compose_notes(
        &self,
        doc: &mut dyn TextDoc,
        title: &str,
        notes: &[String],
    ) -> Result<(), ReportError> {
        for (index, handle) in notes.iter().enumerate() {
            if index == 0 {
                Self::line(doc, "Saga-Child", title, None);
            }
            let note = self.db.get_note_from_handle(handle).map_err(report_error)?;
            let html = note.r#type.value() == NoteType::HTML_CODE;
            doc.write_styled_note(note.get_styledtext(), note.format, "FGR-Note", html, false);
        }
        Ok(())
    }

    /// The sheet, under its title.
    fn compose_family(
        &self,
        doc: &mut dyn TextDoc,
        family: &Family,
        couple: &str,
    ) -> Result<(), ReportError> {
        // The title is written: who it is about follows.
        if !couple.is_empty() {
            Self::line(doc, "FGR-Title", couple, None);
        }

        let mut spouses = Vec::new();
        for handle in [family.get_father_handle(), family.get_mother_handle()] {
            let person = match handle.filter(|h| !h.is_empty()) {
                Some(handle) => self.person(handle)?,
                None if self.s.missing_info => Person::new(),
                None => continue,
            };
            let facts = self.spouse_facts(&person)?;
            spouses.push((person, facts));
        }
        doc.start_table("Couple", "Saga-Couple");
        doc.start_row();
        for (index, (person, facts)) in spouses.iter().enumerate() {
            if index > 0 {
                Self::lines_cell(doc, 1, &[]);
            }
            let frame = match person.get_gender() {
                Person::MALE => "Saga-Male",
                Person::FEMALE => "Saga-Female",
                _ => "Saga-Partner",
            };
            doc.start_cell(frame, 1);
            self.compose_spouse(doc, family, person, facts)?;
            doc.end_cell();
        }
        doc.end_row();
        doc.end_table();
        if self.s.inc_par_notes {
            for (person, _) in &spouses {
                let name = self.display(person)?;
                let title = self.tr("Notes for %s").replacen("%s", &name, 1);
                self.compose_notes(doc, &title, &person.note_list)?;
            }
        }

        if self.s.inc_par_mar {
            self.compose_relationship(doc, family)?;
        }

        let children = family.get_child_ref_list();
        if !children.is_empty() {
            Self::line(doc, "Saga-Section", &self.tr("Children"), None);
            doc.start_table("Children", "Saga-Children");
            for (index, child_ref) in children.iter().enumerate() {
                self.compose_child(doc, index + 1, child_ref.r#ref.as_deref().unwrap_or(""))?;
            }
            doc.end_table();
        }
        Ok(())
    }

    /// The relationship of the couple and its events, as `dump_marriage`.
    fn compose_relationship(
        &self,
        doc: &mut dyn TextDoc,
        family: &Family,
    ) -> Result<(), ReportError> {
        if family.event_ref_list.is_empty() && !self.s.missing_info && !self.s.include_attrs {
            return Ok(());
        }
        let relationship = self.tr(&family.get_relationship().xml_str());
        let header = self.tr("Relationship: %s").replacen("%s", &relationship, 1);
        let header = self.name_with_id(header, family.saga_id.as_ref());
        Self::line(doc, "Saga-Section", &header, None);

        doc.start_table("Relationship", "Saga-Facts");
        let mut marriage = None;
        let mut others = Vec::new();
        for event_ref in &family.event_ref_list {
            let event = self.event(event_ref)?;
            let role = event_ref.get_role().value();
            if event.get_type().value() != EventType::MARRIAGE {
                others.push(event);
            } else if marriage.is_none()
                && (role == EventRoleType::FAMILY || role == EventRoleType::PRIMARY)
            {
                marriage = Some(event);
            }
        }
        let (date, place, detail) = self.event_texts(marriage.as_ref())?;
        Self::fact(doc, &self.tr("Marriage"), &date, &place, &detail);
        for event in &others {
            let (date, place, detail) = self.event_texts(Some(event))?;
            let label = self.tr(&event.get_type().xml_str());
            Self::fact(doc, &label, &date, &place, &detail);
        }
        if self.s.include_attrs {
            for attr in &family.attribute_list {
                doc.start_row();
                Self::lines_cell(doc, 1, &[("Saga-Label", &self.attr_type(attr))]);
                Self::lines_cell(doc, 2, &[("Saga-Text", &attr.value)]);
                doc.end_row();
            }
        }
        doc.end_table();
        if self.s.inc_fam_notes {
            self.compose_notes(doc, &self.tr("Notes"), &family.note_list)?;
        }
        Ok(())
    }

    /// A child, as `dump_child`, in one row, which a page break does not cut.
    fn compose_child(
        &self,
        doc: &mut dyn TextDoc,
        index: usize,
        person_handle: &str,
    ) -> Result<(), ReportError> {
        let person = self.person(person_handle)?;
        doc.start_row();
        doc.start_cell("Saga-ChildRow", 1);
        Self::line(doc, "Saga-Index", &index.to_string(), None);
        doc.end_cell();

        doc.start_cell("Saga-ChildRow", 1);
        let photo = self.photo(&person)?;
        // With photographs, every child leaves them their column, so that the dates and places stay in line.
        if self.s.photos {
            doc.start_table("Portrait", "Saga-ChildPortrait");
            doc.start_row();
            doc.start_cell("Saga-Cell", 1);
        }
        let name = self.name_with_id(self.display(&person)?, person.saga_id.as_ref());
        let name = format!("{} {name}", get_gender_symbol(&person));
        Self::line(
            doc,
            "Saga-Child",
            name.trim_start(),
            self.mark(&person)?.as_ref(),
        );
        doc.start_table("Facts", "Saga-ChildFacts");
        let event_fact = |doc: &mut dyn TextDoc, label: &str, event: Option<&Event>| {
            let (mut date, mut place) = (String::new(), String::new());
            if let Some(event) = event {
                date = self.locale.get_date(event.get_date_object());
                if !event.place.is_empty() {
                    place = self.display_event(event)?;
                }
            }
            Self::fact(doc, &self.tr(label), &date, &place, "");
            Ok::<(), ReportError>(())
        };
        for (label, event_ref) in [
            ("Birth", person.get_birth_ref()),
            ("Death", person.get_death_ref()),
        ] {
            let event = event_ref.map(|r| self.event(r)).transpose()?;
            if event.is_some() || self.s.missing_info {
                event_fact(doc, label, event.as_ref())?;
            }
        }
        if self.s.inc_chi_mar {
            for family_handle in person.get_family_handle_list() {
                let family = self.family(family_handle)?;
                if let Some(spouse_id) = Self::spouse_of(person_handle, &family) {
                    let spouse = self.person(spouse_id)?;
                    let name = self.relative_name(&spouse)?;
                    let name = self.name_with_id(name, family.saga_id.as_ref());
                    doc.start_row();
                    Self::lines_cell(doc, 1, &[("Saga-Label", &self.tr("Spouse"))]);
                    doc.start_cell("Saga-Cell", 2);
                    Self::line(doc, "Saga-Text", &name, self.mark(&spouse)?.as_ref());
                    doc.end_cell();
                    doc.end_row();
                }
                for event_ref in &family.event_ref_list {
                    let event = self.event(event_ref)?;
                    if event.get_type().value() == EventType::MARRIAGE {
                        event_fact(doc, "Marriage", Some(&event))?;
                        break;
                    }
                }
            }
        }
        doc.end_table();
        if self.s.photos {
            doc.end_cell();
            doc.start_cell("Saga-Cell", 1);
            Self::line(doc, "Saga-Gap", "", None);
            Self::add_photo(doc, photo.as_ref(), "right", 2.0, 2.4);
            doc.end_cell();
            doc.end_row();
            doc.end_table();
        }
        Self::line(doc, "Saga-Gap", "", None);
        doc.end_cell();
        doc.end_row();
        Ok(())
    }
}

/// `FamilyGroup(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats. Photographs are read from the tree's media path in the process's environment.
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    write_report_with_media(database, menu, name_formats, doc, &MediaFiles::process())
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

        let filter = menu
            .get_option_by_name("filter")
            .and_then(|o| o.get_filter())
            .cloned();

        let flag = |name: &str| value_of(menu, name).truth();
        let s = Settings {
            saga_ids: flag("inc_id"),
            recursive: flag("recursive"),
            missing_info: flag("missinginfo"),
            generations: flag("generations"),
            inc_fam_notes: flag("incFamNotes"),
            inc_par_events: flag("incParEvents"),
            inc_par_addr: flag("incParAddr"),
            inc_par_notes: flag("incParNotes"),
            inc_par_names: flag("incParNames"),
            inc_par_mar: flag("incParMar"),
            inc_rel_dates: flag("incRelDates"),
            inc_chi_mar: flag("incChiMar"),
            include_attrs: flag("incattrs"),
            photos: flag(PHOTOS),
            place_format: value_of(menu, "place_format").as_int().unwrap_or(-1),
        };

        stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");

        let report = FamilyGroup {
            db,
            locale,
            media,
            s,
        };

        // `write_report`.
        let flist = db.get_handles_sorted(ObjKey::Family, &locale.locale);
        let fam_list = match &filter {
            None => flist,
            Some(filter) => filter
                .apply(db, Some(&flist), false)
                .map_err(report_error)?,
        };
        if fam_list.is_empty() {
            return Err(ReportError::new(
                &tr("Empty report"),
                &tr("You did not specify anybody"),
            ));
        }
        for family_handle in &fam_list {
            report.dump_family(doc, family_handle, 1)?;
            doc.page_break();
        }
        Ok(())
    })
}

/// `FamilyGroupOptions`.
pub struct FamilyGroupOptions {
    family_of_id: FamilyOfId,
}

impl FamilyGroupOptions {
    /// `FamilyGroupOptions(name, dbase)`: the options read the database through `family_of_id`.
    pub fn new(family_of_id: FamilyOfId) -> Self {
        FamilyGroupOptions { family_of_id }
    }

    /// `__update_filters`: the filters of the family `family_id`, its parents named in the option's name format.
    fn update_filters(menu: &mut Menu, family_of_id: &FamilyOfId) {
        let fid = value_of(menu, "family_id").py_str();
        let family = family_of_id(&fid);
        let nfv = value_of(menu, "name_format").as_int().unwrap_or(0);
        // `get_family_filters(database, family, include_single=True, name_format=nfv)`: the parents' names in the format `nfv`.
        let names = family.as_ref().map(|family| {
            let mut displayer = saga_calc::display_name::displayer();
            let real_format = displayer.get_default_format();
            displayer.set_default_format(nfv);
            let name = |person: &Option<Person>, unknown: &str| match person {
                Some(person) => displayer.display(person).unwrap_or_default(),
                None => tr(unknown),
            };
            let father_name = name(&family.father, "unknown father");
            let mother_name = name(&family.mother, "unknown mother");
            displayer.set_default_format(real_format);
            (father_name, mother_name, family.saga_id.clone())
        });
        let filter_list = get_family_filters(
            names
                .as_ref()
                .map(|(f, m, id)| (f.as_str(), m.as_str(), id.as_str())),
            true,
        );
        menu.set_filters("filter", filter_list);
    }

    /// `__filter_changed`: the family is needed by every filter but "Every family"; recursion only for the center family alone.
    fn filter_changed(menu: &mut Menu) {
        let filter_value = value_of(menu, "filter").as_int();
        // "Entire Database" (as "include_single=True"); the other filters need a center family (assume custom ones too).
        menu.set_available("family_id", filter_value != Some(1));

        // only allow recursion if the center family is the only family
        if menu.get_option_by_name("recursive").is_some() {
            if filter_value == Some(0) {
                menu.set_available("recursive", true);
            } else {
                menu.set_value("recursive", PyValue::Bool(false));
                menu.set_available("recursive", false);
            }
        }
    }

    /// `__recursive_changed`.
    fn recursive_changed(menu: &mut Menu) {
        let recursive_value = value_of(menu, "recursive").truth();
        menu.set_available("generations", recursive_value);
    }
}

/// A `BooleanOption` with its help, added to `category`.
fn add_bool(menu: &mut Menu, category: &str, name: &str, label: &str, value: bool, help: &str) {
    let mut option = MenuOption::boolean(&tr(label), value);
    option.set_help(&tr(help));
    menu.add_option(category, name, option);
}

impl OptionsClass for FamilyGroupOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut filter = MenuOption::filter(&tr("Filter"), 0);
        filter.set_help(&tr("Select the filter to be applied to the report."));
        menu.add_option(&category_name, "filter", filter);
        menu.connect(
            "filter",
            Signal::ValueChanged,
            Rc::new(Self::filter_changed),
        );

        let mut fid = MenuOption::family(&tr("Center Family"));
        fid.set_help(&tr("The center family for the filter"));
        menu.add_option(&category_name, "family_id", fid);
        let family_of_id = self.family_of_id.clone();
        menu.connect(
            "family_id",
            Signal::ValueChanged,
            Rc::new(move |menu: &mut Menu| Self::update_filters(menu, &family_of_id)),
        );

        add_bool(
            menu,
            &category_name,
            "recursive",
            "Recursive (down)",
            false,
            "Create reports for all descendants of this family.",
        );
        menu.connect(
            "recursive",
            Signal::ValueChanged,
            Rc::new(Self::recursive_changed),
        );

        let category_name = tr("Report Options (2)");

        stdoptions::add_name_format_option(menu, &category_name);
        let family_of_id = self.family_of_id.clone();
        menu.connect(
            "name_format",
            Signal::ValueChanged,
            Rc::new(move |menu: &mut Menu| Self::update_filters(menu, &family_of_id)),
        );

        Self::update_filters(menu, &self.family_of_id);

        stdoptions::add_place_format_option(menu, &category_name);
        stdoptions::add_private_data_option(menu, &category_name, true);
        stdoptions::add_living_people_option(
            menu,
            &category_name,
            saga_calc::proxy::living::LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            true,
        );
        stdoptions::add_localization_option(menu, &category_name);
        stdoptions::add_date_format_option(menu, &category_name, "trans");

        let category_name = tr("Include");
        for (name, label, value, help) in [
            (
                "incParMar",
                "Parent Marriage",
                true,
                "Whether to include marriage information for parents.",
            ),
            (
                "incParEvents",
                "Parent Events",
                false,
                "Whether to include events for parents.",
            ),
            (
                "incParAddr",
                "Parent Addresses",
                false,
                "Whether to include addresses for parents.",
            ),
            (
                "incParNotes",
                "Parent Notes",
                false,
                "Whether to include notes for parents.",
            ),
            (
                "incattrs",
                "Parent Attributes",
                false,
                "Whether to include attributes.",
            ),
            (
                "incParNames",
                "Alternate Parent Names",
                false,
                "Whether to include alternate names for parents.",
            ),
        ] {
            add_bool(menu, &category_name, name, label, value, help);
        }

        add_bool(
            menu,
            &category_name,
            PHOTOS,
            "Photographs of the people",
            false,
            "Whether to show the first photograph of the parents and of the children.",
        );

        let category_name = tr("Include (2)");
        stdoptions::add_saga_id_option(menu, &category_name, false);
        for (name, label, value, help) in [
            (
                "incFamNotes",
                "Family Notes",
                false,
                "Whether to include notes for families.",
            ),
            (
                "incRelDates",
                "Dates of Relatives",
                false,
                "Whether to include dates for relatives (father, mother, spouse).",
            ),
            (
                "incChiMar",
                "Children Marriages",
                true,
                "Whether to include marriage information for children.",
            ),
            (
                "generations",
                "Generation numbers (recursive only)",
                false,
                "Whether to include the generation on each report (recursive only).",
            ),
            (
                "missinginfo",
                "Print fields for missing information",
                true,
                "Whether to include fields for missing information.",
            ),
        ] {
            add_bool(menu, &category_name, name, label, value, help);
        }
    }

    /// Make default output style for the Family Group Report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        let mut para = ParagraphStyle::new();
        // Paragraph Styles
        let mut font = FontStyle::new();
        font.set_size(4.0);
        para.set_font(&font);
        default_style.add_paragraph_style("FGR-blank", &para);

        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(16.0);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_header_level(1);
        para.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("FGR-Title", &para);

        let mut font = FontStyle::new();
        font.set_type_face(FONT_SERIF);
        font.set_size(10.0);
        font.set_bold(0);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_description(&tr("The basic style used for the text display."));
        default_style.add_paragraph_style("FGR-Normal", &para);

        let mut para = ParagraphStyle::new();
        let mut font = FontStyle::new();
        font.set_type_face(FONT_SERIF);
        font.set_size(10.0);
        font.set_bold(0);
        para.set_font(&font);
        para.set(ParaSet {
            lmargin: Some(0.0),
            ..Default::default()
        });
        para.set_top_margin(0.0);
        para.set_bottom_margin(0.0);
        para.set_description(&tr("The basic style used for the note display."));
        default_style.add_paragraph_style("FGR-Note", &para);

        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(10.0);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_description(&tr("The style used for the text related to the children."));
        default_style.add_paragraph_style("FGR-ChildText", &para);

        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(12.0);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_header_level(3);
        para.set_description(&tr("The style used for the parent's name"));
        default_style.add_paragraph_style("FGR-ParentName", &para);

        // Table Styles
        let cell_style = |padding: f64, top: i64, bottom: i64| {
            let mut cell = TableCellStyle::new();
            cell.set_padding(padding);
            cell.set_top_border(top);
            cell.set_bottom_border(bottom);
            cell.set_right_border(1);
            cell.set_left_border(1);
            cell
        };
        default_style.add_cell_style("FGR-ParentHead", &cell_style(0.2, 1, 1));
        default_style.add_cell_style("FGR-TextContents", &cell_style(0.1, 0, 1));
        default_style.add_cell_style("FGR-TextChild1", &cell_style(0.1, 0, 0));
        default_style.add_cell_style("FGR-TextChild2", &cell_style(0.1, 0, 1));
        default_style.add_cell_style("FGR-TextContentsEnd", &cell_style(0.1, 0, 1));
        default_style.add_cell_style("FGR-ChildName", &cell_style(0.2, 0, 1));

        let mut table = TableStyle::new();
        table.set_width(100);
        table.set_columns(3);
        table.set_column_width(0, 20);
        table.set_column_width(1, 40);
        table.set_column_width(2, 40);
        default_style.add_table_style("FGR-ParentTable", &table);

        let mut table = TableStyle::new();
        table.set_width(100);
        table.set_columns(4);
        table.set_column_width(0, 7);
        table.set_column_width(1, 18);
        table.set_column_width(2, 35);
        table.set_column_width(3, 40);
        default_style.add_table_style("FGR-ChildTable", &table);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spouses_are_husband_and_wife_only_when_married() {
        assert_eq!(spouse_msgid(Person::MALE, true), "Husband");
        assert_eq!(spouse_msgid(Person::FEMALE, true), "Wife");
        assert_eq!(spouse_msgid(Person::UNKNOWN, true), "Partner");
        assert_eq!(spouse_msgid(Person::MALE, false), "Partner");
        assert_eq!(spouse_msgid(Person::FEMALE, false), "Partner");
    }
}
