//! The images that Saga's browser extension recorded, added to people of the tree: a Saga addition (`port/notes.md`, M9), used by `crate::trace`.
//!
//! `saga_calc::tool::geneanet` reads the recording and says where each image would go; [`prepare`] and [`Written::add`] write the ones the user chose. No request is made to the site.

use std::collections::HashMap;

use saga_calc::remotemedia::is_remote;
use saga_calc::tool::geneanet::{
    Action, Place, PlannedImage, ReadError, Recording, SeenImage, SeenPerson,
};
use saga_db::generic::DbGeneric;
use saga_db::txn::DbTxn;
use saga_model::attrbase::AttributeRootBase;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::tagbase::TagBase;

use crate::edit::SaveError;
use crate::i18n::tr;
use crate::media::{MediaPaths, media_for_file};
use crate::media_files::write_aside;
use crate::record_image;

/// An image to add: whose it is in the recording, who they are in the tree, and where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    /// The person's rank in [`Recording::people`].
    pub seen: usize,
    pub person: Handle,
    pub image: PlannedImage,
}

/// Why a recording cannot be read, for the user.
pub(crate) fn unreadable(error: ReadError) -> String {
    tr(match error {
        ReadError::NotARecording => "This is not a trace of Saga's browser extension.",
        ReadError::Damaged => {
            "The file is damaged or incomplete: save it again from the extension."
        }
        ReadError::TooRecent => "A more recent extension saved this file: update Saga to read it.",
    })
}

/// The title of an image: the one it has on the site, with the person's name when it is a record's ("Acte de naissance, Jean Durand"), or their name alone.
fn title(seen: &SeenPerson, image: &SeenImage) -> String {
    match (image.title.as_str(), image.record) {
        ("", _) => seen.name(),
        (title, true) => format!("{title}, {}", seen.name()),
        (title, false) => title.to_owned(),
    }
}

/// The media object of an image, its file written aside.
fn write(
    paths: &MediaPaths,
    recording: &Recording,
    seen: &SeenPerson,
    image: &SeenImage,
) -> Result<Option<Media>, SaveError> {
    let Some((bytes, extension)) = recording.image(image) else {
        return Ok(None);
    };
    let title = title(seen, image);
    let file =
        write_aside(&format!("image.{extension}"), bytes).map_err(|error| SaveError::Dialog {
            title: tr("Could not write the image"),
            text: format!("{title}: {error}"),
        })?;
    let Some(mut media) = media_for_file(paths, &file) else {
        return Ok(None);
    };
    media.desc = title;
    if let Some((year, month, day)) = image.date {
        // A date the calendar refuses is left out.
        let mut date = media.get_date_object().clone();
        if date.set_yr_mon_day(year, month, day, None).is_ok() {
            media.set_date_object(date);
        }
    }
    Ok(Some(media))
}

/// The file of `new` takes the place of the address, or of the small image, of `old`; the address is kept as an attribute, as `media::keep_web_images` does.
fn replace(old: &mut Media, new: &Media) {
    if is_remote(&old.path) {
        let address = record_image::web_address(&old.path);
        old.attribute_list_mut().push(address);
    }
    old.path = new.path.clone();
    old.mime = new.mime.clone();
    old.checksum = new.checksum.clone();
    if old.get_date_object().is_empty() {
        old.set_date_object(new.get_date_object().clone());
    }
}

/// Refer to a media object from an object, unless it does already.
fn refer(owner: &mut impl MediaBase, media: &Handle) -> bool {
    let has = |r: &MediaRef| r.r#ref.as_ref() == Some(media);
    if owner.get_media_list().iter().any(has) {
        return false;
    }
    let mut reference = MediaRef::new();
    reference.r#ref = Some(media.clone());
    owner.add_media_reference(reference);
    true
}

/// The images chosen, their files written aside, before the transaction that adds them.
pub(crate) struct Written<'a>(Vec<(&'a Choice, &'a SeenImage, Media)>);

/// Write aside the files of the images chosen.
pub(crate) fn prepare<'a>(
    paths: &MediaPaths,
    recording: &'a Recording,
    choices: &'a [Choice],
) -> Result<Written<'a>, SaveError> {
    let mut written: Vec<(&Choice, &SeenImage, Media)> = Vec::new();
    for choice in choices.iter().filter(|c| c.image.is_open()) {
        let Some(seen) = recording.people.get(choice.seen) else {
            continue;
        };
        let Some(image) = seen.images.get(choice.image.image) else {
            continue;
        };
        // The record of a marriage is on both spouses: one file.
        let same = written.iter().find(|(_, other, _)| other.id == image.id);
        let media = match same.map(|(.., media)| media.clone()) {
            Some(media) => Some(media),
            None => write(paths, recording, seen, image)?,
        };
        written.extend(media.map(|media| (choice, image, media)));
    }
    Ok(Written(written))
}

impl Written<'_> {
    pub(crate) fn count(&self) -> usize {
        self.0.len()
    }

    /// Add them: their media objects, those of records with the tag "Record", and the references. An image on several people is one media object. The media objects, by the checksum of their file.
    pub(crate) fn add(
        self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
    ) -> Result<HashMap<String, Handle>, SaveError> {
        let mut done: HashMap<String, Handle> = HashMap::new();
        for (choice, image, mut media) in self.0 {
            let tag = if image.record {
                record_image::ensure_record_tag(db, trans)?
            } else {
                None
            };
            let handle = match (&choice.image.action, done.get(&media.checksum)) {
                (Action::Link(handle), _) => handle.clone(),
                (Action::Replace(handle), _) => {
                    let mut old = db.get_media_from_handle(handle)?;
                    if old.checksum != media.checksum {
                        replace(&mut old, &media);
                        db.commit_media(&mut old, trans, None);
                    }
                    handle.clone()
                }
                (_, Some(handle)) => handle.clone(),
                _ => {
                    if let Some(tag) = tag {
                        media.add_tag(tag);
                    }
                    db.add_media(&mut media, trans, true)?
                }
            };
            done.entry(media.checksum).or_insert_with(|| handle.clone());
            match &choice.image.place {
                Place::Person => {
                    let mut person = db.get_person_from_handle(&choice.person)?;
                    if refer(&mut person, &handle) {
                        db.commit_person(&mut person, trans, None);
                    }
                }
                Place::Event {
                    citation: Some(citation),
                    ..
                } => {
                    let mut citation = db.get_citation_from_handle(citation)?;
                    if refer(&mut citation, &handle) {
                        db.commit_citation(&mut citation, trans, None);
                    }
                }
                Place::Event { event, .. } => {
                    let mut event = db.get_event_from_handle(event)?;
                    if refer(&mut event, &handle) {
                        db.commit_event(&mut event, trans, None);
                    }
                }
            }
        }
        Ok(done)
    }
}
