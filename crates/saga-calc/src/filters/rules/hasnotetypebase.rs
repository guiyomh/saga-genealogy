//! Port of gramps/gen/filters/rules/_hasnotetypebase.py: the objects with a note of a type.

use std::sync::{Arc, Mutex};

use saga_model::grampstype::GrampsType;
use saga_model::notetype::NoteType;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `HasNoteTypeBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasNoteTypeBase",
    labels: &[Msg::tr("Note type:")],
    name: Msg::tr("Objects with notes with the particular type"),
    description: Msg::tr("Matches notes with the particular type "),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::hasnotetypebase::make,
};

/// `HasNoteTypeBase`.
#[derive(Debug)]
pub struct HasNoteTypeBase {
    base: RuleBase,
    /// `note_type`: set by `prepare` when the type is given, kept otherwise.
    note_type: Mutex<Option<NoteType>>,
}

/// `HasNoteTypeBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasNoteTypeBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        note_type: Mutex::new(None),
    })
}

impl Rule for HasNoteTypeBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let text = self.base.arg(0)?;
        if !text.is_empty() {
            *self.note_type.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(NoteType::from_xml_str(&text));
        }
        Ok(())
    }

    /// Gramps compares each note's type with `None` when no type is given, which raises an `AttributeError`.
    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let note_type = self
            .note_type
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        for notehandle in obj.note_list()? {
            let note = db.get_note_from_handle(notehandle)?;
            let Some(note_type) = &note_type else {
                return Err(Error::attribute("NoneType", "value"));
            };
            if note.get_type().eq_type(note_type) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
