//! Port of gramps/gen/proxy/living.py: a proxy that hides the living people, or keeps only their names.
//!
//! Deviations (`port/notes.md`, M6): `probably_alive`'s `DatabaseError` (a loop in the tree) is returned as a `HandleError` carrying its message, `ReadDb` having no other error; where Gramps' predicate `include_person` or `has_person_handle` would raise, they are `true` and `false`; `find_backlink_handles` skips a family it cannot read, where Gramps raises; a parent or child the wrapped database does not give (`HandleError`) counts as absent, as a person a wrapped proxy hides is `None` in Gramps, where an unknown handle of the base database raises in Gramps. `iter_families` is not overridden, as in Gramps: it gives the families of the wrapped database unchanged.

use std::sync::Arc;

use saga_date::date::Date;
use saga_db::DbError;
use saga_i18n::Translation;
use saga_model::baseobj::Handle;
use saga_model::family::Family;
use saga_model::name::Name;
use saga_model::nameorigintype::NameOriginType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;

use crate::alive::{AliveError, probably_alive};
use crate::config::config;
use crate::dbread::{DbIter, ReadDb};
use crate::proxy::basedb;
use crate::proxy::proxybase::{ProxyDbBase, hidden};
use crate::sagalocale::SagaLocale;

/// `LivingProxyDb`.
pub struct LivingProxyDb<'a> {
    db: &'a dyn ReadDb,
    /// The way living people are handled: one of the `MODE_` constants.
    pub mode: i64,
    /// `current_date`: the year given, or `None` for today.
    pub current_date: Option<Date>,
    /// `years_after_death`.
    pub years_after_death: i64,
    /// `_p_f_n`: the private given name.
    p_f_n: String,
    /// `_p_s_n`: the private surname.
    p_s_n: String,
}

impl std::fmt::Debug for LivingProxyDb<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LivingProxyDb")
            .field("mode", &self.mode)
            .field("current_date", &self.current_date)
            .field("years_after_death", &self.years_after_death)
            .finish_non_exhaustive()
    }
}

impl<'a> LivingProxyDb<'a> {
    /// `MODE_EXCLUDE_ALL`: living people are removed.
    pub const MODE_EXCLUDE_ALL: i64 = 0;
    /// `MODE_INCLUDE_LAST_NAME_ONLY`: only the surname is kept, the given name is the private given name.
    pub const MODE_INCLUDE_LAST_NAME_ONLY: i64 = 1;
    /// `MODE_INCLUDE_FULL_NAME_ONLY`: only the name is kept.
    pub const MODE_INCLUDE_FULL_NAME_ONLY: i64 = 2;
    /// `MODE_REPLACE_COMPLETE_NAME`: the name is the private given name and surname.
    pub const MODE_REPLACE_COMPLETE_NAME: i64 = 3;
    /// `MODE_INCLUDE_ALL`: nothing is hidden.
    pub const MODE_INCLUDE_ALL: i64 = 99;

    /// `LivingProxyDb(dbase, mode, current_year, years_after_death, llocale)`: `llocale` `None` is the Gramps locale.
    pub fn new(
        dbase: &'a dyn ReadDb,
        mode: i64,
        current_year: Option<i64>,
        years_after_death: i64,
        llocale: Option<&SagaLocale>,
    ) -> Self {
        let current_date = current_year.map(|year| {
            let mut date = Date::new();
            date.set_year(year);
            date
        });
        let translation: Arc<dyn Translation> = match llocale {
            Some(locale) => locale.translation.clone(),
            None => saga_i18n::glocale(),
        };
        let pref = |key: &str| {
            config()
                .get(key)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default()
        };
        let p_f_n = translation.gettext(&pref("preferences.private-given-text"), "");
        let p_s_n = translation.gettext(&pref("preferences.private-surname-text"), "");
        Self {
            db: dbase,
            mode,
            current_date,
            years_after_death,
            p_f_n,
            p_s_n,
        }
    }

    /// `__is_living`: whether the person, read from the base database, is probably alive.
    fn is_living(&self, person: &Person) -> Result<bool, DbError> {
        let handle = person.handle.as_deref().unwrap_or_default();
        let unfil_person = ProxyDbBase::get_unfiltered_person(self, handle)?;
        self.is_living_in(&unfil_person, self.db)
    }

    /// Whether the person is probably alive, as far as `db` tells.
    fn is_living_in(&self, person: &Person, db: &dyn ReadDb) -> Result<bool, DbError> {
        match probably_alive(
            person,
            db,
            self.current_date.as_ref(),
            self.years_after_death,
            None,
            None,
            None,
        ) {
            Ok(alive) => Ok(alive.alive),
            Err(AliveError::Db(err)) => Err(err),
            Err(AliveError::Loop(msg)) => Err(DbError::Handle(format!("DatabaseError: {msg}"))),
        }
    }

    /// The person, restricted if living, or `None` if hidden.
    fn filter_person(&self, person: Person) -> Result<Option<Person>, DbError> {
        if self.is_living(&person)? {
            if self.mode == Self::MODE_EXCLUDE_ALL {
                Ok(None)
            } else {
                Ok(Some(self.restrict_person(&person)))
            }
        } else {
            Ok(Some(person))
        }
    }

    /// The person of a handle in the wrapped database and whether they are living; `None` where Gramps gets `None`, a person the wrapped proxy hides (Saga's `HandleError`).
    fn person_living(&self, handle: &str) -> Result<Option<(Person, bool)>, DbError> {
        let person = match self.db.get_person_from_handle(handle) {
            Ok(person) => person,
            Err(DbError::Handle(_)) => return Ok(None),
            Err(err) => return Err(err),
        };
        let living = self.is_living(&person)?;
        Ok(Some((person, living)))
    }

    /// Whether a parent of the family is living and hidden by the wrapped proxy, a private person for example: the family no longer names them, but its events are still theirs. No Gramps counterpart: Gramps keeps the wedding of someone both private and living.
    fn hidden_parent_is_living(&self, handle: &str) -> Result<bool, DbError> {
        let base = basedb(self.db);
        let family = match base.get_family_from_handle(handle) {
            Ok(family) => family,
            Err(DbError::Handle(_)) => return Ok(false),
            Err(err) => return Err(err),
        };
        for parent in [&family.father_handle, &family.mother_handle] {
            let Some(parent) = parent.as_deref().filter(|h| !h.is_empty()) else {
                continue;
            };
            if self.person_living(parent)?.is_some() {
                continue;
            }
            match base.get_person_from_handle(parent) {
                Ok(person) if self.is_living_in(&person, base)? => return Ok(true),
                Ok(_) | Err(DbError::Handle(_)) => {}
                Err(err) => return Err(err),
            }
        }
        Ok(false)
    }

    /// `__remove_living_from_family`.
    fn remove_living_from_family(&self, mut family: Family) -> Result<Family, DbError> {
        let mut parent_is_living = false;
        if let Some(father_handle) = family.father_handle.clone().filter(|h| !h.is_empty())
            && let Some((_, true)) = self.person_living(&father_handle)?
        {
            parent_is_living = true;
            if self.mode == Self::MODE_EXCLUDE_ALL {
                family.father_handle = None;
            }
        }
        if let Some(mother_handle) = family.mother_handle.clone().filter(|h| !h.is_empty())
            && let Some((_, true)) = self.person_living(&mother_handle)?
        {
            parent_is_living = true;
            if self.mode == Self::MODE_EXCLUDE_ALL {
                family.mother_handle = None;
            }
        }
        let handle = family.handle.as_deref().unwrap_or_default();
        if parent_is_living || self.hidden_parent_is_living(handle)? {
            // Clear all events for families where a parent is living.
            family.event_ref_list = Vec::new();
        }
        if self.mode == Self::MODE_EXCLUDE_ALL {
            for child_ref in family.child_ref_list.clone() {
                let child_handle = child_ref.r#ref.as_deref().unwrap_or_default();
                if let Some((_, true)) = self.person_living(child_handle)? {
                    family.remove_child_ref(&child_ref);
                }
            }
        }
        Ok(family)
    }

    /// `__restrict_person`: a person with only the name kept by the mode, and the handles, gender, ID, privacy and tags.
    fn restrict_person(&self, person: &Person) -> Person {
        let mut new_person = Person::new();
        let mut new_name = Name::new();
        let old_name = &person.primary_name;

        new_name.group_as = old_name.group_as.clone();
        new_name.sort_as = old_name.sort_as;
        new_name.display_as = old_name.display_as;
        new_name.r#type = old_name.r#type.clone();
        if self.mode == Self::MODE_INCLUDE_LAST_NAME_ONLY
            || self.mode == Self::MODE_REPLACE_COMPLETE_NAME
        {
            new_name.first_name = self.p_f_n.clone();
            new_name.title = String::new();
        } else {
            // self.mode == self.MODE_INCLUDE_FULL_NAME_ONLY
            new_name.first_name = old_name.first_name.clone();
            new_name.suffix = old_name.suffix.clone();
            new_name.title = old_name.title.clone();
            new_name.call = old_name.call.clone();
            new_name.nick = old_name.nick.clone();
            new_name.famnick = old_name.famnick.clone();
        }

        let mut surnlst = Vec::new();
        if self.mode == Self::MODE_REPLACE_COMPLETE_NAME {
            let mut old_name = old_name.clone();
            let mut surname = old_name.get_primary_surname().clone();
            surname.surname = self.p_s_n.clone();
            surnlst.push(surname);
        } else {
            for surn in &old_name.surname_list {
                let mut surname = surn.clone();
                let origin = surname.origintype.value();
                if origin == NameOriginType::PATRONYMIC || origin == NameOriginType::MATRONYMIC {
                    surname.surname = self.p_s_n.clone();
                }
                surnlst.push(surname);
            }
        }

        new_name.surname_list = surnlst;
        new_person.primary_name = new_name;
        new_person.private = person.private;
        new_person.gender = person.gender;
        new_person.saga_id = person.saga_id.clone();
        new_person.handle = person.handle.clone();
        new_person.change = person.change;
        new_person.family_list = person.family_list.clone();
        new_person.parent_family_list = person.parent_family_list.clone();
        new_person.tag_list = person.tag_list.clone();
        new_person
    }

    /// Whether `find_backlink_handles` keeps a family.
    fn family_backlink(&self, handle: &str) -> Result<bool, DbError> {
        let family = self.db.get_family_from_handle(handle)?;
        if self.hidden_parent_is_living(handle)? {
            return Ok(false);
        }
        let parent = |handle: &Option<Handle>| -> Result<Option<bool>, DbError> {
            match handle.as_deref().filter(|h| !h.is_empty()) {
                Some(h) => Ok(self.person_living(h)?.map(|(_, living)| !living)),
                None => Ok(None),
            }
        };
        // `father_not_living`: `None` without a father, else whether the father is not living.
        let father_not_living = parent(&family.father_handle)?;
        let mother_not_living = parent(&family.mother_handle)?;
        Ok(match (father_not_living, mother_not_living) {
            (None, None) => true,
            (None, Some(mother)) => mother,
            (Some(father), None) => father,
            (Some(father), Some(mother)) => father && mother,
        })
    }
}

impl ProxyDbBase for LivingProxyDb<'_> {
    fn db(&self) -> &dyn ReadDb {
        self.db
    }

    fn get_person_from_handle(&self, handle: &str) -> Result<Person, DbError> {
        let person = self.db.get_person_from_handle(handle)?;
        self.filter_person(person)?.ok_or_else(|| hidden(handle))
    }

    fn get_family_from_handle(&self, handle: &str) -> Result<Family, DbError> {
        let family = self.db.get_family_from_handle(handle)?;
        self.remove_living_from_family(family)
    }

    fn iter_people(&self) -> DbIter<'_, Result<Person, DbError>> {
        Box::new(
            self.db
                .iter_people()
                .filter_map(move |person| match person {
                    Ok(person) => self.filter_person(person).transpose(),
                    Err(err) => Some(Err(err)),
                }),
        )
    }

    fn get_person_from_saga_id(&self, saga_id: &str) -> Result<Option<Person>, DbError> {
        match self.db.get_person_from_saga_id(saga_id)? {
            Some(person) => self.filter_person(person),
            None => Ok(None),
        }
    }

    fn get_family_from_saga_id(&self, saga_id: &str) -> Result<Option<Family>, DbError> {
        match self.db.get_family_from_saga_id(saga_id)? {
            Some(family) => Ok(Some(self.remove_living_from_family(family)?)),
            None => Ok(None),
        }
    }

    fn include_person(&self, handle: &str) -> bool {
        if self.mode == Self::MODE_EXCLUDE_ALL {
            let living = ProxyDbBase::get_unfiltered_person(self, handle)
                .and_then(|person| self.is_living(&person));
            if let Ok(true) = living {
                return false;
            }
        }
        true
    }

    fn get_default_person(&self) -> Result<Option<Person>, DbError> {
        match self.db.get_default_handle().filter(|h| !h.is_empty()) {
            Some(handle) => {
                let person = self.db.get_person_from_handle(&handle)?;
                self.filter_person(person)
            }
            None => Ok(None),
        }
    }

    fn get_default_handle(&self) -> Option<Handle> {
        let handle = self.db.get_default_handle().filter(|h| !h.is_empty())?;
        ProxyDbBase::get_person_from_handle(self, &handle)
            .ok()
            .map(|_| handle)
    }

    fn has_person_handle(&self, handle: &str) -> bool {
        ProxyDbBase::get_person_from_handle(self, handle).is_ok()
    }

    fn find_backlink_handles(
        &self,
        handle: &str,
        include_classes: Option<&[&str]>,
    ) -> Vec<(String, Handle)> {
        let mut out = Vec::new();
        for (class_name, handle) in self.db.find_backlink_handles(handle, include_classes) {
            let keep = if self.mode == Self::MODE_INCLUDE_ALL {
                true
            } else if class_name == "Person" {
                // Don't get backlinks to living people at all.
                matches!(self.person_living(&handle), Ok(Some((_, false))))
            } else if class_name == "Family" {
                self.family_backlink(&handle).unwrap_or(false)
            } else {
                true
            };
            if keep {
                out.push((class_name, handle));
            }
        }
        out
    }
}
