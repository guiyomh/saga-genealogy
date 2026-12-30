//! What "Add a record" computes, without GPUI: the events of a person, the images of the tree, what an image already shows, the files to preview.

pub mod frames;
pub mod given;

use std::path::PathBuf;

use saga_calc::ReadDb;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::get_date;
use saga_model::eventtype::EventType;
use saga_model::mediaref::{MediaRef, Rect};
use saga_model::sagatype::SagaType;
use saga_usecases::media::MediaPaths;
use saga_usecases::record_form::{RecordEvent, events_of, last_source, suggested};
use saga_usecases::transcription::records_on;

use crate::media::document::Document;
use crate::records::lines::{MediaLine, is_image, media_line};

/// The most images of the tree listed: the search finds the others.
const MOST_IMAGES: usize = 24;

/// What the screen starts with.
#[derive(Debug, Clone, Default)]
pub struct Start {
    /// The person of the record; asked when `None`.
    pub person: Option<(Handle, String)>,
    /// Its event; asked when `None`.
    pub event: Option<Handle>,
    /// The image of the tree it is on, for another record of the same view.
    pub media: Option<Handle>,
    /// The source and the page of the record before, on the same view.
    pub like: Option<(String, String)>,
    /// The web address of the view.
    pub link: Option<String>,
    /// The type of the event of the record before: a register often has one type.
    pub kind: Option<i32>,
}

/// An image of a record to add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Image {
    File(PathBuf),
    /// A PDF, with how many scans it has: each is an image of the record.
    Pdf(PathBuf, usize),
    /// Downloaded from the link of the record, or a scan taken out of its PDF: its name and its bytes.
    Downloaded {
        name: String,
        bytes: Vec<u8>,
    },
    /// An image of the tree.
    Tree(Handle),
}

impl Image {
    /// How many images of the record it is.
    pub fn count(&self) -> usize {
        match self {
            Image::Pdf(_, scans) => *scans,
            _ => 1,
        }
    }
}

/// An event a record may prove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventChoice {
    pub event: RecordEvent,
    /// The type of the event, a value of `EventType`.
    pub kind: i32,
    /// The name of its type: "Birth".
    pub name: String,
    pub label: String,
}

/// The events of a person and of their unions, then those of the usual types they do not have.
pub fn event_choices(db: &DbGeneric, person: &str) -> Vec<EventChoice> {
    let mut choices: Vec<EventChoice> = events_of(db, person)
        .into_iter()
        .filter_map(|(event, _)| {
            let date = get_date(&event);
            let name = event.get_type().to_string();
            let name = crate::i18n::gramps(&name);
            Some(EventChoice {
                kind: event.get_type().value(),
                label: if date.is_empty() {
                    name.clone()
                } else {
                    format!("{name} · {date}")
                },
                name,
                event: RecordEvent::Known(event.handle?),
            })
        })
        .collect();
    let there: Vec<i32> = choices.iter().map(|c| c.kind).collect();
    for kind in [
        EventType::BIRTH,
        EventType::BAPTISM,
        EventType::DEATH,
        EventType::BURIAL,
        EventType::CENSUS,
    ] {
        // Someone is counted at several censuses.
        if kind == EventType::CENSUS || !there.contains(&kind) {
            let name = crate::i18n::gramps(&EventType::from_value(kind).to_string());
            choices.push(EventChoice {
                event: RecordEvent::New(kind),
                kind,
                label: format!("+ {name}"),
                name,
            });
        }
    }
    choices
}

/// An image of the tree to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeImage {
    pub line: MediaLine,
    /// How many records it shows.
    pub records: usize,
}

/// The images of the tree whose title has every word of `query`, those that show a record first.
pub fn tree_images(db: &DbGeneric, query: &str) -> Vec<TreeImage> {
    let query = crate::i18n::fold(query.trim());
    let mut found: Vec<TreeImage> = db
        .iter_media()
        .filter_map(Result::ok)
        .filter(|media| {
            let title = crate::i18n::fold(&media.desc);
            query.split_whitespace().all(|word| title.contains(word))
        })
        .filter_map(|media| line(db, media.handle.as_deref()?))
        .filter(is_image)
        .map(|line| TreeImage {
            records: records_on(db, &line.handle).len(),
            line,
        })
        .collect();
    found.sort_by_key(|image| image.records == 0);
    found.truncate(MOST_IMAGES);
    found
}

fn line(db: &dyn ReadDb, media: &str) -> Option<MediaLine> {
    let mut media_ref = MediaRef::new();
    media_ref.r#ref = Some(media.to_owned());
    media_line(db, &media_ref)
}

/// What an image of the tree says of another record on it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OnImage {
    pub title: String,
    /// Its file, when it can be shown.
    pub file: Option<PathBuf>,
    /// The frames already on it, each with who it is about.
    pub frames: Vec<(Rect, String)>,
    /// The source and the place of a record it shows.
    pub cited: Option<(String, String)>,
}

/// What an image of the tree says of another record on it.
pub fn on_image(db: &DbGeneric, media: &str) -> OnImage {
    let cited = suggested(db, media).and_then(|(source, place)| {
        let source = db.get_source_from_handle(&source).ok()?;
        Some((source.title, place))
    });
    let Some(document) = Document::build(db, &MediaPaths::of(db), media) else {
        return OnImage::default();
    };
    let frames = document.frames().into_iter();
    OnImage {
        file: document.image_path().map(PathBuf::from),
        frames: frames.map(|frame| (frame.rect, frame.label)).collect(),
        cited,
        title: document.title,
    }
}

/// The title of the source cited last.
pub fn last_source_title(db: &DbGeneric) -> Option<String> {
    let source = last_source(db)?;
    Some(db.get_source_from_handle(&source).ok()?.title)
}
