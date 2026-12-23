//! Port of gramps/plugins/textreport/notelinkreport.py: the Note Link Check report, a table of the links of every note, with what each links to and whether it is found.
//!
//! The report reads the links through Gramps' `SimpleAccess` (gramps/gen/simple/_simpleaccess.py), whose unit stays `later`: [`get_link`] and [`describe`] port the two methods it uses (`port/notes.md`, M8).

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_model::GrampsType;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_model::tag::Tag;

use crate::docgen::tablestyle::{TableCellStyle, TableStyle};
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{FONT_SANS_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet};
use crate::drawreport::ancestortree::report_error;
use crate::menu::Menu;
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::utils::pt2cm;
use crate::tr;

/// A primary object or a tag, as `SimpleAccess.get_link` returns it.
/// Objects are kept whole, as Gramps returns them: the enum is as large as its largest object.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum LinkedObject {
    Person(Person),
    Family(Family),
    Event(Event),
    Place(Place),
    Source(Source),
    Citation(Citation),
    Repository(Repository),
    Media(Media),
    Note(Note),
    Tag(Tag),
}

/// `SimpleAccess.get_link(object_class, prop, value)`: the object the database's method `get_<class>_from_<prop>` returns for `value`, `None` when the database has no such method. As in Gramps, a handle the database does not hold is an error, a Gramps ID it does not hold `None`.
pub fn get_link(
    db: &dyn ReadDb,
    object_class: &str,
    prop: &str,
    value: &str,
) -> Result<Option<LinkedObject>, saga_db::DbError> {
    use LinkedObject as L;
    // `self.dbase.method("get_%s_from_%s", object_class, prop)`: the arguments lowered.
    Ok(
        match (
            object_class.to_lowercase().as_str(),
            prop.to_lowercase().as_str(),
        ) {
            ("person", "handle") => Some(L::Person(db.get_person_from_handle(value)?)),
            ("person", "gramps_id") => db.get_person_from_gramps_id(value)?.map(L::Person),
            ("family", "handle") => Some(L::Family(db.get_family_from_handle(value)?)),
            ("family", "gramps_id") => db.get_family_from_gramps_id(value)?.map(L::Family),
            ("event", "handle") => Some(L::Event(db.get_event_from_handle(value)?)),
            ("event", "gramps_id") => db.get_event_from_gramps_id(value)?.map(L::Event),
            ("place", "handle") => Some(L::Place(db.get_place_from_handle(value)?)),
            ("place", "gramps_id") => db.get_place_from_gramps_id(value)?.map(L::Place),
            ("source", "handle") => Some(L::Source(db.get_source_from_handle(value)?)),
            ("source", "gramps_id") => db.get_source_from_gramps_id(value)?.map(L::Source),
            ("citation", "handle") => Some(L::Citation(db.get_citation_from_handle(value)?)),
            ("citation", "gramps_id") => db.get_citation_from_gramps_id(value)?.map(L::Citation),
            ("repository", "handle") => Some(L::Repository(db.get_repository_from_handle(value)?)),
            ("repository", "gramps_id") => {
                db.get_repository_from_gramps_id(value)?.map(L::Repository)
            }
            ("media", "handle") => Some(L::Media(db.get_media_from_handle(value)?)),
            ("media", "gramps_id") => db.get_media_from_gramps_id(value)?.map(L::Media),
            ("note", "handle") => Some(L::Note(db.get_note_from_handle(value)?)),
            ("note", "gramps_id") => db.get_note_from_gramps_id(value)?.map(L::Note),
            ("tag", "handle") => Some(L::Tag(db.get_tag_from_handle(value)?)),
            ("tag", "name") => db.get_tag_from_name(value)?.map(L::Tag),
            _ => None,
        },
    )
}

/// `SimpleAccess.describe(obj)`: a string describing the object, its Gramps ID in brackets; names and places as the preferences display them.
pub fn describe(db: &dyn ReadDb, obj: &LinkedObject) -> Result<String, ReportError> {
    let gid = |id: &Option<String>| id.clone().unwrap_or_default();
    // `name(person)`: the name displayer of the preferences, "" for no person.
    let name = |person: Option<&Person>| -> Result<String, ReportError> {
        match person {
            Some(person) => saga_calc::display_name::displayer()
                .display(person)
                .map_err(report_error),
            None => Ok(String::new()),
        }
    };
    // `__family_parent(family, func)`.
    let parent = |handle: &Option<String>| -> Result<Option<Person>, ReportError> {
        match handle.as_deref().filter(|h| !h.is_empty()) {
            Some(handle) => db
                .get_person_from_handle(handle)
                .map(Some)
                .map_err(report_error),
            None => Ok(None),
        }
    };
    Ok(match obj {
        LinkedObject::Person(person) => {
            format!("{} [{}]", name(Some(person))?, gid(&person.gramps_id))
        }
        LinkedObject::Event(event) => {
            format!("{} [{}]", event.get_type().string(), gid(&event.gramps_id))
        }
        LinkedObject::Family(family) => format!(
            "{}/{} [{}]",
            name(parent(&family.mother_handle)?.as_ref())?,
            name(parent(&family.father_handle)?.as_ref())?,
            gid(&family.gramps_id)
        ),
        LinkedObject::Media(media) => format!("{} [{}]", media.desc, gid(&media.gramps_id)),
        LinkedObject::Source(source) => {
            format!("{} [{}]", source.get_title(), gid(&source.gramps_id))
        }
        LinkedObject::Citation(citation) => format!("[{}]", gid(&citation.gramps_id)),
        LinkedObject::Place(place) => {
            let place_title = saga_calc::display_place::displayer()
                .display(db, Some(place), None, -1)
                .map_err(report_error)?;
            format!("{place_title} [{}]", gid(&place.gramps_id))
        }
        LinkedObject::Repository(repository) => {
            format!(
                "{} [{}]",
                repository.r#type.string(),
                gid(&repository.gramps_id)
            )
        }
        LinkedObject::Note(note) => format!("{} [{}]", note.r#type.string(), gid(&note.gramps_id)),
        LinkedObject::Tag(tag) => format!("[{}]", tag.name),
    })
}

/// A row of four cells of `style`.
fn row(doc: &mut dyn TextDoc, style: &str, cells: [&str; 4]) {
    doc.start_row();
    for text in cells {
        doc.start_cell("NoteLink-TableCell", 1);
        doc.start_paragraph(style, None);
        doc.write_text(text, None, false);
        doc.end_paragraph();
        doc.end_cell();
    }
    doc.end_row();
}

/// `NoteLinkReport(database, options, user)` then `write_report`, into `doc`. The report has no options; its texts are in the language of the interface, as Gramps writes them with `_`.
pub fn write_report(
    database: &dyn ReadDb,
    _menu: &Menu,
    _name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    super::heading(doc, &tr, "Note Link Report", "");
    doc.start_paragraph("NoteLink-Title", None);
    let title = tr("Note Link Check Report");
    let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
    doc.write_text(&title, Some(&mark), false);
    doc.end_paragraph();
    doc.start_table("NoteLinkTable", "NoteLink-Table");

    row(
        doc,
        "NoteLink-Normal-Bold",
        [
            &tr("Note ID"),
            &tr("Link Type"),
            &tr("Links To"),
            &tr("Status"),
        ],
    );

    for note in database.iter_notes() {
        let note = note.map_err(report_error)?;
        for (ldomain, ltype, lprop, lvalue) in note.get_links() {
            let (tagtype, tagvalue, tagcheck) = if ldomain == "gramps" {
                let tagtype = tr(&ltype);
                // Gramps lets the database's `HandleError` of a missing handle propagate.
                match get_link(database, &ltype, &lprop, &lvalue).map_err(report_error)? {
                    Some(ref_obj) => (tagtype, describe(database, &ref_obj)?, tr("Ok")),
                    None => (
                        tagtype,
                        format!("{ldomain}://{ltype}/{lprop}/{lvalue}"),
                        tr("Failed"),
                    ),
                }
            } else {
                (tr("Internet"), lvalue, String::new())
            };
            row(
                doc,
                "NoteLink-Normal",
                [
                    note.gramps_id.as_deref().unwrap_or(""),
                    &tagtype,
                    &tagvalue,
                    &tagcheck,
                ],
            );
        }
    }

    doc.end_table();
    Ok(())
}

/// `NoteLinkOptions`.
#[derive(Debug, Clone, Default)]
pub struct NoteLinkOptions;

impl OptionsClass for NoteLinkOptions {
    /// The report has no options.
    fn add_menu_options(&self, _menu: &mut Menu) {}

    /// Make the default output style for the Note Link Report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        // Paragraph Styles
        let mut f = FontStyle::new();
        f.set_size(16.0);
        f.set_type_face(FONT_SANS_SERIF);
        f.set_bold(1);
        let mut p = ParagraphStyle::new();
        p.set_header_level(1);
        p.set_bottom_border(1);
        p.set_top_margin(pt2cm(3.0));
        p.set_bottom_margin(pt2cm(3.0));
        p.set_font(&f);
        p.set_alignment(PARA_ALIGN_CENTER);
        p.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("NoteLink-Title", &p);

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
        default_style.add_paragraph_style("NoteLink-Heading", &para);

        for (bold, name, description) in [
            (
                false,
                "NoteLink-Normal",
                "The basic style used for the text display.",
            ),
            (
                true,
                "NoteLink-Normal-Bold",
                "The basic style used for table headings.",
            ),
        ] {
            let mut font = FontStyle::new();
            font.set_size(12.0);
            if bold {
                font.set_bold(1);
            }
            let mut p = ParagraphStyle::new();
            p.set_first_indent(-0.75);
            p.set_left_margin(0.75);
            p.set_font(&font);
            p.set_top_margin(pt2cm(3.0));
            p.set_bottom_margin(pt2cm(3.0));
            p.set_description(&tr(description));
            default_style.add_paragraph_style(name, &p);
        }

        // Table Styles
        let cell = TableCellStyle::new();
        default_style.add_cell_style("NoteLink-TableCell", &cell);

        let mut table = TableStyle::new();
        table.set_width(100);
        table.set_columns(4);
        table.set_column_width(0, 10);
        table.set_column_width(1, 15);
        table.set_column_width(2, 65);
        table.set_column_width(3, 10);
        default_style.add_table_style("NoteLink-Table", &table);
    }
}
