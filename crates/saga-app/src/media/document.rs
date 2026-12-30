//! The full-screen document view of the D5 mockup, as data: a media object with its file, the sources and citations, the people who refer to it with their region, its transcription (the first note of type Transcript, else the first note) and what else uses it. `saga_usecases::media::save_region` saves a region.
//!
//! It shows what Gramps' media editor (gramps/gui/editors/editmedia.py) and media reference editor (gramps/gui/editors/editmediaref.py) show of a media object and its references. A region is drawn as in `EditMediaRef`'s selection widget and saved as Gramps saves it: the media reference of the person gets the rectangle (`MediaRef.set_rectangle`), and the person is committed in one transaction, "Edit Person (…)", as `EditPerson.save` does after the reference editor closes (`port/notes.md`, M7).
//!
//! The full path of a media file is `media_path_full` of gramps/gen/utils/file.py (`saga_db::file`), with the tree's media base path, the directory of the `.saga` file as the database directory (`db.get_save_path()`) and the environment of the process.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use saga_calc::recordnumber;
use saga_calc::tool::duplicaterecords::subjects;
use saga_calc::translation::is_translation;
use saga_db::file::UnknownVariable;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::get_date;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::{MediaRef, Rect};
use saga_model::notebase::NoteBase;
use saga_usecases::labels::record_title;
use saga_usecases::media::{MediaPaths, rest_of_record, valid_rectangle};
use saga_usecases::transcription::{
    Holder, Known, Text, known_of_citation, records_on, text, text_in,
};
use saga_usecases::union_record::spouse_on_record;

use crate::i18n::tr;
use crate::media::imageutil;
use crate::media::record_image::{image_name, images};
use crate::media::thumbnails::{SIZE_NORMAL, SIZE_SHEET, Thumbnails};
use crate::person::card::{PersonCard, card, card_of};
use crate::records::lines::{CitationLine, MediaLine, citations, is_image};
use crate::records::list::model::{DetailLine, RecordLink};
use crate::records::list::texts::object_line;
use crate::records::source_list::subject_card;

/// The cached thumbnail of a media line, without making it.
pub fn thumb(paths: &MediaPaths, thumbs: &Thumbnails, line: &MediaLine) -> Option<PathBuf> {
    thumb_of_size(paths, thumbs, line, SIZE_NORMAL)
}

/// The picture of a media line for the person sheet, larger ([`SIZE_SHEET`]); the normal thumbnail while it is being made.
pub fn sheet_thumb(paths: &MediaPaths, thumbs: &Thumbnails, line: &MediaLine) -> Option<PathBuf> {
    thumb_of_size(paths, thumbs, line, SIZE_SHEET).or_else(|| thumb(paths, thumbs, line))
}

/// The file of a media line on this computer: the copy downloaded, for an image of the web.
pub fn local_file(paths: &MediaPaths, thumbs: &Thumbnails, line: &MediaLine) -> Option<PathBuf> {
    if crate::media::remote_media::wants_image(&line.path, &line.mime) {
        crate::media::remote_media::cached(&thumbs.thumb_dir, &line.path)
    } else {
        paths.full_path(&line.path).ok().map(PathBuf::from)
    }
}

/// The cached thumbnail of a media line at a size of `crate::media::thumbnails`.
pub fn thumb_of_size(
    paths: &MediaPaths,
    thumbs: &Thumbnails,
    line: &MediaLine,
    size: i32,
) -> Option<PathBuf> {
    let full = local_file(paths, thumbs, line)?;
    thumbs.cached(&saga_model::path::text(&full), line.rect.as_ref(), size)
}

/// Make the missing thumbnails of the image media lines, and say how many there are; for a background thread.
pub fn make_thumbs(
    paths: &MediaPaths,
    thumbs: &Thumbnails,
    lines: &[MediaLine],
    size: i32,
) -> usize {
    let mut made = 0;
    for line in lines.iter().filter(|line| is_image(line)) {
        // A Saga addition: the image of a URL comes from its downloaded copy (`crate::media::remote_media`).
        let full = if crate::media::remote_media::wants_image(&line.path, &line.mime) {
            match crate::media::remote_media::fetch(&thumbs.thumb_dir, &line.path) {
                Ok(local) => saga_model::path::text(&local),
                Err(_) => continue,
            }
        } else {
            match paths.full_path(&line.path) {
                Ok(full) => full,
                Err(_) => continue,
            }
        };
        let thumb = thumbs.get_thumbnail_path(&full, Some("image/"), line.rect.as_ref(), size);
        if thumb.file().is_some() {
            made += 1;
        }
    }
    made
}

/// The thumbnails of images, made when they are missing, by media object; for a background thread.
pub fn made_thumbs(
    paths: &MediaPaths,
    thumbs: &Thumbnails,
    lines: &[MediaLine],
) -> HashMap<Handle, PathBuf> {
    make_thumbs(paths, thumbs, lines, SIZE_NORMAL);
    let made = lines.iter();
    made.filter_map(|line| Some((line.handle.clone(), thumb(paths, thumbs, line)?)))
        .collect()
}

/// A person who refers to the document: one per media reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocPerson {
    pub person: PersonCard,
    /// The index of the reference in the person's media list.
    pub ref_index: usize,
    pub rect: Option<Rect>,
    /// On the record of their union, the spouse the region stands for too (`share_frames`).
    pub spouse: Option<PersonCard>,
}

impl DocPerson {
    /// The people the region is about: the person, then the spouse who shares it.
    pub fn cards(&self) -> impl Iterator<Item = &PersonCard> {
        std::iter::once(&self.person).chain(&self.spouse)
    }

    /// Who the region is about: "Louis LE GOFF and Marie LE BRIS".
    pub fn label(&self) -> String {
        match &self.spouse {
            Some(spouse) => tr("%s and %s")
                .replacen("%s", &self.person.name, 1)
                .replacen("%s", &spouse.name, 1),
            None => self.person.name.clone(),
        }
    }
}

/// The frame drawn for one spouse on the record of their union stands for the other too, unless they have their own (`saga_usecases::union_record`): one line for both. Nothing is written in the tree.
fn share_frames(db: &DbGeneric, media: &str, people: &mut Vec<DocPerson>) {
    let mut shared: Vec<Handle> = Vec::new();
    for i in 0..people.len() {
        if people[i].rect.is_none() {
            continue;
        }
        let spouse = spouse_on_record(db, media, &people[i].person.handle).filter(|spouse| {
            !people
                .iter()
                .any(|p| p.rect.is_some() && p.person.handle == *spouse)
        });
        people[i].spouse = card_of(db, spouse.as_ref());
        shared.extend(spouse);
    }
    people.retain(|p| !shared.contains(&p.person.handle));
}

/// A citation of the document: its line, and what it proves, the events, people and families that use it.
#[derive(Debug, Clone, PartialEq)]
pub struct DocCitation {
    pub handle: Handle,
    pub saga_id: String,
    pub line: CitationLine,
    pub subjects: Vec<RecordLink>,
    /// The record it is, when the media is one of its images.
    pub record: Option<DocRecord>,
    /// Whether the media is among its images: it can be taken off.
    pub has_image: bool,
}

/// A record on the image: a card of the panel (a Saga addition: Gramps shows the citation and its media apart).
#[derive(Debug, Clone, PartialEq)]
pub struct DocRecord {
    /// "Birth of Jean Martin".
    pub title: String,
    /// The page as the citation has it, and what it says: the place and the number of the record.
    pub written: String,
    pub page: recordnumber::Page,
    /// The people it names.
    pub people: Vec<Handle>,
    /// Their names, in the same order.
    pub names: Vec<String>,
    /// The events it proves: "Birth · 1871".
    pub events: Vec<(Handle, String)>,
    /// Its frame, on the reference of its citation to the image.
    pub frame: Option<Rect>,
    /// The frames of the rest of it on the image, when it goes on over the page (`saga_usecases::media::frame_rest`).
    pub rest: Vec<Rect>,
    /// Its images, this one among them.
    pub pages: Vec<RecordPage>,
    /// Its transcription, with its translation.
    pub transcription: Option<Text>,
    /// What the tree knows of it, for the reading of the handwriting.
    pub known: Known,
}

/// An image of a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordPage {
    pub media: Handle,
    /// "view 13", else "Image 2".
    pub name: String,
    pub file: PathBuf,
    /// The frames of the record on it, in the order they are read; none when it is not framed.
    pub frames: Vec<Rect>,
}

/// A part of a record to read: a frame of one of its images, or a whole one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordPart {
    pub media: Handle,
    pub file: PathBuf,
    /// "view 13", with its place when the image has several: "view 13 · 2/2".
    pub name: String,
    pub area: Option<Rect>,
}

/// A frame drawn on the image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocFrame {
    pub rect: Rect,
    /// Whose it is, with its place when the record has several: "Jean Martin · 1/2".
    pub label: String,
    /// The place in [`Document::people`], for the frame of a person's reference.
    pub person: Option<usize>,
    /// The record: its place in [`Document::citations`], and that of the frame among its own on this image.
    pub record: Option<(usize, usize)>,
}

/// The images of a record with their frames. Trees of before have the frame on the reference of the person only: it is taken where the image has no other record.
fn pages(db: &DbGeneric, citation: &Citation, people: &[Handle]) -> Vec<RecordPage> {
    let images = images(db, citation).into_iter().enumerate();
    images
        .map(|(i, (file, media))| {
            let mut frames: Vec<Rect> =
                frame_on(&citation.media_list, &media).into_iter().collect();
            if frames.is_empty() && records_on(db, &media).len() == 1 {
                let mut people = people.iter();
                frames.extend(people.find_map(|person| {
                    let person = db.get_person_from_handle(person).ok()?;
                    frame_on(&person.media_list, &media)
                }));
            }
            frames.extend(rest_of_record(citation, &media));
            let title = db.get_media_from_handle(&media).map(|m| m.desc);
            RecordPage {
                name: image_name(&title.unwrap_or_default(), i),
                media,
                file,
                frames,
            }
        })
        .collect()
}

/// The frame of the first reference to a media.
fn frame_on(references: &[MediaRef], media: &str) -> Option<Rect> {
    let mut references = references.iter();
    let first = references.find(|r| r.r#ref.as_deref() == Some(media))?;
    valid_rectangle(first.get_rectangle())
}

fn record(db: &DbGeneric, handle: &str, media: &str) -> Option<DocRecord> {
    let citation = db.get_citation_from_handle(handle).ok()?;
    let subjects = subjects(db, handle);
    let mut people: Vec<Handle> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for (person, name) in subjects.iter().flat_map(|s| &s.people) {
        if !people.contains(person) {
            people.push(person.clone());
            names.push(name.clone());
        }
    }
    let events = subjects.iter().filter_map(|subject| {
        let (_, event, year) = subject.event.as_ref()?;
        let text = match year {
            0 => event.clone(),
            year => format!("{event} · {year}"),
        };
        Some((subject.handle.clone(), text))
    });
    Some(DocRecord {
        title: record_title(&subjects).unwrap_or_else(|| tr("Record")),
        events: events.collect(),
        page: recordnumber::split(&citation.page),
        frame: frame_on(&citation.media_list, media),
        rest: rest_of_record(&citation, media),
        pages: pages(db, &citation, &people),
        names,
        written: citation.page,
        people,
        transcription: text(db, &Holder::Citation(handle.to_owned())),
        known: known_of_citation(db, handle),
    })
}

/// Where the file of a document is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileState {
    /// The file is there; its size in pixels, (0, 0) when it is not an image that can be read.
    Found { full_path: String, size: (u32, u32) },
    /// The tree is on another computer, and the file has not been copied yet.
    Coming,
    /// The other computer does not have it.
    Absent,
    /// The file is not at its full path.
    Missing { full_path: String },
    /// The media base path names a variable that is not set.
    Unresolved { variable: String },
}

/// The document view's data.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub handle: Handle,
    pub saga_id: String,
    pub title: String,
    pub path: String,
    pub mime: String,
    pub date: String,
    pub file: FileState,
    /// The media's citations, those of the references, then those the media is the image of (a Saga addition: Gramps' editor lists the last ones among the references only).
    pub citations: Vec<DocCitation>,
    pub people: Vec<DocPerson>,
    /// The transcription: the media's first note of type Transcript, else its first note.
    pub transcription: Option<Text>,
    /// The other objects that refer to it, but for the people and citations above.
    pub used_by: Vec<DetailLine>,
}

impl Document {
    /// The records on the image, with their place among the citations.
    pub fn records(&self) -> impl Iterator<Item = (usize, &DocCitation, &DocRecord)> {
        let citations = self.citations.iter().enumerate();
        citations.filter_map(|(i, c)| Some((i, c, c.record.as_ref()?)))
    }

    /// Whose frame is the one of the record at `citation`: the place in [`Document::people`]. The citation says it (`saga_usecases::media::save_region`); without that, it is one of the frames of its people that no record has, someone named by two such records having a frame for each, in the order of the records.
    pub fn frame_of(&self, citation: usize) -> Option<usize> {
        let record = self.citations.get(citation)?.record.as_ref()?;
        let of = |record: &DocRecord| {
            let frame = record.frame?;
            self.people.iter().position(|p| {
                p.rect == Some(frame) && p.cards().any(|c| record.people.contains(&c.handle))
            })
        };
        if let Some(own) = of(record) {
            return Some(own);
        }
        let taken: Vec<usize> = self.records().filter_map(|(_, _, r)| of(r)).collect();
        record.people.iter().find_map(|person| {
            let rank = self
                .records()
                .take_while(|(i, _, _)| *i < citation)
                .filter(|(_, _, r)| r.people.contains(person) && of(r).is_none())
                .count();
            let framed = self.people.iter().enumerate().filter(|(i, p)| {
                p.rect.is_some()
                    && !taken.contains(i)
                    && p.cards().any(|card| card.handle == *person)
            });
            framed.map(|(i, _)| i).nth(rank)
        })
    }

    /// The first frame of the record at `citation` on this image: that of its person, else that of the record itself.
    fn first_frame(&self, citation: usize) -> Option<Rect> {
        let own = self.frame_of(citation).and_then(|i| self.people[i].rect);
        own.or(self.citations.get(citation)?.record.as_ref()?.frame)
    }

    /// The frames of the record at `citation` on this image, in the order they are read.
    pub fn frames_of(&self, citation: usize) -> Vec<Rect> {
        let record = self.citations.get(citation).and_then(|c| c.record.as_ref());
        let rest = record.into_iter().flat_map(|r| r.rest.iter().copied());
        self.first_frame(citation).into_iter().chain(rest).collect()
    }

    /// The place among the frames of the rest of a record (`saga_usecases::media::frame_rest`) of its frame at `part` on this image; `None` for the first one, which its person has too.
    pub fn rest_place(&self, citation: usize, part: usize) -> Option<usize> {
        part.checked_sub(usize::from(self.first_frame(citation).is_some()))
    }

    /// The parts of the record at `citation` to read, over all its images, in their order.
    pub fn parts_of(&self, citation: usize) -> Vec<RecordPart> {
        let record = self.citations.get(citation).and_then(|c| c.record.as_ref());
        let pages = record.into_iter().flat_map(|r| &r.pages);
        pages
            .flat_map(|page| {
                let frames = if page.media == self.handle {
                    self.frames_of(citation)
                } else {
                    page.frames.clone()
                };
                let count = frames.len();
                let areas = if frames.is_empty() {
                    vec![None]
                } else {
                    frames.into_iter().map(Some).collect()
                };
                areas
                    .into_iter()
                    .enumerate()
                    .map(move |(i, area)| RecordPart {
                        media: page.media.clone(),
                        file: page.file.clone(),
                        name: if count > 1 {
                            format!("{} · {}/{count}", page.name, i + 1)
                        } else {
                            page.name.clone()
                        },
                        area,
                    })
            })
            .collect()
    }

    /// The frames to draw on the image: those of the people, then those only the records have. A record in several parts says which each one is.
    pub fn frames(&self) -> Vec<DocFrame> {
        let mut frames: Vec<DocFrame> = Vec::new();
        for (i, person) in self.people.iter().enumerate() {
            frames.extend(person.rect.map(|rect| DocFrame {
                rect,
                label: person.label(),
                person: Some(i),
                record: None,
            }));
        }
        for (at, _, record) in self.records() {
            let parts = self.parts_of(at);
            let before = parts.iter().take_while(|p| p.media != self.handle).count();
            let person = self.frame_of(at);
            let own = person.map(|i| self.people[i].label());
            let name = match record.names.as_slice() {
                [name] => name.clone(),
                names => own.unwrap_or_else(|| names.join(", ")),
            };
            for (n, rect) in self.frames_of(at).into_iter().enumerate() {
                let place = match parts.len() {
                    0 | 1 => String::new(),
                    all => format!(" · {}/{all}", before + n + 1),
                };
                let mut drawn = frames.iter_mut().filter(|f| n == 0 && f.person.is_some());
                match drawn.find(|f| f.person == person) {
                    // One frame for two citations is the first one's.
                    Some(frame) if frame.record.is_some() => {}
                    Some(frame) => {
                        frame.label = name.clone() + &place;
                        frame.record = Some((at, n));
                    }
                    None => frames.push(DocFrame {
                        rect,
                        label: name.clone() + &place,
                        person: None,
                        record: Some((at, n)),
                    }),
                }
            }
        }
        frames
    }

    /// Whether the card of a record says that the person at this place of [`Document::people`] is on the image.
    pub fn on_a_record(&self, person: usize) -> bool {
        let Some(on) = self.people.get(person) else {
            return false;
        };
        self.records().any(|(i, _, record)| {
            self.frame_of(i) == Some(person)
                || on.rect.is_none() && record.people.contains(&on.person.handle)
        })
    }

    /// Whom a new frame for the record at `citation` is for: a person of the record, on their reference to the image that has no frame, when there is one.
    pub fn frame_target(&self, citation: usize) -> Option<(Handle, Option<usize>)> {
        if let Some(i) = self.frame_of(citation) {
            let person = &self.people[i];
            return Some((person.person.handle.clone(), Some(person.ref_index)));
        }
        let record = self.citations.get(citation)?.record.as_ref()?;
        let free = self
            .people
            .iter()
            .find(|p| p.rect.is_none() && record.people.contains(&p.person.handle));
        match free {
            Some(p) => Some((p.person.handle.clone(), Some(p.ref_index))),
            None => Some((record.people.first()?.clone(), None)),
        }
    }

    /// The document of a media object, or `None` when the tree has no such media.
    pub fn build(db: &DbGeneric, paths: &MediaPaths, handle: &str) -> Option<Self> {
        let media = db.get_media_from_handle(handle).ok()?;
        let path = media.get_path().clone();
        let file = match paths.full_path(&path) {
            Err(UnknownVariable(variable)) => FileState::Unresolved { variable },
            Ok(full_path) if Path::new(&full_path).is_file() => FileState::Found {
                size: imageutil::image_size(Path::new(&full_path)),
                full_path,
            },
            Ok(_) if paths.coming(&path) => FileState::Coming,
            Ok(_) if paths.shared() => FileState::Absent,
            Ok(full_path) => FileState::Missing { full_path },
        };
        let mut people = Vec::new();
        let mut citation_handles: Vec<Handle> = media.get_citation_list().clone();
        let mut image_of: Vec<Handle> = Vec::new();
        let mut used_by = Vec::new();
        for (class, owner) in db.find_backlink_handles(handle, None) {
            if class == "Person" {
                let Ok(person) = db.get_person_from_handle(&owner) else {
                    continue;
                };
                let person_card = card(db, &person);
                for (ref_index, media_ref) in person.get_media_list().iter().enumerate() {
                    if media_ref.r#ref.as_deref() != Some(handle) {
                        continue;
                    }
                    for c in media_ref.get_citation_list() {
                        if !citation_handles.contains(c) {
                            citation_handles.push(c.clone());
                        }
                    }
                    people.push(DocPerson {
                        person: person_card.clone(),
                        ref_index,
                        rect: valid_rectangle(media_ref.get_rectangle()),
                        spouse: None,
                    });
                }
            } else if class == "Citation" {
                if !image_of.contains(&owner) {
                    image_of.push(owner);
                }
            } else {
                used_by.push(object_line(db, &class, &owner));
            }
        }
        share_frames(db, handle, &mut people);
        for handle in &image_of {
            if !citation_handles.contains(handle) {
                citation_handles.push(handle.clone());
            }
        }
        // The records in the order of their numbers, then the sources of the media itself.
        let records = records_on(db, handle);
        citation_handles.sort_by_key(|h| records.iter().position(|r| r == h).unwrap_or(usize::MAX));
        let citations = citation_handles
            .iter()
            .filter_map(|cited| {
                Some(DocCitation {
                    record: records
                        .contains(cited)
                        .then(|| record(db, cited, handle))
                        .flatten(),
                    has_image: image_of.contains(cited),
                    handle: cited.clone(),
                    saga_id: db
                        .get_citation_from_handle(cited)
                        .ok()?
                        .saga_id
                        .unwrap_or_default(),
                    line: citations(db, std::slice::from_ref(cited)).pop()?,
                    subjects: subjects(db, cited)
                        .iter()
                        .filter_map(subject_card)
                        .collect(),
                })
            })
            .collect();
        let transcription = saga_usecases::transcription::transcript(db, handle)
            .or_else(|| {
                let notes = media.get_note_list().iter();
                let mut notes = notes.filter_map(|note| db.get_note_from_handle(note).ok());
                notes.find(|note| !is_translation(note))
            })
            .and_then(|note| text_in(db, media.get_note_list(), &note));
        Some(Document {
            handle: handle.to_owned(),
            saga_id: media.saga_id.clone().unwrap_or_default(),
            title: media.get_description().clone(),
            path,
            mime: media.get_mime_type().clone(),
            date: get_date(&media),
            file,
            citations,
            people,
            transcription,
            used_by,
        })
    }

    /// The image file to show, when there is one.
    pub fn image_path(&self) -> Option<&str> {
        match &self.file {
            FileState::Found { full_path, .. } if self.mime.starts_with("image") => Some(full_path),
            _ => None,
        }
    }

    /// The image's size in pixels, (0, 0) when unknown.
    pub fn size(&self) -> (u32, u32) {
        match &self.file {
            FileState::Found { size, .. } => *size,
            _ => (0, 0),
        }
    }

    /// Why there is no picture: the file missing, its path unresolved, or a type that is not an image.
    pub fn no_image_reason(&self) -> Option<String> {
        match &self.file {
            FileState::Coming => Some(tr(
                "The image is on its way from the computer that shares the tree.",
            )),
            FileState::Absent => Some(tr(
                "The computer that shares the tree does not have this file.",
            )),
            FileState::Missing { full_path } => {
                Some(tr("The file is missing: %s").replace("%s", full_path))
            }
            FileState::Unresolved { variable } => {
                Some(tr("The media base path uses {%s}, which is not set.").replace("%s", variable))
            }
            FileState::Found { size, .. } if !self.mime.starts_with("image") || *size == (0, 0) => {
                Some(tr("No preview for this type of document."))
            }
            FileState::Found { .. } => None,
        }
    }

    /// The short description under the title: type, size in pixels, date, Gramps ID.
    pub fn details(&self) -> String {
        let mut parts = Vec::new();
        if !self.mime.is_empty() {
            parts.push(self.mime.clone());
        }
        let (w, h) = self.size();
        if w > 0 {
            parts.push(format!("{w} × {h}"));
        }
        if !self.date.is_empty() {
            parts.push(self.date.clone());
        }
        if !self.saga_id.is_empty() {
            parts.push(self.saga_id.clone());
        }
        parts.join(" · ")
    }
}
