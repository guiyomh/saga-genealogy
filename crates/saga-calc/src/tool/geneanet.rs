//! "Import a trace": the people and the images that Saga's browser extension (`extension/geneanet/`) recorded from a tree on Geneanet, a Saga addition (`port/notes.md`, M9).
//!
//! Geneanet's GEDCOM export names one image per person at most, and its export of images does not say who is on which. The extension writes a tar archive: `geneanet.json`, which says so, and the images. [`Recording::read`] reads it; [`plan`] finds each person in the tree and says where each image would go, and writes nothing. `saga_usecases::trace` adds what the user chose.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use saga_db::file::md5_hex;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::name::Name;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;
use serde_json::Value;

use super::comparetrees::first_record;
use super::duplicaterecords::RecordKind;
use super::normalizeplaces::key;
use crate::dbread::ReadDb;
use crate::utils_db::{get_birth_or_fallback, get_death_or_fallback};

/// `FORMAT` and `VERSION` of `extension/geneanet/lib.js`.
const FORMAT: &str = "saga-geneanet";
const VERSION: u64 = 1;

/// The images Saga takes from a recording, by the extension of their file.
const EXTENSIONS: [&str; 7] = ["jpg", "png", "gif", "webp", "tif", "bmp", "pdf"];

/// Year, month and day; 0 for what is not known.
pub type Day = (i64, i64, i64);

/// Why a file cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// It is not a file of the extension.
    NotARecording,
    /// It is one, cut short or damaged.
    Damaged,
    /// A more recent version of the extension wrote it.
    TooRecent,
}

/// A person named by another: a parent or a spouse.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Relative {
    given: String,
    surname: String,
}

/// An image of a person on Geneanet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenImage {
    /// What tells it from the others: an image can be on several people.
    pub id: String,
    /// The image of a record (Geneanet's "acte"), not a photo.
    pub record: bool,
    pub title: String,
    pub date: Option<Day>,
    pub url: String,
    /// Its file in the archive, when the extension could download it.
    pub file: Option<String>,
}

/// A person the user looked at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenPerson {
    pub given: String,
    pub surname: String,
    pub birth: Option<Day>,
    pub death: Option<Day>,
    father: Option<Relative>,
    mother: Option<Relative>,
    spouses: Vec<Relative>,
    /// The address of their main image.
    portrait: Option<String>,
    pub images: Vec<SeenImage>,
}

impl SeenPerson {
    pub fn name(&self) -> String {
        format!("{} {}", self.given, self.surname).trim().to_owned()
    }

    /// The image that shows them best: their portrait, else a photo, else a record.
    pub fn main_image(&self) -> Option<&SeenImage> {
        let is_portrait = |image: &SeenImage| {
            let at = self.portrait.as_deref();
            at.is_some_and(|at| same_image(at, &image.url))
        };
        let images = self.images.iter().filter(|image| image.file.is_some());
        images.min_by_key(|image| (!is_portrait(image), image.record))
    }
}

/// A file of the extension.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Recording {
    pub people: Vec<SeenPerson>,
    /// The description of the recording, which `super::geneanet_tree` reads for the rest of what the pages said; its people are those of `people`, in the same order.
    pub(super) about: Value,
    bytes: Vec<u8>,
    files: HashMap<String, Range<usize>>,
    /// The MD5 of each image file, as the media objects keep it.
    checksums: HashMap<String, String>,
}

/// The files of a tar archive: their names, and where they are in it.
fn tar_files(bytes: &[u8]) -> Option<HashMap<String, Range<usize>>> {
    let mut files = HashMap::new();
    let mut at = 0;
    while let Some(header) = bytes.get(at..at + 512) {
        if header.iter().all(|b| *b == 0) {
            break;
        }
        if &header[257..262] != b"ustar" {
            return None;
        }
        let text = |range: Range<usize>| {
            let field = &header[range];
            let end = field.iter().position(|b| *b == 0).unwrap_or(field.len());
            std::str::from_utf8(&field[..end]).ok()
        };
        let size = usize::from_str_radix(text(124..136)?.trim(), 8).ok()?;
        let start = at + 512;
        let end = start.checked_add(size).filter(|end| *end <= bytes.len())?;
        files.insert(text(0..100)?.to_owned(), start..end);
        at = start + size.div_ceil(512) * 512;
    }
    Some(files)
}

fn day(value: &Value) -> Option<Day> {
    let mut parts = value.as_str()?.splitn(3, '-').map(str::parse::<i64>);
    let mut next = || parts.next()?.ok();
    Some((next()?, next()?, next()?)).filter(|(year, ..)| *year != 0)
}

pub(super) fn string(value: &Value, name: &str) -> String {
    value[name].as_str().unwrap_or_default().trim().to_owned()
}

fn relative(value: &Value) -> Option<Relative> {
    value.is_object().then(|| Relative {
        given: string(value, "p"),
        surname: string(value, "n"),
    })
}

pub(super) fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

impl Recording {
    /// Read a file of the extension.
    pub fn read(bytes: Vec<u8>) -> Result<Self, ReadError> {
        if bytes.get(257..262) != Some(b"ustar") {
            return Err(ReadError::NotARecording);
        }
        let files = tar_files(&bytes).ok_or(ReadError::Damaged)?;
        let about = files.get("geneanet.json").ok_or(ReadError::NotARecording)?;
        let about: Value =
            serde_json::from_slice(&bytes[about.clone()]).map_err(|_| ReadError::Damaged)?;
        if about["format"] != FORMAT {
            return Err(ReadError::NotARecording);
        }
        if about["version"].as_u64().is_none_or(|v| v > VERSION) {
            return Err(ReadError::TooRecent);
        }
        let image = |value: &Value| SeenImage {
            id: string(value, "id"),
            record: value["type"] == "acte",
            title: string(value, "title"),
            date: day(&value["date"]),
            url: string(value, "url"),
            file: value["file"]
                .as_str()
                .filter(|name| files.contains_key(*name) && extension(name).is_some())
                .map(str::to_owned),
        };
        let people = list(&about["people"])
            .iter()
            .map(|value| SeenPerson {
                given: string(value, "firstname"),
                surname: string(value, "lastname"),
                birth: day(&value["birth"]),
                death: day(&value["death"]),
                father: relative(&value["father"]),
                mother: relative(&value["mother"]),
                spouses: list(&value["spouses"])
                    .iter()
                    .filter_map(relative)
                    .collect(),
                portrait: value["portrait"].as_str().map(str::to_owned),
                images: list(&value["media"]).iter().map(image).collect(),
            })
            .collect();
        let checksums = files
            .iter()
            .filter(|(name, _)| extension(name).is_some())
            .map(|(name, range)| (name.clone(), md5_hex(&bytes[range.clone()])))
            .collect();
        Ok(Recording {
            people,
            about,
            bytes,
            files,
            checksums,
        })
    }

    /// Whether it says what the pages do of the people: an extension older than 0.2.0 kept only the images.
    pub fn has_facts(&self) -> bool {
        let people = list(&self.about["people"]);
        people.iter().all(|person| person["events"].is_array())
    }

    /// Whether the user asked for the relatives of the person too.
    pub fn with_family(&self) -> bool {
        self.about["family"] != false
    }

    /// The bytes of an image, and the extension of its file.
    pub fn image(&self, image: &SeenImage) -> Option<(&[u8], &'static str)> {
        let name = image.file.as_deref()?;
        let bytes = self.bytes.get(self.files.get(name)?.clone())?;
        Some((bytes, extension(name)?))
    }

    /// The checksum of an image's file.
    pub fn checksum(&self, image: &SeenImage) -> Option<&str> {
        self.checksums
            .get(image.file.as_deref()?)
            .map(String::as_str)
    }
}

fn extension(name: &str) -> Option<&'static str> {
    let (_, end) = name.rsplit_once('.')?;
    EXTENSIONS.into_iter().find(|e| *e == end)
}

/// The folder of an address, without its scheme, and its file's name without what follows `?`.
fn address(url: &str) -> Option<(&str, &str)> {
    let url = url.split(['?', '#']).next()?;
    url.split_once("://")?.1.rsplit_once('/')
}

/// Whether two addresses of Geneanet are the same image: a photo is a folder, which holds it in several sizes; a portrait cut out of it is in that folder too, under a number.
fn same_image(one: &str, other: &str) -> bool {
    let (Some((folder, name)), Some((other_folder, other_name))) = (address(one), address(other))
    else {
        return false;
    };
    let whole = |name: &str| {
        let stem = name.split('.').next().unwrap_or_default();
        ["normal", "medium", "small", "thumb"].contains(&stem.to_lowercase().as_str())
    };
    folder.contains("geneanet.org/")
        && folder == other_folder
        && (name == other_name || (whole(name) && whole(other_name)))
}

/// Where an image goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// The person's own media.
    Person,
    /// The record of an event: the media of its first citation, those of the event when it has none.
    Event {
        event: Handle,
        /// What the event is, in the user's language.
        kind: String,
        citation: Option<Handle>,
    },
}

/// What adding an image does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// A new media object.
    Add,
    /// The tree has a media object at an address of this image, on the web or downloaded in a small size: this file takes its place.
    Replace(Handle),
    /// The tree has this image, elsewhere: it is linked here too.
    Link(Handle),
    /// Nothing: the image is there already.
    Nothing,
    /// Nothing: the extension could not download it.
    NoFile,
}

/// An image, and where it goes if its person is the one chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedImage {
    /// Its rank among the images of the person seen.
    pub image: usize,
    pub place: Place,
    pub action: Action,
    /// The record has another image already, perhaps from the archives.
    pub other_image: bool,
    /// The event is the only one of that kind, and Geneanet gives the record another year.
    pub other_date: bool,
}

impl PlannedImage {
    /// Whether there is something to do.
    pub fn is_open(&self) -> bool {
        !matches!(self.action, Action::Nothing | Action::NoFile)
    }

    /// Whether the user should look at it before it is added.
    pub fn is_doubtful(&self) -> bool {
        self.other_image || self.other_date
    }
}

/// A person of the tree who may be the one seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub person: Handle,
    pub saga_id: String,
    pub name: String,
    /// The years of birth and death, 0 when not known.
    pub years: (i64, i64),
    pub images: Vec<PlannedImage>,
}

/// A person seen, and who they are in the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedPerson {
    /// Their rank in [`Recording::people`].
    pub seen: usize,
    /// The people of that name whom nothing excludes; all of them when something excludes each.
    pub candidates: Vec<Candidate>,
    /// One candidate only, whose dates or family do not say otherwise.
    pub sure: bool,
}

pub(super) fn names(person: &Person) -> impl Iterator<Item = &Name> {
    std::iter::once(&person.primary_name).chain(&person.alternate_names)
}

pub(super) fn name_key(name: &Name) -> String {
    key(&format!("{} {}", name.first_name, name.get_surname()))
}

fn bears(db: &dyn ReadDb, person: Option<&Handle>, relative: &Relative) -> bool {
    let wanted = key(&format!("{} {}", relative.given, relative.surname));
    person
        .and_then(|h| db.get_person_from_handle(h).ok())
        .is_some_and(|p| names(&p).any(|n| name_key(n) == wanted))
}

/// The years of birth and death, 0 when not known.
pub fn years(db: &dyn ReadDb, person: &Person) -> (i64, i64) {
    let birth = get_birth_or_fallback(db, person, None).ok().flatten();
    let death = get_death_or_fallback(db, person, None).ok().flatten();
    let year = |found: Option<crate::utils_db::FallbackEvent>| {
        found.map_or(0, |f| saga_date::civil_year(&f.event.date))
    };
    (year(birth), year(death))
}

/// How much the dates and the family of a person of that name agree with the person seen; `None` when a date excludes them.
fn agreement(db: &dyn ReadDb, seen: &SeenPerson, person: &Person) -> Option<usize> {
    let mut score = 0;
    let (birth, death) = years(db, person);
    for (known, year) in [(seen.birth, birth), (seen.death, death)] {
        let known = known.map_or(0, |(y, ..)| y);
        if known != 0 && year != 0 {
            match (known - year).abs() {
                0 => score += 2,
                // An approximate date, or a baptism for a birth.
                1 | 2 => {}
                _ => return None,
            }
        }
    }
    if let Some(family) = person
        .get_main_parents_family_handle()
        .and_then(|h| db.get_family_from_handle(h).ok())
    {
        for (relative, parent) in [
            (&seen.father, &family.father_handle),
            (&seen.mother, &family.mother_handle),
        ] {
            let same = |r: &Relative| bears(db, parent.as_ref(), r);
            score += usize::from(relative.as_ref().is_some_and(same));
        }
    }
    let married = person
        .get_family_handle_list()
        .iter()
        .filter_map(|h| db.get_family_from_handle(h).ok())
        .flat_map(|f| [f.father_handle, f.mother_handle])
        .flatten()
        .any(|h| {
            Some(&h) != person.handle.as_ref()
                && seen.spouses.iter().any(|s| bears(db, Some(&h), s))
        });
    Some(score + usize::from(married))
}

/// The kind of record a title names, in the languages of Geneanet most used: "Acte de naissance", "Birth record"…
pub(super) fn record_kind(title: &str) -> Option<RecordKind> {
    let title = key(title);
    let says = |words: &[&str]| words.iter().any(|w| title.contains(w));
    if says(&["naissance", "bapteme", "birth", "baptism"]) {
        Some(RecordKind::Birth)
    } else if says(&["mariage", "marriage"]) {
        Some(RecordKind::Marriage)
    } else if says(&["deces", "inhumation", "sepulture", "death", "burial"]) {
        Some(RecordKind::Death)
    } else {
        None
    }
}

/// How close an event is to a record, 0 being the closest; `None` when it is another's.
fn distance(event: &Event, image: &SeenImage) -> Option<u8> {
    let kind = RecordKind::of(event.r#type.value());
    let wanted = record_kind(&image.title);
    if wanted.is_some_and(|w| w != kind) {
        return None;
    }
    let (year, month, day) = event.date.get_ymd();
    match image.date {
        Some(date) if date == (year, month, day) => Some(0),
        // Without a kind, only the whole date tells the event.
        _ if wanted.is_none() => None,
        Some((y, ..)) if y == year => Some(1),
        // A burial or a baptism the day after New Year's Eve.
        Some((y, ..)) if (y - year).abs() == 1 => Some(2),
        Some(_) if year == 0 => Some(3),
        Some(_) => None,
        None => Some(3),
    }
}

/// The event a record belongs to, and whether its year is another: a year typed wrong on Geneanet does not hide the only birth, marriage or death.
fn event_of<'e>(events: &'e [Event], image: &SeenImage) -> Option<(&'e Event, bool)> {
    let close = events
        .iter()
        .filter_map(|e| Some((distance(e, image)?, e)))
        .min_by_key(|(distance, _)| *distance);
    if let Some((_, event)) = close {
        return Some((event, false));
    }
    let wanted = record_kind(&image.title)?;
    let mut same = events
        .iter()
        .filter(|e| RecordKind::of(e.r#type.value()) == wanted);
    same.next()
        .filter(|_| same.next().is_none())
        .map(|e| (e, true))
}

/// The events of a person and of their marriages.
fn events(db: &dyn ReadDb, person: &Person) -> Vec<Event> {
    let families = person
        .get_family_handle_list()
        .iter()
        .filter_map(|h| db.get_family_from_handle(h).ok());
    let refs = person
        .event_ref_list
        .iter()
        .cloned()
        .chain(families.flat_map(|f| f.event_ref_list));
    refs.filter_map(|r| db.get_event_from_handle(r.r#ref.as_deref()?).ok())
        .collect()
}

/// The images of the tree, by what tells them.
struct Known {
    by_checksum: HashMap<String, Vec<Handle>>,
    /// The media at Geneanet, by handle.
    at_geneanet: Vec<(String, Handle)>,
}

impl Known {
    fn of(db: &dyn ReadDb) -> Self {
        let mut known = Known {
            by_checksum: HashMap::new(),
            at_geneanet: Vec::new(),
        };
        for media in db.iter_media().filter_map(Result::ok) {
            let Some(handle) = media.handle.clone() else {
                continue;
            };
            known.at_geneanet.extend(
                addresses(&media)
                    .filter(|url| url.contains("geneanet.org/"))
                    .map(|url| (url.to_owned(), handle.clone())),
            );
            if !media.checksum.is_empty() {
                known
                    .by_checksum
                    .entry(media.checksum)
                    .or_default()
                    .push(handle);
            }
        }
        known
    }
}

/// The addresses of a media object: its path, and those its attributes keep once a file took its place ("Web address").
pub(super) fn addresses(media: &Media) -> impl Iterator<Item = &str> {
    std::iter::once(media.path.as_str())
        .chain(media.attribute_list.iter().map(|a| a.value.as_str()))
        .filter(|text| crate::remotemedia::is_remote(text))
}

/// The media of an image's place.
fn media_at(db: &dyn ReadDb, person: &Person, place: &Place) -> Vec<Handle> {
    let list = |media: &[saga_model::mediaref::MediaRef]| {
        media.iter().filter_map(|r| r.r#ref.clone()).collect()
    };
    match place {
        Place::Person => list(person.get_media_list()),
        Place::Event {
            event, citation, ..
        } => {
            let mut found: Vec<Handle> = db
                .get_event_from_handle(event)
                .map(|e| list(e.get_media_list()))
                .unwrap_or_default();
            // The image may be on another citation of the event, or one the user chose.
            let of_event = db.get_event_from_handle(event).ok();
            let citations = of_event.map(|e| e.citation_list).unwrap_or_default();
            for handle in citations.iter().chain(citation) {
                if let Ok(citation) = db.get_citation_from_handle(handle) {
                    found.extend(list(Citation::get_media_list(&citation)));
                }
            }
            found
        }
    }
}

fn planned(
    db: &dyn ReadDb,
    recording: &Recording,
    seen: &SeenPerson,
    person: &Person,
    known: &Known,
) -> Vec<PlannedImage> {
    let events = events(db, person);
    let mut images: Vec<PlannedImage> = seen
        .images
        .iter()
        .enumerate()
        .map(|(index, image)| {
            let event = image.record.then(|| event_of(&events, image)).flatten();
            let place = match event {
                Some((event, _)) => Place::Event {
                    event: event.handle.clone().unwrap_or_default(),
                    kind: event.r#type.to_string(),
                    citation: first_record(db, &event.citation_list),
                },
                None => Place::Person,
            };
            let there = media_at(db, person, &place);
            let mut other_image = false;
            // Of the media objects that are this image, the one of this place first.
            let best = |found: Vec<&Handle>| {
                let here = found.iter().find(|h| there.contains(h));
                here.or(found.first()).map(|h| (*h).clone())
            };
            let action = match recording.checksum(image) {
                None => Action::NoFile,
                Some(checksum) => {
                    let same = best(
                        known
                            .by_checksum
                            .get(checksum)
                            .into_iter()
                            .flatten()
                            .collect(),
                    );
                    let at = known.at_geneanet.iter();
                    let at = at.filter(|(url, _)| same_image(url, &image.url));
                    match (same, best(at.map(|(_, handle)| handle).collect())) {
                        (Some(handle), _) if there.contains(&handle) => Action::Nothing,
                        (_, Some(handle)) if there.contains(&handle) => Action::Replace(handle),
                        (Some(handle), _) => Action::Link(handle),
                        (None, Some(handle)) => Action::Replace(handle),
                        (None, None) => Action::Add,
                    }
                }
            };
            if place != Place::Person && matches!(action, Action::Add | Action::Link(_)) {
                other_image = !there.is_empty();
            }
            PlannedImage {
                image: index,
                place,
                action,
                other_image,
                other_date: event.is_some_and(|(_, other)| other),
            }
        })
        .collect();
    // The first media of a person is their portrait.
    let portrait = |p: &PlannedImage| {
        let url = &seen.images[p.image].url;
        seen.portrait
            .as_deref()
            .is_some_and(|at| same_image(at, url))
    };
    images.sort_by_key(|p| !portrait(p));
    images
}

/// How many images of the first person of a recording the tree has, for the person of the tree they are: the image itself, known by its address, or any image of the same record.
pub fn images_there(db: &dyn ReadDb, recording: &Recording, person: &Handle) -> usize {
    let (Some(seen), Ok(person)) = (recording.people.first(), db.get_person_from_handle(person))
    else {
        return 0;
    };
    let (events, known) = (events(db, &person), Known::of(db));
    let is_there = |image: &&SeenImage| {
        let event = image.record.then(|| event_of(&events, image)).flatten();
        let has_record = event.is_some_and(|(event, _)| {
            let place = Place::Event {
                event: event.handle.clone().unwrap_or_default(),
                kind: String::new(),
                citation: None,
            };
            !media_at(db, &person, &place).is_empty()
        });
        let mut at = known.at_geneanet.iter();
        has_record || at.any(|(url, _)| same_image(url, &image.url))
    };
    seen.images.iter().filter(is_there).count()
}

/// Where the images of people of a recording go: each is given by their rank in it and by who they are in the tree.
pub fn images_of(
    db: &dyn ReadDb,
    recording: &Recording,
    people: &[(usize, Handle)],
) -> Vec<Vec<PlannedImage>> {
    let known = Known::of(db);
    let of = |(seen, person): &(usize, Handle)| {
        let seen = recording.people.get(*seen)?;
        let person = db.get_person_from_handle(person).ok()?;
        Some(planned(db, recording, seen, &person, &known))
    };
    people.iter().map(|p| of(p).unwrap_or_default()).collect()
}

/// Find the people of a recording in the tree, and where their images go.
pub fn plan(db: &dyn ReadDb, recording: &Recording) -> Vec<PlannedPerson> {
    let known = Known::of(db);
    let wanted: HashSet<String> = recording.people.iter().map(|p| key(&p.name())).collect();
    let mut by_name: HashMap<String, Vec<Person>> = HashMap::new();
    for person in db.iter_people().filter_map(Result::ok) {
        let keys: HashSet<String> = names(&person)
            .map(name_key)
            .filter(|k| wanted.contains(k))
            .collect();
        for name in keys {
            by_name.entry(name).or_default().push(person.clone());
        }
    }
    let none = Vec::new();
    recording
        .people
        .iter()
        .enumerate()
        .map(|(index, seen)| {
            let people = by_name.get(&key(&seen.name())).unwrap_or(&none);
            let mut possible: Vec<(usize, &Person)> = people
                .iter()
                .filter_map(|p| Some((agreement(db, seen, p)?, p)))
                .collect();
            let mut sure = possible.len() == 1;
            if possible.is_empty() {
                possible = people.iter().map(|p| (0, p)).collect();
            } else if possible.len() > 1 {
                possible.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
                if possible[0].0 > possible[1].0 {
                    possible.truncate(1);
                    sure = true;
                }
            }
            let candidates = possible
                .into_iter()
                .filter_map(|(_, person)| {
                    Some(Candidate {
                        person: person.handle.clone()?,
                        saga_id: person.saga_id.clone().unwrap_or_default(),
                        name: crate::display_name::displayer()
                            .display_format(person, Name::FNLN)
                            .unwrap_or_default()
                            .trim()
                            .to_owned(),
                        years: years(db, person),
                        images: planned(db, recording, seen, person, &known),
                    })
                })
                .collect();
            PlannedPerson {
                seen: index,
                candidates,
                sure,
            }
        })
        .collect()
}
