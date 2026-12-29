//! What the pages say of an event, a citation or a media object, one line each, without GPUI.

use saga_calc::ReadDb;
use saga_calc::records::{Act, act_of, is_record};
use saga_model::baseobj::Handle;
use saga_model::datebase::{DateBase, get_date};
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::mediaref::MediaRef;
use saga_usecases::citation_links;
use saga_usecases::labels::place_of;
use saga_usecases::media::valid_rectangle;

use crate::person::card::{PersonCard, card};

/// A citation of an event: the source title and page, and Gramps' confidence level (0, very low, to 4, very high).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationLine {
    pub handle: Handle,
    /// The record its event is about, and whether it is that one (`saga_calc::records::is_record`); `None` for what is no birth, marriage or death.
    pub record: Option<(Act, bool)>,
    pub text: String,
    pub confidence: i64,
    /// The web links of its notes (their `LINK` tags), which open the record (a Saga addition, for the links "Normalise sources from web links" puts there).
    pub links: Vec<String>,
}

/// An event of the person or of one of their families.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventLine {
    pub handle: Handle,
    pub type_name: String,
    pub date: String,
    /// The date in words, for the civil status (`crate::ui::date_input::written`); empty without a date.
    pub date_words: String,
    /// For a date in another calendar than the Gregorian one: that calendar, and the Gregorian date it is, in words.
    pub gregorian: Option<(String, String)>,
    pub sort_value: i64,
    pub place: String,
    pub description: String,
    /// The person's role, when it is not the primary one (or the family one for a family event).
    pub role: Option<String>,
    /// The other people the event names, with their role.
    pub participants: Vec<(PersonCard, String)>,
    pub citations: Vec<CitationLine>,
}

/// A media object of the person or family, with the region of the reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaLine {
    pub handle: Handle,
    pub title: String,
    pub path: String,
    pub mime: String,
    pub rect: Option<saga_model::mediaref::Rect>,
}

pub(crate) fn citations(db: &dyn ReadDb, handles: &[Handle]) -> Vec<CitationLine> {
    handles
        .iter()
        .filter_map(|handle| db.get_citation_from_handle(handle).ok())
        .map(|citation| {
            let source = citation
                .get_reference_handle()
                .and_then(|h| db.get_source_from_handle(h).ok())
                .map(|source| source.get_title().clone())
                .unwrap_or_default();
            let page = citation.get_page();
            let text = match (source.is_empty(), page.is_empty()) {
                (false, false) => format!("{source}, {page}"),
                (false, true) => source,
                (true, _) => page.clone(),
            };
            let links = citation_links::of(db, &citation);
            CitationLine {
                handle: citation.handle.clone().unwrap_or_default(),
                record: None,
                text,
                confidence: citation.get_confidence_level(),
                links,
            }
        })
        .collect()
}

/// The citations of an event, each saying whether it is its record.
fn event_citations(db: &dyn ReadDb, event: &Event) -> Vec<CitationLine> {
    let mut lines = citations(db, &event.citation_list);
    if let Some(act) = act_of(event.get_type()) {
        for line in &mut lines {
            if let Ok(citation) = db.get_citation_from_handle(&line.handle) {
                line.record = Some((act, is_record(db, &citation, act)));
            }
        }
    }
    lines
}

/// An event as the sheet shows it, for `person` with `role`.
pub(crate) fn event_line(
    db: &dyn ReadDb,
    event: &Event,
    person_handle: &str,
    role: Option<String>,
) -> EventLine {
    let handle = event.handle.clone().unwrap_or_default();
    let mut participants = Vec::new();
    for (class, other) in db.find_backlink_handles(&handle, Some(&["Person"])) {
        if class != "Person" || other == person_handle {
            continue;
        }
        let Ok(other_person) = db.get_person_from_handle(&other) else {
            continue;
        };
        for event_ref in other_person.get_event_ref_list() {
            if event_ref.r#ref.as_deref() == Some(handle.as_str()) {
                participants.push((card(db, &other_person), event_ref.get_role().to_string()));
            }
        }
    }
    EventLine {
        handle,
        type_name: event.get_type().to_string(),
        date: get_date(event),
        date_words: if event.get_date_object().is_empty() {
            String::new()
        } else {
            crate::ui::date_input::written(event.get_date_object())
        },
        gregorian: crate::ui::date_input::gregorian(event.get_date_object()),
        sort_value: event.get_date_object().get_sort_value(),
        place: place_of(db, event),
        description: event.get_description().to_owned(),
        role,
        participants,
        citations: event_citations(db, event),
    }
}

/// Whether a media line is an image: its MIME type says so, or it is a URL whose image Saga fetches (`crate::media::remote_media::wants_image`).
pub fn is_image(line: &MediaLine) -> bool {
    line.mime.starts_with("image")
        || crate::media::remote_media::wants_image(&line.path, &line.mime)
}

/// A media line of a person or family: the media and the region of the reference.
pub fn media_line(db: &dyn ReadDb, media_ref: &MediaRef) -> Option<MediaLine> {
    let handle = media_ref.r#ref.clone()?;
    let media = db.get_media_from_handle(&handle).ok()?;
    Some(MediaLine {
        handle,
        title: media.get_description().clone(),
        path: media.get_path().clone(),
        mime: media.get_mime_type().clone(),
        rect: valid_rectangle(media_ref.get_rectangle()),
    })
}
