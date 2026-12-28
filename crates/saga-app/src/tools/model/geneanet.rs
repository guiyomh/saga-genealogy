//! The people and the images of "Add the images from Geneanet".

use std::collections::HashSet;
use std::sync::Arc;

use saga_calc::tool::geneanet::{Candidate, PlannedImage, PlannedPerson, Recording};
use saga_usecases::geneanet::Choice;

/// A row of the screen: a person seen on Geneanet, someone of the tree they may be, or one of their images (its rank in [`Candidate::images`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneanetRow {
    Person(usize),
    Candidate(usize, usize),
    Image(usize, usize),
}

/// The people of a recording and their images, who each is in the tree, and the images ticked. Only what is sure is ticked at first.
#[derive(Debug, Clone, PartialEq)]
pub struct GeneanetModel {
    pub recording: Arc<Recording>,
    pub people: Vec<PlannedPerson>,
    /// Who each person is: a rank in their candidates.
    chosen: Vec<Option<usize>>,
    /// The images ticked: the person, and the image's rank in the recording.
    ticked: HashSet<(usize, usize)>,
}

impl GeneanetModel {
    pub fn new(recording: Arc<Recording>, people: Vec<PlannedPerson>) -> Self {
        let mut model = GeneanetModel {
            recording,
            chosen: vec![None; people.len()],
            people,
            ticked: HashSet::new(),
        };
        for p in 0..model.people.len() {
            if model.people[p].sure {
                model.choose(p, 0);
            }
        }
        model
    }

    /// The plan made again after a change of the tree, with the people the user chose and the ticks they took away.
    pub fn refreshed(&self, people: Vec<PlannedPerson>) -> Self {
        let mut model = GeneanetModel::new(self.recording.clone(), people);
        for p in 0..model.people.len().min(self.people.len()) {
            let Some(before) = self.candidate(p) else {
                continue;
            };
            let candidates = &model.people[p].candidates;
            if let Some(c) = candidates.iter().position(|c| c.person == before.person) {
                model.choose(p, c);
                let ticked = &self.ticked;
                model
                    .ticked
                    .retain(|key| key.0 != p || ticked.contains(key));
            }
        }
        model
    }

    /// Who a person is in the tree, once it is known.
    pub fn candidate(&self, person: usize) -> Option<&Candidate> {
        self.people[person].candidates.get(self.chosen[person]?)
    }

    pub fn is_chosen(&self, person: usize, candidate: usize) -> bool {
        self.chosen[person] == Some(candidate)
    }

    /// This person is that one of the tree: tick their images, but not those to look at first (`PlannedImage::is_doubtful`).
    fn choose(&mut self, person: usize, candidate: usize) {
        self.chosen[person] = Some(candidate);
        self.ticked.retain(|(p, _)| *p != person);
        let images = &self.people[person].candidates[candidate].images;
        let open = images.iter().filter(|i| i.is_open() && !i.is_doubtful());
        self.ticked.extend(open.map(|i| (person, i.image)));
    }

    fn image(&self, person: usize, image: usize) -> Option<&PlannedImage> {
        self.candidate(person)?.images.get(image)
    }

    pub fn ticked(&self, person: usize, image: usize) -> bool {
        self.image(person, image)
            .is_some_and(|i| self.ticked.contains(&(person, i.image)))
    }

    /// Whether every image of a person that can be added is ticked.
    pub fn person_ticked(&self, person: usize) -> bool {
        let Some(candidate) = self.candidate(person) else {
            return false;
        };
        let mut open = candidate.images.iter().filter(|i| i.is_open()).peekable();
        open.peek().is_some() && open.all(|i| self.ticked.contains(&(person, i.image)))
    }

    pub fn toggle(&mut self, row: GeneanetRow) {
        match row {
            GeneanetRow::Person(p) => {
                let on = !self.person_ticked(p);
                let Some(candidate) = self.candidate(p) else {
                    return;
                };
                let open = candidate.images.iter().filter(|i| i.is_open());
                let keys: Vec<_> = open.map(|i| (p, i.image)).collect();
                for key in keys {
                    if on {
                        self.ticked.insert(key);
                    } else {
                        self.ticked.remove(&key);
                    }
                }
            }
            GeneanetRow::Candidate(p, c) if self.is_chosen(p, c) => {
                self.chosen[p] = None;
                self.ticked.retain(|(person, _)| *person != p);
            }
            GeneanetRow::Candidate(p, c) => self.choose(p, c),
            GeneanetRow::Image(p, i) => {
                let Some(image) = self.image(p, i).filter(|i| i.is_open()) else {
                    return;
                };
                let key = (p, image.image);
                if !self.ticked.remove(&key) {
                    self.ticked.insert(key);
                }
            }
        }
    }

    /// The people to choose first, then those found, then those the tree does not have.
    pub fn rows(&self) -> Vec<GeneanetRow> {
        let mut order: Vec<usize> = (0..self.people.len()).collect();
        order.sort_by_key(|p| {
            let person = &self.people[*p];
            (person.candidates.is_empty(), person.sure)
        });
        let mut rows = Vec::new();
        for p in order {
            rows.push(GeneanetRow::Person(p));
            if !self.people[p].sure {
                let count = self.people[p].candidates.len();
                rows.extend((0..count).map(|c| GeneanetRow::Candidate(p, c)));
            }
            if let Some(candidate) = self.candidate(p) {
                rows.extend((0..candidate.images.len()).map(|i| GeneanetRow::Image(p, i)));
            }
        }
        rows
    }

    /// The people found, those to choose, and those the tree does not have.
    pub fn counts(&self) -> (usize, usize, usize) {
        let found = self.chosen.iter().flatten().count();
        let missing = self.people.iter().filter(|p| p.candidates.is_empty());
        let missing = missing.count();
        (found, self.people.len() - found - missing, missing)
    }

    /// What Add does: the images ticked.
    pub fn choices(&self) -> Vec<Choice> {
        let mut choices = Vec::new();
        for (p, person) in self.people.iter().enumerate() {
            let Some(candidate) = self.candidate(p) else {
                continue;
            };
            let images = candidate.images.iter();
            let ticked = images.filter(|i| self.ticked.contains(&(p, i.image)));
            choices.extend(ticked.map(|image| Choice {
                seen: person.seen,
                person: candidate.person.clone(),
                image: image.clone(),
            }));
        }
        choices
    }
}
