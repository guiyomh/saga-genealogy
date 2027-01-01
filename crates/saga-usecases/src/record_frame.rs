//! The frames drawn on an image, and whose they are: a Saga addition (`port/notes.md`, M9).
//!
//! A record is framed on the reference of its citation to the image and, for its first frame, on that of a person it is about. The window and the AI assistant both ask here which frame is the one of a record, and whom a new one is for.

use saga_calc::ReadDb;
use saga_calc::tool::duplicaterecords::subjects;
use saga_model::baseobj::Handle;
use saga_model::mediaref::{MediaRef, Rect};

use crate::media::{rest_of_record, valid_rectangle};
use crate::transcription::records_on;
use crate::union_record::spouse_on_record;

/// A reference of a person to the image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonFrame {
    pub person: Handle,
    /// The index of the reference in the person's media list.
    pub ref_index: usize,
    pub rect: Option<Rect>,
    /// On the record of their union, the spouse the frame stands for too ([`share_frames`]).
    pub spouse: Option<Handle>,
}

impl PersonFrame {
    fn is_of(&self, person: &Handle) -> bool {
        self.person == *person || self.spouse.as_ref() == Some(person)
    }
}

/// A record the image shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordFrame {
    pub citation: Handle,
    /// The people it names.
    pub people: Vec<Handle>,
    /// Its frame, on the reference of its citation to the image.
    pub frame: Option<Rect>,
    /// The frames of the rest of it on the image (`crate::media::frame_rest`).
    pub rest: Vec<Rect>,
}

/// The frames of an image. The records are found by their place in [`ImageFrames::records`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImageFrames {
    pub people: Vec<PersonFrame>,
    /// In the order of their numbers.
    pub records: Vec<RecordFrame>,
}

/// The frame of the first reference to a media.
pub fn frame_on(references: &[MediaRef], media: &str) -> Option<Rect> {
    let mut references = references.iter();
    let first = references.find(|r| r.r#ref.as_deref() == Some(media))?;
    valid_rectangle(first.get_rectangle())
}

/// The people who refer to an image: one line per reference.
pub fn people_on(db: &dyn ReadDb, media: &str) -> Vec<PersonFrame> {
    let mut people = Vec::new();
    for (_, handle) in db.find_backlink_handles(media, Some(&["Person"])) {
        let Ok(person) = db.get_person_from_handle(&handle) else {
            continue;
        };
        for (ref_index, media_ref) in person.media_list.iter().enumerate() {
            if media_ref.r#ref.as_deref() == Some(media) {
                people.push(PersonFrame {
                    person: handle.clone(),
                    ref_index,
                    rect: valid_rectangle(media_ref.get_rectangle()),
                    spouse: None,
                });
            }
        }
    }
    share_frames(db, media, &mut people);
    people
}

/// The frame drawn for one spouse on the record of their union stands for the other too, unless they have their own (`crate::union_record`): one line for both. Nothing is written in the tree.
fn share_frames(db: &dyn ReadDb, media: &str, people: &mut Vec<PersonFrame>) {
    let mut shared: Vec<Handle> = Vec::new();
    for i in 0..people.len() {
        if people[i].rect.is_none() {
            continue;
        }
        let spouse = spouse_on_record(db, media, &people[i].person).filter(|spouse| {
            !people
                .iter()
                .any(|p| p.rect.is_some() && p.person == *spouse)
        });
        shared.extend(spouse.clone());
        people[i].spouse = spouse;
    }
    people.retain(|p| !shared.contains(&p.person));
}

impl ImageFrames {
    pub fn of(db: &dyn ReadDb, media: &str) -> Self {
        let record = |handle: Handle| {
            let citation = db.get_citation_from_handle(&handle).ok()?;
            let mut people: Vec<Handle> = Vec::new();
            for subject in subjects(db, &handle) {
                for (person, _) in subject.people {
                    if !people.contains(&person) {
                        people.push(person);
                    }
                }
            }
            Some(RecordFrame {
                frame: frame_on(&citation.media_list, media),
                rest: rest_of_record(&citation, media),
                citation: handle,
                people,
            })
        };
        ImageFrames {
            people: people_on(db, media),
            records: records_on(db, media)
                .into_iter()
                .filter_map(record)
                .collect(),
        }
    }

    /// The place of the record of a citation.
    pub fn place_of(&self, citation: &str) -> Option<usize> {
        self.records.iter().position(|r| r.citation == citation)
    }

    /// Whose frame is the one of a record: the place in [`ImageFrames::people`]. The citation says it (`crate::media::save_region`); without that, it is one of the frames of its people that no record has, someone named by two such records having a frame for each, in the order of the records.
    pub fn frame_of(&self, record: usize) -> Option<usize> {
        let asked = self.records.get(record)?;
        let of = |record: &RecordFrame| {
            let frame = record.frame?;
            self.people
                .iter()
                .position(|p| p.rect == Some(frame) && record.people.iter().any(|h| p.is_of(h)))
        };
        if let Some(own) = of(asked) {
            return Some(own);
        }
        let taken: Vec<usize> = self.records.iter().filter_map(of).collect();
        asked.people.iter().find_map(|person| {
            let rank = self.records[..record]
                .iter()
                .filter(|r| r.people.contains(person) && of(r).is_none())
                .count();
            let framed = self
                .people
                .iter()
                .enumerate()
                .filter(|(i, p)| p.rect.is_some() && !taken.contains(i) && p.is_of(person));
            framed.map(|(i, _)| i).nth(rank)
        })
    }

    /// The first frame of a record on this image: that of its person, else that of the record itself.
    pub fn first_frame(&self, record: usize) -> Option<Rect> {
        let own = self.frame_of(record).and_then(|i| self.people[i].rect);
        own.or(self.records.get(record)?.frame)
    }

    /// The frames of a record on this image, in the order they are read.
    pub fn frames_of(&self, record: usize) -> Vec<Rect> {
        let rest = self.records.get(record).into_iter();
        let rest = rest.flat_map(|r| r.rest.iter().copied());
        self.first_frame(record).into_iter().chain(rest).collect()
    }

    /// Whom a new frame for a record is for: a person of the record, on their reference to the image that has no frame, when there is one.
    pub fn target(&self, record: usize) -> Option<(Handle, Option<usize>)> {
        if let Some(i) = self.frame_of(record) {
            let person = &self.people[i];
            return Some((person.person.clone(), Some(person.ref_index)));
        }
        let record = self.records.get(record)?;
        let free = self
            .people
            .iter()
            .find(|p| p.rect.is_none() && record.people.contains(&p.person));
        match free {
            Some(p) => Some((p.person.clone(), Some(p.ref_index))),
            None => Some((record.people.first()?.clone(), None)),
        }
    }
}
