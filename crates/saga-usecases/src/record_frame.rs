//! The frames drawn on an image, and whose they are: a Saga addition (`port/notes.md`, M9).
//!
//! A record is framed on the reference of its citation to the image and, for its first frame, on that of a person it is about. The window and the AI assistant both ask here which frame is the one of a record, and whom a new one is for.

use saga_calc::ReadDb;
use saga_calc::tool::duplicaterecords::subjects;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::{MediaRef, Rect};
use saga_model::person::Person;

use crate::edit::{SaveError, Saved};
use crate::i18n::tr;
use crate::media::{
    add_rest, frame_record, framed_alike, refer, rest_of_record, rest_places, valid_rectangle,
};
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

/// Who takes the first frame of a record when it is drawn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Together {
    /// The people, and their reference to the image that takes it, when there is one: that of the record first, then those of the records that had the same frame.
    pub people: Vec<(Handle, Option<usize>)>,
    /// The citations: that of the record, and those that had the same frame.
    pub citations: Vec<Citation>,
}

/// Who takes the first frame of a record with it, as when it is drawn in the window; `None` when the citation is not a record of the image.
pub fn together(db: &DbGeneric, citation: &str, media: &str) -> Option<Together> {
    let frames = ImageFrames::of(db, media);
    let record = frames.place_of(citation)?;
    let former = frames.first_frame(record);
    let citations = framed_alike(db, media, former, Some(citation));
    let mut people: Vec<_> = frames.target(record).into_iter().collect();
    let alike = citations.iter().filter_map(|c| c.handle.as_deref());
    let alike = alike.filter_map(|c| frames.frame_of(frames.place_of(c)?));
    for person in alike.map(|i| &frames.people[i]) {
        let line = (person.person.clone(), Some(person.ref_index));
        if person.rect == former && !people.contains(&line) {
            people.push(line);
        }
    }
    Some(Together { people, citations })
}

/// Whether writing the frames of a record left the others where they were: those that had its first frame have the new one, and nothing else moves.
fn others_stay(
    before: &ImageFrames,
    after: &ImageFrames,
    citation: &str,
    alike: &[Citation],
) -> bool {
    let first = after.place_of(citation).and_then(|i| after.first_frame(i));
    before.records.iter().enumerate().all(|(i, record)| {
        if record.citation == citation {
            return true;
        }
        let Some(now) = after.place_of(&record.citation) else {
            return false;
        };
        let mut expected = before.frames_of(i);
        let moves = alike
            .iter()
            .any(|c| c.handle.as_ref() == Some(&record.citation));
        if moves && let (Some(frame), Some(first)) = (expected.first_mut(), first) {
            *frame = first;
        }
        after.frames_of(now) == expected
    })
}

/// The people who take a frame, with it on their reference to the image, or on a new one; nothing is written.
fn frame_people(
    db: &DbGeneric,
    media: &str,
    people: &[(Handle, Option<usize>)],
    rect: Option<Rect>,
) -> Result<Vec<Person>, SaveError> {
    let mut changed: Vec<Person> = Vec::new();
    for (handle, index) in people {
        let known = changed
            .iter()
            .position(|p| p.handle.as_ref() == Some(handle));
        let at = match known {
            Some(at) => at,
            None => {
                changed.push(db.get_person_from_handle(handle)?);
                changed.len() - 1
            }
        };
        let person = &mut changed[at];
        match index.and_then(|i| person.media_list_mut().get_mut(i)) {
            Some(media_ref) => media_ref.set_rectangle(rect),
            None => {
                let mut media_ref = refer(media.to_owned());
                media_ref.set_rectangle(rect);
                person.add_media_reference(media_ref);
            }
        }
    }
    Ok(changed)
}

/// Draw again the first frame of a record that names nobody, or take it away without a region: its citation has it, and those that had the same frame, with their people.
pub fn frame_alone(db: &mut DbGeneric, citation: &str, media: &str, rect: Option<Rect>) -> Saved {
    let owner = db.get_citation_from_handle(citation)?;
    let rect = valid_rectangle(rect);
    let Some(mut together) = together(db, citation, media) else {
        return Ok(None);
    };
    let mut people = frame_people(db, media, &together.people, rect)?;
    let msg = tr("Edit Citation (%s)").replace("%s", owner.get_page());
    db.with_txn(&msg, |db, trans| {
        for person in &mut people {
            db.commit_person(person, trans, None);
        }
        for owner in &mut together.citations {
            frame_record(owner, media, rect);
            db.commit_citation(owner, trans, None);
        }
        Ok(Some(msg.clone()))
    })
}

/// Write all the frames of a record on an image, in the order they are read, in one transaction: the first as `crate::media::save_region` does, the next as `crate::media::frame_rest` does. `None`, and nothing is written, when one is no frame, when they are fewer than those the record has, which would take one away, or when the citation is not a record of the image. Refused when the frame of another record would change for it: a person of both, whose frames in the tree do not agree with those of the records.
pub fn save_frames(db: &mut DbGeneric, citation: &str, media: &str, frames: &[Rect]) -> Saved {
    let there = ImageFrames::of(db, media);
    let (Some(record), Some(together)) = (there.place_of(citation), together(db, citation, media))
    else {
        return Ok(None);
    };
    let wrong = frames.iter().any(|f| valid_rectangle(Some(*f)).is_none());
    if wrong || frames.is_empty() || frames.len() < there.frames_of(record).len() {
        return Ok(None);
    }
    // A record whose first frame was taken away still has the next ones: they are drawn again at their place.
    let only_rest =
        there.first_frame(record).is_none() && frames.len() == there.records[record].rest.len();
    let (first, rest) = if only_rest {
        (None, frames)
    } else {
        (frames.first().copied(), &frames[1..])
    };

    let Together {
        people,
        mut citations,
    } = together;
    let mut changed = match first {
        Some(_) => frame_people(db, media, &people, first)?,
        None => Vec::new(),
    };
    let mut msg = String::new();
    for owner in &mut citations {
        if first.is_some() {
            frame_record(owner, media, first);
        }
        if owner.handle.as_deref() == Some(citation) {
            let places = rest_places(owner, media);
            for (i, rect) in rest.iter().enumerate() {
                match places.get(i) {
                    Some(place) => owner.media_list_mut()[*place].set_rectangle(Some(*rect)),
                    None => {
                        add_rest(owner, media, *rect);
                    }
                }
            }
            msg = tr("Edit Citation (%s)").replace("%s", owner.get_page());
        }
    }
    db.with_txn(&msg, |db, trans| {
        for person in &mut changed {
            db.commit_person(person, trans, None);
        }
        for owner in &mut citations {
            db.commit_citation(owner, trans, None);
        }
        if first.is_some()
            && !others_stay(&there, &ImageFrames::of(db, media), citation, &citations)
        {
            return Err(SaveError::Dialog {
                // Read by the assistant, as the refusals of `crate::assistant`.
                title: "The frame of another record of this image would move with this one: the user draws it in Saga.".to_owned(),
                text: String::new(),
            });
        }
        Ok(Some(msg.clone()))
    })
}
