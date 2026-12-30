//! The photos one may choose as the portrait of a person, and the square frame drawn on a photo.

use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::eventbase::EventBase;
use saga_model::mediaref::{MediaRef, Rect};
use saga_model::person::Person;
use saga_usecases::media::valid_rectangle;
use saga_usecases::media_names::MediaNames;

use crate::records::lines::{MediaLine, is_image, media_line};

/// The most photos a search shows.
const MOST: usize = 12;
/// The least of the shorter side a frame takes, in percent.
pub const SMALLEST: f32 = 10.;

/// A photo of the tree, to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoLine {
    /// The media, with the region of the person on it.
    pub line: MediaLine,
    /// What it shows, as the Media screen says it.
    pub name: String,
    pub note: String,
}

fn photo_line(db: &DbGeneric, names: &MediaNames, media_ref: &MediaRef) -> Option<PhotoLine> {
    let line = media_line(db, media_ref).filter(is_image)?;
    if saga_calc::portrait::is_record(db, &line.handle) {
        return None;
    }
    let named = names.name(&db.get_media_from_handle(&line.handle).ok()?);
    Some(PhotoLine {
        line,
        name: named.name,
        note: named.note,
    })
}

/// The photos of a person: theirs, then those of their events and of their unions, each once; the images of records are left out.
pub fn photos_of(db: &DbGeneric, person: &Person) -> Vec<PhotoLine> {
    let names = MediaNames::of(db);
    let mut refs: Vec<MediaRef> = person.media_list.clone();
    let events = person.get_event_ref_list().iter();
    for event in events.filter_map(|r| db.get_event_from_handle(r.r#ref.as_ref()?).ok()) {
        refs.extend(event.media_list);
    }
    for handle in &person.family_list {
        let Ok(family) = db.get_family_from_handle(handle) else {
            continue;
        };
        refs.extend(family.media_list.iter().cloned());
        let events = family.get_event_ref_list().iter();
        for event in events.filter_map(|r| db.get_event_from_handle(r.r#ref.as_ref()?).ok()) {
            refs.extend(event.media_list);
        }
    }
    // The region of an event or of a union on a photo is not the one of the person.
    for media_ref in refs.iter_mut().skip(person.media_list.len()) {
        media_ref.set_rectangle(None);
    }
    let mut seen: Vec<Handle> = Vec::new();
    refs.iter()
        .filter(|r| {
            let new = r.r#ref.as_ref().is_some_and(|h| !seen.contains(h));
            seen.extend(r.r#ref.clone().filter(|_| new));
            new
        })
        .filter_map(|r| photo_line(db, &names, r))
        .collect()
}

/// The photos of the tree whose name has every word of `query`; none without a word.
pub fn search(db: &DbGeneric, query: &str) -> Vec<PhotoLine> {
    let query = crate::i18n::fold(query.trim());
    if query.is_empty() {
        return Vec::new();
    }
    let names = MediaNames::of(db);
    db.iter_media()
        .filter_map(Result::ok)
        .filter_map(|media| {
            let mut media_ref = MediaRef::new();
            media_ref.r#ref = media.handle;
            let photo = photo_line(db, &names, &media_ref)?;
            let text = format!("{} {} {}", photo.name, photo.note, photo.line.title);
            let text = crate::i18n::fold(&text);
            query
                .split_whitespace()
                .all(|word| text.contains(word))
                .then_some(photo)
        })
        .take(MOST)
        .collect()
}

/// A square frame on a picture, in its pixels: its corner and its side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub side: f32,
    /// The width and the height of the picture.
    picture: (f32, f32),
}

impl Frame {
    /// The frame of a region, squared around its middle; without one, in the upper middle, where a face often is.
    pub fn new(picture: (f32, f32), rect: Option<Rect>) -> Self {
        let shorter = picture.0.min(picture.1);
        let (x, y, side) = match valid_rectangle(rect) {
            Some(rect) => {
                let [left, top, right, bottom] = rect.map(|p| p as f32 / 100.);
                let (width, height) = ((right - left) * picture.0, (bottom - top) * picture.1);
                let side = width.max(height);
                let middle = (left * picture.0 + width / 2., top * picture.1 + height / 2.);
                (middle.0 - side / 2., middle.1 - side / 2., side)
            }
            None => {
                let side = shorter * 0.6;
                ((picture.0 - side) / 2., (picture.1 - side) / 4., side)
            }
        };
        Frame {
            x,
            y,
            side,
            picture,
        }
        .kept()
    }

    /// The same, inside the picture.
    fn kept(mut self) -> Self {
        let shorter = self.picture.0.min(self.picture.1);
        self.side = self.side.clamp(shorter * SMALLEST / 100., shorter);
        self.x = self.x.clamp(0., self.picture.0 - self.side);
        self.y = self.y.clamp(0., self.picture.1 - self.side);
        self
    }

    pub fn moved(self, x: f32, y: f32) -> Self {
        Frame {
            x: self.x + x,
            y: self.y + y,
            ..self
        }
        .kept()
    }

    /// The side, in percent of the shorter side of the picture.
    pub fn percent(self) -> f32 {
        self.side / self.picture.0.min(self.picture.1) * 100.
    }

    /// The same middle, with another side.
    pub fn resized(self, percent: f32) -> Self {
        let side = self.picture.0.min(self.picture.1) * percent / 100.;
        let by = (self.side - side) / 2.;
        Frame {
            x: self.x + by,
            y: self.y + by,
            side,
            ..self
        }
        .kept()
    }

    /// The region, in percent of the picture as the tree keeps it; at least one percent each way, for a picture much longer than wide.
    pub fn rect(self) -> Rect {
        let percent = |at: f32, of: f32| (at / of * 100.).round() as i32;
        let left = percent(self.x, self.picture.0).min(99);
        let top = percent(self.y, self.picture.1).min(99);
        [
            left,
            top,
            percent(self.x + self.side, self.picture.0).max(left + 1),
            percent(self.y + self.side, self.picture.1).max(top + 1),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_stays_square_and_inside_the_picture() {
        let frame = Frame::new((900., 600.), Some([48, 29, 81, 79]));
        assert_eq!(frame.side, 300.);
        assert_eq!(frame.moved(5000., -5000.).rect(), [67, 0, 100, 50]);
        let whole = frame.resized(100.);
        assert_eq!((whole.y, whole.side), (0., 600.));
        assert_eq!(whole.percent(), 100.);
        assert_eq!(frame.resized(0.).percent(), SMALLEST);
    }

    #[test]
    fn a_region_that_is_not_square_is_squared_around_its_middle() {
        // 100 by 300 pixels, in the middle of the picture.
        let frame = Frame::new((1000., 1000.), Some([45, 35, 55, 65]));
        assert_eq!(frame.rect(), [35, 35, 65, 65]);
        // One wider than the picture is high cannot be.
        let wide = Frame::new((1000., 400.), Some([0, 0, 100, 50]));
        assert_eq!(wide.side, 400.);
    }

    #[test]
    fn without_a_region_the_frame_starts_above_the_middle() {
        assert_eq!(Frame::new((500., 1000.), None).rect(), [20, 18, 80, 48]);
    }

    #[test]
    fn the_smallest_frame_is_a_region() {
        let rect = Frame::new((300., 5000.), None).resized(SMALLEST).rect();
        assert!(rect[2] > rect[0] && rect[3] > rect[1], "{rect:?}");
    }
}
