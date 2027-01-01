//! The frames of the records for an assistant: those the tree has, which it reads, and those it prepares with [`FRAME`].
//!
//! Every frame it reads or gives is on the image as it sees it (`super::picture`).

use image::metadata::Orientation;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::media::Media;
use saga_model::mediaref::{MediaRef, Rect};
use saga_usecases::assistant::{Change, Object};
use saga_usecases::record_frame::{ImageFrames, together};
use serde_json::{Value, json};

use super::picture;
use super::tools::{self, Answer, Refusal, Tree, text_of};

/// The tool that prepares the frames of a record.
pub(super) const FRAME: &str = "frame_record";

/// The media of references, once each: a record that goes on over the page has two frames on one image.
pub(super) fn distinct(references: &[MediaRef]) -> Vec<&Handle> {
    let mut found: Vec<&Handle> = Vec::new();
    for handle in references.iter().filter_map(|r| r.r#ref.as_ref()) {
        if !found.contains(&handle) {
            found.push(handle);
        }
    }
    found
}

/// How the image of a media object is turned for the assistant; not at all when its file is not there or is no image.
fn orientation(tree: &Tree<'_>, media: &Media) -> Orientation {
    let file = tree.file(media);
    file.and_then(|file| picture::orientation(&file).ok())
        .unwrap_or(Orientation::NoTransforms)
}

/// The frames of a record on an image, as the assistant sees it.
fn frames_of(
    frames: &ImageFrames,
    record: Option<usize>,
    turned: impl FnOnce() -> Orientation,
) -> Vec<Rect> {
    let stored = record.map_or_else(Vec::new, |record| frames.frames_of(record));
    if stored.is_empty() {
        return stored;
    }
    let turned = turned();
    stored
        .into_iter()
        .map(|f| picture::seen(f, turned))
        .collect()
}

/// The media of a citation in short, each with the frames of its record.
pub(super) fn images(tree: &Tree<'_>, citation: &Citation) -> Answer {
    let of = citation.handle.as_deref().unwrap_or_default();
    let image = |handle: &Handle| {
        let mut image = tree.pictured(handle)?;
        let frames = ImageFrames::of(tree.db, handle);
        let media = tree.db.get_media_from_handle(handle)?;
        let frames = frames_of(&frames, frames.place_of(of), || orientation(tree, &media));
        if !frames.is_empty() {
            image["frames"] = json!(frames);
        }
        Ok(image)
    };
    distinct(&citation.media_list)
        .into_iter()
        .map(image)
        .collect()
}

/// The records framed on an image.
pub(super) fn records(tree: &Tree<'_>, media: &Media) -> Answer {
    let frames = ImageFrames::of(tree.db, media.handle.as_deref().unwrap_or_default());
    let turned = orientation(tree, media);
    let mut found = Vec::new();
    for (place, record) in frames.records.iter().enumerate() {
        let drawn = frames_of(&frames, Some(place), || turned);
        if !drawn.is_empty() {
            let citation = tree.db.get_citation_from_handle(&record.citation)?;
            found.push(json!({
                "citation": citation.saga_id,
                "page": citation.page,
                "frames": drawn,
            }));
        }
    }
    Ok(Value::Array(found))
}

/// The change `frame_record` prepares, from its arguments, and the image with the frames drawn on it.
pub(super) fn parse(tree: &Tree<'_>, arguments: &Value) -> Result<(Change, String), Refusal> {
    let id = text_of(arguments, "citation")?;
    let citation = tree.show(&Object::new(ObjKey::Citation, &id))?;
    let images: Vec<&str> = citation["media"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|image| image["id"].as_str())
        .collect();
    let media = match (&arguments["media"], images.as_slice()) {
        (Value::Null, []) => {
            return Err(Refusal(format!(
                "{id} has no image: add it or attach it first."
            )));
        }
        (Value::Null, [only]) => (*only).to_owned(),
        (Value::Null, _) => {
            return Err(Refusal(format!(
                "{id} has several images: give in “media” the one the frame is on: {}.",
                images.join(", ")
            )));
        }
        _ => text_of(arguments, "media")?,
    };
    let regions = arguments["regions"].as_array().into_iter().flatten();
    let frames: Vec<Rect> = regions
        .map(|region| match tools::region(region) {
            Ok(Some(region)) => Ok(whole_percents(region)),
            _ => Err(Refusal(
                "Each of “regions” is [left, top, right, bottom], in percent of the image, from 0 to 100."
                    .to_owned(),
            )),
        })
        .collect::<Result<_, Refusal>>()?;
    if frames.is_empty() {
        return Err(Refusal(
            "“regions” is a list of regions, each as [left, top, right, bottom].".to_owned(),
        ));
    }
    tree.name(&Object::new(ObjKey::Media, &media))?;
    let found = tree.db.get_media_from_saga_id(&media)?.unwrap_or_default();
    let file = tree.file(&found).ok_or_else(|| {
        Refusal(format!(
            "The image of {media} is not on this computer: without it, the frame cannot be checked."
        ))
    })?;
    let unread = |error| Refusal(format!("{media} is not an image Saga reads: {error}"));
    let turned = picture::orientation(&file).map_err(unread)?;
    let drawn = picture::framed(&file, &frames).map_err(unread)?;
    let change = Change::FrameRecord {
        citation: id,
        media,
        frames: frames
            .into_iter()
            .map(|f| picture::stored(f, turned))
            .collect(),
    };
    Ok((change, drawn))
}

/// A region in whole percents, as the tree keeps it: made larger, so that no writing is cut.
fn whole_percents([left, top, right, bottom]: [f64; 4]) -> Rect {
    // From 0 to 100: `tools::region` checked it.
    #[allow(clippy::cast_possible_truncation)]
    let whole = |n: f64| n as i32;
    [
        whole(left.floor()),
        whole(top.floor()),
        whole(right.ceil()),
        whole(bottom.ceil()),
    ]
}

/// What takes the frame besides the citation: the person it is for, then the other citations that share it. One the assistant does not see is refused, as it would be changed unseen.
pub(super) fn others(
    tree: &Tree<'_>,
    db: &DbGeneric,
    citation: &str,
    media: &str,
) -> Result<Vec<Value>, Refusal> {
    let handle = |found: Option<Option<Handle>>| found.flatten().unwrap_or_default();
    let record = handle(db.get_citation_from_saga_id(citation)?.map(|c| c.handle));
    let image = handle(db.get_media_from_saga_id(media)?.map(|m| m.handle));
    let Some(together) = together(db, &record, &image) else {
        return Ok(Vec::new());
    };
    let refused = || {
        Refusal(
            "This frame is also that of a person or a record left out of what you see, living or private: the user draws it in Saga."
                .to_owned(),
        )
    };
    let on_image = |r: &&MediaRef| r.r#ref.as_deref() == Some(image.as_str());
    let of_record = together.citations.iter().flat_map(|c| &c.media_list);
    let mut private = of_record.filter(on_image).any(|r| r.private);
    let mut objects = Vec::new();
    if let Some((person, index)) = &together.person {
        let person = db.get_person_from_handle(person)?;
        let reference = index.and_then(|i| person.media_list.get(i));
        private |= reference.is_some_and(|r| r.private);
        objects.push(Object::new(
            ObjKey::Person,
            &person.saga_id.unwrap_or_default(),
        ));
    }
    for other in together.citations {
        if other.handle.as_deref() != Some(record.as_str()) {
            objects.push(Object::new(
                ObjKey::Citation,
                &other.saga_id.unwrap_or_default(),
            ));
        }
    }
    // The view leaves a private reference out of an object it shows.
    if private && !tree.shown.private {
        return Err(refused());
    }
    let names = objects.iter().map(|object| tree.name(object));
    names.collect::<Result<_, _>>().map_err(|_| refused())
}

/// The frames of an image in an answer about a citation.
fn frames_in<'a>(citation: &'a Value, media: &str) -> &'a [Value] {
    let images = citation["media"].as_array().into_iter().flatten();
    let mut images = images.filter(|image| image["id"].as_str() == Some(media));
    let frames = images.next().and_then(|image| image["frames"].as_array());
    frames.map_or(&[], Vec::as_slice)
}

/// A frame in words.
fn place(frame: &Value) -> String {
    let side = |i: usize| frame[i].as_i64().unwrap_or_default();
    format!(
        "left {}%, top {}%, right {}%, bottom {}%",
        side(0),
        side(1),
        side(2),
        side(3)
    )
}

/// What the frames change, for the user: none when the tree has them already. `seen` is what the change was prepared from (`super::write::look`).
pub(super) fn lines(media: &str, seen: &Value, after: &Value) -> Vec<String> {
    let (old, new) = (frames_in(&seen["before"], media), frames_in(after, media));
    if old == new {
        return Vec::new();
    }
    let label = |object: &Value| {
        let text = |key: &str| object[key].as_str().unwrap_or_default();
        format!("{} ({})", text("id"), text("label"))
    };
    let mut others = seen["others"].as_array().into_iter().flatten();
    let mut lines = vec![format!(
        "on the image {}",
        others.next().map(label).unwrap_or_default()
    )];
    for (i, frame) in new.iter().enumerate() {
        let part = match new.len() {
            1 => "frame".to_owned(),
            all => format!("frame {} of {all}", i + 1),
        };
        lines.push(match old.get(i) {
            Some(former) if former == frame => format!("{part}: {}, as it is", place(frame)),
            Some(former) => format!("{part}: {}, it was {}", place(frame), place(former)),
            None => format!("{part}: {}", place(frame)),
        });
    }
    lines.extend(others.map(|other| format!("the same first frame for {}", label(other))));
    lines
}
