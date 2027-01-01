//! Port of gramps/plugins/tool/check.py
//!
//! What is wrong in a record alone: its ID, its names, its texts, its file.

use std::collections::HashSet;

use saga_db::dbconst::{ALL_KEYS, ObjKey};
use saga_db::file::{create_checksum, find_file, media_path_full};
use saga_db::{DbError, DbObject};
use saga_model::baseobj::BaseObject;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
use saga_model::tableobj::TableObject;
use saga_model::tag::Tag;

use super::super::ToolError;
use super::{CheckIntegrity, Finding, Problem};
use crate::display_name::displayer;

impl CheckIntegrity<'_> {
    /// `cleanup_empty_objects`: remove the records whose state, but for the change time, the ID and the handle, is that of a new one.
    pub(super) fn remove_empty_records(&mut self) -> Result<(), ToolError> {
        for key in [
            ObjKey::Person,
            ObjKey::Family,
            ObjKey::Event,
            ObjKey::Source,
            ObjKey::Citation,
            ObjKey::Place,
            ObjKey::Media,
            ObjKey::Repository,
            ObjKey::Note,
        ] {
            let mut new = with_type!(key, T => T::default().get_object_state());
            let new = new.as_object_mut().map(std::mem::take).unwrap_or_default();
            let says_nothing = |state: &serde_json::Value| {
                new.iter().all(|(field, value)| {
                    ["change", "saga_id", "handle"].contains(&field.as_str())
                        || state.get(field) == Some(value)
                })
            };
            let rows = self.db.iter_raw_data(key);
            let empty = rows.filter_map(|row| match row {
                Ok((handle, state)) => says_nothing(&state).then_some(Ok(handle)),
                Err(error) => Some(Err(error)),
            });
            for handle in empty.collect::<Result<Vec<_>, _>>()? {
                self.note(Problem::EmptyRecord, key, &handle)?;
                self.db.remove(key, &handle, &mut self.trans);
                *self.corrected.empty_records.entry(key).or_default() += 1;
            }
        }
        Ok(())
    }

    /// `fix_alt_place_names`: drop the empty alternative names, those equal to the name, and repeats.
    pub(super) fn correct_place_names(&mut self) -> Result<(), ToolError> {
        for handle in self.db.get_handles(ObjKey::Place) {
            let mut place: Place = self.load(&handle)?;
            let mut names = Vec::new();
            for name in &place.alt_names {
                if !name.value.is_empty() && *name != place.name && !names.contains(name) {
                    names.push(name.clone());
                }
            }
            if names.len() != place.alt_names.len() {
                self.note(Problem::PlaceNames, ObjKey::Place, &handle)?;
                place.alt_names = names;
                self.commit(&mut place);
                self.corrected.place_names += 1;
            }
        }
        Ok(())
    }

    /// `fix_ctrlchars_in_notes`: the control characters of the notes become spaces, which keeps the places of the styles.
    pub(super) fn replace_control_characters(&mut self) -> Result<(), ToolError> {
        // A vertical tab and a form feed go, as in `strip_dict`.
        let goes = |c: char| c < ' ' && !['\t', '\n', '\r'].contains(&c);
        for handle in self.db.get_handles(ObjKey::Note) {
            let mut note: Note = self.load(&handle)?;
            if note.text.string.contains(goes) {
                self.note(Problem::ControlCharacters, ObjKey::Note, &handle)?;
                note.text.string = note.text.string.replace(goes, " ");
                self.commit(&mut note);
            }
        }
        Ok(())
    }

    fn full_path(&self, media: &Media) -> Result<String, ToolError> {
        let save_path = self.save_path.as_deref();
        Ok(media_path_full(self.db, &media.path, save_path, &self.env)?)
    }

    /// `cleanup_missing_photos` from the command line: the media whose file is missing are only listed.
    pub(super) fn list_missing_files(&mut self) -> Result<(), ToolError> {
        for handle in self.db.get_handles(ObjKey::Media) {
            let path = self.full_path(&self.load(&handle)?)?;
            let on_the_web = path.starts_with("http://") || path.starts_with("https://");
            if !path.is_empty() && !on_the_web && find_file(&path).is_empty() {
                self.note(Problem::FileMissing, ObjKey::Media, &handle)?;
                self.corrected.missing_files += 1;
            }
        }
        Ok(())
    }

    /// `check_checksum`: the checksum of each media file. Where the file cannot be read, Gramps erases the one known, which tells the file when it is found again: Saga keeps it. Only a repair does it: a verification would read every photo and every film, and hold the window meanwhile.
    pub(super) fn update_checksums(&mut self) -> Result<(), ToolError> {
        if self.verifying {
            return Ok(());
        }
        for handle in self.db.get_handles(ObjKey::Media) {
            let mut media: Media = self.load(&handle)?;
            let checksum = create_checksum(&self.full_path(&media)?);
            if checksum.is_empty() || checksum == media.checksum {
                continue;
            }
            if !media.checksum.is_empty() {
                self.note(Problem::FileChanged, ObjKey::Media, &handle)?;
            }
            media.checksum = checksum;
            self.commit(&mut media);
        }
        Ok(())
    }

    /// `cleanup_deleted_name_formats`: names that use a deleted name format go back to the default one; the formats are then dropped from the name displayer, and the tree keeps the displayer's custom formats.
    pub(super) fn correct_name_formats(&mut self) -> Result<(), ToolError> {
        let formats = self.db.name_formats.iter();
        let deleted: Vec<i64> = formats
            .filter(|format| !format[3].as_bool().unwrap_or(false))
            .filter_map(|format| format[0].as_i64())
            .collect();
        for handle in self.db.get_handles(ObjKey::Person) {
            let mut person: Person = self.load(&handle)?;
            let mut changed = false;
            let names = std::iter::once(&mut person.primary_name);
            for name in names.chain(&mut person.alternate_names) {
                for format in [&mut name.sort_as, &mut name.display_as] {
                    if deleted.contains(format) {
                        *format = Name::DEF;
                        changed = true;
                    }
                }
            }
            if changed {
                self.note(Problem::NameFormat, ObjKey::Person, &handle)?;
                self.commit(&mut person);
                self.corrected.name_formats += 1;
            }
        }
        if self.verifying {
            // The name displayer is that of the whole application.
            return Ok(());
        }
        let mut displayer = displayer();
        for number in deleted {
            displayer.del_name_format(number);
        }
        let formats = displayer.get_name_format(false, true, false).into_iter();
        self.db.name_formats = formats
            .map(|(number, name, format, active)| serde_json::json!([number, name, format, active]))
            .collect();
        Ok(())
    }

    /// `fix_duplicated_sagaid`: in each table, a record whose ID an earlier one has gets a new one.
    pub(super) fn correct_same_ids(&mut self) -> Result<(), ToolError> {
        for key in [
            ObjKey::Citation,
            ObjKey::Event,
            ObjKey::Family,
            ObjKey::Media,
            ObjKey::Note,
            ObjKey::Person,
            ObjKey::Place,
            ObjKey::Repository,
            ObjKey::Source,
        ] {
            with_type!(key, T => self.correct_ids_of::<T>()?);
        }
        Ok(())
    }

    fn correct_ids_of<T: DbObject>(&mut self) -> Result<(), ToolError> {
        let mut seen = HashSet::new();
        for mut record in self.all::<T>()? {
            if seen.insert(record.db_saga_id().map(str::to_owned)) {
                continue;
            }
            let id = self.db.find_next_saga_id(T::KEY)?;
            let handle = record.handle().cloned().unwrap_or_default();
            self.note(Problem::SameId(id.clone()), T::KEY, &handle)?;
            record.db_set_saga_id(id.clone());
            self.commit(&mut record);
            self.corrected.same_ids += 1;
            seen.insert(Some(id));
        }
        Ok(())
    }

    /// The records of a table, in the order they were added.
    fn all<T: DbObject>(&self) -> Result<Vec<T>, DbError> {
        self.db.iter_objects().collect()
    }

    /// `check_note_links`: drop the links of the notes to records that do not exist.
    pub(super) fn remove_dead_note_links(&mut self) -> Result<(), ToolError> {
        for mut note in self.all::<Note>()? {
            let handle = note.handle().cloned().unwrap_or_default();
            let (dead, kept): (Vec<_>, Vec<_>) = note
                .text
                .get_tags()
                .iter()
                .cloned()
                .partition(|tag| self.is_dead_link(tag));
            for _ in &dead {
                self.note(Problem::NoteLink, ObjKey::Note, &handle)?;
            }
            self.corrected.bad_note_links += dead.len();
            // Gramps stores every note again.
            if !dead.is_empty() || self.as_gramps {
                note.text.set_tags(kept);
                self.commit(&mut note);
            }
        }
        Ok(())
    }

    /// Whether this is a link to a record that does not exist. A link that does not read `class/property/value`, or names no class, is left alone.
    fn is_dead_link(&self, tag: &StyledTextTag) -> bool {
        if tag.name.value() == StyledTextTagType::LINK
            && let Some(StyleValue::Str(link)) = &tag.value
            && let Some(link) = link.strip_prefix("gramps://")
            && let [class, property, value] = link.split('/').collect::<Vec<_>>()[..]
            && let Some(key) = ALL_KEYS
                .into_iter()
                .find(|key| key.class_name().eq_ignore_ascii_case(class))
        {
            match property {
                "handle" => !self.db.has_handle(key, value),
                "gramps_id" => !self.db.has_saga_id(key, value),
                _ => false,
            }
        } else {
            false
        }
    }

    /// `fix_duplicated_event_role_names`: custom event roles that bear the name of a standard role become that role.
    pub(super) fn correct_event_roles(&mut self) -> Result<(), ToolError> {
        let standard = EventRoleType::get_standard_names();
        let mut twice = self.db.get_event_roles();
        twice.retain(|role| standard.contains(role));
        if twice.is_empty() {
            return Ok(());
        }
        self.corrected.duplicate_roles = twice.len();
        self.findings.extend(twice.iter().map(|role| Finding {
            problem: Problem::RoleTwice,
            record: None,
            name: role.clone(),
            saga_id: String::new(),
        }));
        for mut person in self.all::<Person>()? {
            if self.correct_roles_of(&mut person.event_ref_list, &twice) {
                self.commit(&mut person);
            }
        }
        for mut family in self.all::<Family>()? {
            if self.correct_roles_of(&mut family.event_ref_list, &twice) {
                self.commit(&mut family);
            }
        }
        for role in &twice {
            self.db.discard_custom_type("event_roles", role);
        }
        Ok(())
    }

    /// Returns whether a role changed.
    fn correct_roles_of(&mut self, events: &mut [EventRef], twice: &[String]) -> bool {
        let before = self.corrected.duplicate_role_references;
        for event in events {
            let role = event.role.string();
            if event.role.value() == EventRoleType::CUSTOM && twice.contains(&role) {
                event.role = EventRoleType::from_string(&role);
                self.corrected.duplicate_role_references += 1;
            }
        }
        self.corrected.duplicate_role_references > before
    }
}
