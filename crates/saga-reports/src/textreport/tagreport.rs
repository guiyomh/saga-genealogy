//! Port of gramps/plugins/textreport/tagreport.py: the Tag Report, a table per kind of object (people, families, events, places, notes, media, repositories, sources, citations) of the objects that carry a tag.
//!
//! Gramps puts the database behind a `CacheProxyDb`, which only caches reads; Saga reads the proxies directly. The filters' matches come sorted by handle, where Gramps' `GenericFilter.apply` gives them in the order of a Python `set` (`port/notes.md`, M8).

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::filters::rules::RuleClass;
use saga_calc::filters::{GenericFilter, Namespace};
use saga_calc::grampslocale::gramps_locale;
use saga_calc::proxy::living::LivingProxyDb;
use saga_calc::pyvalue::PyValue;
use saga_db::dbconst::ObjKey;
use saga_model::GrampsType;
use saga_model::notetype::NoteType;
use saga_model::urltype::UrlType;

use super::{non_empty, preferences_name_format, value_of};
use crate::docgen::tablestyle::{TableCellStyle, TableStyle};
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{FONT_SANS_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet};
use crate::drawreport::ancestortree::report_error;
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{get_person_mark, pt2cm};
use crate::tr;

/// The report's state: its database (behind the proxies), locale, tag and place format.
struct TagReport<'a> {
    database: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    tag: String,
    place_format: i64,
}

/// A cell of `TR-TableCell` holding one paragraph of `style`, with `text` written when there is one.
fn cell(doc: &mut dyn TextDoc, style: &str, text: Option<&str>, mark: Option<&IndexMark>) {
    doc.start_cell("TR-TableCell", 1);
    doc.start_paragraph(style, None);
    if let Some(text) = text {
        doc.write_text(text, mark, false);
    }
    doc.end_paragraph();
    doc.end_cell();
}

/// A cell of text, as Gramps writes its plain columns.
fn text_cell(doc: &mut dyn TextDoc, text: &str) {
    cell(doc, "TR-Normal", Some(text), None);
}

/// A date's cell: `if date: write_text(date)`.
fn date_cell(doc: &mut dyn TextDoc, date: &str) {
    cell(doc, "TR-Normal", Some(date).filter(|d| !d.is_empty()), None);
}

/// The heading of a section and the first row of its table, the column titles in `TR-Normal-Bold`, each spanning its number of columns.
fn start_section(
    doc: &mut dyn TextDoc,
    locale: &ReportLocale,
    header: &str,
    table: &str,
    columns: &[(&str, usize)],
) {
    doc.start_paragraph("TR-Heading", None);
    let header = locale.tr(header);
    let mark = IndexMark::new(&header, INDEX_TYPE_TOC, 2);
    doc.write_text(&header, Some(&mark), false);
    doc.end_paragraph();

    doc.start_table(table, "TR-Table");
    doc.start_row();
    for (column, span) in columns {
        doc.start_cell("TR-TableCell", *span);
        doc.start_paragraph("TR-Normal-Bold", None);
        doc.write_text(&locale.tr(column), None, false);
        doc.end_paragraph();
        doc.end_cell();
    }
    doc.end_row();
}

impl TagReport<'_> {
    /// The handles among `handles` of the objects of `namespace` with the tag: `GenericFilterFactory(namespace)` with the rule `HasTag([tag])`, applied.
    fn tagged(
        &self,
        namespace: Namespace,
        rule: &'static RuleClass,
        handles: &[String],
    ) -> Result<Vec<String>, ReportError> {
        let mut a_filter = GenericFilter::new(namespace);
        a_filter.add_rule(rule.new_rule(vec![self.tag.clone()], false, false));
        a_filter
            .apply(self.database, Some(handles), false)
            .map_err(report_error)
    }

    /// `get_<class>_handles(sort_handles=True, locale=self._locale)`.
    fn sorted_handles(&self, key: ObjKey) -> Vec<String> {
        self.database.get_handles_sorted(key, &self.locale.locale)
    }

    /// `write_people`.
    fn write_people(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        use saga_calc::filters::rules::person::HAS_TAG;
        let plist = self.database.get_person_handles();
        let ind_list = self.tagged(Namespace::Person, &HAS_TAG, &plist)?;
        if ind_list.is_empty() {
            return Ok(());
        }
        start_section(
            doc,
            self.locale,
            "People",
            "PeopleTable",
            &[("Id", 1), ("Name", 1), ("Birth", 1), ("Death", 1)],
        );
        for person_handle in &ind_list {
            let person = self
                .database
                .get_person_from_handle(person_handle)
                .map_err(report_error)?;
            doc.start_row();
            text_cell(doc, person.gramps_id.as_deref().unwrap_or(""));
            let name = self
                .locale
                .name_display
                .display(&person)
                .map_err(report_error)?;
            let mark = get_person_mark(self.database, Some(&person)).map_err(report_error)?;
            cell(doc, "TR-Normal", Some(&name), mark.as_ref());
            for event_ref in [person.get_birth_ref(), person.get_death_ref()] {
                let text = match event_ref {
                    Some(event_ref) => {
                        let event = self
                            .database
                            .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
                            .map_err(report_error)?;
                        Some(self.locale.get_date(&event.date))
                    }
                    None => None,
                };
                cell(doc, "TR-Normal", text.as_deref(), None);
            }
            doc.end_row();
        }
        doc.end_table();
        Ok(())
    }

    /// A parent's cell of a family: the name and its index mark, empty without a parent.
    fn parent_cell(
        &self,
        doc: &mut dyn TextDoc,
        handle: &Option<String>,
    ) -> Result<(), ReportError> {
        match non_empty(handle) {
            Some(handle) => {
                let parent = self
                    .database
                    .get_person_from_handle(handle)
                    .map_err(report_error)?;
                let mark = get_person_mark(self.database, Some(&parent)).map_err(report_error)?;
                let name = self
                    .locale
                    .name_display
                    .display(&parent)
                    .map_err(report_error)?;
                cell(doc, "TR-Normal", Some(&name), mark.as_ref());
            }
            None => cell(doc, "TR-Normal", None, None),
        }
        Ok(())
    }

    /// `write_families`.
    fn write_families(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        use saga_calc::filters::rules::family::HAS_TAG;
        let flist = self.database.get_family_handles();
        let fam_list = self.tagged(Namespace::Family, &HAS_TAG, &flist)?;
        if fam_list.is_empty() {
            return Ok(());
        }
        start_section(
            doc,
            self.locale,
            "Families",
            "FamilyTable",
            &[("Id", 1), ("Father", 1), ("Mother", 1), ("Relationship", 1)],
        );
        for family_handle in &fam_list {
            let family = self
                .database
                .get_family_from_handle(family_handle)
                .map_err(report_error)?;
            doc.start_row();
            text_cell(doc, family.gramps_id.as_deref().unwrap_or(""));
            self.parent_cell(doc, &family.father_handle)?;
            self.parent_cell(doc, &family.mother_handle)?;
            // `str(relation)`: in the language of the interface, as Gramps writes it.
            text_cell(doc, &family.get_relationship().string());
            doc.end_row();
        }
        doc.end_table();
        Ok(())
    }

    /// `write_events`.
    fn write_events(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        use saga_calc::filters::rules::event::HAS_TAG;
        let elist = self.database.get_event_handles();
        let event_list = self.tagged(Namespace::Event, &HAS_TAG, &elist)?;
        if event_list.is_empty() {
            return Ok(());
        }
        start_section(
            doc,
            self.locale,
            "Events",
            "EventTable",
            &[("Id", 1), ("Type", 1), ("Participants", 1), ("Date", 1)],
        );
        for event_handle in &event_list {
            let event = self
                .database
                .get_event_from_handle(event_handle)
                .map_err(report_error)?;
            doc.start_row();
            text_cell(doc, event.gramps_id.as_deref().unwrap_or(""));
            // `self._(self._get_type(event.get_type()))`: `_get_type` is `xml_str`.
            text_cell(doc, &self.locale.tr(&event.get_type().xml_str()));
            let participants =
                saga_calc::utils_db::get_participant_from_event(self.database, event_handle, false)
                    .map_err(report_error)?;
            text_cell(doc, &participants);
            date_cell(doc, &self.locale.get_date(&event.date));
            doc.end_row();
        }
        doc.end_table();
        Ok(())
    }

    /// `write_places`.
    fn write_places(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        use saga_calc::filters::rules::place::HAS_TAG;
        let plist = self.database.get_place_handles();
        let place_list = self.tagged(Namespace::Place, &HAS_TAG, &plist)?;
        if place_list.is_empty() {
            return Ok(());
        }
        start_section(
            doc,
            self.locale,
            "Places",
            "PlaceTable",
            &[("Id", 1), ("Title", 1), ("Name", 1), ("Type", 1)],
        );
        for place_handle in &place_list {
            let place = self
                .database
                .get_place_from_handle(place_handle)
                .map_err(report_error)?;
            let place_title = saga_calc::display_place::displayer()
                .display(self.database, Some(&place), None, self.place_format)
                .map_err(report_error)?;
            doc.start_row();
            text_cell(doc, place.gramps_id.as_deref().unwrap_or(""));
            text_cell(doc, &place_title);
            text_cell(doc, &place.name.value);
            text_cell(doc, &place.get_type().string());
            doc.end_row();
        }
        doc.end_table();
        Ok(())
    }

    /// `write_notes`.
    fn write_notes(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        use saga_calc::filters::rules::note::HAS_TAG;
        let nlist = self.database.get_note_handles();
        let note_list = self.tagged(Namespace::Note, &HAS_TAG, &nlist)?;
        if note_list.is_empty() {
            return Ok(());
        }
        start_section(
            doc,
            self.locale,
            "Notes",
            "NoteTable",
            &[("Id", 1), ("Type", 1), ("Text", 2)],
        );
        for note_handle in &note_list {
            let note = self
                .database
                .get_note_from_handle(note_handle)
                .map_err(report_error)?;
            doc.start_row();
            text_cell(doc, note.gramps_id.as_deref().unwrap_or(""));
            text_cell(doc, &note.r#type.string());
            doc.start_cell("TR-TableCell", 2);
            doc.write_styled_note(
                note.get_styledtext(),
                note.get_format(),
                "TR-Note",
                note.r#type.value() == NoteType::HTML_CODE,
                false,
            );
            doc.end_cell();
            doc.end_row();
        }
        doc.end_table();
        Ok(())
    }

    /// `write_media`.
    fn write_media(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        use saga_calc::filters::rules::media::HAS_TAG;
        let mlist = self.sorted_handles(ObjKey::Media);
        let media_list = self.tagged(Namespace::Media, &HAS_TAG, &mlist)?;
        if media_list.is_empty() {
            return Ok(());
        }
        start_section(
            doc,
            self.locale,
            "Media",
            "MediaTable",
            &[("Id", 1), ("Title", 1), ("Type", 1), ("Date", 1)],
        );
        for media_handle in &media_list {
            let media = self
                .database
                .get_media_from_handle(media_handle)
                .map_err(report_error)?;
            doc.start_row();
            text_cell(doc, media.gramps_id.as_deref().unwrap_or(""));
            text_cell(doc, &media.desc);
            text_cell(doc, &media.mime);
            date_cell(doc, &self.locale.get_date(&media.date));
            doc.end_row();
        }
        doc.end_table();
        Ok(())
    }

    /// `write_repositories`.
    fn write_repositories(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        use saga_calc::filters::rules::repository::HAS_TAG;
        let rlist = self.database.get_repository_handles();
        let repo_list = self.tagged(Namespace::Repository, &HAS_TAG, &rlist)?;
        if repo_list.is_empty() {
            return Ok(());
        }
        start_section(
            doc,
            self.locale,
            "Repositories",
            "ReopTable",
            &[("Id", 1), ("Name", 1), ("Type", 1), ("Email Address", 1)],
        );
        for repo_handle in &repo_list {
            let repo = self
                .database
                .get_repository_from_handle(repo_handle)
                .map_err(report_error)?;
            doc.start_row();
            text_cell(doc, repo.gramps_id.as_deref().unwrap_or(""));
            text_cell(doc, &repo.name);
            text_cell(doc, &repo.r#type.string());
            let home_page = repo
                .urls
                .iter()
                .find(|url| url.get_type().value() == UrlType::EMAIL)
                .map_or("", |url| url.path.as_str());
            text_cell(doc, home_page);
            doc.end_row();
        }
        doc.end_table();
        Ok(())
    }

    /// `write_sources`.
    fn write_sources(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        use saga_calc::filters::rules::source::HAS_TAG;
        let slist = self.sorted_handles(ObjKey::Source);
        let source_list = self.tagged(Namespace::Source, &HAS_TAG, &slist)?;
        if source_list.is_empty() {
            return Ok(());
        }
        start_section(
            doc,
            self.locale,
            "Source",
            "SourceTable",
            &[
                ("Id", 1),
                ("Title", 1),
                ("Author", 1),
                ("Publication Information", 1),
            ],
        );
        for source_handle in &source_list {
            let source = self
                .database
                .get_source_from_handle(source_handle)
                .map_err(report_error)?;
            doc.start_row();
            text_cell(doc, source.gramps_id.as_deref().unwrap_or(""));
            text_cell(doc, &source.title);
            text_cell(doc, &source.author);
            text_cell(doc, &source.pubinfo);
            doc.end_row();
        }
        doc.end_table();
        Ok(())
    }

    /// `write_citations`.
    fn write_citations(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        use saga_calc::filters::rules::citation::HAS_TAG;
        let clist = self.sorted_handles(ObjKey::Citation);
        let citation_list = self.tagged(Namespace::Citation, &HAS_TAG, &clist)?;
        if citation_list.is_empty() {
            return Ok(());
        }
        start_section(
            doc,
            self.locale,
            "Citations",
            "CitationTable",
            &[("Id", 1), ("Volume/Page", 1), ("Date", 1), ("Source", 1)],
        );
        for citation_handle in &citation_list {
            let citation = self
                .database
                .get_citation_from_handle(citation_handle)
                .map_err(report_error)?;
            doc.start_row();
            text_cell(doc, citation.gramps_id.as_deref().unwrap_or(""));
            text_cell(doc, &citation.page);
            date_cell(doc, &self.locale.get_date(&citation.date));
            let source = self
                .database
                .get_source_from_handle(citation.source_handle.as_deref().unwrap_or(""))
                .map_err(report_error)?;
            text_cell(doc, &source.title);
            doc.end_row();
        }
        doc.end_table();
        Ok(())
    }
}

/// `TagReport(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats.
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = preferences_name_format();
    // `set_locale`, `run_date_format_option`, then the proxies (the living one takes the report's locale).
    let llocale = report_locale(&trans, name_formats, name_format).locale;
    stdoptions::with_report_database(database, menu, Some(&llocale), &mut |db| {
        let mut base = ReportBase {
            database: db,
            standalone: false,
            locale: Some(report_locale(&trans, name_formats, name_format)),
        };
        stdoptions::run_date_format_option(&mut base, menu);

        let lv = value_of(menu, "living_people");
        let living_desc = {
            let locale = base.locale.as_ref().expect("set above");
            let description = menu
                .get_option_by_name("living_people")
                .and_then(|o| {
                    o.get_items(true)
                        .iter()
                        .find(|(value, _)| value.py_eq(&lv))
                        .map(|(_, description)| locale.tr(description))
                })
                .unwrap_or_default();
            locale.tr("(Living people: %(option_name)s)").replacen(
                "%(option_name)s",
                &description,
                1,
            )
        };

        let tag = value_of(menu, "tag").py_str();
        if tag.is_empty() {
            return Err(ReportError::new(
                &tr("Tag Report"),
                &tr("You must first create a tag before running this report."),
            ));
        }

        stdoptions::run_name_format_option(&mut base, menu);
        let place_format = value_of(menu, "place_format").as_int().unwrap_or(-1);
        let locale = base.locale.as_ref().expect("set above");

        let report = TagReport {
            database: db,
            locale,
            tag,
            place_format,
        };

        // `write_report`.
        super::heading(doc, &|s: &str| locale.tr(s), "Tag Report", &report.tag);
        doc.start_paragraph("TR-Title", None);
        // feature request 2356: avoid genitive form
        let title = locale
            .tr("Tag Report for %s Items")
            .replacen("%s", &report.tag, 1);
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        doc.write_text(&title, Some(&mark), false);
        doc.end_paragraph();
        if !lv.py_eq(&PyValue::Int(LivingProxyDb::MODE_INCLUDE_ALL)) {
            doc.start_paragraph("TR-ReportSubtitle", None);
            doc.write_text(&living_desc, None, false);
            doc.end_paragraph();
        }
        report.write_people(doc)?;
        report.write_families(doc)?;
        report.write_events(doc)?;
        report.write_places(doc)?;
        report.write_notes(doc)?;
        report.write_media(doc)?;
        report.write_repositories(doc)?;
        report.write_sources(doc)?;
        report.write_citations(doc)
    })
}

/// `TagOptions`: the options of the Tag Report. The tag option lists the tree's tags, which Gramps reads from the database in `add_menu_options`; Saga reads them when the options are made ([`TagOptions::new`]).
#[derive(Debug, Clone, Default)]
pub struct TagOptions {
    /// The names of the tree's tags, in the order of `get_tag_handles(sort_handles=True)`.
    pub tags: Vec<String>,
}

impl TagOptions {
    /// `TagOptions(name, dbase)`: the names of the tags of `dbase`, sorted by name in the interface's locale.
    pub fn new(dbase: &dyn ReadDb) -> Self {
        let tags = dbase
            .get_handles_sorted(ObjKey::Tag, gramps_locale())
            .iter()
            .filter_map(|handle| dbase.get_tag_from_handle(handle).ok())
            .map(|tag| tag.name)
            .collect();
        TagOptions { tags }
    }
}

impl OptionsClass for TagOptions {
    /// Add options to the menu for the tag report.
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut tag_option = match self.tags.first() {
            Some(first) => {
                let mut option =
                    MenuOption::enumerated_list(&tr("Tag"), PyValue::Str(first.clone()));
                for tag_name in &self.tags {
                    option.add_item(PyValue::Str(tag_name.clone()), tag_name);
                }
                option
            }
            None => {
                let mut option =
                    MenuOption::enumerated_list(&tr("Tag"), PyValue::Str(String::new()));
                option.add_item(PyValue::Str(String::new()), "");
                option
            }
        };
        tag_option.set_help(&tr("The tag to use for the report"));
        menu.add_option(&category_name, "tag", tag_option);

        stdoptions::add_name_format_option(menu, &category_name);
        stdoptions::add_place_format_option(menu, &category_name);
        stdoptions::add_private_data_option(menu, &category_name, true);
        stdoptions::add_living_people_option(
            menu,
            &category_name,
            LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            true,
        );
        stdoptions::add_localization_option(menu, &category_name);
        stdoptions::add_date_format_option(menu, &category_name, "trans");
    }

    /// Make the default output style for the Tag Report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        // Paragraph Styles
        let mut font = FontStyle::new();
        font.set_size(16.0);
        font.set_type_face(FONT_SANS_SERIF);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_header_level(1);
        para.set_top_margin(pt2cm(3.0));
        para.set_bottom_margin(pt2cm(3.0));
        para.set_font(&font);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("TR-Title", &para);

        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(12.0);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_header_level(1);
        para.set_top_margin(pt2cm(3.0));
        para.set_bottom_margin(pt2cm(3.0));
        para.set_font(&font);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_description(&tr("The style used for the subtitle."));
        default_style.add_paragraph_style("TR-ReportSubtitle", &para);

        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(14.0);
        font.set_italic(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_header_level(2);
        para.set_top_margin(0.25);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for the section headers."));
        default_style.add_paragraph_style("TR-Heading", &para);

        for (bold, name, description) in [
            (
                false,
                "TR-Normal",
                "The basic style used for the text display.",
            ),
            (
                true,
                "TR-Normal-Bold",
                "The basic style used for table headings.",
            ),
        ] {
            let mut font = FontStyle::new();
            font.set_size(12.0);
            if bold {
                font.set_bold(1);
            }
            let mut para = ParagraphStyle::new();
            para.set_first_indent(-0.75);
            para.set_left_margin(0.75);
            para.set_font(&font);
            para.set_top_margin(pt2cm(3.0));
            para.set_bottom_margin(pt2cm(3.0));
            para.set_description(&tr(description));
            default_style.add_paragraph_style(name, &para);
        }

        let mut para = ParagraphStyle::new();
        para.set_first_indent(-0.75);
        para.set_left_margin(0.75);
        para.set_top_margin(pt2cm(3.0));
        para.set_bottom_margin(pt2cm(3.0));
        para.set_description(&tr("The basic style used for the note display."));
        default_style.add_paragraph_style("TR-Note", &para);

        // Table Styles
        let cell = TableCellStyle::new();
        default_style.add_cell_style("TR-TableCell", &cell);

        let mut table = TableStyle::new();
        table.set_width(100);
        table.set_columns(4);
        table.set_column_width(0, 10);
        table.set_column_width(1, 30);
        table.set_column_width(2, 30);
        table.set_column_width(3, 30);
        default_style.add_table_style("TR-Table", &table);
    }
}
