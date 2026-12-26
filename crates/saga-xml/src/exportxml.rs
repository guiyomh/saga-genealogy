//! Port of gramps/plugins/export/exportxml.py: the Gramps XML writer.
//!
//! [`GrampsXmlWriter::write_xml_data`] writes the database as Gramps 6.0.8 does, byte for byte; [`XmlWriter::write`] and [`export_data`] write it to a file, compressed with gzip or not.
//!
//! Progress goes to the user's `callback` through an `UpdateCallback` (`saga_db::updatecallback`), one step per object, as in Gramps ([`GrampsXmlWriter::set_user`], [`export_data_with_user`]).
//!
//! Deviations (`port/notes.md`, M3): the date of the header is the UTC date of [`saga_db::clock::time`] (Gramps takes the local date); writing to standard output (`-`) and `write_handle` are not ported; errors are returned instead of reported to the user; the export filters and options of the GUI's option box are not ported.

use std::io::Write as _;

use saga_calc::ReadDb;
use saga_date::date::{Calendar, Date, Dmy, Modifier, Quality};
use saga_db::clock;
use saga_db::generic::DbError;
use saga_db::updatecallback::UpdateCallback;
use saga_db::user::User;
use saga_model::address::Address;
use saga_model::attribute::Attribute;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::family::Family;
use saga_model::ldsord::LdsOrd;
use saga_model::location::Location;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::personref::PersonRef;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::srcattribute::SrcAttribute;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::StyleValue;
use saga_model::surname::Surname;
use saga_model::tag::Tag;
use saga_model::url::Url;

use crate::libgrampsxml::GRAMPS_XML_VERSION;
use crate::pyutil::{escape, splitlines, strip};

/// `URL_HOMEPAGE` of gramps/gen/const.py.
pub const URL_HOMEPAGE: &str = "http://gramps-project.org/";
/// `VERSION` of gramps/version.py.
pub const VERSION: &str = "6.0.8";

fn tr(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}

/// `strip_dict`: the control characters that XML 1.0 does not allow, removed by `str.translate`.
fn strip_controls(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(*c as u32, 0..=8 | 11 | 12 | 14..=31))
        .collect()
}

/// `escxml`: `&`, `<`, `>` and `"` escaped.
pub fn escxml(d: &str) -> String {
    escape(d, &[('"', "&quot;"), ('<', "&lt;"), ('>', "&gt;")])
}

/// `fix`: stripped of white space and control characters, then escaped.
fn fix(line: &str) -> String {
    escxml(&strip_controls(strip(line)))
}

/// `conf_priv`.
fn conf_priv(private: bool) -> &'static str {
    if private { " priv=\"1\"" } else { "" }
}

/// `get_iso_date`: a `(day, month, year)` value as `YYYY-MM-DD`, with `?` for the unknown parts before a known one.
fn get_iso_date(date: Dmy) -> String {
    let y = if date.year == 0 {
        "????".to_owned()
    } else {
        format!("{:04}", date.year)
    };
    let m = if date.month == 0 {
        if date.day == 0 {
            String::new()
        } else {
            "-??".to_owned()
        }
    } else {
        format!("-{:02}", date.month)
    };
    let d = if date.day == 0 {
        String::new()
    } else {
        format!("-{:02}", date.day)
    };
    let ret = format!("{y}{m}{d}");
    if ret.replace(['-', '?'], "").is_empty() {
        String::new()
    } else {
        ret
    }
}

/// The civil date (year, month, day) of the clock, in UTC.
fn today() -> (i64, i64, i64) {
    let days = (clock::time() as i64).div_euclid(86_400);
    // 2440588 is the serial day number of 1970-01-01.
    saga_date::gcalendar::gregorian_ymd(2_440_588 + days)
}

/// `GrampsXmlWriter`: writes a database as Gramps XML.
pub struct GrampsXmlWriter<'a> {
    db: &'a dyn ReadDb,
    /// `UpdateCallback.__init__(self, user.callback)`.
    progress: UpdateCallback<'a>,
    /// `strip_photos`: 0 keeps media paths, 1 keeps their file names, 2 removes the leading slash of absolute paths.
    pub strip_photos: i32,
    /// `compress`: write with gzip.
    pub compress: bool,
    /// `version`: the Gramps version written in the header.
    pub version: String,
    g: String,
}

/// `DbWriteFailure`: the two messages of a failed write.
#[derive(Debug, Clone, PartialEq)]
pub enum ExportError {
    /// `DbWriteFailure(message, detail)`.
    Write(String, String),
    /// An object of the database that does not load.
    Db(String),
}

impl From<DbError> for ExportError {
    fn from(err: DbError) -> Self {
        ExportError::Db(err.to_string())
    }
}

impl<'a> GrampsXmlWriter<'a> {
    /// `GrampsXmlWriter(db, strip_photos, compress, version)`.
    pub fn new(db: &'a dyn ReadDb, strip_photos: i32, compress: bool, version: &str) -> Self {
        Self {
            db,
            progress: UpdateCallback::default(),
            strip_photos,
            compress,
            version: version.to_owned(),
            g: String::new(),
        }
    }

    /// The `user` of `GrampsXmlWriter(db, strip_photos, compress, version, user)`, who gets the progress.
    pub fn set_user(&mut self, user: Box<dyn User + 'a>) {
        self.progress = UpdateCallback::new(user);
    }

    /// `write`: write the database to the file `filename`.
    pub fn write(&mut self, filename: &str) -> Result<(), ExportError> {
        let base = saga_model::path::dirname(filename);
        let base_dir = if base.is_empty() { "." } else { base };
        let meta = std::fs::metadata(base_dir);
        match meta {
            Ok(m) if m.is_dir() => {
                // On Windows, a folder such as Documents has this attribute, and is written all the same.
                if !cfg!(windows) && m.permissions().readonly() {
                    return Err(ExportError::Write(
                        tr("Failure writing %s").replace("%s", filename),
                        tr(
                            "The database cannot be saved because you do not have permission to write to the directory. Please make sure you have write access to the directory and try again.",
                        ),
                    ));
                }
            }
            _ => {
                return Err(ExportError::Write(
                    tr("No directory"),
                    tr("There is no directory %s.\n\nPlease select another directory or create it.").replace("%s", base),
                ));
            }
        }
        if let Ok(m) = std::fs::metadata(filename)
            && m.permissions().readonly()
        {
            return Err(ExportError::Write(
                tr("Failure writing %s").replace("%s", filename),
                tr(
                    "The database cannot be saved because you do not have permission to write to the file. Please make sure you have write access to the file and try again.",
                ),
            ));
        }
        let data = self.write_xml_data()?;
        let bytes = if self.compress {
            let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            enc.write_all(data.as_bytes())
                .and_then(|()| enc.finish())
                .map_err(|e| {
                    ExportError::Write(
                        tr("Failure writing %s").replace("%s", filename),
                        e.to_string(),
                    )
                })?
        } else {
            data.into_bytes()
        };
        std::fs::write(filename, bytes).map_err(|e| {
            ExportError::Write(
                tr("Failure writing %s").replace("%s", filename),
                e.to_string(),
            )
        })
    }

    /// `write_xml_data`: the whole XML document.
    pub fn write_xml_data(&mut self) -> Result<String, ExportError> {
        self.g.clear();
        let (year, month, day) = today();
        let db = self.db;
        let owner = db.get_researcher();
        let person_len = db.get_number_of_people();
        let family_len = db.get_number_of_families();
        let event_len = db.get_number_of_events();
        let citation_len = db.get_number_of_citations();
        let source_len = db.get_number_of_sources();
        let place_len = db.get_number_of_places();
        let repo_len = db.get_number_of_repositories();
        let obj_len = db.get_number_of_media();
        let note_len = db.get_number_of_notes();
        let tag_len = db.get_number_of_tags();
        self.progress.set_total(
            (person_len
                + family_len
                + event_len
                + citation_len
                + source_len
                + place_len
                + repo_len
                + obj_len
                + note_len
                + tag_len) as f64,
        );

        self.w("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        self.w(&format!(
            "<!DOCTYPE database PUBLIC \"-//Gramps//DTD Gramps XML {GRAMPS_XML_VERSION}//EN\"\n\"{URL_HOMEPAGE}xml/{GRAMPS_XML_VERSION}/grampsxml.dtd\">\n"
        ));
        self.w(&format!(
            "<database xmlns=\"{URL_HOMEPAGE}xml/{GRAMPS_XML_VERSION}/\">\n"
        ));
        self.w("  <header>\n");
        self.w(&format!(
            "    <created date=\"{year:04}-{month:02}-{day:02}\""
        ));
        let version = self.version.clone();
        self.w(&format!(" version=\"{version}\""));
        self.w("/>\n");
        self.w("    <researcher>\n");
        self.write_line("resname", &owner.name, 3);
        self.write_line("resaddr", &owner.addr, 3);
        self.write_line("reslocality", &owner.locality, 3);
        self.write_line("rescity", &owner.city, 3);
        self.write_line("resstate", &owner.state, 3);
        self.write_line("rescountry", &owner.country, 3);
        self.write_line("respostal", &owner.postal, 3);
        self.write_line("resphone", &owner.phone, 3);
        self.write_line("resemail", &owner.email, 3);
        self.w("    </researcher>\n");
        self.write_metadata();
        self.w("  </header>\n");

        self.write_name_formats();

        if tag_len > 0 {
            self.w("  <tags>\n");
            for handle in db.get_tag_handles() {
                let tag = db.get_tag_from_handle(&handle)?;
                self.write_tag(&tag, 2);
                self.progress.update(None);
            }
            self.w("  </tags>\n");
        }
        if event_len > 0 {
            self.w("  <events>\n");
            for handle in db.get_event_handles() {
                let event = db.get_event_from_handle(&handle)?;
                self.write_event(&event, 2);
                self.progress.update(None);
            }
            self.w("  </events>\n");
        }
        if person_len > 0 {
            self.w("  <people");
            if let Some(person) = db.get_default_person()? {
                self.w(&format!(" home=\"_{}\"", person.handle.unwrap_or_default()));
            }
            self.w(">\n");
            for handle in db.get_person_handles() {
                let person = db.get_person_from_handle(&handle)?;
                self.write_person(&person, 2);
                self.progress.update(None);
            }
            self.w("  </people>\n");
        }
        if family_len > 0 {
            self.w("  <families>\n");
            for handle in db.get_family_handles() {
                let family = db.get_family_from_handle(&handle)?;
                self.write_family(&family, 2);
                self.progress.update(None);
            }
            self.w("  </families>\n");
        }
        if citation_len > 0 {
            self.w("  <citations>\n");
            for handle in db.get_citation_handles() {
                let citation = db.get_citation_from_handle(&handle)?;
                self.write_citation(&citation, 2);
                self.progress.update(None);
            }
            self.w("  </citations>\n");
        }
        if source_len > 0 {
            self.w("  <sources>\n");
            for handle in db.get_source_handles() {
                let source = db.get_source_from_handle(&handle)?;
                self.write_source(&source, 2);
                self.progress.update(None);
            }
            self.w("  </sources>\n");
        }
        if place_len > 0 {
            self.w("  <places>\n");
            for handle in db.get_place_handles() {
                let place = db.get_place_from_handle(&handle)?;
                self.write_place_obj(&place, 2);
                self.progress.update(None);
            }
            self.w("  </places>\n");
        }
        if obj_len > 0 {
            self.w("  <objects>\n");
            for handle in db.get_media_handles() {
                let obj = db.get_media_from_handle(&handle)?;
                self.write_object(&obj, 2);
                self.progress.update(None);
            }
            self.w("  </objects>\n");
        }
        if repo_len > 0 {
            self.w("  <repositories>\n");
            for handle in db.get_repository_handles() {
                let repo = db.get_repository_from_handle(&handle)?;
                self.write_repository(&repo, 2);
                self.progress.update(None);
            }
            self.w("  </repositories>\n");
        }
        if note_len > 0 {
            self.w("  <notes>\n");
            for handle in db.get_note_handles() {
                let note = db.get_note_from_handle(&handle)?;
                self.write_note(&note, 2);
                self.progress.update(None);
            }
            self.w("  </notes>\n");
        }

        self.write_bookmarks();
        self.write_namemaps();

        self.w("</database>\n");
        Ok(std::mem::take(&mut self.g))
    }

    fn w(&mut self, text: &str) {
        self.g.push_str(text);
    }

    /// `write_metadata`.
    fn write_metadata(&mut self) {
        // The folder of the copies says nothing of the tree, when it is another computer's.
        let mediapath = self.db.get_mediapath();
        if let Some(mediapath) = mediapath.filter(|m| !m.starts_with(saga_db::file::SHARED_MEDIA)) {
            self.write_line("mediapath", &mediapath, 2);
        }
    }

    /// `write_namemaps`.
    fn write_namemaps(&mut self) {
        let keys = self.db.get_name_group_keys();
        if !keys.is_empty() {
            self.w("  <namemaps>\n");
            for key in keys {
                let value = self.db.get_name_group_mapping(&key);
                self.w(&format!(
                    "    <map type=\"group_as\" key=\"{}\" value=\"{}\"/>\n",
                    fix(&key),
                    fix(&value)
                ));
            }
            self.w("  </namemaps>\n");
        }
    }

    /// `write_bookmarks`.
    fn write_bookmarks(&mut self) {
        let db = self.db;
        let kinds = [
            ("person", db.get_bookmarks()),
            ("family", db.get_family_bookmarks()),
            ("event", db.get_event_bookmarks()),
            ("source", db.get_source_bookmarks()),
            ("citation", db.get_citation_bookmarks()),
            ("place", db.get_place_bookmarks()),
            ("media", db.get_media_bookmarks()),
            ("repository", db.get_repo_bookmarks()),
            ("note", db.get_note_bookmarks()),
        ];
        if kinds.iter().any(|(_, marks)| !marks.is_empty()) {
            self.w("  <bookmarks>\n");
            for (target, marks) in kinds {
                for handle in marks {
                    self.w(&format!(
                        "    <bookmark target=\"{target}\" hlink=\"_{handle}\"/>\n"
                    ));
                }
            }
            self.w("  </bookmarks>\n");
        }
    }

    /// `write_name_formats`.
    fn write_name_formats(&mut self) {
        let name_formats = self.db.name_formats();
        if !name_formats.is_empty() {
            self.w("  <name-formats>\n");
            for fmt in &name_formats {
                let number = fmt.get(0).and_then(serde_json::Value::as_i64).unwrap_or(0);
                let name = fmt.get(1).and_then(serde_json::Value::as_str).unwrap_or("");
                let fmt_str = fmt.get(2).and_then(serde_json::Value::as_str).unwrap_or("");
                let active = match fmt.get(3) {
                    Some(serde_json::Value::Bool(b)) => i64::from(*b),
                    Some(v) => v.as_i64().unwrap_or(0),
                    None => 0,
                };
                self.g.push_str(&format!(
                    "    <format number=\"{number}\" name=\"{}\" fmt_str=\"{}\" active=\"{active}\"/>\n",
                    escxml(name),
                    escxml(fmt_str)
                ));
            }
            self.w("  </name-formats>\n");
        }
    }

    /// `write_tag`.
    fn write_tag(&mut self, tag: &Tag, index: usize) {
        self.write_table_tag("tag", tag.handle.as_deref(), tag.change, index, false);
        self.w(&format!(" name=\"{}\"", escxml(&tag.name)));
        self.w(&format!(" color=\"{}\"", tag.color));
        self.w(&format!(" priority=\"{}\"", tag.priority));
        self.w("/>\n");
    }

    /// `write_note_list`.
    fn write_note_list(&mut self, note_list: &[Handle], indent: usize) {
        for handle in note_list {
            self.write_ref("noteref", handle, indent, true, "");
        }
    }

    fn write_citation_refs(&mut self, citation_list: &[Handle], indent: usize) {
        for handle in citation_list {
            self.write_ref("citationref", handle, indent, true, "");
        }
    }

    fn write_tag_refs(&mut self, tag_list: &[Handle], indent: usize) {
        for handle in tag_list {
            self.write_ref("tagref", handle, indent, true, "");
        }
    }

    /// `write_note`.
    fn write_note(&mut self, note: &Note, index: usize) {
        self.write_primary_tag(
            "note",
            note.handle.as_deref(),
            note.change,
            note.saga_id.as_deref(),
            note.private,
            index,
            false,
        );
        let ntype = escxml(&note.r#type.xml_str());
        self.w(&format!(" type=\"{ntype}\""));
        if note.format != Note::FLOWED {
            self.w(&format!(" format=\"{}\"", note.format));
        }
        self.w(">\n");
        self.write_text("text", &note.text.string, index + 1);
        if !note.text.tags.is_empty() {
            self.write_styles(&note.text.tags, index + 1);
        }
        self.write_tag_refs(&note.tag_list, index + 1);
        self.w(&format!("{}</note>\n", "  ".repeat(index)));
    }

    /// `write_styles`: a value is written when it is true in Python (`str(True)` is "True").
    fn write_styles(&mut self, styles: &[StyledTextTag], index: usize) {
        for style in styles {
            let name = style.name.xml_str();
            self.w(&format!("{}<style name=\"{name}\"", "  ".repeat(index)));
            let value = match &style.value {
                Some(StyleValue::Bool(true)) => Some("True".to_owned()),
                Some(StyleValue::Str(s)) if !s.is_empty() => Some(s.clone()),
                Some(StyleValue::Int(i)) if *i != 0 => Some(i.to_string()),
                _ => None,
            };
            if let Some(value) = value {
                self.w(&format!(" value=\"{}\"", escxml(&value)));
            }
            self.w(">\n");
            for (start, end) in &style.ranges {
                self.w(&format!(
                    "{}<range start=\"{start}\" end=\"{end}\"/>\n",
                    "  ".repeat(index + 1)
                ));
            }
            self.w(&format!("{}</style>\n", "  ".repeat(index)));
        }
    }

    /// `write_text`: not stripped, unlike `write_line`.
    fn write_text(&mut self, val: &str, text: &str, indent: usize) {
        if text.is_empty() {
            return;
        }
        self.w(&"  ".repeat(indent));
        self.w(&format!(
            "<{val}>{}</{val}>\n",
            escxml(&strip_controls(text))
        ));
    }

    /// `write_person`.
    fn write_person(&mut self, person: &Person, index: usize) {
        let sp = "  ".repeat(index);
        self.write_primary_tag(
            "person",
            person.handle.as_deref(),
            person.change,
            person.saga_id.as_deref(),
            person.private,
            index,
            true,
        );
        let gender = match person.gender {
            Person::MALE => "M",
            Person::FEMALE => "F",
            Person::OTHER => "X",
            _ => "U",
        };
        self.write_line("gender", gender, index + 1);
        self.dump_name(&person.primary_name, false, index + 1);
        for name in &person.alternate_names {
            self.dump_name(name, true, index + 1);
        }
        for event_ref in &person.event_ref_list {
            self.dump_event_ref(event_ref, index + 1);
        }
        for lds_ord in &person.lds_ord_list {
            self.dump_ordinance(lds_ord, index + 1);
        }
        self.write_media_list(&person.media_list, index + 1);
        self.write_address_list(&person.address_list, index + 1);
        self.write_attribute_list(&person.attribute_list, 3);
        self.write_url_list(&person.urls, index + 1);
        for handle in &person.parent_family_list {
            self.write_ref("childof", handle, index + 1, true, "");
        }
        for handle in &person.family_list {
            self.write_ref("parentin", handle, index + 1, true, "");
        }
        for person_ref in &person.person_ref_list {
            self.dump_person_ref(person_ref, index + 1);
        }
        self.write_note_list(&person.note_list, index + 1);
        self.write_citation_refs(&person.citation_list, index + 1);
        self.write_tag_refs(&person.tag_list, index + 1);
        self.w(&format!("{sp}</person>\n"));
    }

    /// `write_family`: its event references are always indented by 3.
    fn write_family(&mut self, family: &Family, index: usize) {
        let sp = "  ".repeat(index);
        self.write_family_handle(family, index);
        if let Some(h) = &family.father_handle {
            self.write_ref("father", h, index + 1, true, "");
        }
        if let Some(h) = &family.mother_handle {
            self.write_ref("mother", h, index + 1, true, "");
        }
        for event_ref in &family.event_ref_list {
            self.dump_event_ref(event_ref, 3);
        }
        for lds_ord in &family.lds_ord_list {
            self.dump_ordinance(lds_ord, index + 1);
        }
        self.write_media_list(&family.media_list, index + 1);
        for child_ref in &family.child_ref_list {
            self.dump_child_ref(child_ref, index + 1);
        }
        self.write_attribute_list(&family.attribute_list, 3);
        self.write_note_list(&family.note_list, index + 1);
        self.write_citation_refs(&family.citation_list, index + 1);
        self.write_tag_refs(&family.tag_list, index + 1);
        self.w(&format!("{sp}</family>\n"));
    }

    /// `write_citation`.
    fn write_citation(&mut self, citation: &Citation, index: usize) {
        let sp = "  ".repeat(index);
        self.write_primary_tag(
            "citation",
            citation.handle.as_deref(),
            citation.change,
            citation.saga_id.as_deref(),
            citation.private,
            index,
            true,
        );
        self.write_date(&citation.date, index + 1);
        self.write_line("page", &citation.page, index + 1);
        self.write_line_always("confidence", &citation.confidence.to_string(), index + 1);
        self.write_note_list(&citation.note_list, index + 1);
        self.write_media_list(&citation.media_list, index + 1);
        self.write_srcattribute_list(&citation.attribute_list, index + 1);
        if let Some(h) = &citation.source_handle {
            self.write_ref("sourceref", h, index + 1, true, "");
        }
        self.write_tag_refs(&citation.tag_list, index + 1);
        self.w(&format!("{sp}</citation>\n"));
    }

    /// `write_source`.
    fn write_source(&mut self, source: &Source, index: usize) {
        let sp = "  ".repeat(index);
        self.write_primary_tag(
            "source",
            source.handle.as_deref(),
            source.change,
            source.saga_id.as_deref(),
            source.private,
            index,
            true,
        );
        self.write_force_line("stitle", &source.title, index + 1);
        self.write_line("sauthor", &source.author, index + 1);
        self.write_line("spubinfo", &source.pubinfo, index + 1);
        self.write_line("sabbrev", &source.abbrev, index + 1);
        self.write_note_list(&source.note_list, index + 1);
        self.write_media_list(&source.media_list, index + 1);
        self.write_srcattribute_list(&source.attribute_list, index + 1);
        self.write_reporef_list(&source.reporef_list, index + 1);
        self.write_tag_refs(&source.tag_list, index + 1);
        self.w(&format!("{sp}</source>\n"));
    }

    /// `write_repository`.
    fn write_repository(&mut self, repo: &Repository, index: usize) {
        let sp = "  ".repeat(index);
        self.write_primary_tag(
            "repository",
            repo.handle.as_deref(),
            repo.change,
            repo.saga_id.as_deref(),
            repo.private,
            index,
            true,
        );
        self.write_line("rname", &repo.name, index + 1);
        let rtype = repo.r#type.xml_str();
        if !rtype.is_empty() {
            self.write_line("type", &rtype, index + 1);
        }
        self.write_address_list(&repo.address_list, index + 1);
        self.write_url_list(&repo.urls, index + 1);
        self.write_note_list(&repo.note_list, index + 1);
        self.write_tag_refs(&repo.tag_list, index + 1);
        self.w(&format!("{sp}</repository>\n"));
    }

    /// `write_address_list`.
    fn write_address_list(&mut self, list: &[Address], index: usize) {
        let sp = "  ".repeat(index);
        for address in list {
            self.w(&format!("{sp}<address{}>\n", conf_priv(address.private)));
            self.write_date(&address.date, index + 1);
            self.write_line("street", &address.street, index + 1);
            self.write_line("locality", &address.locality, index + 1);
            self.write_line("city", &address.city, index + 1);
            self.write_line("county", &address.county, index + 1);
            self.write_line("state", &address.state, index + 1);
            self.write_line("country", &address.country, index + 1);
            self.write_line("postal", &address.postal, index + 1);
            self.write_line("phone", &address.phone, index + 1);
            self.write_note_list(&address.note_list, index + 1);
            self.write_citation_refs(&address.citation_list, index + 1);
            self.w(&format!("{sp}</address>\n"));
        }
    }

    /// `dump_person_ref`.
    fn dump_person_ref(&mut self, personref: &PersonRef, index: usize) {
        let Some(r) = personref.r#ref.as_deref().filter(|r| !r.is_empty()) else {
            return;
        };
        let sp = "  ".repeat(index);
        let extra = format!(
            "{} rel=\"{}\"",
            conf_priv(personref.private),
            escxml(&personref.rel)
        );
        if personref.citation_list.is_empty() && personref.note_list.is_empty() {
            self.write_ref("personref", r, index, true, &extra);
        } else {
            self.write_ref("personref", r, index, false, &extra);
            self.write_citation_refs(&personref.citation_list, index + 1);
            self.write_note_list(&personref.note_list, index + 1);
            self.w(&format!("{sp}</personref>\n"));
        }
    }

    /// `dump_child_ref`.
    fn dump_child_ref(&mut self, childref: &ChildRef, index: usize) {
        let Some(r) = childref.r#ref.as_deref().filter(|r| !r.is_empty()) else {
            return;
        };
        let sp = "  ".repeat(index);
        let frel_text = if childref.frel.is_default() {
            String::new()
        } else {
            format!(" frel=\"{}\"", escxml(&childref.frel.xml_str()))
        };
        let mrel_text = if childref.mrel.is_default() {
            String::new()
        } else {
            format!(" mrel=\"{}\"", escxml(&childref.mrel.xml_str()))
        };
        let extra = format!("{}{mrel_text}{frel_text}", conf_priv(childref.private));
        if childref.citation_list.is_empty() && childref.note_list.is_empty() {
            self.write_ref("childref", r, index, true, &extra);
        } else {
            self.write_ref("childref", r, index, false, &extra);
            self.write_citation_refs(&childref.citation_list, index + 1);
            self.write_note_list(&childref.note_list, index + 1);
            self.w(&format!("{sp}</childref>\n"));
        }
    }

    /// `dump_event_ref`.
    fn dump_event_ref(&mut self, eventref: &EventRef, index: usize) {
        let Some(r) = eventref.r#ref.as_deref().filter(|r| !r.is_empty()) else {
            return;
        };
        let sp = "  ".repeat(index);
        let role = escxml(&eventref.role.xml_str());
        let role_text = if role.is_empty() {
            String::new()
        } else {
            format!(" role=\"{role}\"")
        };
        let extra = format!("{}{role_text}", conf_priv(eventref.private));
        if eventref.citation_list.is_empty()
            && eventref.attribute_list.is_empty()
            && eventref.note_list.is_empty()
        {
            self.write_ref("eventref", r, index, true, &extra);
        } else {
            self.write_ref("eventref", r, index, false, &extra);
            self.write_attribute_list(&eventref.attribute_list, index + 1);
            self.write_note_list(&eventref.note_list, index + 1);
            self.write_citation_refs(&eventref.citation_list, index + 1);
            self.w(&format!("{sp}</eventref>\n"));
        }
    }

    /// `dump_place_ref`.
    fn dump_place_ref(&mut self, placeref: &PlaceRef, index: usize) {
        let sp = "  ".repeat(index);
        let r = placeref.r#ref.clone().unwrap_or_default();
        if placeref.date.is_empty() {
            self.write_ref("placeref", &r, index, true, "");
        } else {
            self.write_ref("placeref", &r, index, false, "");
            self.write_date(&placeref.date, index + 1);
            self.w(&format!("{sp}</placeref>\n"));
        }
    }

    /// `dump_place_name`.
    fn dump_place_name(&mut self, place_name: &PlaceName, index: usize) {
        let sp = "  ".repeat(index);
        self.w(&format!("{sp}<pname value=\"{}\"", fix(&place_name.value)));
        if !place_name.lang.is_empty() {
            self.w(&format!(" lang=\"{}\"", fix(&place_name.lang)));
        }
        if place_name.date.is_empty() {
            self.w("/>\n");
        } else {
            self.w(">\n");
            self.write_date(&place_name.date, index + 1);
            self.w(&format!("{sp}</pname>\n"));
        }
    }

    /// `write_event`: the primary tag is always indented by 2, the type by two more spaces than the index.
    fn write_event(&mut self, event: &Event, index: usize) {
        self.write_primary_tag(
            "event",
            event.handle.as_deref(),
            event.change,
            event.saga_id.as_deref(),
            event.private,
            2,
            true,
        );
        let sp = "  ".repeat(index);
        let etype = event.r#type.xml_str();
        self.w(&format!("  {sp}<type>{}</type>\n", fix(&etype)));
        self.write_date(&event.date, index + 1);
        self.write_ref("place", &event.place, index + 1, true, "");
        self.write_line("description", &event.description, index + 1);
        self.write_attribute_list(&event.attribute_list, index + 1);
        self.write_note_list(&event.note_list, index + 1);
        self.write_citation_refs(&event.citation_list, index + 1);
        self.write_media_list(&event.media_list, index + 1);
        self.write_tag_refs(&event.tag_list, index + 1);
        self.w(&format!("{sp}</event>\n"));
    }

    /// `dump_ordinance`.
    fn dump_ordinance(&mut self, ord: &LdsOrd, index: usize) {
        let name = ord.type2xml();
        let sp = "  ".repeat(index);
        let sp2 = "  ".repeat(index + 1);
        self.w(&format!(
            "{sp}<lds_ord type=\"{name}\"{}>\n",
            conf_priv(ord.private)
        ));
        if !ord.date.is_empty() {
            self.write_date(&ord.date, index + 1);
        }
        if !ord.temple.is_empty() {
            self.w(&format!("{sp2}<temple val=\"{}\"/>\n", fix(&ord.temple)));
        }
        self.write_ref("place", &ord.place, index + 1, true, "");
        if ord.status != 0 {
            self.w(&format!("{sp2}<status val=\"{}\"/>\n", ord.status2xml()));
        }
        if let Some(famc) = ord.famc.as_deref().filter(|f| !f.is_empty()) {
            self.w(&format!("{sp2}<sealed_to hlink=\"_{famc}\"/>\n"));
        }
        self.write_note_list(&ord.note_list, index + 1);
        self.write_citation_refs(&ord.citation_list, index + 1);
        self.w(&format!("{sp}</lds_ord>\n"));
    }

    /// `write_ref`: nothing for an empty handle.
    fn write_ref(
        &mut self,
        tagname: &str,
        handle: &str,
        index: usize,
        close: bool,
        extra_text: &str,
    ) {
        if !handle.is_empty() {
            let close_tag = if close { "/" } else { "" };
            let sp = "  ".repeat(index);
            self.w(&format!(
                "{sp}<{tagname} hlink=\"_{handle}\"{extra_text}{close_tag}>\n"
            ));
        }
    }

    /// `write_primary_tag`.
    #[allow(clippy::too_many_arguments)]
    fn write_primary_tag(
        &mut self,
        tagname: &str,
        handle: Option<&str>,
        change: i64,
        saga_id: Option<&str>,
        private: bool,
        index: usize,
        close: bool,
    ) {
        let id_text = format!(" id=\"{}\"", escxml(saga_id.unwrap_or("")));
        self.write_table_tag(tagname, handle, change, index, false);
        self.w(&id_text);
        self.w(conf_priv(private));
        if close {
            self.w(">\n");
        }
    }

    /// `write_table_tag`.
    fn write_table_tag(
        &mut self,
        tagname: &str,
        handle: Option<&str>,
        change: i64,
        index: usize,
        close: bool,
    ) {
        let sp = "  ".repeat(index);
        self.w(&format!(
            "{sp}<{tagname} handle=\"_{}\" change=\"{change}\"",
            handle.unwrap_or("None")
        ));
        if close {
            self.w(">\n");
        }
    }

    /// `write_family_handle`.
    fn write_family_handle(&mut self, family: &Family, index: usize) {
        let sp = "  ".repeat(index);
        self.write_primary_tag(
            "family",
            family.handle.as_deref(),
            family.change,
            family.saga_id.as_deref(),
            family.private,
            index,
            true,
        );
        let rel = escxml(&family.r#type.xml_str());
        if !rel.is_empty() {
            self.w(&format!("  {sp}<rel type=\"{rel}\"/>\n"));
        }
    }

    /// `write_surname`.
    fn write_surname(&mut self, surname: &Surname, indent: usize) {
        let der = surname.origintype.xml_str();
        self.w(&format!("{}<surname", "  ".repeat(indent)));
        if !surname.prefix.is_empty() {
            self.w(&format!(" prefix=\"{}\"", escxml(&surname.prefix)));
        }
        if !surname.primary {
            self.w(" prim=\"0\"");
        }
        if !surname.connector.is_empty() {
            self.w(&format!(" connector=\"{}\"", escxml(&surname.connector)));
        }
        if !der.is_empty() {
            self.w(&format!(" derivation=\"{}\"", escxml(&der)));
        }
        self.w(&format!(">{}</surname>\n", fix(&surname.surname)));
    }

    /// `write_line`: nothing for an empty value.
    fn write_line(&mut self, tagname: &str, value: &str, indent: usize) {
        if !value.is_empty() {
            self.w(&format!(
                "{}<{tagname}>{}</{tagname}>\n",
                "  ".repeat(indent),
                fix(value)
            ));
        }
    }

    /// `write_line_nofix`: a value already fixed.
    fn write_line_nofix(&mut self, tagname: &str, value: &str, indent: usize) {
        if !value.is_empty() {
            self.w(&format!(
                "{}<{tagname}>{value}</{tagname}>\n",
                "  ".repeat(indent)
            ));
        }
    }

    /// `write_line_always`.
    fn write_line_always(&mut self, tagname: &str, value: &str, indent: usize) {
        self.w(&format!(
            "{}<{tagname}>{}</{tagname}>\n",
            "  ".repeat(indent),
            fix(value)
        ));
    }

    /// `write_force_line`: written even when empty.
    fn write_force_line(&mut self, label: &str, value: &str, indent: usize) {
        self.write_line_always(label, value, indent);
    }

    /// `write_date`.
    fn write_date(&mut self, date: &Date, indent: usize) {
        let sp = "  ".repeat(indent);
        let cal = date.get_calendar();
        let calstr = if cal != Calendar::Gregorian {
            format!(" cformat=\"{}\"", cal.name())
        } else {
            String::new()
        };
        let qual_str = match date.get_quality() {
            Quality::Estimated => " quality=\"estimated\"",
            Quality::Calculated => " quality=\"calculated\"",
            Quality::None => "",
        };
        let dualdated_str = if date.get_slash() {
            " dualdated=\"1\""
        } else {
            ""
        };
        let newyear = date.newyear_to_str();
        let newyear_str = if newyear.is_empty() {
            String::new()
        } else {
            format!(" newyear=\"{newyear}\"")
        };
        let mode = date.get_modifier();
        if date.is_compound() {
            let tagname = if mode == Modifier::Range {
                "daterange"
            } else {
                "datespan"
            };
            let d1 = get_iso_date(date.get_start_date());
            let d2 = get_iso_date(date.get_stop_date());
            if !d1.is_empty() || !d2.is_empty() {
                self.w(&format!(
                    "{sp}<{tagname} start=\"{d1}\" stop=\"{d2}\"{qual_str}{calstr}{dualdated_str}{newyear_str}/>\n"
                ));
            }
        } else if mode != Modifier::TextOnly {
            let date_str = get_iso_date(date.get_start_date());
            if date_str.is_empty() {
                return;
            }
            let mode_str = match mode {
                Modifier::Before => " type=\"before\"",
                Modifier::After => " type=\"after\"",
                Modifier::About => " type=\"about\"",
                Modifier::From => " type=\"from\"",
                Modifier::To => " type=\"to\"",
                _ => "",
            };
            self.w(&format!(
                "{sp}<dateval val=\"{date_str}\"{mode_str}{qual_str}{calstr}{dualdated_str}{newyear_str}/>\n"
            ));
        } else {
            self.w(&format!(
                "{sp}<datestr val=\"{}\"/>\n",
                fix(date.get_text())
            ));
        }
    }

    /// `dump_name`: the date of a name is always written, indented by 4 (`Date` has no truth value).
    fn dump_name(&mut self, name: &Name, alternative: bool, index: usize) {
        let sp = "  ".repeat(index);
        let name_type = name.r#type.xml_str();
        let lines = splitlines(&name.first_name);
        let firstname = if lines.len() != 1 {
            lines.concat()
        } else {
            name.first_name.clone()
        };
        self.w(&format!("{sp}<name"));
        if alternative {
            self.w(" alt=\"1\"");
        }
        if !name_type.is_empty() {
            self.w(&format!(" type=\"{}\"", escxml(&name_type)));
        }
        if name.private {
            self.w(" priv=\"1\"");
        }
        if name.sort_as != 0 {
            self.w(&format!(" sort=\"{}\"", name.sort_as));
        }
        if name.display_as != 0 {
            self.w(&format!(" display=\"{}\"", name.display_as));
        }
        self.w(">\n");
        self.write_line("first", &firstname, index + 1);
        self.write_line("call", &name.call, index + 1);
        for surname in &name.surname_list {
            self.write_surname(surname, index + 1);
        }
        self.write_line("suffix", &name.suffix, index + 1);
        self.write_line("title", &name.title, index + 1);
        self.write_line("nick", &name.nick, index + 1);
        self.write_line("familynick", &name.famnick, index + 1);
        self.write_line("group", &name.group_as, index + 1);
        self.write_date(&name.date, 4);
        self.write_note_list(&name.note_list, index + 1);
        self.write_citation_refs(&name.citation_list, index + 1);
        self.w(&format!("{sp}</name>\n"));
    }

    /// `dump_location`: always indented by 6.
    fn dump_location(&mut self, loc: &Location) {
        if loc.is_empty() {
            return;
        }
        self.w("      <location");
        for (attr, value) in [
            ("street", &loc.street),
            ("locality", &loc.locality),
            ("city", &loc.city),
            ("parish", &loc.parish),
            ("county", &loc.county),
            ("state", &loc.state),
            ("country", &loc.country),
            ("postal", &loc.postal),
            ("phone", &loc.phone),
        ] {
            let value = fix(value);
            if !value.is_empty() {
                self.w(&format!(" {attr}=\"{value}\""));
            }
        }
        self.w("/>\n");
    }

    /// `write_attribute_list`.
    fn write_attribute_list(&mut self, list: &[Attribute], indent: usize) {
        let sp = "  ".repeat(indent);
        for attr in list {
            self.w(&format!(
                "{sp}<attribute{} type=\"{}\" value=\"{}\"",
                conf_priv(attr.private),
                escxml(&attr.r#type.xml_str()),
                fix(&attr.value)
            ));
            if attr.note_list.is_empty() && attr.citation_list.is_empty() {
                self.w("/>\n");
            } else {
                self.w(">\n");
                self.write_citation_refs(&attr.citation_list, indent + 1);
                self.write_note_list(&attr.note_list, indent + 1);
                self.w(&format!("{sp}</attribute>\n"));
            }
        }
    }

    /// `write_srcattribute_list`.
    fn write_srcattribute_list(&mut self, list: &[SrcAttribute], indent: usize) {
        let sp = "  ".repeat(indent);
        for srcattr in list {
            self.w(&format!(
                "{sp}<srcattribute{} type=\"{}\" value=\"{}\"",
                conf_priv(srcattr.private),
                escxml(&srcattr.r#type.xml_str()),
                fix(&srcattr.value)
            ));
            self.w("/>\n");
        }
    }

    /// `write_media_list`: a region covering the whole image is not written.
    fn write_media_list(&mut self, list: &[MediaRef], indent: usize) {
        let sp = "  ".repeat(indent);
        for photo in list {
            self.w(&format!(
                "{sp}<objref hlink=\"_{}\"",
                photo.r#ref.as_deref().unwrap_or("")
            ));
            if photo.private {
                self.w(" priv=\"1\"");
            }
            let rect = photo.rect.filter(|r| {
                !(r.iter().all(|c| *c == 0)
                    || (r[0] == 0 && r[1] == 0 && r[2] == 100 && r[3] == 100))
            });
            if photo.attribute_list.is_empty()
                && photo.note_list.is_empty()
                && photo.citation_list.is_empty()
                && rect.is_none()
            {
                self.w("/>\n");
            } else {
                self.w(">\n");
                if let Some([x1, y1, x2, y2]) = rect {
                    self.w(&format!(" {sp}<region corner1_x=\"{x1}\" corner1_y=\"{y1}\" corner2_x=\"{x2}\" corner2_y=\"{y2}\"/>\n"));
                }
                self.write_attribute_list(&photo.attribute_list, indent + 1);
                self.write_citation_refs(&photo.citation_list, indent + 1);
                self.write_note_list(&photo.note_list, indent + 1);
                self.w(&format!("{sp}</objref>\n"));
            }
        }
    }

    /// `write_reporef_list`.
    fn write_reporef_list(&mut self, rrlist: &[RepoRef], index: usize) {
        for reporef in rrlist {
            let Some(r) = reporef.r#ref.as_deref().filter(|r| !r.is_empty()) else {
                continue;
            };
            let priv_text = if reporef.private { " priv=\"1\"" } else { "" };
            let callno_text = if reporef.call_number.is_empty() {
                String::new()
            } else {
                format!(" callno=\"{}\"", escxml(&reporef.call_number))
            };
            let mtype = reporef.media_type.xml_str();
            let type_text = if mtype.is_empty() {
                String::new()
            } else {
                format!(" medium=\"{}\"", escxml(&mtype))
            };
            let extra = format!("{priv_text}{callno_text}{type_text}");
            if reporef.note_list.is_empty() {
                self.write_ref("reporef", r, index, true, &extra);
            } else {
                self.write_ref("reporef", r, index, false, &extra);
                self.write_note_list(&reporef.note_list, index + 1);
                self.w(&format!("{}</reporef>\n", "  ".repeat(index)));
            }
        }
    }

    /// `write_url_list`.
    fn write_url_list(&mut self, list: &[Url], index: usize) {
        let sp = "  ".repeat(index);
        for url in list {
            let url_type = url.r#type.xml_str();
            let type_text = if url_type.is_empty() {
                String::new()
            } else {
                format!(" type=\"{}\"", escxml(&url_type))
            };
            let desc_text = if url.desc.is_empty() {
                String::new()
            } else {
                format!(" description=\"{}\"", fix(&url.desc))
            };
            let path_text = format!("  href=\"{}\"", fix(&url.path));
            self.w(&format!(
                "{sp}<url{}{path_text}{type_text}{desc_text}/>\n",
                conf_priv(url.private)
            ));
        }
    }

    /// `write_place_obj`: its URLs are always indented by 1.
    fn write_place_obj(&mut self, place: &Place, index: usize) {
        self.write_primary_tag(
            "placeobj",
            place.handle.as_deref(),
            place.change,
            place.saga_id.as_deref(),
            place.private,
            index,
            false,
        );
        let ptype = fix(&place.place_type.xml_str());
        self.w(&format!(" type=\"{ptype}\""));
        self.w(">\n");
        let title = fix(&place.title);
        let code = fix(&place.code);
        self.write_line_nofix("ptitle", &title, index + 1);
        self.write_line_nofix("code", &code, index + 1);
        self.dump_place_name(&place.name, index + 1);
        for pname in &place.alt_names {
            self.dump_place_name(pname, index + 1);
        }
        let longitude = fix(&place.long);
        let lat = fix(&place.lat);
        if !longitude.is_empty() || !lat.is_empty() {
            self.w(&format!(
                "{}<coord long=\"{longitude}\" lat=\"{lat}\"/>\n",
                "  ".repeat(index + 1)
            ));
        }
        for placeref in &place.placeref_list {
            self.dump_place_ref(placeref, index + 1);
        }
        for loc in &place.alt_loc {
            self.dump_location(loc);
        }
        self.write_media_list(&place.media_list, index + 1);
        self.write_url_list(&place.urls, 1);
        self.write_note_list(&place.note_list, index + 1);
        self.write_citation_refs(&place.citation_list, index + 1);
        self.write_tag_refs(&place.tag_list, index + 1);
        self.w(&format!("{}</placeobj>\n", "  ".repeat(index)));
    }

    /// `write_object`.
    fn write_object(&mut self, obj: &Media, index: usize) {
        self.write_primary_tag(
            "object",
            obj.handle.as_deref(),
            obj.change,
            obj.saga_id.as_deref(),
            obj.private,
            index,
            true,
        );
        let desc_text = if obj.desc.is_empty() {
            String::new()
        } else {
            format!(" description=\"{}\"", fix(&obj.desc))
        };
        let checksum_text = if obj.checksum.is_empty() {
            String::new()
        } else {
            format!(" checksum=\"{}\"", obj.checksum)
        };
        // Gramps writes `/` on Windows too, so that another system finds the files of a package.
        let mut path = saga_model::path::from_system(&obj.path);
        if self.strip_photos == 1 {
            path = saga_model::path::basename(&path).to_owned();
        } else if self.strip_photos == 2 && saga_db::file::isabs(&path) {
            path = saga_model::path::splitdrive(&path)
                .1
                .get(1..)
                .unwrap_or_default()
                .to_owned();
        }
        self.w(&format!(
            "{}<file src=\"{}\" mime=\"{}\"{checksum_text}{desc_text}/>\n",
            "  ".repeat(index + 1),
            fix(&path),
            fix(&obj.mime)
        ));
        self.write_attribute_list(&obj.attribute_list, 3);
        self.write_note_list(&obj.note_list, index + 1);
        if !obj.date.is_empty() {
            self.write_date(&obj.date, index + 1);
        }
        self.write_citation_refs(&obj.citation_list, index + 1);
        self.write_tag_refs(&obj.tag_list, index + 1);
        self.w(&format!("{}</object>\n", "  ".repeat(index)));
    }
}

/// `XmlWriter`: the writer of the export plugin, with the Gramps version in the header.
pub struct XmlWriter<'a>(pub GrampsXmlWriter<'a>);

impl<'a> XmlWriter<'a> {
    /// `XmlWriter(dbase, user, strip_photos, compress)`.
    pub fn new(db: &'a dyn ReadDb, strip_photos: i32, compress: bool) -> Self {
        Self(GrampsXmlWriter::new(db, strip_photos, compress, VERSION))
    }

    /// `write`.
    pub fn write(&mut self, filename: &str) -> Result<(), ExportError> {
        self.0.write(filename)
    }
}

/// [`export_data`], reporting progress to `user`.
pub fn export_data_with_user(
    database: &dyn ReadDb,
    filename: &str,
    compress: bool,
    user: &mut dyn User,
) -> Result<(), ExportError> {
    if std::path::Path::new(filename).is_file() {
        let _ = std::fs::copy(filename, format!("{filename}.bak"));
    }
    let mut writer = XmlWriter::new(database, 0, compress);
    writer.0.set_user(Box::new(user));
    writer.write(filename)
}

/// `export_data`: back up an existing file to `FILENAME.bak`, then write the database to it, compressed or not.
pub fn export_data(
    database: &dyn ReadDb,
    filename: &str,
    compress: bool,
) -> Result<(), ExportError> {
    if std::path::Path::new(filename).is_file() {
        let _ = std::fs::copy(filename, format!("{filename}.bak"));
    }
    XmlWriter::new(database, 0, compress).write(filename)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_dates() {
        let dmy = |day, month, year| Dmy {
            day,
            month,
            year,
            slash: false,
        };
        assert_eq!(get_iso_date(dmy(0, 0, 0)), "");
        assert_eq!(get_iso_date(dmy(3, 0, 0)), "????-??-03");
        assert_eq!(get_iso_date(dmy(3, 0, 1900)), "1900-??-03");
        assert_eq!(get_iso_date(dmy(0, 5, 0)), "????-05");
        assert_eq!(get_iso_date(dmy(1, 2, 33)), "0033-02-01");
        assert_eq!(get_iso_date(dmy(0, 0, -5)), "-005");
    }

    #[test]
    fn fix_strips_and_escapes() {
        assert_eq!(
            fix("  a & <b> \"c\"\u{1}\t"),
            "a &amp; &lt;b&gt; &quot;c&quot;"
        );
        assert_eq!(escxml("'"), "'");
    }
}
