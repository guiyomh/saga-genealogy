//! Port of gramps/plugins/textreport/indivcomplete.py: for each person the filter chooses, a summary with their first photograph, then tables of their relationship to the home person, alternate names, events by group, alternate parents, families, addresses, associations, attributes, LDS ordinances, tags, images and notes, and the endnotes of their sources.
//!
//! Deviations (`port/notes.md`, M8): Gramps reads media files through `media_path_full(database, path)` and warns through the report's `User`; Saga's report takes both from its caller ([`MediaFiles`]), as the Detailed Ancestral report does. The options read the database through a lookup of a person by Gramps ID ([`PersonOfId`]); a filter's matches come in handle order, where Gramps gives them in the order of a Python `set` (`GenericFilter.apply`). A media of the gallery missing from the database is an error of the database, where Gramps' proxies may return `None` and the report then asks the user to repair the tree (`notify_db_repair`). `CacheProxyDb` only caches reads and is not ported.

use std::collections::HashMap;
use std::rc::Rc;

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::lds::TEMPLES;
use saga_calc::relationship::{RelationshipCalculator, get_relationship_calculator};
use saga_db::dbconst::ObjKey;
use saga_model::attribute::Attribute;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::ldsord::LdsOrd;
use saga_model::mediaref::MediaRef;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::styledtext::StyledText;

use super::{preferences_name_format, value_of};
use crate::docgen::textdoc::{Crop, INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{
    FONT_SANS_SERIF, FontStyle, PARA_ALIGN_CENTER, PARA_ALIGN_RIGHT, ParagraphStyle, StyleSheet,
    TableCellStyle, TableStyle,
};
use crate::drawreport::ancestortree::report_error;
use crate::graph::relgraph::PersonOfId;
use crate::menu::{Menu, MenuOption, Signal};
use crate::report::ReportError;
use crate::report::bibliography::Bibliography;
use crate::report::endnotes;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
pub use crate::report::utils::MediaFiles;
use crate::report::utils::{
    get_address_str, get_person_filters, get_person_mark, insert_image, pt2cm,
};
use crate::tr;

/// `CUSTOM`.
const CUSTOM: &str = "Custom";

/// `SECTION_LIST`: the event groups of `EventType`'s menu, then "Custom".
fn section_list() -> Vec<&'static str> {
    let mut list: Vec<&str> = <EventType as SagaType>::get_menu_standard_xml()
        .iter()
        .map(|(group, _)| *group)
        .collect();
    list.push(CUSTOM);
    list
}

/// `TYPE2GROUP`: the group of each event type.
fn type2group() -> HashMap<i32, &'static str> {
    let mut map = HashMap::new();
    for (group, types) in <EventType as SagaType>::get_menu_standard_xml() {
        for event_type in *types {
            map.insert(*event_type, *group);
        }
    }
    map.insert(EventType::CUSTOM, CUSTOM);
    map.insert(EventType::UNKNOWN, "Unknown");
    map
}

/// The options the report reads in `__init__`.
struct Settings {
    use_pagebreak: bool,
    sort: bool,
    name_is_title: bool,
    use_attrs: bool,
    use_census: bool,
    use_saga_id: bool,
    use_images: bool,
    use_notes: bool,
    use_srcs: bool,
    use_src_notes: bool,
    use_tags: bool,
    section_list: Vec<String>,
    place_format: i64,
    increlname: bool,
}

/// `IndivCompleteReport`.
struct IndivCompleteReport<'a> {
    db: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    media: &'a MediaFiles<'a>,
    s: Settings,
    home_person: Option<Person>,
    rel_calc: Option<RelationshipCalculator>,
    bibli: Bibliography,
    family_notes_list: Vec<String>,
    names_notes_list: Vec<String>,
    mime0: Option<String>,
    person: Person,
}

impl IndivCompleteReport<'_> {
    fn tr(&self, msgid: &str) -> String {
        self.locale.tr(msgid)
    }

    fn get_person(&self, handle: &str) -> Result<Person, ReportError> {
        self.db.get_person_from_handle(handle).map_err(report_error)
    }

    fn mark(&self, person: &Person) -> Result<Option<IndexMark>, ReportError> {
        get_person_mark(self.db, Some(person)).map_err(report_error)
    }

    fn display(&self, person: &Person) -> Result<String, ReportError> {
        self.locale
            .name_display
            .display(person)
            .map_err(report_error)
    }

    /// `attr.get_type().type2base()`: Gramps raises `IndexError` out of its table.
    fn type2base(attr: &Attribute) -> Result<String, ReportError> {
        attr.r#type
            .type2base()
            .ok_or_else(|| ReportError::new("list index out of range", ""))
    }

    /// A place's name and its endnotes, for an event or an LDS ordinance: `_pd.display_event(self._db, event, self.place_format)` and `self._cite_endnote(place)`.
    fn place_of(
        &mut self,
        place_handle: &str,
        date: &saga_date::date::Date,
    ) -> Result<(String, String), ReportError> {
        if place_handle.is_empty() {
            return Ok((String::new(), String::new()));
        }
        let place = self
            .db
            .get_place_from_handle(place_handle)
            .map_err(report_error)?;
        let place_name = saga_calc::display_place::displayer()
            .display(self.db, Some(&place), Some(date), self.s.place_format)
            .map_err(report_error)?;
        let place_endnote = self.cite_endnote(&place, "")?;
        Ok((place_name, place_endnote))
    }

    /// A note with its Gramps ID when asked, as `write_styled_note(text, note.get_format(), "IDS-Normal", contains_html=...)`.
    fn write_note_text(&self, doc: &mut dyn TextDoc, notehandle: &str) -> Result<(), ReportError> {
        let note = self
            .db
            .get_note_from_handle(notehandle)
            .map_err(report_error)?;
        let mut text = note.get_styledtext().clone();
        if self.s.use_saga_id {
            // `StyledText + str`: the tags are kept.
            text = StyledText::new(
                format!(
                    "{} [{}]",
                    text.string,
                    note.saga_id.as_deref().unwrap_or("")
                ),
                text.tags.clone(),
            );
        }
        doc.write_styled_note(
            &text,
            note.format,
            "IDS-Normal",
            note.r#type.value() == NoteType::HTML_CODE,
            false,
        );
        Ok(())
    }

    /// `write_fact`: writes a single event.
    fn write_fact(
        &mut self,
        doc: &mut dyn TextDoc,
        event_ref: &EventRef,
        event: &Event,
        show_type: bool,
    ) -> Result<(), ReportError> {
        let role = event_ref.get_role();
        let description = event.description.clone();

        let date = self.locale.get_date(event.get_date_object());
        let (place_name, place_endnote) = self.place_of(&event.place, event.get_date_object())?;
        let date_place = self.combine("%(str1)s in %(str2)s. ", "%s. ", &date, &place_name);

        let (column_1, column_2) = if show_type {
            // Groups with more than one type
            let mut column_1 = self.tr(&event.get_type().xml_str());
            if role.value() != EventRoleType::PRIMARY && role.value() != EventRoleType::FAMILY {
                column_1 = column_1 + " (" + &self.tr(&role.xml_str()) + ")";
            }
            // Translators: needed for Arabic, ignore otherwise
            let column_2 = self.combine("%(str1)s, %(str2)s", "%s", &description, &date_place);
            (column_1, column_2)
        } else {
            // Groups with a single type (remove event type from first column)
            // Translators: needed for Arabic, ignore otherwise
            let column_2 = self.combine("%(str1)s, %(str2)s", "%s", &description, &place_name);
            (date.clone(), column_2)
        };

        let event_ref_endnotes = self.cite_endnote(event_ref, &place_endnote)?;
        let endnotes = self.cite_endnote(event, &event_ref_endnotes)?;

        doc.start_row();
        self.write_cell(doc, &column_1, None, None, "IDS-Normal", 1);
        doc.start_cell("IDS-NormalCell", 1);
        doc.about("event", event.handle.as_deref().unwrap_or(""));
        doc.start_paragraph("IDS-Normal", None);
        doc.write_text(&column_2, None, false);
        if !endnotes.is_empty() {
            doc.start_superscript();
            doc.write_text(&endnotes, None, false);
            doc.end_superscript();
        }
        doc.end_paragraph();

        let attrs: Vec<Attribute> = event
            .attribute_list
            .iter()
            .chain(&event_ref.attribute_list)
            .cloned()
            .collect();
        self.do_attributes(doc, &attrs)?;

        for notehandle in &event.note_list {
            self.write_note_text(doc, notehandle)?;
        }

        doc.end_cell();
        doc.end_row();
        Ok(())
    }

    /// `write_p_entry`: write parent entry.
    fn write_p_entry(
        &self,
        doc: &mut dyn TextDoc,
        label: &str,
        parent_name: &str,
        rel_type: &str,
        pmark: Option<&IndexMark>,
    ) {
        doc.start_row();
        self.write_cell(doc, label, None, None, "IDS-Normal", 1);
        if !parent_name.is_empty() {
            // Translators: e.g. (a stepfather): John Smith, relationship: Step
            let text = self
                .tr("%(parent-name)s, relationship: %(rel-type)s")
                .replace("%(parent-name)s", parent_name)
                .replace("%(rel-type)s", &self.tr(rel_type));
            self.write_cell(doc, &text, None, pmark, "IDS-Normal", 1);
        } else {
            self.write_cell(doc, "", None, None, "IDS-Normal", 1);
        }
        doc.end_row();
    }

    /// The start of a section: a table with its title.
    fn section_head(&self, doc: &mut dyn TextDoc, table: &str, title: &str, cells: usize) {
        doc.start_table(table, "IDS-IndTable");
        doc.start_row();
        doc.start_cell("IDS-TableHead", cells);
        self.write_paragraph(doc, title, None, None, "IDS-SectionTitle");
        doc.end_cell();
        doc.end_row();
    }

    /// The end of a section: the table, then an empty paragraph.
    fn section_end(doc: &mut dyn TextDoc) {
        doc.end_table();
        doc.start_paragraph("IDS-Normal", None);
        doc.end_paragraph();
    }

    /// `write_note`.
    fn write_note(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let mut notelist = self.person.note_list.clone();
        notelist.extend(self.family_notes_list.iter().cloned());
        for note_handle in &self.names_notes_list {
            if !notelist.contains(note_handle) {
                notelist.push(note_handle.clone());
            }
        }
        if notelist.is_empty() || !self.s.use_notes {
            return Ok(());
        }
        self.section_head(doc, "note", &self.tr("Notes"), 2);

        for notehandle in &notelist {
            doc.start_row();
            doc.start_cell("IDS-NormalCell", 2);
            self.write_note_text(doc, notehandle)?;
            doc.end_cell();
            doc.end_row();
        }

        Self::section_end(doc);
        Ok(())
    }

    /// `write_alt_parents`.
    fn write_alt_parents(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let family_handle_list = self.person.get_parent_family_handle_list();
        if family_handle_list.len() < 2 {
            return Ok(());
        }

        self.section_head(doc, "altparents", &self.tr("Alternate Parents"), 2);

        for family_handle in family_handle_list {
            if Some(family_handle) == self.person.get_main_parents_family_handle() {
                continue;
            }

            let family = self
                .db
                .get_family_from_handle(family_handle)
                .map_err(report_error)?;

            // Get the mother and father relationships
            let mut frel = String::new();
            let mut mrel = String::new();
            for child_ref in family.get_child_ref_list() {
                if child_ref.r#ref == self.person.handle {
                    frel = child_ref.get_father_relation().to_string();
                    mrel = child_ref.get_mother_relation().to_string();
                }
            }

            match family.get_father_handle().filter(|h| !h.is_empty()) {
                Some(father_handle) => {
                    let father = self.get_person(father_handle)?;
                    let fname = self.display(&father)?;
                    let mark = self.mark(&father)?;
                    self.write_p_entry(doc, &self.tr("Father"), &fname, &frel, mark.as_ref());
                }
                None => self.write_p_entry(doc, &self.tr("Father"), "", "", None),
            }

            match family.get_mother_handle().filter(|h| !h.is_empty()) {
                Some(mother_handle) => {
                    let mother = self.get_person(mother_handle)?;
                    let mname = self.display(&mother)?;
                    let mark = self.mark(&mother)?;
                    self.write_p_entry(doc, &self.tr("Mother"), &mname, &mrel, mark.as_ref());
                }
                None => self.write_p_entry(doc, &self.tr("Mother"), "", "", None),
            }
        }

        Self::section_end(doc);
        Ok(())
    }

    /// `get_name`: prepare the name to display.
    fn get_name(&self, person: &Person) -> Result<String, ReportError> {
        let name = self.display(person)?;
        if self.s.use_saga_id {
            Ok(format!(
                "{name} [{}]",
                person.saga_id.as_deref().unwrap_or("")
            ))
        } else {
            Ok(name)
        }
    }

    /// `write_home_relationship`: the person's relationship to the home/default person.
    fn write_home_relationship(&mut self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        if !self.s.increlname {
            return Ok(());
        }
        let Some(home_person) = &self.home_person else {
            return Ok(());
        };
        if home_person.handle == self.person.handle {
            return Ok(());
        }
        let Some(rel_calc) = self.rel_calc.as_mut() else {
            return Ok(());
        };
        let (home_relationship, _, _) = rel_calc
            .get_one_relationship(
                self.db,
                Some(home_person),
                &self.person,
                Some(&self.locale.locale),
            )
            .map_err(report_error)?;
        if home_relationship.is_empty() {
            return Ok(());
        }

        self.section_head(
            doc,
            "homerelation",
            &self.tr("Relationship to home person"),
            2,
        );
        doc.start_row();
        self.write_cell(doc, &home_relationship, None, None, "IDS-Normal", 2);
        doc.end_row();
        Self::section_end(doc);
        Ok(())
    }

    /// `write_alt_names`.
    fn write_alt_names(&mut self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let alt_names = self.person.get_alternate_names().clone();
        if alt_names.is_empty() {
            return Ok(());
        }

        self.section_head(doc, "altnames", &self.tr("Alternate Names"), 2);

        for name in &alt_names {
            self.names_notes_list.extend(name.note_list.iter().cloned());
            let name_type = self.tr(&name.get_type().xml_str());
            doc.start_row();
            self.write_cell(doc, &name_type, None, None, "IDS-Normal", 1);
            let text = self
                .locale
                .name_display
                .display_name(Some(name))
                .map_err(report_error)?;
            let endnotes = self.cite_endnote(name, "")?;
            self.write_cell(doc, &text, Some(&endnotes), None, "IDS-Normal", 1);
            doc.end_row();
        }
        Self::section_end(doc);
        Ok(())
    }

    /// `write_addresses`.
    fn write_addresses(&mut self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let alist = self.person.address_list.clone();
        if alist.is_empty() {
            return Ok(());
        }

        self.section_head(doc, "addresses", &self.tr("Addresses"), 2);

        for addr in &alist {
            let text = get_address_str(addr);
            let date = self.locale.get_date(addr.get_date_object());
            let endnotes = self.cite_endnote(addr, "")?;
            doc.start_row();
            self.write_cell(doc, &date, None, None, "IDS-Normal", 1);
            self.write_cell(doc, &text, Some(&endnotes), None, "IDS-Normal", 1);
            doc.end_row();
        }
        Self::section_end(doc);
        Ok(())
    }

    /// `write_associations`.
    fn write_associations(&mut self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let person_refs = self.person.get_person_ref_list().clone();
        if person_refs.is_empty() {
            return Ok(());
        }

        self.section_head(doc, "associations", &self.tr("Associations"), 2);
        for person_ref in &person_refs {
            let endnotes = self.cite_endnote(person_ref, "")?;
            let relationship = &person_ref.rel;
            let associate = self.get_person(person_ref.r#ref.as_deref().unwrap_or(""))?;
            let associate_name = self.display(&associate)?;
            doc.start_row();
            self.write_cell(doc, &self.tr(relationship), None, None, "IDS-Normal", 1);
            self.write_cell(doc, &associate_name, Some(&endnotes), None, "IDS-Normal", 1);
            doc.end_row();
        }
        Self::section_end(doc);
        Ok(())
    }

    /// `write_attributes`.
    fn write_attributes(&mut self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let attr_list = self.person.attribute_list.clone();
        if attr_list.is_empty() || !self.s.use_attrs {
            return Ok(());
        }

        self.section_head(doc, "attributes", &self.tr("Attributes"), 2);

        for attr in &attr_list {
            let attr_type = Self::type2base(attr)?;
            doc.start_row();
            self.write_cell(doc, &self.tr(&attr_type), None, None, "IDS-Normal", 1);
            let endnotes = self.cite_endnote(attr, "")?;
            self.write_cell(doc, &attr.value, Some(&endnotes), None, "IDS-Normal", 1);
            doc.end_row();
        }
        Self::section_end(doc);
        Ok(())
    }

    /// The cells of an LDS ordinance: type with its endnotes, date, status, temple and place.
    fn lds_cells(&mut self, lds_ord: &LdsOrd) -> Result<[(String, String); 5], ReportError> {
        let otype = self.tr(&lds_ord.type2str());
        let date = self.locale.get_date(lds_ord.get_date_object());
        let status = self.tr(&lds_ord.status2str());
        let temple = TEMPLES.name(lds_ord.get_temple());
        let (place_name, place_endnote) =
            self.place_of(&lds_ord.place, lds_ord.get_date_object())?;
        let endnotes = self.cite_endnote(lds_ord, &place_endnote)?;
        Ok([
            (otype, endnotes),
            (date, String::new()),
            (status, String::new()),
            (temple, String::new()),
            (place_name, String::new()),
        ])
    }

    /// The headings of an ordinance table.
    fn lds_headings(&self, doc: &mut dyn TextDoc) {
        for heading in ["Type", "Date", "Status", "Temple", "Place"] {
            self.write_cell(doc, &self.tr(heading), None, None, "IDS-TableSection", 1);
        }
    }

    /// `write_LDS_ordinances`.
    fn write_lds_ordinances(&mut self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let ord_list = self.person.lds_ord_list.clone();
        if ord_list.is_empty() {
            return Ok(());
        }

        self.section_head(doc, "ordinances", &self.tr("LDS Ordinance"), 2);
        doc.end_table();

        doc.start_table("ordinances3", "IDS-OrdinanceTable");
        doc.start_row();
        self.lds_headings(doc);
        doc.end_row();

        for lds_ord in &ord_list {
            let cells = self.lds_cells(lds_ord)?;
            doc.start_row();
            for (text, endnotes) in &cells {
                self.write_cell(doc, text, Some(endnotes), None, "IDS-Normal", 1);
            }
            doc.end_row();
        }
        Self::section_end(doc);
        Ok(())
    }

    /// `write_tags`.
    fn write_tags(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let thlist = &self.person.tag_list;
        if thlist.is_empty() || !self.s.use_tags {
            return Ok(());
        }
        let mut tags = Vec::new();

        self.section_head(doc, "tags", &self.tr("Tags"), 2);
        for tag_handle in thlist {
            let tag = self
                .db
                .get_tag_from_handle(tag_handle)
                .map_err(report_error)?;
            tags.push(tag.name);
        }
        tags.sort();
        for text in &tags {
            doc.start_row();
            self.write_cell(doc, text, None, None, "IDS-Normal", 2);
            doc.end_row();
        }
        Self::section_end(doc);
        Ok(())
    }

    /// `write_images`.
    fn write_images(&mut self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let media_list = self.person.media_list.clone();
        if !self.s.use_images || media_list.is_empty() {
            return Ok(());
        }

        let mut i_total = 0;
        for media_ref in &media_list {
            if let Some(media_handle) = media_ref.r#ref.as_deref().filter(|h| !h.is_empty()) {
                let media = self
                    .db
                    .get_media_from_handle(media_handle)
                    .map_err(report_error)?;
                if media.get_mime_type().starts_with("image") {
                    i_total += 1;
                }
            }
        }
        if i_total == 0 {
            return Ok(());
        }
        // if there is only one image, and it is the first Gallery item, it
        // will be shown up at the top, so there's no reason to show it here;
        // but if there's only one image and it is not the first Gallery
        // item (maybe the first is a PDF, say), then we need to show it
        if i_total == 1
            && self
                .mime0
                .as_deref()
                .is_some_and(|mime| mime.starts_with("image"))
        {
            return Ok(());
        }

        doc.start_table("images", "IDS-GalleryTable");
        let cells = 3; // the GalleryTable has 3 cells
        doc.start_row();
        doc.start_cell("IDS-TableHead", cells);
        self.write_paragraph(doc, &self.tr("Images"), None, None, "IDS-SectionTitle");
        doc.end_cell();
        doc.end_row();
        let mut image_count = 0;
        for media_ref in &media_list {
            let media = self
                .db
                .get_media_from_handle(media_ref.r#ref.as_deref().unwrap_or(""))
                .map_err(report_error)?;
            let mime_type = media.get_mime_type();
            if !mime_type.starts_with("image") {
                continue;
            }
            let description = media.get_description();
            if image_count % cells == 0 {
                doc.start_row();
            }
            doc.start_cell("IDS-NormalCell", 1);
            self.write_paragraph(doc, description, None, None, "IDS-ImageCaption");
            let filename = (self.media.path_full)(self.db, media.get_path());
            if let Some((title, warning)) = insert_image(
                self.db, doc, media_ref, &filename, 5.0, 5.0, "", None, "center",
            )
            .map_err(report_error)?
            {
                (self.media.warn)(&title, &warning);
            }
            let attrs: Vec<Attribute> = media
                .attribute_list
                .iter()
                .chain(&media_ref.attribute_list)
                .cloned()
                .collect();
            self.do_attributes(doc, &attrs)?;
            doc.end_cell();
            if image_count % cells == cells - 1 {
                doc.end_row();
            }
            image_count += 1;
        }
        if image_count % cells != 0 {
            doc.end_row();
        }
        Self::section_end(doc);
        Ok(())
    }

    /// `write_families`.
    fn write_families(&mut self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let family_handle_list = self.person.get_family_handle_list().clone();
        if family_handle_list.is_empty() {
            return Ok(());
        }

        self.section_head(doc, "three", &self.tr("Families"), 2);
        doc.end_table();

        for family_handle in &family_handle_list {
            doc.start_table("three", "IDS-IndTable");
            let family = self
                .db
                .get_family_from_handle(family_handle)
                .map_err(report_error)?;
            self.family_notes_list
                .extend(family.note_list.iter().cloned());
            let spouse_id = if self.person.handle.as_ref() == family.get_father_handle() {
                family.get_mother_handle()
            } else {
                family.get_father_handle()
            };
            doc.start_row();
            doc.start_cell("IDS-NormalCell", 2);
            doc.about("family", family_handle);
            let (text, mark) = match spouse_id.filter(|h| !h.is_empty()) {
                Some(spouse_id) => {
                    let spouse = self.get_person(spouse_id)?;
                    (self.get_name(&spouse)?, self.mark(&spouse)?)
                }
                None => (self.tr("unknown"), None),
            };
            let endnotes = self.cite_endnote(&family, "")?;
            self.write_paragraph(doc, &text, Some(&endnotes), mark.as_ref(), "IDS-Spouse");
            doc.end_cell();
            doc.end_row();

            for (event_ref, event) in self.get_event_list(&family.event_ref_list)? {
                self.write_fact(doc, &event_ref, &event, true)?;
            }

            let child_ref_list = family.get_child_ref_list();
            if !child_ref_list.is_empty() {
                doc.start_row();
                self.write_cell(doc, &self.tr("Children"), None, None, "IDS-Normal", 1);
                doc.start_cell("IDS-ListCell", 1);
                for child_ref in child_ref_list {
                    let child = self.get_person(child_ref.r#ref.as_deref().unwrap_or(""))?;
                    let name = self.get_name(&child)?;
                    let mark = self.mark(&child)?;
                    let endnotes = self.cite_endnote(child_ref, "")?;
                    self.write_paragraph(doc, &name, Some(&endnotes), mark.as_ref(), "IDS-Normal");
                }
                doc.end_cell();
                doc.end_row();
            }

            let attr_list = &family.attribute_list;
            if !attr_list.is_empty() && self.s.use_attrs {
                doc.start_row();
                self.write_cell(doc, &self.tr("Attributes"), None, None, "IDS-Normal", 1);
                doc.start_cell("IDS-ListCell", 1);
                self.do_attributes(doc, attr_list)?;
                doc.end_cell();
                doc.end_row();
            }

            doc.end_table();

            let ord_list = &family.lds_ord_list;
            if !ord_list.is_empty() {
                doc.start_table("ordinances2", "IDS-OrdinanceTable2");
                doc.start_row();
                self.write_cell(doc, &self.tr("LDS Ordinance"), None, None, "IDS-Normal", 1);
                self.lds_headings(doc);
                doc.end_row();

                for lds_ord in ord_list {
                    let cells = self.lds_cells(lds_ord)?;
                    doc.start_row();
                    self.write_cell(doc, "", None, None, "IDS-Normal", 1);
                    for (text, endnotes) in &cells {
                        self.write_cell(doc, text, Some(endnotes), None, "IDS-Normal", 1);
                    }
                    doc.end_row();
                }
                doc.end_table();
            }
        }

        doc.start_paragraph("IDS-Normal", None);
        doc.end_paragraph();
        Ok(())
    }

    /// `get_event_list`: the (EventRef, Event) pairs, ordered by event date if the user option is set.
    fn get_event_list(
        &self,
        event_ref_list: &[EventRef],
    ) -> Result<Vec<(EventRef, Event)>, ReportError> {
        let mut event_list = Vec::new();
        for (ind, event_ref) in event_ref_list.iter().enumerate() {
            let event = self
                .db
                .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
                .map_err(report_error)?;
            if event.get_type().value() == EventType::CENSUS && !self.s.use_census {
                continue;
            }
            let sort_value = event.get_date_object().get_sort_value();
            // first sort on date, equal dates, then sort as in GUI.
            event_list.push((format!("{sort_value}{ind:04}"), event_ref.clone(), event));
        }

        if self.s.sort {
            event_list.sort_by(|a, b| a.0.cmp(&b.0));
        }

        Ok(event_list
            .into_iter()
            .map(|(_, event_ref, event)| (event_ref, event))
            .collect())
    }

    /// `write_section`: writes events in a single event group.
    fn write_section(
        &mut self,
        doc: &mut dyn TextDoc,
        event_ref_list: &[EventRef],
        event_group_sect: &str,
    ) -> Result<(), ReportError> {
        self.section_head(doc, event_group_sect, &self.tr(event_group_sect), 2);

        for (event_ref, event) in self.get_event_list(event_ref_list)? {
            self.write_fact(doc, &event_ref, &event, true)?;
        }

        Self::section_end(doc);
        Ok(())
    }

    /// `write_events`: the events, in a separate section for each event group the user chose, the others in the first group's.
    fn write_events(&mut self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let sections = section_list();
        let type2group = type2group();
        let mut event_dict: HashMap<&str, Vec<EventRef>> = HashMap::new();
        for event_ref in &self.person.event_ref_list {
            let event = self
                .db
                .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
                .map_err(report_error)?;
            let value = event.get_type().value();
            let mut group = *type2group
                .get(&value)
                .ok_or_else(|| ReportError::new(&value.to_string(), ""))?;
            if !self.s.section_list.contains(&tr(group)) {
                group = sections[0];
            }
            event_dict.entry(group).or_default().push(event_ref.clone());
        }

        // Write separate event group sections
        for group in &sections {
            if let Some(refs) = event_dict.get(group) {
                self.write_section(doc, refs, group)?;
            }
        }
        Ok(())
    }

    /// `write_cell`.
    fn write_cell(
        &self,
        doc: &mut dyn TextDoc,
        text: &str,
        endnotes: Option<&str>,
        mark: Option<&IndexMark>,
        style: &str,
        span: usize,
    ) {
        doc.start_cell("IDS-NormalCell", span);
        self.write_paragraph(doc, text, endnotes, mark, style);
        doc.end_cell();
    }

    /// `write_paragraph`.
    fn write_paragraph(
        &self,
        doc: &mut dyn TextDoc,
        text: &str,
        endnotes: Option<&str>,
        mark: Option<&IndexMark>,
        style: &str,
    ) {
        doc.start_paragraph(style, None);
        doc.write_text(text, mark, false);
        if let Some(endnotes) = endnotes.filter(|e| !e.is_empty()) {
            doc.start_superscript();
            doc.write_text(endnotes, None, false);
            doc.end_superscript();
        }
        doc.end_paragraph();
    }

    /// `write_person`.
    fn write_person(&mut self, doc: &mut dyn TextDoc, count: usize) -> Result<(), ReportError> {
        if count != 0 {
            doc.page_break();
        }
        self.bibli = Bibliography::new(Bibliography::MODE_DATE | Bibliography::MODE_PAGE);

        let person = self.person.clone();
        let (title1, second) = if self.s.name_is_title {
            (self.display(&person)?, None)
        } else {
            let text2 = self.display(&person)?;
            let mark2 = IndexMark::new(&text2, INDEX_TYPE_TOC, 2);
            (self.tr("Complete Individual Report"), Some((text2, mark2)))
        };
        let mark1 = IndexMark::new(&title1, INDEX_TYPE_TOC, 1);
        let subject = self.display(&person)?;
        doc.about("person", person.handle.as_deref().unwrap_or(""));
        super::heading(
            doc,
            &|s: &str| self.tr(s),
            "Complete Individual Report",
            &subject,
        );
        doc.start_paragraph("IDS-Title", None);
        doc.write_text(&title1, Some(&mark1), false);
        doc.end_paragraph();
        if let Some((text2, mark2)) = &second {
            doc.start_paragraph("IDS-Title", None);
            doc.write_text(text2, Some(mark2), false);
            doc.end_paragraph();
        }

        doc.start_paragraph("IDS-Normal", None);
        doc.end_paragraph();

        let name = person.get_primary_name();
        let text = self.get_name(&person)?;
        let mark = self.mark(&person)?;
        let endnotes = self.cite_endnote(&person, "")?;
        let endnotes = self.cite_endnote(name, &endnotes)?;

        let (mut father, mut fmark, mut mother, mut mmark) =
            (String::new(), None, String::new(), None);
        if let Some(family_handle) = person
            .get_main_parents_family_handle()
            .filter(|h| !h.is_empty())
        {
            let family = self
                .db
                .get_family_from_handle(family_handle)
                .map_err(report_error)?;
            if let Some(father_inst_id) = family.get_father_handle().filter(|h| !h.is_empty()) {
                let father_inst = self.get_person(father_inst_id)?;
                father = self.get_name(&father_inst)?;
                fmark = self.mark(&father_inst)?;
            }
            if let Some(mother_inst_id) = family.get_mother_handle().filter(|h| !h.is_empty()) {
                let mother_inst = self.get_person(mother_inst_id)?;
                mother = self.get_name(&mother_inst)?;
                mmark = self.mark(&mother_inst)?;
            }
        }

        let media_list = &person.media_list;
        let mut p_style = "IDS-PersonTable2";
        self.mime0 = None;
        let mut image: Option<(String, &MediaRef)> = None;
        if self.s.use_images && !media_list.is_empty() {
            let media0 = &media_list[0];
            let media = self
                .db
                .get_media_from_handle(media0.r#ref.as_deref().unwrap_or(""))
                .map_err(report_error)?;
            let mime0 = media.get_mime_type().clone();
            self.mime0 = Some(mime0.clone());
            if mime0.starts_with("image") {
                let image_filename = (self.media.path_full)(self.db, media.get_path());
                if std::path::Path::new(&image_filename).exists() {
                    p_style = "IDS-PersonTable"; // this is tested for, also
                    image = Some((image_filename, media0));
                } else {
                    (self.media.warn)(
                        &tr("Could not add photo to page"),
                        // Translators: for French, else ignore
                        &tr("%(str1)s: %(str2)s")
                            .replace("%(str1)s", &image_filename)
                            .replace("%(str2)s", &tr("File does not exist")),
                    );
                }
            }
        }

        doc.start_table("person", p_style);
        doc.start_row();

        // Translators: needed for French, ignore otherwise
        doc.start_cell("IDS-NormalCell", 1);
        for label in ["Name", "Gender", "Father", "Mother"] {
            let text = self.tr("%s:").replacen("%s", &self.tr(label), 1);
            self.write_paragraph(doc, &text, None, None, "IDS-Normal");
        }
        doc.end_cell();

        doc.start_cell("IDS-NormalCell", 1);
        self.write_paragraph(doc, &text, Some(&endnotes), mark.as_ref(), "IDS-Normal");
        let gender = match person.get_gender() {
            Person::MALE => "Male",
            Person::FEMALE => "Female",
            Person::OTHER => "Other",
            _ => "Unknown",
        };
        self.write_paragraph(doc, &self.tr(gender), None, None, "IDS-Normal");
        self.write_paragraph(doc, &father, None, fmark.as_ref(), "IDS-Normal");
        self.write_paragraph(doc, &mother, None, mmark.as_ref(), "IDS-Normal");
        doc.end_cell();

        if let Some((image_filename, media0)) = image {
            doc.start_cell("IDS-NormalCell", 1);
            let crop: Option<Crop> = media0.get_rectangle().map(|r| {
                [
                    i64::from(r[0]),
                    i64::from(r[1]),
                    i64::from(r[2]),
                    i64::from(r[3]),
                ]
            });
            doc.add_media(&image_filename, "right", 4.0, 4.0, "", None, crop);
            let mut endnotes = self.cite_endnote(media0, "")?;
            let attr_list = &media0.attribute_list;
            let mut text = String::new();
            if attr_list.is_empty() || !self.s.use_attrs {
                text = tr("(image)");
            } else {
                for attr in attr_list {
                    let attr_type = Self::type2base(attr)?;
                    // Translators: needed for French, ignore otherwise
                    text = self
                        .tr("%(str1)s: %(str2)s")
                        .replace("%(str1)s", &self.tr(&attr_type))
                        .replace("%(str2)s", &attr.value);
                    endnotes = self.cite_endnote(attr, &endnotes)?;
                    self.write_paragraph(
                        doc,
                        &format!("({text})"),
                        Some(&endnotes),
                        None,
                        "IDS-ImageNote",
                    );
                    endnotes = String::new();
                }
            }
            if !endnotes.is_empty() && attr_list.is_empty() {
                self.write_paragraph(doc, &text, Some(&endnotes), None, "IDS-ImageNote");
            }
            doc.end_cell();
        }

        doc.end_row();
        doc.end_table();

        doc.start_paragraph("IDS-Normal", None);
        doc.end_paragraph();

        self.write_home_relationship(doc)?;
        self.write_alt_names(doc)?;
        self.write_events(doc)?;
        self.write_alt_parents(doc)?;
        self.write_families(doc)?;
        self.write_addresses(doc)?;
        self.write_associations(doc)?;
        self.write_attributes(doc)?;
        self.write_lds_ordinances(doc)?;
        self.write_tags(doc)?;
        self.write_images(doc)?;
        self.write_note(doc)?;
        if self.s.use_srcs {
            if self.s.use_pagebreak && self.bibli.get_citation_count() != 0 {
                doc.page_break();
            }
            endnotes::write_endnotes(
                &self.bibli,
                self.db,
                doc,
                self.s.use_src_notes,
                false,
                self.locale,
            )?;
        }
        Ok(())
    }

    /// `combine`: combine two strings with a given format.
    fn combine(&self, format_both: &str, format_single: &str, str1: &str, str2: &str) -> String {
        if !str1.is_empty() && !str2.is_empty() {
            self.tr(format_both)
                .replace("%(str1)s", str1)
                .replace("%(str2)s", str2)
        } else if !str1.is_empty() {
            format_single.replacen("%s", str1, 1)
        } else if !str2.is_empty() {
            format_single.replacen("%s", str2, 1)
        } else {
            String::new()
        }
    }

    /// `_cite_endnote`: cite any endnotes the object has, after `prior`.
    fn cite_endnote(&mut self, obj: &dyn CitationBase, prior: &str) -> Result<String, ReportError> {
        if !self.s.use_srcs {
            return Ok(String::new());
        }
        let txt = endnotes::cite_source(&mut self.bibli, self.db, obj, self.locale)?;
        if txt.is_empty() {
            return Ok(prior.to_owned());
        }
        if !prior.is_empty() {
            // Translators: needed for Arabic, ignore otherwise
            return Ok(self
                .tr("%(str1)s, %(str2)s")
                .replace("%(str1)s", prior)
                .replace("%(str2)s", &txt));
        }
        Ok(txt)
    }

    /// `do_attributes`: a convenience method.
    fn do_attributes(
        &mut self,
        doc: &mut dyn TextDoc,
        attr_list: &[Attribute],
    ) -> Result<(), ReportError> {
        if !self.s.use_attrs {
            return Ok(());
        }
        for attr in attr_list {
            let attr_type = Self::type2base(attr)?;
            // Translators: needed for French, ignore otherwise
            let text = self
                .tr("%(str1)s: %(str2)s")
                .replace("%(str1)s", &self.tr(&attr_type))
                .replace("%(str2)s", &attr.value);
            let endnotes = self.cite_endnote(attr, "")?;
            self.write_paragraph(doc, &text, Some(&endnotes), None, "IDS-Normal");
        }
        Ok(())
    }
}

/// `IndivCompleteReport(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats. Images are read from the tree's media path in the process's environment; see [`write_report_with_media`].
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

        let flag = |name: &str| value_of(menu, name).truth();
        let filter = menu
            .get_option_by_name("filter")
            .and_then(|o| o.get_filter())
            .cloned();
        let section_list = menu
            .get_option_by_name("sections")
            .map(|o| o.get_selected())
            .unwrap_or_default();
        let s = Settings {
            use_pagebreak: flag("pageben"),
            sort: flag("sort"),
            name_is_title: flag("name_title"),
            use_attrs: flag("incl_attrs"),
            use_census: flag("incl_census"),
            use_saga_id: flag("inc_id"),
            use_images: flag("images"),
            use_notes: flag("incl_notes"),
            use_srcs: flag("cites"),
            use_src_notes: flag("incsrcnotes"),
            use_tags: flag("incl_tags"),
            section_list,
            place_format: value_of(menu, "place_format").as_int().unwrap_or(-1),
            increlname: flag("incl_relname"),
        };

        stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");

        let home_person = db.get_default_person().map_err(report_error)?; // might be None
        let rel_calc = (s.increlname && home_person.is_some())
            .then(|| get_relationship_calculator(true, Some(&locale.locale)));

        let mut report = IndivCompleteReport {
            db,
            locale,
            media,
            s,
            home_person,
            rel_calc,
            bibli: Bibliography::new(Bibliography::MODE_DATE | Bibliography::MODE_PAGE),
            family_notes_list: Vec::new(),
            names_notes_list: Vec::new(),
            mime0: None,
            person: Person::new(),
        };

        // `write_report`.
        let plist = db.get_handles_sorted(ObjKey::Person, &locale.locale);
        let ind_list = match &filter {
            Some(filter) => filter
                .apply(db, Some(&plist), false)
                .map_err(report_error)?,
            None => plist,
        };
        if ind_list.is_empty() {
            return Err(ReportError::new(
                &tr("Empty report"),
                &tr("You did not specify anybody"),
            ));
        }

        for (count, person_handle) in ind_list.iter().enumerate() {
            report.person = report.get_person(person_handle)?;
            report.family_notes_list = Vec::new();
            report.names_notes_list = Vec::new();
            report.write_person(doc, count)?;
        }
        Ok(())
    })
}

/// `IndivCompleteOptions`.
pub struct IndivCompleteOptions {
    person_of_id: PersonOfId,
}

impl IndivCompleteOptions {
    /// `IndivCompleteOptions(name, dbase)`: the options read the database through `person_of_id`.
    pub fn new(person_of_id: PersonOfId) -> Self {
        IndivCompleteOptions { person_of_id }
    }

    /// `__update_filters`: the filters of the person `pid`, named in the option's name format.
    fn update_filters(menu: &mut Menu, person_of_id: &PersonOfId) {
        let gid = value_of(menu, "pid").py_str();
        let person = person_of_id(&gid);
        let nfv = value_of(menu, "name_format").as_int().unwrap_or(0);
        // `get_person_filters(person, include_single=True, name_format=nfv)`: the name in the format `nfv`.
        let name = person.as_ref().map(|person| {
            let mut displayer = saga_calc::display_name::displayer();
            let real_format = displayer.get_default_format();
            displayer.set_default_format(nfv);
            let name = displayer.display(person).unwrap_or_default();
            displayer.set_default_format(real_format);
            name
        });
        let pid = person
            .as_ref()
            .map(|p| p.saga_id.clone().unwrap_or_default());
        let filter_list = get_person_filters(name.as_deref().zip(pid.as_deref()), true);
        menu.set_filters("filter", filter_list);
    }

    /// `__filter_changed`: the person is needed by every filter but "Entire Database".
    fn filter_changed(menu: &mut Menu) {
        let filter_value = value_of(menu, "filter");
        // "Entire Database" (as "include_single=True"); the other filters need a center person (assume custom ones too).
        menu.set_available("pid", filter_value.as_int() != Some(1));
    }

    /// `__sources_changed`: if endnotes are not enabled, disable sources in the endnotes.
    fn sources_changed(menu: &mut Menu) {
        let cites_value = value_of(menu, "cites").truth();
        menu.set_available("incsrcnotes", cites_value);
    }
}

/// A `BooleanOption` with its help, added to `category`.
fn add_bool(menu: &mut Menu, category: &str, name: &str, label: &str, value: bool, help: &str) {
    let mut option = MenuOption::boolean(&tr(label), value);
    option.set_help(&tr(help));
    menu.add_option(category, name, option);
}

impl OptionsClass for IndivCompleteOptions {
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

        let mut pid = MenuOption::person(&tr("Filter Person"));
        pid.set_help(&tr("The center person for the filter."));
        menu.add_option(&category_name, "pid", pid);
        let person_of_id = self.person_of_id.clone();
        menu.connect(
            "pid",
            Signal::ValueChanged,
            Rc::new(move |menu: &mut Menu| Self::update_filters(menu, &person_of_id)),
        );

        add_bool(
            menu,
            &category_name,
            "sort",
            "List events chronologically",
            true,
            "Whether to sort events into chronological order.",
        );
        add_bool(
            menu,
            &category_name,
            "pageben",
            "Page break before end notes",
            false,
            "Whether to start a new page before the end notes.",
        );
        add_bool(
            menu,
            &category_name,
            "name_title",
            "Use name of person as title",
            false,
            "Whether the title should be the name of the person, or 'Complete Individual Report'",
        );

        let category_name = tr("Report Options (2)");

        stdoptions::add_name_format_option(menu, &category_name);
        let person_of_id = self.person_of_id.clone();
        menu.connect(
            "name_format",
            Signal::ValueChanged,
            Rc::new(move |menu: &mut Menu| Self::update_filters(menu, &person_of_id)),
        );

        Self::update_filters(menu, &self.person_of_id);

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
        add_bool(
            menu,
            &category_name,
            "incl_notes",
            "Include Notes",
            true,
            "Whether to include Person and Family Notes.",
        );
        add_bool(
            menu,
            &category_name,
            "cites",
            "Include Source Information",
            true,
            "Whether to cite sources.",
        );
        menu.connect(
            "cites",
            Signal::ValueChanged,
            Rc::new(Self::sources_changed),
        );
        add_bool(
            menu,
            &category_name,
            "incsrcnotes",
            "Include sources notes",
            false,
            "Whether to include source notes in the Endnotes section. Only works if Include sources is selected.",
        );
        menu.connect(
            "incsrcnotes",
            Signal::ValueChanged,
            Rc::new(Self::sources_changed),
        );
        Self::sources_changed(menu);
        add_bool(
            menu,
            &category_name,
            "images",
            "Include Photo/Images from Gallery",
            true,
            "Whether to include images.",
        );

        let category_name = tr("Include (2)");
        stdoptions::add_saga_id_option(menu, &category_name, false);
        for (name, label, value, help) in [
            (
                "incl_tags",
                "Include Tags",
                true,
                "Whether to include tags.",
            ),
            (
                "incl_attrs",
                "Include Attributes",
                true,
                "Whether to include attributes.",
            ),
            (
                "incl_census",
                "Include Census Events",
                true,
                "Whether to include Census Events.",
            ),
            (
                "incl_relname",
                "Include relationship to center person",
                false,
                "Whether to include relationships to the center person",
            ),
        ] {
            add_bool(menu, &category_name, name, label, value, help);
        }

        let category_name = tr("Sections");
        let mut opt = MenuOption::boolean_list(&tr("Event groups"));
        opt.set_help(&tr("Check if a separate section is required."));
        let sections = section_list();
        for section in &sections[1..] {
            opt.add_button(&tr(section), true);
        }
        menu.add_option(&category_name, "sections", opt);
    }

    /// Make the default output style for the Individual Complete Report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        // Paragraph Styles
        let paragraph = |size: f64, bold: bool, italic: bool, sans: bool| {
            let mut font = FontStyle::new();
            if bold {
                font.set_bold(1);
            }
            if sans {
                font.set_type_face(FONT_SANS_SERIF);
            }
            font.set_size(size);
            if italic {
                font.set_italic(1);
            }
            let mut para = ParagraphStyle::new();
            para.set_font(&font);
            para
        };

        let mut para = paragraph(16.0, true, false, true);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_top_margin(pt2cm(8.0));
        para.set_bottom_margin(pt2cm(8.0));
        para.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("IDS-Title", &para);

        for (name, size, bold, italic, sans, align, description) in [
            (
                "IDS-SectionTitle",
                12.0,
                true,
                true,
                true,
                None,
                "The style used for the section headers.",
            ),
            (
                "IDS-Spouse",
                12.0,
                true,
                false,
                true,
                None,
                "The style used for the spouse's name.",
            ),
            (
                "IDS-Normal",
                12.0,
                false,
                false,
                false,
                None,
                "The basic style used for the text display.",
            ),
            (
                "IDS-TableSection",
                12.0,
                false,
                true,
                false,
                None,
                "The basic style used for table headings.",
            ),
            (
                "IDS-ImageNote",
                8.0,
                false,
                false,
                false,
                Some(PARA_ALIGN_RIGHT),
                "The style used for image notes.",
            ),
            (
                "IDS-ImageCaption",
                8.0,
                false,
                false,
                false,
                Some(PARA_ALIGN_CENTER),
                "The style used for image descriptions.",
            ),
        ] {
            let mut para = paragraph(size, bold, italic, sans);
            if let Some(align) = align {
                para.set_alignment(align);
            }
            para.set_top_margin(pt2cm(3.0));
            para.set_bottom_margin(pt2cm(3.0));
            para.set_description(&tr(description));
            default_style.add_paragraph_style(name, &para);
        }

        // Table Styles
        let table = |widths: &[i64]| {
            let mut tbl = TableStyle::new();
            tbl.set_width(100);
            tbl.set_columns(widths.len());
            for (index, width) in widths.iter().enumerate() {
                tbl.set_column_width(index, *width);
            }
            tbl
        };
        default_style.add_table_style("IDS-IndTable", &table(&[20, 80]));
        default_style.add_table_style("IDS-ParentsTable", &table(&[50, 50]));

        let mut cell = TableCellStyle::new();
        cell.set_top_border(1);
        cell.set_bottom_border(1);
        default_style.add_cell_style("IDS-TableHead", &cell);

        let cell = TableCellStyle::new();
        default_style.add_cell_style("IDS-NormalCell", &cell);

        let mut cell = TableCellStyle::new();
        cell.set_longlist(1);
        default_style.add_cell_style("IDS-ListCell", &cell);

        default_style.add_table_style("IDS-PersonTable", &table(&[20, 50, 30]));
        default_style.add_table_style("IDS-PersonTable2", &table(&[20, 80]));
        // Type, Date, Status, Temple, Place
        default_style.add_table_style("IDS-OrdinanceTable", &table(&[22, 22, 16, 22, 18]));
        // empty, Type, Date, Status, Temple, Place
        default_style.add_table_style("IDS-OrdinanceTable2", &table(&[20, 18, 18, 14, 18, 12]));
        default_style.add_table_style("IDS-GalleryTable", &table(&[33, 33, 34]));

        endnotes::add_endnote_styles(default_style);
    }
}
