//! The frames of a record to add, on each of its images, and what is said of them.

use std::path::PathBuf;

use saga_model::mediaref::Rect;

use crate::i18n::tr;
use crate::media::document::RecordPart;
use crate::media::record_card::part_names;

/// The frames of a record: for each of its images, those drawn on it, in the order they are read. An image has several when the record goes on over the page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Frames(Vec<Vec<Rect>>);

/// A line of the card: an image that is not framed, or a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub image: usize,
    /// Its place among the frames of its image.
    pub place: usize,
    pub name: String,
    pub what: String,
    pub framed: bool,
}

impl Frames {
    /// The record has images more: they are not framed.
    pub fn add_images(&mut self, count: usize) {
        self.0.resize(self.0.len() + count, Vec::new());
    }

    /// An image is taken off the record.
    pub fn take_out(&mut self, image: usize) {
        if image < self.0.len() {
            self.0.remove(image);
        }
    }

    /// The frames of an image.
    pub fn of(&self, image: usize) -> &[Rect] {
        self.0.get(image).map_or(&[], Vec::as_slice)
    }

    /// Draw a frame again, the one at `place`, or one more after the others; where it is.
    pub fn draw(&mut self, image: usize, place: Option<usize>, rect: Rect) -> usize {
        let Some(frames) = self.0.get_mut(image) else {
            return 0;
        };
        match place.filter(|place| *place < frames.len()) {
            Some(place) => {
                frames[place] = rect;
                place
            }
            None => {
                frames.push(rect);
                frames.len() - 1
            }
        }
    }

    /// Take a frame away.
    pub fn remove(&mut self, image: usize, place: usize) {
        if let Some(frames) = self.0.get_mut(image)
            && place < frames.len()
        {
            frames.remove(place);
        }
    }

    /// Every frame with its image.
    pub fn all(&self) -> Vec<(usize, Rect)> {
        let images = self.0.iter().enumerate();
        images
            .flat_map(|(i, frames)| frames.iter().map(move |rect| (i, *rect)))
            .collect()
    }

    /// The image to frame when the record goes on: the first one without a frame from `shown` on, then before it.
    pub fn next_unframed(&self, shown: usize) -> Option<usize> {
        let count = self.0.len();
        let mut images = (shown..count).chain(0..shown.min(count));
        images.find(|i| self.0[*i].is_empty())
    }

    /// What is said of them beside the page: "1 image framed of 2".
    pub fn said(&self) -> String {
        let images = self.0.len();
        let framed = self.0.iter().filter(|frames| !frames.is_empty()).count();
        let number = |text: String, n: usize| text.replace("%d", &n.to_string());
        match (images, framed) {
            (0, _) => tr("No image"),
            (_, 0) => tr("to be framed"),
            (1, _) if self.0[0].len() > 1 => number(tr("%d frames"), self.0[0].len()),
            (1, _) => tr("1 image framed"),
            _ if framed == images => number(tr("%d images framed"), images),
            (_, 1) => number(tr("1 image framed of %d"), images),
            _ => tr("%1$d images framed of %2$d")
                .replace("%1$d", &framed.to_string())
                .replace("%2$d", &images.to_string()),
        }
    }

    /// The lines of the card, `names` being those of the images.
    pub fn parts(&self, names: &[String]) -> Vec<Part> {
        let mut parts = Vec::new();
        for (image, (name, frames)) in names.iter().zip(&self.0).enumerate() {
            for place in 0..frames.len().max(1) {
                let framed = !frames.is_empty();
                parts.push(Part {
                    image,
                    place,
                    name: match frames.len() {
                        0 | 1 => name.clone(),
                        all => format!("{name} · {}/{all}", place + 1),
                    },
                    what: if framed {
                        tr("framed")
                    } else {
                        tr("to be framed")
                    },
                    framed,
                });
            }
        }
        // The frames of one image are named as on the card of a record that is saved.
        if let [frames] = self.0.as_slice()
            && frames.len() > 1
        {
            let of = |rect: &Rect| RecordPart {
                media: String::new(),
                file: PathBuf::new(),
                name: String::new(),
                area: Some(*rect),
            };
            let named = part_names(&frames.iter().map(of).collect::<Vec<_>>());
            for (part, (name, what)) in parts.iter_mut().zip(named) {
                (part.name, part.what) = (name, what);
            }
        }
        parts
    }

    /// The name of the record on each of its frames: with its place when there are several, "Jean Martin · 1/2".
    pub fn labels(&self, name: &str) -> Vec<String> {
        match self.all().len() {
            1 => vec![name.to_owned()],
            all => (1..=all).map(|i| format!("{name} · {i}/{all}")).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: Rect = [0, 5, 45, 25];
    const RIGHT: Rect = [50, 60, 100, 95];

    fn lines(frames: &Frames, names: &[&str]) -> Vec<String> {
        let names: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
        let parts = frames.parts(&names).into_iter();
        parts.map(|p| format!("{}, {}", p.name, p.what)).collect()
    }

    #[test]
    fn the_frames_of_two_images() {
        let mut frames = Frames::default();
        assert_eq!(frames.said(), "No image");
        frames.add_images(2);
        assert_eq!(frames.said(), "to be framed");
        assert_eq!(frames.draw(0, Some(0), RIGHT), 0);
        assert_eq!(frames.said(), "1 image framed of 2");
        assert_eq!(
            lines(&frames, &["View 5", "View 6"]),
            ["View 5, framed", "View 6, to be framed"]
        );
        assert_eq!(frames.labels("Jean"), ["Jean"]);
        assert_eq!(frames.next_unframed(0), Some(1));
        assert_eq!(frames.draw(1, Some(0), LEFT), 0);
        assert_eq!(frames.said(), "2 images framed");
        assert_eq!(frames.next_unframed(0), None);
        assert_eq!(frames.labels("Jean"), ["Jean · 1/2", "Jean · 2/2"]);
        // Drawn again, it is the same frame.
        assert_eq!(frames.draw(0, Some(0), LEFT), 0);
        assert_eq!(frames.all(), [(0, LEFT), (1, LEFT)]);
        // The first image goes with its frame.
        frames.take_out(0);
        assert_eq!(frames.all(), [(0, LEFT)]);
        assert_eq!(frames.said(), "1 image framed");
    }

    #[test]
    fn the_image_to_frame_next_is_searched_from_the_one_shown() {
        let mut frames = Frames::default();
        frames.add_images(3);
        frames.draw(1, None, LEFT);
        assert_eq!(frames.next_unframed(1), Some(2));
        frames.draw(2, None, LEFT);
        assert_eq!(frames.next_unframed(2), Some(0));
    }

    #[test]
    fn two_frames_on_one_image() {
        let mut frames = Frames::default();
        frames.add_images(1);
        assert_eq!(frames.said(), "to be framed");
        frames.draw(0, None, LEFT);
        assert_eq!(frames.draw(0, None, RIGHT), 1);
        assert_eq!(frames.said(), "2 frames");
        assert_eq!(
            lines(&frames, &["Image 1"]),
            ["Frame 1, left page", "Frame 2, right page"]
        );
        frames.add_images(1);
        assert_eq!(
            lines(&frames, &["Image 1", "Image 2"]),
            [
                "Image 1 · 1/2, framed",
                "Image 1 · 2/2, framed",
                "Image 2, to be framed"
            ]
        );
        frames.remove(0, 0);
        assert_eq!(frames.all(), [(0, RIGHT)]);
    }
}
