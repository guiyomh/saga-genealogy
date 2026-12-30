//! Choosing the photo that stands for a person, framing it on their face, and taking it off (`saga_calc::portrait` says which one it is). A Saga addition: in Gramps, one reorders the gallery.
//!
//! The portrait is put first in the person's media, so that Gramps' own reports show it too. The frame is the region of their reference to it, as on a group photo. Taking it off keeps the photos with the person, each with an attribute that says it is not the portrait: the next one does not take its place.

use std::path::{Path, PathBuf};

use saga_calc::portrait::{NOT_THE_PORTRAIT, candidates, is_passed_over, is_record};
use saga_db::generic::DbGeneric;
use saga_db::txn::DbTxn;
use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::{Attribute, AttributeRoot};
use saga_model::attrtype::AttributeType;
use saga_model::baseobj::Handle;
use saga_model::mediaref::{MediaRef, Rect};
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use crate::edit::{SaveError, Saved, person_name};
use crate::event_form::differs;
use crate::i18n::tr;
use crate::media::{MediaPaths, TreeFiles, known_file, media_for_file, refer, valid_rectangle};
use crate::media_files::with_files;

/// A photo chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Photo {
    /// A media object of the tree.
    Tree(Handle),
    /// A file, which the tree may have already under another name.
    File(PathBuf),
}

/// What becomes of the portrait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortraitChange {
    /// This photo, framed or whole.
    Set(Photo, Option<Rect>),
    /// No portrait; the photos stay with the person.
    TakeOff,
}

/// Why a file cannot be a portrait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    NotAnImage,
    /// The tree has it as the image of a record: the frame of the person on it is the one of the record.
    Record,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self {
            Refusal::NotAnImage => tr("This file is not an image. Choose a photo."),
            Refusal::Record => {
                tr("This image is the one of a record: it cannot be a portrait. Choose a photo.")
            }
        })
    }
}

impl std::error::Error for Refusal {}

/// The photo a file is: the media object the tree has of it, else the file.
pub fn photo_of(db: &DbGeneric, file: &Path) -> Result<Photo, Refusal> {
    let media = media_for_file(&MediaPaths::of(db), file).ok_or(Refusal::NotAnImage)?;
    if !media.mime.starts_with("image/") {
        return Err(Refusal::NotAnImage);
    }
    match known_file(db, file) {
        Some(handle) if is_record(db, &handle) => Err(Refusal::Record),
        Some(handle) => Ok(Photo::Tree(handle)),
        None => Ok(Photo::File(file.to_owned())),
    }
}

/// The region a person has on a media object, if they refer to it.
pub fn region_on(person: &Person, media: &str) -> Option<Rect> {
    let mut own = person.media_list.iter();
    let media_ref = own.find(|r| r.r#ref.as_deref() == Some(media))?;
    valid_rectangle(media_ref.get_rectangle())
}

fn may_stand_again(media_ref: &mut MediaRef) {
    if is_passed_over(media_ref) {
        let mut attributes = media_ref.get_attribute_list().clone();
        attributes.retain(|a| !NOT_THE_PORTRAIT.is(&a.get_type().xml_str()));
        media_ref.set_attribute_list(attributes);
    }
}

fn set(person: &mut Person, media: Handle, rect: Option<Rect>) {
    let own = &mut person.media_list;
    let place = own.iter().position(|r| r.r#ref.as_ref() == Some(&media));
    let mut media_ref = match place {
        Some(place) => own.remove(place),
        None => refer(media),
    };
    may_stand_again(&mut media_ref);
    media_ref.set_rectangle(valid_rectangle(rect));
    own.insert(0, media_ref);
}

fn take_off(db: &DbGeneric, person: &mut Person) {
    let shown: Vec<Handle> = candidates(db, person)
        .filter_map(|r| r.r#ref.clone())
        .collect();
    for media_ref in &mut person.media_list {
        let stands = media_ref.r#ref.as_ref().is_some_and(|h| shown.contains(h));
        if stands && !is_passed_over(media_ref) {
            let mut attribute = Attribute::default();
            attribute.set_type(AttributeType::from_string(&tr(NOT_THE_PORTRAIT.en)));
            attribute.set_value(tr("Yes"));
            media_ref.add_attribute(attribute);
        }
    }
}

/// Make a change that needs no new media object; `false` for a file, which may.
fn arrange(db: &DbGeneric, person: &mut Person, change: &PortraitChange) -> bool {
    match change {
        PortraitChange::TakeOff => take_off(db, person),
        PortraitChange::Set(Photo::Tree(media), rect) => set(person, media.clone(), *rect),
        PortraitChange::Set(Photo::File(_), _) => return false,
    }
    true
}

/// Make the change on a person, not saved yet; a file the tree does not have becomes a media object.
pub(crate) fn apply(
    db: &mut DbGeneric,
    person: &mut Person,
    change: &PortraitChange,
    trans: &mut DbTxn,
) -> Result<(), SaveError> {
    arrange(db, person, change);
    if let PortraitChange::Set(Photo::File(file), rect) = change
        && let Some(mut media) = media_for_file(&MediaPaths::of(db), file)
    {
        let known = TreeFiles::of(db).find(&media, file);
        let media = match known {
            Some(handle) => handle,
            None => db.add_media(&mut media, trans, true)?,
        };
        set(person, media, *rect);
    }
    Ok(())
}

/// Change the portrait of a person of the tree: one transaction, "Edit Person (name)". `None` when nothing changes.
pub fn save(db: &mut DbGeneric, person: &str, change: &PortraitChange) -> Saved {
    let mut person = db.get_person_from_handle(person)?;
    if arrange(db, &mut person, change) && !differs(db, &person) {
        return Ok(None);
    }
    let msg = tr("Edit Person (%s)").replace("%s", &person_name(&person));
    with_files(db, &msg, |db, trans| {
        apply(db, &mut person, change, trans)?;
        db.commit_person(&mut person, trans, None);
        Ok(Some(msg.clone()))
    })
}
