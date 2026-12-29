//! The sources an event has, as its block shows them (`crate::records::event_block`), each with its media, and the media of the event itself. A Saga addition: they can be taken off the event there, one by one.

use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::mediaref::MediaRef;
use saga_usecases::event_form::DetachedMedia;

use crate::i18n::{gramps, tr};

/// A source the event has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationRow {
    pub handle: Handle,
    pub title: String,
    pub page: String,
    /// The web address of the record.
    pub link: Option<String>,
    pub media: Vec<MediaRow>,
}

/// A media object of the event, or of one of its sources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaRow {
    pub handle: Handle,
    /// Its title, else the name of its file.
    pub title: String,
    pub is_image: bool,
}

impl MediaRow {
    /// What it is, under its title.
    pub(crate) fn kind(&self) -> String {
        if self.is_image {
            tr("Image of the record")
        } else {
            gramps("Media")
        }
    }
}

/// The media the references of an object point to, each once.
pub(crate) fn media_rows(db: &DbGeneric, references: &[MediaRef]) -> Vec<MediaRow> {
    let mut rows: Vec<MediaRow> = Vec::new();
    for handle in references.iter().filter_map(|r| r.r#ref.as_ref()) {
        if rows.iter().any(|row| row.handle == *handle) {
            continue;
        }
        let Ok(media) = db.get_media_from_handle(handle) else {
            continue;
        };
        rows.push(MediaRow {
            handle: handle.clone(),
            title: saga_usecases::delete::object_name(db, saga_db::dbconst::ObjKey::Media, handle),
            is_image: media.mime.starts_with("image/"),
        });
    }
    rows
}

pub(crate) fn citation_row(db: &DbGeneric, handle: &Handle) -> Option<CitationRow> {
    let citation = db.get_citation_from_handle(handle).ok()?;
    let title = citation
        .get_reference_handle()
        .and_then(|h| db.get_source_from_handle(h).ok())
        .map(|s| s.title)
        .unwrap_or_default();
    let link = citation
        .note_list
        .iter()
        .filter_map(|h| db.get_note_from_handle(h).ok())
        .flat_map(|note| saga_usecases::citation_links::note_links(&note))
        .next();
    Some(CitationRow {
        handle: handle.clone(),
        title,
        media: media_rows(db, &citation.media_list),
        page: citation.page,
        link,
    })
}

/// The media taken off in a block, until the page is saved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaOff {
    /// Those of the event itself.
    pub event: Vec<Handle>,
    /// Those of its sources.
    pub sources: Vec<DetachedMedia>,
}

impl MediaOff {
    /// Take a media object off `citation`, or off the event itself.
    pub fn take_off(&mut self, citation: Option<&Handle>, media: &Handle) {
        match citation {
            Some(citation) => self.sources.push(DetachedMedia {
                citation: citation.clone(),
                media: media.clone(),
            }),
            None => self.event.push(media.clone()),
        }
    }

    /// Whether it is taken off.
    pub(crate) fn has(&self, citation: Option<&Handle>, media: &Handle) -> bool {
        match citation {
            Some(citation) => self
                .sources
                .iter()
                .any(|d| d.citation == *citation && d.media == *media),
            None => self.event.contains(media),
        }
    }
}

/// Take the references to a media object that was deleted out of a list.
pub(crate) fn forget_media(references: &mut Vec<MediaRef>, media: &str) {
    references.retain(|r| r.r#ref.as_deref() != Some(media));
}
