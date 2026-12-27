//! Port of gramps/plugins/lib/librecurse.py: the walks over a person's ancestors (`AscendPerson`) for the tree charts.
//!
//! Gramps' classes are mixins whose methods a report overrides; here the report is an [`AscendHandler`] and the walk calls it. `_StopRecurse` (a report asks the walk to stop going deeper from the box it just added) is the handler's [`AscendHandler::take_stop`]. `DescendPerson`, the walk of the descendant charts, comes with them (`port/plans/etape-8.md`, batch 5).

use std::collections::HashSet;

use saga_calc::dbread::ReadDb;
use saga_db::DbError;

/// A place in the walk: `(generation, index)`, both from 1. The index is the Sosa number within its generation: the father of `i` is `2i`, the mother `2i + 1`.
pub type Index = (i64, i64);

/// What a report does with the people and families the walk meets.
pub trait AscendHandler {
    /// The errors of the handler; the walk's own are database errors.
    type Error: From<DbError>;

    /// `add_person(index, indi_handle, fams_handle)`: a person, or an empty box (`None`, `None`) when the walk fills out unknown ancestors.
    fn add_person(
        &mut self,
        index: Index,
        indi_handle: Option<&str>,
        fams_handle: Option<&str>,
    ) -> Result<(), Self::Error>;

    /// `add_person_again`: a person met before (pedigree collapse).
    fn add_person_again(
        &mut self,
        _index: Index,
        _indi_handle: Option<&str>,
        _fams_handle: Option<&str>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    /// `add_marriage(index, indi_handle, fams_handle)`: the parents' family of the person at `index` halved.
    fn add_marriage(
        &mut self,
        _index: Index,
        _indi_handle: Option<&str>,
        _fams_handle: Option<&str>,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    /// `not can_recurse()` then `continue_recursion()`: whether the handler asked, since the last call, to stop going deeper.
    fn take_stop(&mut self) -> bool {
        false
    }
}

/// `AscendPerson`: walk the ancestors of a person, father first.
pub struct AscendPerson<'a> {
    database: &'a dyn ReadDb,
    max_generations: i64,
    fill_out: i64,
    /// `_PersonSeen.people_seen`.
    people_seen: HashSet<String>,
}

impl<'a> AscendPerson<'a> {
    /// `AscendPerson(dbase, maxgen, maxfill)`. Gramps asserts `maxgen > 0` and `maxfill >= 0`, which a report option of 0 given on the command line fails; here such a value becomes the least that is allowed (`port/notes.md`, M9).
    pub fn new(database: &'a dyn ReadDb, maxgen: i64, maxfill: i64) -> Self {
        AscendPerson {
            database,
            max_generations: maxgen.max(1),
            fill_out: maxfill.max(0),
            people_seen: HashSet::new(),
        }
    }

    /// `_PersonSeen._add_person`.
    fn add_person<H: AscendHandler>(
        &mut self,
        handler: &mut H,
        index: Index,
        person_handle: Option<&str>,
        family_handle: Option<&str>,
    ) -> Result<(), H::Error> {
        match person_handle {
            Some(h) if self.people_seen.contains(h) => {
                handler.add_person_again(index, person_handle, family_handle)?;
            }
            _ => handler.add_person(index, person_handle, family_handle)?,
        }
        if let Some(h) = person_handle {
            self.people_seen.insert(h.to_owned());
        }
        Ok(())
    }

    /// `__fill`: empty boxes for `mx_fill` generations of unknown ancestors.
    fn fill<H: AscendHandler>(
        &mut self,
        handler: &mut H,
        generation: i64,
        index: i64,
        mx_fill: i64,
    ) -> Result<(), H::Error> {
        if generation > self.max_generations || mx_fill == 0 {
            return Ok(());
        }
        handler.add_person((generation, index), None, None)?;
        if handler.take_stop() {
            return Ok(());
        }
        self.fill(handler, generation + 1, index * 2, mx_fill - 1)?;
        if mx_fill > 1 {
            handler.add_marriage((generation + 1, index * 2), None, None)?;
            if handler.take_stop() {
                return Ok(());
            }
        }
        self.fill(handler, generation + 1, index * 2 + 1, mx_fill - 1)
    }

    /// `__iterate`.
    fn iterate<H: AscendHandler>(
        &mut self,
        handler: &mut H,
        generation: i64,
        index: i64,
        person_handle: Option<&str>,
        full_family_handle: Option<&str>,
    ) -> Result<(), H::Error> {
        if generation > self.max_generations {
            return Ok(());
        }
        let Some(person_handle) = person_handle else {
            return self.fill(handler, generation, index, self.fill_out);
        };
        let person = self
            .database
            .get_person_from_handle(person_handle)
            .map_err(H::Error::from)?;
        self.add_person(
            handler,
            (generation, index),
            Some(person_handle),
            full_family_handle,
        )?;
        if handler.take_stop() {
            return Ok(());
        }
        let family_handle = person.get_main_parents_family_handle().cloned();
        let (father_handle, mother_handle) = match &family_handle {
            Some(fh) => {
                let family = self
                    .database
                    .get_family_from_handle(fh)
                    .map_err(H::Error::from)?;
                (
                    family.father_handle.clone().filter(|h| !h.is_empty()),
                    family.mother_handle.clone().filter(|h| !h.is_empty()),
                )
            }
            None => (None, None),
        };
        let fam = family_handle.as_deref();
        self.iterate(
            handler,
            generation + 1,
            index * 2,
            father_handle.as_deref(),
            fam,
        )?;
        if generation < self.max_generations {
            let at = (generation + 1, index * 2);
            if father_handle.is_some() {
                handler.add_marriage(at, father_handle.as_deref(), fam)?;
            } else if mother_handle.is_some() {
                handler.add_marriage(at, mother_handle.as_deref(), fam)?;
            } else if fam.is_some() {
                handler.add_marriage(at, None, fam)?;
            } else if self.fill_out > 0 {
                handler.add_marriage(at, None, None)?;
            }
            if handler.take_stop() {
                return Ok(());
            }
        }
        self.iterate(
            handler,
            generation + 1,
            index * 2 + 1,
            mother_handle.as_deref(),
            fam,
        )
    }

    /// `recurse(person_handle)`: walk from the person, generation 1, index 1.
    pub fn recurse<H: AscendHandler>(
        &mut self,
        handler: &mut H,
        person_handle: &str,
    ) -> Result<(), H::Error> {
        let person = self
            .database
            .get_person_from_handle(person_handle)
            .map_err(H::Error::from)?;
        let family = person.get_main_parents_family_handle().cloned();
        self.iterate(handler, 1, 1, Some(person_handle), family.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A number of generations of 0, as `maxgen=0` on the command line gives, does not stop Saga: it is one generation.
    #[test]
    fn no_generation_is_one_generation() {
        let db = saga_db::DbGeneric::new();
        let ascend = AscendPerson::new(&db, 0, -1);
        assert_eq!(ascend.max_generations, 1);
        assert_eq!(ascend.fill_out, 0);
    }
}
