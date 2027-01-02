//! What Saga writes in a GEDCOM file beyond Gramps (`GedcomOptions::complete`): each thing where the standard, 5.5.1, has a place for it, and the rest in words of its own, which start with "_" as the standard allows. Saga reads them back (`libgedcom/own.rs`); another program ignores them. The specification is `docs/specs/exporter.md`.
//!
//! - `_ATTR value`, with `TYPE`, `NOTE`, `SOUR`, `_PRIV`: an attribute of what the line is under; `_LINK Y` when it is that of the link to the event, not of the event, or under a citation, when it says something of it for this event only ("Not the record").
//! - `_FACT Y`, first under `EVEN` or `OCCU`: this event is an attribute.
//! - `_NOTE @N1@`, `_SOUR @S1@`: a note and a citation where the standard has none.
//! - `_TYPE`: the type of a note, of a text or of a web link; `_REL`, that of a union; `_TITL`, the description of an address; `_DATE`, the date of a name or an image; `_CROP left top right bottom`, a frame on an image, in percent; `_STATUS`, that of an LDS ordinance; `_MEDI`, a medium that is not one of the standard.
//! - `_NONE Y`: the line before is there for the standard only, which wants one: the type of an event of which nothing is known, the name of an owner without a name.
//!
//! The types are in English, as in `.gramps`, to be read in every language.

use super::*;
use saga_calc::records::is_record_mark;
use saga_model::attrtype::AttributeType;
use saga_model::childref::ChildRef;
use saga_model::familyreltype::FamilyRelType;
use saga_model::srcattribute::SrcAttribute;
use saga_model::srcmediatype::SourceMediaType;
use saga_model::url::Url;

/// The page of a citation, which the standard cuts at 248 characters, those written twice counted so.
pub(super) fn page(page: &str) -> String {
    let mut length = 0;
    page.chars()
        .take_while(|c| {
            length += if *c == '@' { 2 } else { 1 };
            length <= 248
        })
        .collect()
}

/// The format of an image, which the standard requires: that of its file, or for the image of a site, whose address often ends with something else, what Saga knows of it.
pub(super) fn form(media: &Media) -> String {
    let extension = splitext(&media.path).1;
    let extension = extension.trim_start_matches('.');
    let is_known = crate::mimetypes::types_map(&format!(".{}", extension.to_lowercase())).is_some();
    let is_web = media.path.contains("://");
    if !extension.is_empty() && (is_known || !is_web) {
        return extension.to_owned();
    }
    match media.mime.split_once('/') {
        Some((_, "jpeg")) => "jpg".to_owned(),
        Some((_, kind)) if !kind.is_empty() => kind.to_owned(),
        _ => "unknown".to_owned(),
    }
}

/// The word of the standard for an attribute of an event, and how many of them an event may have.
fn event_word(attr: &Attribute) -> Option<(&'static str, usize)> {
    let kind = &attr.r#type;
    if kind.value() == AttributeType::CAUSE {
        return Some(("CAUS", 1));
    }
    if kind.value() == AttributeType::AGENCY {
        return Some(("AGNC", 1));
    }
    let words = [
        ("Phone", "PHON"),
        ("FAX", "FAX"),
        ("EMAIL", "EMAIL"),
        ("WWW", "WWW"),
    ];
    let word = words.iter().find(|(name, _)| kind.eq_str(&tr(name)));
    word.map(|(_, word)| (*word, 3))
}

/// The notes of these types are texts of the source: a transcription is one.
fn is_source_text(note: &Note) -> bool {
    [NoteType::SOURCE_TEXT, NoteType::TRANSCRIPT].contains(&note.r#type.value())
}

impl GedcomWriter<'_> {
    /// The notes, where the standard has no place for them.
    fn own_notes(&mut self, level: usize, notes: &[String]) {
        for handle in notes {
            if let Some(gid) = self.gid::<Note>(handle) {
                self.link(level, "_NOTE", &gid);
                self.notes_linked.insert(handle.clone());
            }
        }
    }

    /// The citations, where the standard has no place for them.
    fn own_sources(&mut self, level: usize, citations: &[String]) {
        for handle in citations {
            self.cited(level, "_SOUR", handle);
        }
    }

    /// What is known of an attribute that the standard gives a line, but without a place for the rest.
    fn details(&mut self, level: usize, attr: &Attribute) {
        self.private(level, attr.private);
        self.own_notes(level, &attr.note_list);
        self.own_sources(level, &attr.citation_list);
    }

    /// An attribute that the standard has no line for.
    fn own_attribute(&mut self, level: usize, attr: &Attribute, of_link: bool) {
        self.w(level, "_ATTR", &attr.value);
        self.kind(level + 1, &attr.r#type);
        if of_link {
            self.w(level + 1, "_LINK", "Y");
        }
        self.private(level + 1, attr.private);
        self.note_references(&attr.note_list, level + 1);
        self.source_references(&attr.citation_list, level + 1);
    }

    fn kind(&mut self, level: usize, kind: &impl SagaType) {
        let kind = kind.xml_str();
        if !kind.is_empty() {
            self.w(level, "TYPE", &kind);
        }
    }

    /// An attribute of a source or a citation that the standard has no line for.
    fn own_source_attribute(&mut self, level: usize, attr: &SrcAttribute) {
        self.w(level, "_ATTR", &attr.value);
        self.kind(level + 1, &attr.r#type);
        self.private(level + 1, attr.private);
    }

    pub(super) fn note_type(&mut self, level: usize, note: &Note) {
        let kind = note.r#type.xml_str();
        if !kind.is_empty() {
            self.w(level, "_TYPE", &kind);
        }
    }

    pub(super) fn own_title(&mut self, level: usize, title: &str) {
        if !title.is_empty() {
            self.w(level, "_TITL", title);
        }
    }

    /// A `DATE` line: a date as it is, or a text, which the standard wants in parentheses.
    pub(super) fn dated(&mut self, level: usize, token: &str, date: &Date, text: &str) {
        if !self.complete {
            self.w(level, token, text);
        } else if date.get_start_date() != Date::EMPTY || to_phrase(date).is_some() {
            self.write_lines(level, token, text, 72, false);
        } else {
            let text = text.replace(['\r', '\n'], " ");
            if phrase(&text).is_some() {
                self.w(level, token, &text);
            } else {
                self.w(level, token, &format!("({text})"));
            }
        }
    }

    pub(super) fn own_date(&mut self, level: usize, date: &Date) {
        if let Some(text) = gedcom_date(date) {
            self.dated(level, "_DATE", date, &text);
        }
    }

    /// The attributes of a person, but the nickname that is in the name.
    pub(super) fn person_attributes(&mut self, person: &Person) {
        let in_name = self
            .nickname_of_name(person)
            .filter(|_| py_strip(&person.primary_name.nick).is_empty());
        let mut once: Vec<String> = Vec::new();
        for (at, attr) in person.attribute_list.iter().enumerate() {
            // `NICK` has no place for what the attribute cites.
            let is_bare = attr.note_list.is_empty() && attr.citation_list.is_empty();
            if in_name == Some(at) && is_bare {
                continue;
            }
            let key = attr.r#type.xml_str();
            let value = py_strip(&attr.value).replace('\r', " ");
            if key == "RESN" && value.is_empty() {
                // What an import keeps of `RESN locked`: what is confidential is private.
                if !person.private && !once.contains(&key) {
                    self.w(1, "RESN", "locked");
                    once.push(key);
                }
                continue;
            }
            let is_second = once.contains(&key);
            match key.as_str() {
                _ if value.is_empty() => self.own_attribute(1, attr, false),
                "REFN" | "_UID" | "_FSFTID" => {
                    self.w(1, &key, &value);
                    self.details(2, attr);
                }
                "AFN" | "RFN" if !is_second => {
                    self.w(1, &key, &value);
                    self.details(2, attr);
                    once.push(key);
                }
                _ => {
                    let word = lookup(PERSONALCONSTANTATTRIBUTES, attr.r#type.value());
                    if attr.r#type.value() == AttributeType::OCCUPATION {
                        self.w(1, "OCCU", &value);
                        self.w(2, "_FACT", "Y");
                    } else if let Some(word) = word {
                        self.w(1, word, &value);
                    } else {
                        self.w(1, "FACT", &value);
                        self.kind(2, &attr.r#type);
                    }
                    self.private(2, attr.private);
                    self.note_references(&attr.note_list, 2);
                    self.source_references(&attr.citation_list, 2);
                }
            }
        }
    }

    /// The attributes of a family: the standard has only the number of children, and the events.
    pub(super) fn family_facts(&mut self, attributes: &[Attribute]) {
        let mut has_children = false;
        for attr in attributes {
            let key = attr.r#type.xml_str();
            let value = py_strip(&attr.value).replace('\r', " ");
            let is_children = attr.r#type.value() == AttributeType::NUM_CHILD;
            if is_children && !has_children && !value.is_empty() {
                has_children = true;
                self.w(1, "NCHI", &value);
                self.details(2, attr);
            } else if ["REFN", "_UID"].contains(&key.as_str()) && !value.is_empty() {
                self.w(1, &key, &value);
                self.details(2, attr);
            } else {
                self.w(1, "EVEN", &value);
                self.w(2, "_FACT", "Y");
                self.kind(2, &attr.r#type);
                self.confidential(2, attr.private);
                self.note_references(&attr.note_list, 2);
                self.source_references(&attr.citation_list, 2);
            }
        }
    }

    /// The type of a union, unless the import guesses it from the wedding.
    pub(super) fn union_type(&mut self, family: &Family) {
        let events = family.event_ref_list.iter().filter_map(|r| r.r#ref.clone());
        let events: Vec<Event> = events.filter_map(|h| self.get::<Event>(&h)).collect();
        let is_married = events
            .iter()
            .any(|event| event.r#type.value() == EventType::MARRIAGE);
        let guessed = if is_married {
            FamilyRelType::MARRIED
        } else {
            FamilyRelType::UNKNOWN
        };
        let kind = family.r#type.xml_str();
        if family.r#type.value() != guessed && !kind.is_empty() {
            self.w(1, "_REL", &kind);
        }
    }

    /// The first line of an event of a person, whose word is empty for an event that the standard does not name.
    pub(super) fn person_event_line(&mut self, word: &str, event: &Event, event_ref: &EventRef) {
        let has_description = !py_strip(&event.description).is_empty();
        let needs_value = NEEDS_PARAMETER.contains(&word);
        // The standard has this one for families only.
        if word.is_empty() || word == "DIVF" || (needs_value && !has_description) {
            self.w(1, "EVEN", &event.description);
            self.kind(2, &event.r#type);
        } else if needs_value {
            self.w(1, word, &event.description);
        } else {
            self.event_line(word, event, event_ref);
        }
    }

    /// The first line of an event that the standard names. An event of which nothing is known says "Y", where the standard allows it, else its type, for a line alone would say nothing.
    pub(super) fn event_line(&mut self, word: &str, event: &Event, event_ref: &EventRef) {
        let has_description = !py_strip(&event.description).is_empty();
        let is_known = event_has_subordinate_data(Some(event), event_ref);
        let may_say_yes = ["CHR", "MARR"].contains(&word) || word.starts_with('_');
        self.w(1, word, if is_known || !may_say_yes { "" } else { "Y" });
        if has_description {
            self.w(2, "TYPE", &event.description);
        } else if !is_known && !may_say_yes {
            self.kind(2, &event.r#type);
            self.w(2, "_NONE", "Y");
        }
    }

    /// The attributes of an event and those of the link to it: an age belongs to the link.
    pub(super) fn event_attributes(
        &mut self,
        event: &Event,
        event_ref: &EventRef,
        of_family: bool,
    ) {
        let mut written: Vec<&str> = Vec::new();
        let count = |written: &[&str], word: &str| written.iter().filter(|w| **w == word).count();
        for (attributes, of_link) in [
            (&event_ref.attribute_list, true),
            (&event.attribute_list, false),
        ] {
            for attr in attributes {
                // Written with the citation it is about.
                if !of_link && is_record_mark(attr) && !attr.citation_list.is_empty() {
                    continue;
                }
                let age = match attr.r#type.value() {
                    AttributeType::AGE if of_link && !of_family => Some("AGE"),
                    AttributeType::FATHER_AGE if of_family => Some("HUSB"),
                    AttributeType::MOTHER_AGE if of_family => Some("WIFE"),
                    _ => None,
                };
                let word = match age {
                    Some(word) => Some((word, 1)),
                    None if of_link => None,
                    None => event_word(attr),
                };
                let word = word
                    .filter(|(word, most)| !attr.value.is_empty() && count(&written, word) < *most);
                match word {
                    Some((word @ ("HUSB" | "WIFE"), _)) => {
                        self.w(2, word, "");
                        self.w(3, "AGE", &attr.value);
                        self.details(4, attr);
                        written.push(word);
                    }
                    Some((word, _)) => {
                        self.w(2, word, &attr.value);
                        self.details(3, attr);
                        written.push(word);
                    }
                    None => self.own_attribute(2, attr, of_link),
                }
            }
        }
    }

    /// Under a citation of an event, whether it is the record of this event: the mark points to the citation, which has no number in the file.
    pub(super) fn record_marks(&mut self, event: &Event, citation: &str) {
        for mark in event.attribute_list.iter().filter(|a| is_record_mark(a)) {
            if mark.citation_list.iter().any(|handle| handle == citation) {
                self.w(3, "_ATTR", &mark.value);
                self.kind(4, &mark.r#type);
                self.w(4, "_LINK", "Y");
                self.private(4, mark.private);
            }
        }
    }

    /// What is known of the link between a witness and the event.
    pub(super) fn witness_details(&mut self, event_ref: &EventRef) {
        self.note_references(&event_ref.note_list, 3);
        self.source_references(&event_ref.citation_list, 3);
        for attr in &event_ref.attribute_list {
            self.own_attribute(3, attr, false);
        }
    }

    /// The link between a child and a family: the standard has one word for both parents, and three links.
    pub(super) fn child_link(&mut self, child: &ChildRef) {
        let word = match child.frel.value() {
            _ if !same_type(&child.frel, &child.mrel) => None,
            ChildRefType::ADOPTED => Some("adopted"),
            ChildRefType::BIRTH => Some("birth"),
            ChildRefType::FOSTER => Some("foster"),
            _ => None,
        };
        if let Some(word) = word {
            self.w(2, "PEDI", word);
        } else {
            self.w(2, "_FREL", &pedigree_type(&child.frel));
            self.w(2, "_MREL", &pedigree_type(&child.mrel));
        }
        self.private(2, child.private);
        self.note_references(&child.note_list, 2);
        self.own_sources(2, &child.citation_list);
    }

    /// How to reach a person, which the standard has only under an event, and the web links.
    pub(super) fn person_urls(&mut self, urls: &[Url]) {
        for url in urls.iter().filter(|url| !url.path.is_empty()) {
            let word = match url.r#type.value() {
                UrlType::EMAIL => Some("EMAIL"),
                UrlType::WEB_HOME => Some("WWW"),
                _ if url.r#type.eq_str(&tr("Phone")) => Some("PHON"),
                _ if url.r#type.eq_str(&tr("FAX")) => Some("FAX"),
                _ => None,
            };
            if let Some(word) = word {
                self.w(1, word, &url.path);
                self.own_title(2, &url.desc);
            } else {
                self.w(1, "OBJE", "");
                self.writeln(2, "FILE", &url.path, 255);
                self.w(3, "FORM", "url");
                if !url.desc.is_empty() {
                    self.w(3, "TITL", &url.desc);
                }
                self.w(2, "_TYPE", &url.r#type.xml_str());
            }
            self.private(2, url.private);
        }
    }

    /// The attributes of a source.
    pub(super) fn source_attributes(&mut self, source: &Source) {
        let mut has_apid = false;
        for attr in &source.attribute_list {
            let key = attr.r#type.xml_str();
            let is_apid = key == "_APID" && !has_apid;
            has_apid |= is_apid;
            if (is_apid || key == "REFN") && !attr.private && !attr.value.is_empty() {
                self.w(1, &key, &attr.value);
            } else {
                self.own_source_attribute(1, attr);
            }
        }
    }

    /// The medium of a source in a repository: one of the words of the standard, after the number it is kept under, or its own.
    pub(super) fn medium(&mut self, level: usize, reporef: &RepoRef) {
        let medium = &reporef.media_type;
        let is_standard = !medium.is_custom() && medium.value() != SourceMediaType::UNKNOWN;
        if reporef.call_number.is_empty() || !is_standard {
            self.w(level + 1, "_MEDI", &medium.xml_str());
        } else {
            self.w(level + 2, "MEDI", &medium.xml_str().to_lowercase());
        }
    }

    /// What a citation says after its page and how sure it is: its date, its texts with the transcription, its notes, its images and its attributes.
    pub(super) fn citation_details(&mut self, level: usize, citation: &Citation) {
        self.citing += 1;
        let notes = citation.note_list.iter();
        let notes: Vec<Note> = notes.filter_map(|h| self.get::<Note>(h)).collect();
        let (texts, others): (Vec<&Note>, Vec<&Note>) =
            notes.iter().partition(|note| is_source_text(note));
        // An empty text has no line, and no record either.
        self.texts_written
            .extend(texts.iter().filter_map(|note| note.handle.clone()));
        let texts: Vec<&&Note> = texts.iter().filter(|n| !n.get().is_empty()).collect();
        if !citation.date.is_empty() || !texts.is_empty() {
            self.w(level, "DATA", "");
            self.date(level + 1, &citation.date);
            for note in texts {
                self.w(level + 1, "TEXT", &note.get());
                self.note_type(level + 2, note);
                self.private(level + 2, note.private);
            }
        }
        let others: Vec<String> = others.iter().filter_map(|n| n.handle.clone()).collect();
        self.note_references(&others, level);
        self.photos(&citation.media_list, level);
        self.citation_attributes(level, &citation.attribute_list);
        self.citing -= 1;
    }

    /// The attributes of a citation: the event that the record is about, a number of Ancestry, and the others.
    fn citation_attributes(&mut self, level: usize, attributes: &[SrcAttribute]) {
        let find = |key: &str| {
            let is = |a: &SrcAttribute| a.r#type.xml_str() == key;
            let good = |a: &SrcAttribute| !a.private && !a.value.is_empty();
            attributes.iter().position(|a| is(a) && good(a))
        };
        let event = find("EVEN");
        let role = find("EVEN:ROLE").filter(|_| event.is_some());
        let apid = find("_APID");
        if let Some(event) = event {
            self.w(level, "EVEN", &attributes[event].value);
        }
        if let Some(role) = role {
            self.w(level + 1, "ROLE", &attributes[role].value);
        }
        if let Some(apid) = apid {
            self.w(level, "_APID", &attributes[apid].value);
        }
        for (at, attr) in attributes.iter().enumerate() {
            if ![event, role, apid].contains(&Some(at)) {
                self.own_source_attribute(level, attr);
            }
        }
    }

    /// Whether the text of a note is already in the file, in the citations that have it, and nothing points to the note itself.
    pub(super) fn is_written_where_cited(&self, handle: &str) -> bool {
        self.texts_written.contains(handle) && !self.notes_linked.contains(handle)
    }

    /// What is known of an image after its title.
    pub(super) fn media_details(&mut self, media: &Media) {
        self.own_date(1, &media.date);
        let mut has_rin = false;
        for attr in &media.attribute_list {
            let key = attr.r#type.xml_str();
            let is_number = match key.as_str() {
                "REFN" => true,
                "RIN" => !std::mem::replace(&mut has_rin, true),
                _ => false,
            };
            if is_number && !attr.value.is_empty() {
                self.w(1, &key, &attr.value.replace('\r', " "));
                self.details(2, attr);
            } else {
                self.own_attribute(1, attr, false);
            }
        }
        self.note_references(&media.note_list, 1);
        self.source_references(&media.citation_list, 1);
        self.change(media.change, 1);
    }

    /// What is known of the link to an image, for which the standard has no place at all.
    pub(super) fn photo_details(&mut self, level: usize, photo: &MediaRef) {
        if let Some([left, top, right, bottom]) = photo.rect {
            self.w(level, "_CROP", &format!("{left} {top} {right} {bottom}"));
        }
        // The citations of the image of a citation have images too, and so on without end.
        if self.citing >= 2 {
            return;
        }
        for attr in &photo.attribute_list {
            self.own_attribute(level, attr, false);
        }
        self.own_notes(level, &photo.note_list);
        self.own_sources(level, &photo.citation_list);
    }
}
