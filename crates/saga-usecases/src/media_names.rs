//! What the media screen calls a media, a Saga addition (`port/notes.md`, M9): who and what it is of, rather than its title, which after an import is often a web address. The rule is the one that names the files ([`crate::media_files`]).

use saga_calc::civil_year;
use saga_calc::remotemedia::is_remote;
use saga_calc::tool::duplicaterecords::{self, subjects};
use saga_calc::tool::recordimagebatch::is_archive;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::media::Media;
use saga_model::surnamebase::SurnameBase;

use crate::delete::{class_label, object_name};
use crate::i18n::tr;
use crate::media::{valid_rectangle, wants_image};
pub use crate::media_files::Kind;
use crate::media_files::{about, of_couple};
use crate::record_image;

/// What a media is called.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaName {
    pub kind: Kind,
    /// "Louis MOREAU", both names for a couple; without anyone, the title, else the name of the file.
    pub name: String,
    /// What it is of: "Birth · 1871", the title of a photo.
    pub note: String,
    /// The surname it is filed under, in capitals; empty without anyone, or without a surname.
    pub surname: String,
    /// The year of the event, else of the media.
    pub year: Option<i64>,
}

/// Gives the media their names, all with the same tag of the records.
pub struct MediaNames<'a> {
    db: &'a DbGeneric,
    record: Option<Handle>,
}

/// Someone: the first name then the surname in capitals, and that surname.
fn person(db: &DbGeneric, handle: &str) -> Option<(String, String)> {
    let person = db.get_person_from_handle(handle).ok()?;
    let name = &person.primary_name;
    let surname = name.get_surname().trim().to_uppercase();
    let whole = format!("{} {surname}", name.get_first_name().trim());
    let whole = whole.trim();
    let whole = if whole.is_empty() {
        tr("Unknown surname")
    } else {
        whole.to_owned()
    };
    Some((whole, surname))
}

/// The end of a path, `/` or `\` between its folders.
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The title the user gave: neither a web address nor the name of the file.
fn own_title(media: &Media) -> Option<&str> {
    let title = media.desc.trim();
    let file = file_name(&media.path);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    (!title.is_empty() && !is_remote(title) && title != file && title != stem).then_some(title)
}

/// "Birth · 1871", without what is not known.
fn joined(what: &str, year: Option<i64>) -> String {
    let year = year.map(|y| y.to_string());
    let parts = [what.to_owned(), year.unwrap_or_default()];
    let parts: Vec<String> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    parts.join(" · ")
}

impl<'a> MediaNames<'a> {
    pub fn of(db: &'a DbGeneric) -> Self {
        MediaNames {
            db,
            record: record_image::record_tag(db),
        }
    }

    pub fn name(&self, media: &Media) -> MediaName {
        let handle = media.handle.as_deref().unwrap_or_default();
        let (kind, subject) = about(self.db, media, handle, self.record.as_ref());
        // The type of an image still on the web may say nothing.
        let kind = match kind {
            Kind::Other if wants_image(&media.path, &media.mime) => Kind::Photo,
            kind => kind,
        };
        let year = subject.as_ref().and_then(|s| s.event.as_ref());
        let year = year.map_or(0, |(_, _, year)| *year);
        let year = [year, civil_year(media.get_date_object())]
            .into_iter()
            .find(|year| *year != 0);
        let people: Vec<(String, String)> = subject.as_ref().map_or_else(Vec::new, |subject| {
            let count = if of_couple(self.db, subject) { 2 } else { 1 };
            let people = subject.people.iter();
            people
                .filter_map(|(h, _)| person(self.db, h))
                .take(count)
                .collect()
        });
        let event = subject.and_then(|s| s.event).map(|(_, name, _)| name);
        let sort = match kind {
            Kind::Record => tr("Record"),
            Kind::Photo => tr("Photo"),
            Kind::Other => tr("Document"),
        };
        let title = own_title(media);
        let Some((_, surname)) = people.first() else {
            let file = media.desc.trim();
            let file = if file.is_empty() || is_remote(file) {
                file_name(&media.path)
            } else {
                file
            };
            let name = match title {
                Some(title) => title.to_owned(),
                None if is_remote(&media.path) => tr("Web image"),
                None => file.to_owned(),
            };
            return MediaName {
                kind,
                name,
                note: joined(&sort, year),
                surname: String::new(),
                year,
            };
        };
        // The title of a record is its source and page, as Saga writes it: the event says more.
        let what = match (kind, event, title) {
            (Kind::Record, Some(event), _) => event,
            (_, _, Some(title)) => title.to_owned(),
            (_, Some(event), _) => event,
            _ => sort,
        };
        let names: Vec<&str> = people.iter().map(|(name, _)| name.as_str()).collect();
        MediaName {
            kind,
            name: names.join(" & "),
            note: match year {
                // "The house in 1912" says it.
                Some(y) if what.contains(&y.to_string()) => what,
                year => joined(&what, year),
            },
            surname: surname.clone(),
            year,
        }
    }
}

/// Someone or something a media illustrates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaUse {
    /// "Louis MOREAU", or the name of the place, the source…
    pub who: String,
    /// "Birth · 1871", "region" for the frame of a person on a photo.
    pub what: String,
    pub target: (ObjKey, Handle),
}

/// Who and what a media illustrates: the people first, those of its events and of the records it is the image of included, each once for each event; then the families without anyone, the places, sources, repositories and notes.
pub fn uses(db: &DbGeneric, media: &str) -> Vec<MediaUse> {
    let mut found: Vec<MediaUse> = Vec::new();
    let mut add = |one: MediaUse| {
        let same =
            |u: &MediaUse| u.target == one.target && (u.what == one.what || one.what.is_empty());
        if !found.iter().any(same) {
            found.push(one);
        }
    };
    let framed = |person: &str| {
        db.get_person_from_handle(person).is_ok_and(|p| {
            let mut own = p.media_list.iter();
            own.any(|r| {
                r.r#ref.as_deref() == Some(media) && valid_rectangle(r.get_rectangle()).is_some()
            })
        })
    };
    let mut others = Vec::new();
    for direct in subjects(db, media) {
        let of = match direct.class.as_str() {
            "Citation" => {
                let of = subjects(db, &direct.handle);
                if of.iter().all(|s| s.people.is_empty()) {
                    others.push((direct.class, direct.handle));
                    continue;
                }
                of
            }
            _ => vec![direct],
        };
        for subject in of {
            if subject.people.is_empty() {
                others.push((subject.class, subject.handle));
                continue;
            }
            for (handle, _) in &subject.people {
                let Some((who, _)) = person(db, handle) else {
                    continue;
                };
                let what = match &subject.event {
                    Some((_, event, year)) => joined(event, Some(*year).filter(|y| *y != 0)),
                    None if subject.class == "Person" && framed(handle) => tr("region"),
                    None => String::new(),
                };
                add(MediaUse {
                    who,
                    what,
                    target: (ObjKey::Person, handle.clone()),
                });
            }
        }
    }
    // Someone with an event, or a frame, is not named once more without.
    for (class, handle) in others {
        let Some(key) = ObjKey::from_class_name(&class) else {
            continue;
        };
        add(MediaUse {
            who: object_name(db, key, &handle),
            what: class_label(key),
            target: (key, handle),
        });
    }
    let named: Vec<(ObjKey, Handle)> = found
        .iter()
        .filter(|u| !u.what.is_empty())
        .map(|u| u.target.clone())
        .collect();
    found.retain(|u| !u.what.is_empty() || !named.contains(&u.target));
    found
}

/// The web page of a media: its own address, the one it was downloaded from, else the one of the record it is the image of; and whether it is on the site of an archive.
pub fn page(db: &DbGeneric, media: &Media) -> Option<(String, bool)> {
    let own = std::iter::once(&media.path).chain(media.attribute_list.iter().map(|a| &a.value));
    let own = own.map(|text| text.trim()).find(|text| is_remote(text));
    let url = own.map(str::to_owned).or_else(|| {
        let handle = media.handle.as_deref()?;
        let records = crate::transcription::records_on(db, handle);
        records.iter().find_map(|record| {
            let citation = db.get_citation_from_handle(record).ok()?;
            duplicaterecords::addresses(db, &citation)
                .into_iter()
                .next()
        })
    })?;
    let archive = is_archive(&url);
    Some((url, archive))
}

/// When a media was added to the tree, in seconds since 1970: what its handle says (`create_id` begins it with the time, in hexadecimal ten thousandths of a second), else its last change.
pub fn added(media: &Media) -> i64 {
    // From October 2025 on, the time takes twelve digits: it begins with 1.
    let of = |handle: &str| {
        let digits = if handle.starts_with('1') { 12 } else { 11 };
        let time = i64::from_str_radix(handle.get(..digits)?, 16).ok()? / 10_000;
        // From 2001, when Gramps began, to one day after the last change.
        (978_307_200..=media.change.saturating_add(86_400))
            .contains(&time)
            .then_some(time)
    };
    media.handle.as_deref().and_then(of).unwrap_or(media.change)
}
