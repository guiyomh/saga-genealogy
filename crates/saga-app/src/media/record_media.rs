//! The images of the records, among the media of the events of a person and of their citations: a Saga addition, without GPUI.

use saga_calc::ReadDb;
use saga_model::baseobj::Handle;
use saga_model::family::Family;
use saga_model::person::Person;

use crate::i18n::tr;
use crate::person::card::card_of;
use crate::records::lines::{EventLine, MediaLine};

/// A media object of the events shown, or of their citations: the image of a record, most often (a Saga addition).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordMedia {
    pub line: MediaLine,
    /// The events it is about, "Birth, 1855-06-21", in the order of the sheet.
    pub events: Vec<String>,
    /// Where it is in the source, "view 4, record no. 5": the page of its first citation; empty for a media of an event only.
    pub page: String,
    /// The next pages of the same record, each with its place in the source.
    pub more: Vec<(MediaLine, String)>,
    /// The handles of `events`, and the source of the first citation: what tells the pages of one record.
    pub about: (Vec<Handle>, Option<Handle>),
}

impl RecordMedia {
    /// The line under its image: its events, then the places of its pages in the source, each written once.
    pub fn note(&self) -> String {
        let pages = std::iter::once(&self.page).chain(self.more.iter().map(|(_, page)| page));
        let mut parts: Vec<&str> = Vec::new();
        for part in self.events.iter().chain(pages) {
            if !part.is_empty() && !parts.contains(&part.as_str()) {
                parts.push(part);
            }
        }
        parts.join(" · ")
    }
}

/// Join the pages of a record: the images that one source gives for the same events, in the order of their views. An image there twice, as two media objects of one file, is one page.
fn join_pages(records: Vec<RecordMedia>) -> Vec<RecordMedia> {
    let mut joined: Vec<Vec<RecordMedia>> = Vec::new();
    for record in records {
        let same = |pages: &&mut Vec<RecordMedia>| {
            record.about.1.is_some() && pages[0].about == record.about
        };
        match joined.iter_mut().find(same) {
            Some(pages) if pages.iter().any(|p| p.line.path == record.line.path) => {}
            Some(pages) => pages.push(record),
            None => joined.push(vec![record]),
        }
    }
    joined
        .into_iter()
        .filter_map(|mut pages| {
            pages.sort_by_key(|p| saga_calc::recordnumber::view(&p.page));
            let mut pages = pages.into_iter();
            let mut first = pages.next()?;
            first.more = pages.map(|p| (p.line, p.page)).collect();
            Some(first)
        })
        .collect()
}

/// Whether a media object is the image of a record: a citation refers to it.
fn is_record(db: &dyn ReadDb, media: &str) -> bool {
    !db.find_backlink_handles(media, Some(&["Citation"]))
        .is_empty()
}

/// The photo that stands for a person: their first media, when it is an image, as in Gramps' relationship view (`write_person`); the images of records are passed over, a frame drawn on one does not make it a portrait (a Saga addition).
pub fn portrait(db: &dyn ReadDb, person: &Person) -> Option<MediaLine> {
    person
        .media_list
        .iter()
        .filter(|r| r.r#ref.as_deref().is_some_and(|h| !is_record(db, h)))
        .find_map(|r| crate::records::lines::media_line(db, r))
        .filter(crate::records::lines::is_image)
}

/// The region the spouse has on the record of the couple's union: it stands for the person too (`saga_usecases::union_record`).
fn spouse_region(db: &dyn ReadDb, media: &str, person: &str) -> Option<saga_model::mediaref::Rect> {
    let spouse = saga_usecases::union_record::spouse_on_record(db, media, person)?;
    let spouse = db.get_person_from_handle(&spouse).ok()?;
    let mut on_media = spouse
        .media_list
        .iter()
        .filter(|r| r.r#ref.as_deref() == Some(media));
    on_media.find_map(|r| saga_usecases::media::valid_rectangle(r.get_rectangle()))
}

/// The media attached to the families themselves, neither to an event nor to a citation: both spouses have them on their sheet, under the name of the other.
fn add_union_media(
    db: &dyn ReadDb,
    families: &[Family],
    person: &str,
    records: &mut Vec<RecordMedia>,
) {
    for family in families {
        let spouse = [family.get_father_handle(), family.get_mother_handle()]
            .into_iter()
            .flatten()
            .find(|h| *h != person);
        let label = match card_of(db, spouse) {
            Some(spouse) => tr("Union with %s").replace("%s", &spouse.name),
            None => family.get_relationship().to_string(),
        };
        for media_ref in &family.media_list {
            let Some(line) = crate::records::lines::media_line(db, media_ref) else {
                continue;
            };
            if records.iter().all(|r| r.line.handle != line.handle) {
                records.push(RecordMedia {
                    line,
                    events: vec![label.clone()],
                    page: String::new(),
                    more: Vec::new(),
                    about: (Vec::new(), None),
                });
            }
        }
    }
}

/// The media `own` of `person` and those of the events, of their citations and of the families, each on one side only: the media of a citation is a record, cropped to the person's region when they have one on it, else to the one of their spouse on the record of their union; one of an event or a family only, such as a photograph, stays with the person's own when it is there.
pub(crate) fn split_media(
    db: &dyn ReadDb,
    person: &str,
    events: &[EventLine],
    families: &[Family],
    mut own: Vec<MediaLine>,
) -> (Vec<MediaLine>, Vec<RecordMedia>) {
    let mut records = record_media(db, events);
    add_union_media(db, families, person, &mut records);
    records.retain_mut(|record| {
        let at = |line: &&MediaLine| line.handle == record.line.handle;
        if own.iter().any(|line| at(&line)) && !is_record(db, &record.line.handle) {
            return false;
        }
        // The frame the citation says is the one of its record, else the first of the person's.
        let said = record.line.rect;
        let mut frames = own.iter().filter(at).filter_map(|line| line.rect);
        let region = frames.clone().find(|r| Some(*r) == said).or(frames.next());
        if let Some(rect) = region.or_else(|| spouse_region(db, &record.line.handle, person)) {
            record.line.rect = Some(rect);
        }
        true
    });
    own.retain(|line| records.iter().all(|r| r.line.handle != line.handle));
    (own, join_pages(records))
}

/// The media of the events and of their citations, each once, in the order of the events.
pub(crate) fn record_media(db: &dyn ReadDb, events: &[EventLine]) -> Vec<RecordMedia> {
    let mut records: Vec<RecordMedia> = Vec::new();
    for line in events {
        let Ok(event) = db.get_event_from_handle(&line.handle) else {
            continue;
        };
        let label = if line.date.is_empty() {
            line.type_name.clone()
        } else {
            format!("{}, {}", line.type_name, line.date)
        };
        let of_citations = event
            .citation_list
            .iter()
            .filter_map(|h| db.get_citation_from_handle(h).ok())
            .flat_map(|citation| {
                let page = citation.page.trim().to_owned();
                let source = citation.source_handle.clone();
                citation
                    .media_list
                    .into_iter()
                    .map(move |r| (r, page.clone(), source.clone()))
            });
        let of_event = event
            .media_list
            .iter()
            .map(|r| (r.clone(), String::new(), None));
        for (media_ref, page, source) in of_event.chain(of_citations) {
            let Some(media) = crate::records::lines::media_line(db, &media_ref) else {
                continue;
            };
            match records.iter_mut().find(|r| r.line.handle == media.handle) {
                Some(record) => {
                    if !record.events.contains(&label) {
                        record.events.push(label.clone());
                    }
                    if !record.about.0.contains(&line.handle) {
                        record.about.0.push(line.handle.clone());
                    }
                    if record.about.1.is_none() {
                        record.about.1 = source;
                    }
                    if record.page.is_empty() {
                        record.page = page;
                    }
                }
                None => records.push(RecordMedia {
                    line: media,
                    events: vec![label.clone()],
                    page,
                    more: Vec::new(),
                    about: (vec![line.handle.clone()], source),
                }),
            }
        }
    }
    records
}
