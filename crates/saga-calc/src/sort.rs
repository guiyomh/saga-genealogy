//! Port of gramps/gen/sort.py
//!
//! The sort keys Gramps' lists and reports use: people by surname, by displayed name or by birth date; events by date, place, description, ID or type; places by displayed title; media by title. The string keys are the collation keys of the locale ([`GrampsLocale::sort_key`]), whose bytes differ from Gramps' (`port/notes.md`, M6): only the order they give is Gramps'.
//!
//! Where Gramps returns `0` (or `False`) for an empty handle, a key Python cannot compare with the strings of the other handles, Saga returns `None`. The commented-out `cmp` functions of Gramps are not ported.

use saga_date::date::Date;
use saga_db::DbError;
use saga_model::datebase::DateBase;
use saga_model::surnamebase::SurnameBase;

use crate::dbread::ReadDb;
use crate::display_name::{self, NameDisplayError};
use crate::display_place::{self, PlaceDisplayError};
use crate::grampslocale::{GrampsLocale, gramps_locale};
use crate::utils_db::{DisplayError, get_birth_or_fallback};

/// `Sort`.
pub struct Sort<'a> {
    pub database: &'a dyn ReadDb,
    /// `glocale`, the locale whose collation the keys follow.
    locale: &'a GrampsLocale,
}

impl<'a> Sort<'a> {
    /// `Sort(database)`, with the locale of the process.
    pub fn new(database: &'a dyn ReadDb) -> Self {
        Self::with_locale(database, gramps_locale())
    }

    /// `Sort(database)` with another locale than the process one.
    pub fn with_locale(database: &'a dyn ReadDb, locale: &'a GrampsLocale) -> Self {
        Sort { database, locale }
    }

    /// `by_last_name_key`: the surname, given name and suffix of the primary name.
    pub fn by_last_name_key(&self, first_id: &str) -> Result<String, DbError> {
        let first = self.database.get_person_from_handle(first_id)?;
        let name1 = &first.primary_name;
        let fsn = name1.get_surname();
        let ffn = &name1.first_name;
        let fsu = &name1.suffix;
        Ok(self.locale.sort_key(&format!("{fsn}{ffn}{fsu}")))
    }

    /// `by_sorted_name_key`: the primary name in its sort format.
    pub fn by_sorted_name_key(&self, first_id: &str) -> Result<String, DisplayError> {
        let first = self.database.get_person_from_handle(first_id)?;
        let name1 = display_name::displayer()
            .sorted(&first)
            .map_err(|e: NameDisplayError| DisplayError::Name(e))?;
        Ok(self.locale.sort_key(&name1))
    }

    /// `by_birthdate_key`: the sort value of the birth, or of its fallback, on eight digits, then `by_last_name_key`.
    pub fn by_birthdate_key(&self, first_id: &str) -> Result<String, DbError> {
        let first = self.database.get_person_from_handle(first_id)?;
        let date1 = match get_birth_or_fallback(self.database, &first, None)? {
            Some(birth1) => birth1.event.get_date_object().clone(),
            None => Date::default(),
        };
        let dsv1 = date1.get_sort_value();
        Ok(format!("{dsv1:08}{}", self.by_last_name_key(first_id)?))
    }

    /// `by_date_key`: the sort value of an event's date; `0` for no handle.
    pub fn by_date_key(&self, a_id: &str) -> Result<i64, DbError> {
        if a_id.is_empty() {
            return Ok(0);
        }
        let a_obj = self.database.get_event_from_handle(a_id)?;
        Ok(a_obj.get_date_object().get_sort_value())
    }

    /// `by_place_title_key`: the place as the place displayer writes it.
    pub fn by_place_title_key(&self, a_id: &str) -> Result<Option<String>, DisplayError> {
        if a_id.is_empty() {
            return Ok(None);
        }
        let a_obj = self.database.get_place_from_handle(a_id)?;
        let title = display_place::displayer()
            .display(self.database, Some(&a_obj), None, -1)
            .map_err(|e: PlaceDisplayError| DisplayError::Place(e))?;
        Ok(Some(self.locale.sort_key(&title)))
    }

    /// `by_event_place_key`: the event's place as the place displayer writes it.
    pub fn by_event_place_key(&self, a_id: &str) -> Result<Option<String>, DisplayError> {
        if a_id.is_empty() {
            return Ok(None);
        }
        let evt_a = self.database.get_event_from_handle(a_id)?;
        let title = display_place::displayer()
            .display_event(self.database, Some(&evt_a), -1)
            .map_err(DisplayError::Place)?;
        Ok(Some(self.locale.sort_key(&title)))
    }

    /// `by_event_description_key`.
    pub fn by_event_description_key(&self, a_id: &str) -> Result<Option<String>, DbError> {
        if a_id.is_empty() {
            return Ok(None);
        }
        let evt_a = self.database.get_event_from_handle(a_id)?;
        Ok(Some(self.locale.sort_key(&evt_a.description)))
    }

    /// `by_event_id_key`.
    pub fn by_event_id_key(&self, a_id: &str) -> Result<Option<String>, DbError> {
        if a_id.is_empty() {
            return Ok(None);
        }
        let evt_a = self.database.get_event_from_handle(a_id)?;
        Ok(Some(
            self.locale
                .sort_key(evt_a.gramps_id.as_deref().unwrap_or_default()),
        ))
    }

    /// `by_event_type_key`: the event type as displayed.
    pub fn by_event_type_key(&self, a_id: &str) -> Result<Option<String>, DbError> {
        if a_id.is_empty() {
            return Ok(None);
        }
        let evt_a = self.database.get_event_from_handle(a_id)?;
        Ok(Some(self.locale.sort_key(&evt_a.r#type.to_string())))
    }

    /// `by_media_title_key`: the media's description.
    pub fn by_media_title_key(&self, a_id: &str) -> Result<Option<String>, DbError> {
        if a_id.is_empty() {
            return Ok(None);
        }
        let obj_a = self.database.get_media_from_handle(a_id)?;
        Ok(Some(self.locale.sort_key(&obj_a.desc)))
    }
}
