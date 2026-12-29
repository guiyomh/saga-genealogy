//! The people of a page: their names, their dates and their photograph, read from the database the report itself reads (private and living people taken out).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameDisplay;
use saga_calc::sagalocale::SagaLocale;
use saga_calc::utils_db::get_participant_from_event;
use saga_chart::scene::Image;
use saga_date::date::{Date, Modifier, Quality};
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::person::Person as Record;
use saga_model::surnamebase::SurnameBase;

use crate::report::reportbase::ReportLocale;
use crate::report::utils::process_media_path_full;

/// An image, with the size of the part of it that is shown.
#[derive(Debug, Clone)]
pub struct Photo {
    pub image: Image,
    /// The size of the whole image, in pixels.
    pub size: (f32, f32),
}

impl Photo {
    pub fn read(path: &str, crop: Option<[i64; 4]>) -> Option<Photo> {
        let mut image = Image::new(std::fs::read(path).ok()?)?;
        image.region = crop
            .map(|c| c.map(|v| v as i32))
            .filter(|[l, t, r, b]| r > l && b > t);
        let (w, h) = image.pixel_size()?;
        Some(Photo {
            image,
            size: (w.max(1) as f32, h.max(1) as f32),
        })
    }

    /// The part shown: its left, top, width and height, in pixels.
    pub fn shown(&self) -> (f32, f32, f32, f32) {
        let (w, h) = self.size;
        match self.image.region {
            Some(region) => {
                let [l, t, r, b] = region.map(|v| v as f32 / 100.0);
                (l * w, t * h, (r - l) * w, (b - t) * h)
            }
            None => (0.0, 0.0, w, h),
        }
    }
}

/// An event as a page shows it.
#[derive(Debug, Clone, Default)]
pub struct Fact {
    /// "1926", "~1926" when the year is not sure, empty without one.
    pub year: String,
    /// The date in the report's language.
    pub date: String,
    /// The day and the month alone, when the date is a day.
    pub day: String,
    /// The place's own name.
    pub place: String,
    /// The place as Gramps displays it.
    pub place_title: String,
    pub coordinates: Option<(f64, f64)>,
    pub sort: i64,
}

impl Fact {
    /// "2 mai 1926, Angers".
    pub fn line(&self) -> String {
        joined(&[&self.date, &self.place])
    }
}

/// The texts that are not empty, between commas.
pub fn joined(texts: &[&str]) -> String {
    let texts: Vec<&str> = texts.iter().copied().filter(|t| !t.is_empty()).collect();
    texts.join(", ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Gender {
    Male,
    Female,
    #[default]
    Other,
}

/// A person of a page.
#[derive(Debug, Clone, Default)]
pub struct Person {
    pub handle: String,
    /// The usual first name and the surname, or the name as the report's format writes it.
    pub name: String,
    /// The usual first name.
    pub first: String,
    /// Every first name.
    pub given: String,
    /// The entry of the index: "Marchand, Henri Émile".
    pub key: String,
    pub gender: Gender,
    pub birth: Option<Fact>,
    pub death: Option<Fact>,
    pub photo: Option<Photo>,
}

impl Person {
    /// "1926 – 1998", "1926 –", "– 1998"; empty when nothing is known.
    pub fn years(&self) -> String {
        let year = |f: &Option<Fact>| f.as_ref().map_or(String::new(), |f| f.year.clone());
        let (birth, death) = (year(&self.birth), year(&self.death));
        match (birth.is_empty(), death.is_empty()) {
            (true, true) => String::new(),
            (false, false) => format!("{birth} – {death}"),
            (false, true) if self.death.is_some() => format!("{birth} – ?"),
            (false, true) => format!("{birth} –"),
            (true, false) => format!("– {death}"),
        }
    }
}

/// The reader of a report's people.
pub struct People<'a> {
    pub db: &'a dyn ReadDb,
    pub locale: &'a ReportLocale,
    /// Whether the names are written "first name, surname" rather than in a format of the user's.
    pub plain_names: bool,
    pub place_format: i64,
    pub photos: &'a Photos,
    known: RefCell<HashMap<String, Option<Rc<Person>>>>,
}

/// The path of an image and the part of it that is shown.
type Crop = (String, Option<[i64; 4]>);

/// The photographs already read, shared by the reports of a book.
#[derive(Default)]
pub struct Photos(RefCell<HashMap<Crop, Option<Photo>>>);

impl Photos {
    pub fn get(&self, path: &str, crop: Option<[i64; 4]>) -> Option<Photo> {
        self.0
            .borrow_mut()
            .entry((path.to_owned(), crop))
            .or_insert_with(|| Photo::read(path, crop))
            .clone()
    }
}

/// The year of a date, marked when it is not sure.
pub fn year_of(date: &Date) -> String {
    let year = saga_date::civil_year(date);
    if year == 0 || !date.get_year_valid() {
        return String::new();
    }
    let sure = date.get_modifier() == Modifier::None && date.get_quality() == Quality::None;
    if sure {
        year.to_string()
    } else {
        format!("~{year}")
    }
}

impl<'a> People<'a> {
    pub fn new(
        db: &'a dyn ReadDb,
        locale: &'a ReportLocale,
        plain_names: bool,
        place_format: i64,
        photos: &'a Photos,
    ) -> Self {
        People {
            db,
            locale,
            plain_names,
            place_format,
            photos,
            known: RefCell::default(),
        }
    }

    pub fn event(&self, handle: Option<&String>) -> Option<Event> {
        self.db.get_event_from_handle(handle?).ok()
    }

    pub fn family(&self, handle: Option<&String>) -> Option<Family> {
        let handle = handle.filter(|h| !h.is_empty())?;
        self.db.get_family_from_handle(handle).ok()
    }

    pub fn record(&self, handle: &str) -> Option<Record> {
        self.db.get_person_from_handle(handle).ok()
    }

    pub fn fact(&self, event: &Event) -> Fact {
        let date = event.get_date_object();
        let place = (!event.place.is_empty())
            .then(|| self.db.get_place_from_handle(&event.place).ok())
            .flatten();
        let title = place.as_ref().map(|_| {
            saga_calc::display_place::displayer()
                .display_event(self.db, Some(event), self.place_format)
                .unwrap_or_default()
        });
        let day = if date.is_valid()
            && date.get_modifier() == Modifier::None
            && date.get_day_valid()
            && date.get_day() != 0
        {
            self.day_of(date)
        } else {
            String::new()
        };
        Fact {
            year: year_of(date),
            date: self.locale.get_date(date),
            day,
            place: place
                .as_ref()
                .map(|p| p.name.value.clone())
                .unwrap_or_default(),
            place_title: title.unwrap_or_default(),
            coordinates: place
                .as_ref()
                .and_then(|p| saga_calc::tilemap::decimal(&p.lat, &p.long)),
            sort: date.get_sort_value(),
        }
    }

    /// "2 mai": the day and the month, in the report's language.
    fn day_of(&self, date: &Date) -> String {
        let text = self.locale.ldd.base();
        let month = text
            .ds
            .long_months
            .get(date.get_month() as usize)
            .map(ToString::to_string)
            .unwrap_or_default();
        if month.is_empty() {
            return String::new();
        }
        format!("{} {month}", date.get_day())
    }

    /// The card of a person; `None` when the report does not see them.
    pub fn get(&self, handle: &str) -> Option<Rc<Person>> {
        if handle.is_empty() {
            return None;
        }
        if let Some(known) = self.known.borrow().get(handle) {
            return known.clone();
        }
        let person = self.record(handle).map(|r| Rc::new(self.card(handle, &r)));
        self.known
            .borrow_mut()
            .insert(handle.to_owned(), person.clone());
        person
    }

    fn card(&self, handle: &str, record: &Record) -> Person {
        let name = record.get_primary_name();
        let given = name.get_first_name().trim().to_owned();
        let call = name.get_call_name().trim();
        let first = if call.is_empty() {
            given
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_owned()
        } else {
            call.to_owned()
        };
        let shown = self.shown_name(record, &first, &self.locale.name_display);
        let fact = |event_ref: Option<&saga_model::eventref::EventRef>| {
            let event = self.event(event_ref?.r#ref.as_ref())?;
            Some(self.fact(&event))
        };
        Person {
            handle: handle.to_owned(),
            first: if first.is_empty() {
                shown.clone()
            } else {
                first
            },
            name: shown,
            given,
            key: joined(&[
                name.get_surname().trim(),
                name.get_first_name().trim(),
                name.get_suffix().trim(),
            ]),
            gender: match record.get_gender() {
                Record::MALE => Gender::Male,
                Record::FEMALE => Gender::Female,
                _ => Gender::Other,
            },
            birth: fact(record.get_birth_ref()),
            death: fact(record.get_death_ref()),
            photo: self.photo_of(&record.media_list),
        }
    }

    fn shown_name(&self, record: &Record, first: &str, display: &NameDisplay) -> String {
        let name = record.get_primary_name();
        let whole = display.display(record).unwrap_or_default();
        let whole = if whole.trim().is_empty() {
            self.locale.tr("Unknown")
        } else {
            whole
        };
        let surname = name.get_surname();
        if !self.plain_names || first.is_empty() || surname.trim().is_empty() {
            return whole;
        }
        let suffix = name.get_suffix();
        format!("{first} {} {suffix}", surname.trim())
            .trim()
            .to_owned()
    }

    /// The first image of a gallery whose file is there.
    pub fn photo_of(&self, media: &[saga_model::mediaref::MediaRef]) -> Option<Photo> {
        media.iter().find_map(|media_ref| self.picture(media_ref))
    }

    /// The image of a reference, cut to its region; `None` for another kind of file or a missing one.
    pub fn picture(&self, media_ref: &saga_model::mediaref::MediaRef) -> Option<Photo> {
        let media = self
            .db
            .get_media_from_handle(media_ref.r#ref.as_deref()?)
            .ok()?;
        if !media.get_mime_type().starts_with("image") {
            return None;
        }
        let path = process_media_path_full(self.db, media.get_path());
        self.photos
            .get(&path, media_ref.get_rectangle().map(|r| r.map(i64::from)))
    }

    /// The father and the mother of a person.
    pub fn parents(&self, handle: &str) -> [Option<Rc<Person>>; 2] {
        let family = self
            .record(handle)
            .and_then(|r| self.family(r.get_main_parents_family_handle()));
        match family {
            Some(f) => {
                [&f.father_handle, &f.mother_handle].map(|h| h.as_deref().and_then(|h| self.get(h)))
            }
            None => [None, None],
        }
    }

    /// The people an event is about: the person, or the couple.
    pub fn of_event(&self, handle: &str) -> Vec<Rc<Person>> {
        let mut out: Vec<Rc<Person>> = Vec::new();
        for (class, object) in self
            .db
            .find_backlink_handles(handle, Some(&["Person", "Family"]))
        {
            let handles = if class == "Person" {
                vec![Some(object)]
            } else {
                self.family(Some(&object))
                    .map(|f| vec![f.father_handle, f.mother_handle])
                    .unwrap_or_default()
            };
            for person in handles.into_iter().flatten().filter_map(|h| self.get(&h)) {
                if !out.iter().any(|p| p.handle == person.handle) {
                    out.push(person);
                }
            }
        }
        out
    }

    /// Who took part in an event, in words.
    pub fn participants(&self, handle: &str) -> String {
        get_participant_from_event(self.db, handle, false).unwrap_or_default()
    }

    pub fn saga_locale(&self) -> &SagaLocale {
        &self.locale.locale
    }
}
