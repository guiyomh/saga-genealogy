//! Port of gramps/gen/utils/libformatting.py (`FormattingHelper`).
//!
//! The short texts of a person and of a family that Gramps' views put in their cells and boxes: the name, then the birth and death dates and places, or the marriage date, type and place; a place title is cut to 25 characters. Each text is kept in a cache, by handle and line count, until `clear_cache`.
//!
//! `ImportInfo`, the other class of the file, is in `crates/saga-gedcom/src/libformatting.rs`. Deviations (`port/notes.md`, M7): it lives in `saga-app`, the only user of it, while `saga-calc` is extended by another session; there is no `uistate`, so the symbols follow the preferences `utf8.in-use` and `utf8.death-symbol` directly, which Gramps' `uistate` copies; `use_markup`, the Pango markup of Gramps' GTK views, is not ported: Saga's views style their text themselves.

use std::cell::RefCell;
use std::collections::HashMap;

use saga_calc::ReadDb;
use saga_calc::display_name;
use saga_calc::display_place;
use saga_calc::symbols::Symbols;
use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback, get_marriage_or_fallback};
use saga_model::datebase::get_date;
use saga_model::family::Family;
use saga_model::person::Person;

/// The death symbol the preferences choose (`uistate.death_symbol`).
pub fn death_symbol(symbols: &Symbols) -> &str {
    let index = usize::try_from(crate::preferences::get_int("utf8.death-symbol")).unwrap_or(0);
    symbols.get_death_symbol_for_char(index.min(symbols.get_death_symbols().len() - 1))
}

/// `FormattingHelper`.
pub struct FormattingHelper {
    text_cache: RefCell<HashMap<(String, usize), String>>,
    male: String,
    female: String,
    bth: String,
    marr: String,
    dth: String,
}

impl Default for FormattingHelper {
    fn default() -> Self {
        Self::new()
    }
}

impl FormattingHelper {
    /// `FormattingHelper(dbstate)`; the database is given to each call.
    pub fn new() -> Self {
        let mut helper = Self {
            text_cache: RefCell::default(),
            male: String::new(),
            female: String::new(),
            bth: String::new(),
            marr: String::new(),
            dth: String::new(),
        };
        helper.reload_symbols();
        helper
    }

    /// `reload_symbols`: the symbols when the preferences say to use them, else their replacements and the Latin cross's.
    pub fn reload_symbols(&mut self) {
        let symbols = Symbols::new();
        self.clear_cache();
        let in_use = crate::preferences::get_bool("utf8.in-use");
        let get = |symbol: usize| {
            if in_use {
                symbols.get_symbol_for_string(symbol).to_owned()
            } else {
                symbols.get_symbol_fallback(symbol).to_owned()
            }
        };
        self.male = get(Symbols::SYMBOL_MALE);
        self.female = get(Symbols::SYMBOL_FEMALE);
        self.marr = get(Symbols::SYMBOL_MARRIAGE);
        self.bth = get(Symbols::SYMBOL_BIRTH);
        self.dth = if in_use {
            death_symbol(&symbols).to_owned()
        } else {
            symbols
                .get_death_symbol_fallback(Symbols::DEATH_SYMBOL_LATIN_CROSS)
                .to_owned()
        };
    }

    /// The symbols of male and female, which Gramps keeps for its views.
    pub fn gender_symbols(&self) -> (&str, &str) {
        (&self.male, &self.female)
    }

    fn cached(&self, handle: &str, line_count: usize) -> Option<String> {
        self.text_cache
            .borrow()
            .get(&(handle.to_owned(), line_count))
            .cloned()
    }

    fn keep(&self, handle: &str, line_count: usize, text: &str) {
        self.text_cache
            .borrow_mut()
            .insert((handle.to_owned(), line_count), text.to_owned());
    }

    /// `format_relation(family, line_count)`: the marriage (or the event standing for it) of a family's parents, on up to three lines; the relationship type when there is none.
    pub fn format_relation(
        &self,
        db: &dyn ReadDb,
        family: Option<&Family>,
        line_count: usize,
    ) -> String {
        let Some(family) = family else {
            return String::new();
        };
        let handle = family.handle.clone().unwrap_or_default();
        if let Some(text) = self.cached(&handle, line_count) {
            return text;
        }
        let marriage = get_marriage_or_fallback(db, family, None)
            .ok()
            .flatten()
            .map(|found| found.event);
        let (mdate, mplace, name) = match &marriage {
            Some(marriage) => (
                format!("{} {}", self.marr, get_date(marriage)),
                self.get_place_name(db, &marriage.place),
                marriage.get_type().to_string(),
            ),
            None => (String::new(), String::new(), String::new()),
        };
        let mut text = String::new();
        if line_count >= 1 {
            text.push_str(&mdate);
            text.push('\n');
        }
        if line_count >= 2 {
            text.push_str(&name);
            text.push('\n');
        }
        if line_count >= 3 {
            text.push_str(&mplace);
            text.push('\n');
        }
        if text.is_empty() {
            text = family.get_relationship().to_string();
        }
        self.keep(&handle, line_count, &text);
        text
    }

    /// `get_place_name(place_handle)`: the place's title as the place displayer gives it, cut to 24 characters and "..." when longer than 25.
    pub fn get_place_name(&self, db: &dyn ReadDb, place_handle: &str) -> String {
        if place_handle.is_empty() {
            return String::new();
        }
        let Ok(place) = db.get_place_from_handle(place_handle) else {
            return String::new();
        };
        let title = display_place::displayer()
            .display(db, Some(&place), None, -1)
            .unwrap_or_default();
        if title.chars().count() > 25 {
            let mut cut: String = title.chars().take(24).collect();
            cut.push_str("...");
            cut
        } else {
            title
        }
    }

    /// `format_person(person, line_count)`: the name; from three lines, the birth and death dates (or the events standing for them); from five, their places too.
    pub fn format_person(
        &self,
        db: &dyn ReadDb,
        person: Option<&Person>,
        line_count: usize,
    ) -> String {
        let Some(person) = person else {
            return String::new();
        };
        let handle = person.handle.clone().unwrap_or_default();
        if let Some(text) = self.cached(&handle, line_count) {
            return text;
        }
        let name = display_name::displayer()
            .display(person)
            .unwrap_or_default();
        let mut text = name.clone();
        if line_count >= 3 {
            let date_place = |event: Option<saga_model::event::Event>| match event {
                Some(event) => (get_date(&event), self.get_place_name(db, &event.place)),
                None => (String::new(), String::new()),
            };
            let (bdate, bplace) = date_place(
                get_birth_or_fallback(db, person, None)
                    .ok()
                    .flatten()
                    .map(|found| found.event),
            );
            let (ddate, dplace) = date_place(
                get_death_or_fallback(db, person, None)
                    .ok()
                    .flatten()
                    .map(|found| found.event),
            );
            text = if line_count < 5 {
                format!("{name}\n{} {bdate}\n{} {ddate}", self.bth, self.dth)
            } else {
                format!(
                    "{name}\n{} {bdate}\n  {bplace}\n{} {ddate}\n  {dplace}",
                    self.bth, self.dth
                )
            };
        }
        self.keep(&handle, line_count, &text);
        text
    }

    /// `clear_cache`.
    pub fn clear_cache(&self) {
        self.text_cache.borrow_mut().clear();
    }
}
