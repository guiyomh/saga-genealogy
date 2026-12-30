//! "Add a record": the image of a record, its source, its page and number, the event it proves and the frame of the person on it, in one transaction. A Saga addition (`port/notes.md`): Gramps asks for each in an editor of its own. The same image may be given again for another record it shows: it is added once ([`crate::media`]).

use saga_calc::recordnumber;
use saga_calc::tool::comparetrees::cites_a_tree;
use saga_calc::tool::normalizesources::{Wording, link_note};
use saga_db::generic::DbGeneric;
use saga_db::txn::DbTxn;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::Rect;
use saga_model::note::Note;
use saga_model::sagatype::SagaType;

use crate::edit::SaveError;
use crate::event_form::{NewCitation, write_citation};
use crate::i18n::tr;
use crate::media::{RecordFile, RecordFiles, frame_record, refer, refer_all, valid_rectangle};
use crate::media_files::with_files;

/// The event a record proves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordEvent {
    /// One of the tree: of the person, or of one of their families.
    Known(Handle),
    /// A new one of the person, of this type (a value of `EventType`).
    New(i32),
}

/// Where a record is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordSource {
    /// What its web address says: the site and the register.
    Link,
    /// A source of the tree.
    Tree(Handle),
    /// A new one, by its title.
    Title(String),
}

/// The images of a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordImages {
    /// Files; those the tree has already are used again.
    Files(Vec<RecordFile>),
    /// Media objects of the tree.
    Tree(Vec<Handle>),
}

/// A record to add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordForm {
    pub person: Handle,
    pub event: RecordEvent,
    pub source: RecordSource,
    /// The web address of the record.
    pub link: Option<String>,
    /// The page and the number, as [`crate::labels::record_page`] writes them; the page the link gives when empty.
    pub page: String,
    /// A value of `Citation`, from very low to very high.
    pub confidence: i64,
    pub note: String,
    pub images: RecordImages,
    /// The parts of the images where the record of the person is, in percent, each with the place of its image: at most one for each.
    pub frames: Vec<(usize, Rect)>,
}

/// A record added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    /// The name of the transaction.
    pub message: String,
    pub citation: Handle,
    pub event: Handle,
    /// Its images, in the order they were given.
    pub media: Vec<Handle>,
}

/// What an image of the tree says of a new record on it: the source and the place of a record it shows already, without its number.
pub fn suggested(db: &DbGeneric, media: &str) -> Option<(Handle, String)> {
    let records = crate::transcription::records_on(db, media);
    records.iter().find_map(|record| {
        let citation = db.get_citation_from_handle(record).ok()?;
        let place = recordnumber::split(&citation.page).place;
        Some((citation.source_handle?, place))
    })
}

/// The source of the citation changed last: the user often goes through one register at a time.
pub fn last_source(db: &DbGeneric) -> Option<Handle> {
    db.iter_citations()
        .filter_map(Result::ok)
        .filter(|citation| citation.source_handle.is_some() && !cites_a_tree(db, citation))
        .max_by_key(|citation| citation.change)?
        .source_handle
}

/// The events of a person a record may be about, and those of their families, each with the family: the main ones of the person first, then in the order of their lists.
pub fn events_of(db: &DbGeneric, person: &str) -> Vec<(Event, Option<Handle>)> {
    let Ok(person) = db.get_person_from_handle(person) else {
        return Vec::new();
    };
    let event = |r: &EventRef| db.get_event_from_handle(r.r#ref.as_ref()?).ok();
    let own = person.event_ref_list.iter();
    let mut events: Vec<_> = own
        .filter(|r| r.get_role().is_primary())
        .filter_map(event)
        .map(|event| (event, None))
        .collect();
    for family in &person.family_list {
        if let Ok(of) = db.get_family_from_handle(family) {
            let own = of.event_ref_list.iter().filter_map(event);
            events.extend(own.map(|event| (event, Some(family.clone()))));
        }
    }
    events
}

/// Add a record. The image, the source and the event are used again when the tree has them; `None` when the person or the event is not in the tree any more.
pub fn add(
    db: &mut DbGeneric,
    form: &RecordForm,
    wording: &Wording,
) -> Result<Option<Added>, SaveError> {
    if db.get_person_from_handle(&form.person).is_err() {
        return Ok(None);
    }
    let msg = tr("Add a record");
    with_files(db, &msg, |db, trans| {
        let mut event = match &form.event {
            RecordEvent::Known(handle) => db.get_event_from_handle(handle)?,
            RecordEvent::New(kind) => new_event(db, &form.person, *kind, trans)?,
        };
        let Some(mut citation) = cite(db, form, &event, wording, trans)? else {
            return Err(SaveError::Dialog {
                title: tr("Cannot save the record"),
                text: tr("The link is not a web address."),
            });
        };
        let media = match &form.images {
            RecordImages::Files(files) => {
                RecordFiles::of(db, &citation, files)?.write(db, trans)?
            }
            RecordImages::Tree(media) => media.clone(),
        };
        refer_all(&mut citation, media.clone());
        for (media, rect) in framed(&media, &form.frames) {
            frame_record(&mut citation, media, valid_rectangle(Some(rect)));
        }
        if !form.note.trim().is_empty() {
            let note = db.add_note(&mut Note::new(form.note.trim()), trans, true)?;
            citation.note_list.push(note);
        }
        citation.set_confidence_level(form.confidence);
        db.commit_citation(&mut citation, trans, None);
        let citation = citation.handle.unwrap_or_default();
        event.add_citation(citation.clone());
        db.commit_event(&mut event, trans, None);
        for (media, rect) in framed(&media, &form.frames) {
            write_frame(db, &form.person, media, rect, trans)?;
        }
        Ok(Some(Added {
            message: msg.clone(),
            citation,
            event: event.handle.unwrap_or_default(),
            media,
        }))
    })
}

/// The images of a record that are framed, each with its frame.
fn framed<'a>(
    media: &'a [Handle],
    frames: &'a [(usize, Rect)],
) -> impl Iterator<Item = (&'a Handle, Rect)> {
    let frames = frames.iter();
    frames.filter_map(|(index, rect)| Some((media.get(*index)?, *rect)))
}

fn new_event(
    db: &mut DbGeneric,
    person: &str,
    kind: i32,
    trans: &mut DbTxn,
) -> Result<Event, SaveError> {
    let mut event = Event::new();
    event.set_type(EventType::from_value(kind));
    let handle = db.add_event(&mut event, trans, true)?;
    let mut person = db.get_person_from_handle(person)?;
    let mut event_ref = EventRef::new();
    event_ref.r#ref = Some(handle);
    event_ref.set_role(EventRoleType::from_value(EventRoleType::PRIMARY));
    person.add_event_ref(event_ref);
    db.set_birth_death_index(&mut person)?;
    db.commit_person(&mut person, trans, None);
    Ok(event)
}

/// The citation of the record, with its web address as a note; `None` for a link that is not one.
fn cite(
    db: &mut DbGeneric,
    form: &RecordForm,
    event: &Event,
    wording: &Wording,
    trans: &mut DbTxn,
) -> Result<Option<Citation>, SaveError> {
    let link = form.link.as_deref().map(str::trim).unwrap_or_default();
    let page = form.page.clone();
    let new = match &form.source {
        RecordSource::Link => NewCitation::Link(link.to_owned()),
        RecordSource::Tree(handle) => NewCitation::Source {
            handle: handle.clone(),
            page,
        },
        RecordSource::Title(title) => NewCitation::Title {
            title: title.clone(),
            page,
        },
    };
    let Some(mut citation) = write_citation(db, new, event, wording, trans)? else {
        return Ok(None);
    };
    if form.source == RecordSource::Link {
        if !form.page.is_empty() {
            citation.page.clone_from(&form.page);
        }
    } else if !link.is_empty() {
        let note = db.add_note(&mut link_note(link, link), trans, true)?;
        citation.note_list.push(note);
    }
    Ok(Some(citation))
}

/// The frame of a person on an image: on their reference to it when it has none, else on a new one, as another record of theirs on the same image has its own.
fn write_frame(
    db: &mut DbGeneric,
    person: &str,
    media: &Handle,
    rect: Rect,
    trans: &mut DbTxn,
) -> Result<(), SaveError> {
    let Some(rect) = valid_rectangle(Some(rect)) else {
        return Ok(());
    };
    let mut person = db.get_person_from_handle(person)?;
    let free = person
        .media_list_mut()
        .iter_mut()
        .find(|r| r.r#ref.as_ref() == Some(media) && valid_rectangle(r.get_rectangle()).is_none());
    match free {
        Some(media_ref) => media_ref.set_rectangle(Some(rect)),
        None => {
            let mut media_ref = refer(media.clone());
            media_ref.set_rectangle(Some(rect));
            person.add_media_reference(media_ref);
        }
    }
    db.commit_person(&mut person, trans, None);
    Ok(())
}
