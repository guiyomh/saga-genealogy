//! Port of gramps/gen/filters/rules/note/_hasnote.py: the notes with a text and a type.

use std::sync::{Arc, Mutex};

use saga_model::grampstype::GrampsType;
use saga_model::notetype::NoteType;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.note.HasNote`.
pub static CLASS: RuleClass = RuleClass {
    module: "note",
    class_name: "HasNote",
    labels: &[Msg::tr("Text:"), Msg::tr("Note type:")],
    name: Msg::tr("Notes matching parameters"),
    description: Msg::tr("Matches Notes with particular parameters"),
    category: Msg::tr("General filters"),
    allow_regex: true,
    namespace: None,
    make,
};

/// `HasNote`.
#[derive(Debug)]
pub struct HasNote {
    base: RuleBase,
    /// `note_type`: `None` until a rule with a type is prepared, and kept by a later `prepare` without one, as in Gramps.
    note_type: Mutex<Option<NoteType>>,
}

/// `HasNote(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasNote {
        base: RuleBase::new(class, arg, use_regex, use_case),
        note_type: Mutex::new(None),
    })
}

impl Rule for HasNote {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        let note_type = self.base.arg(1)?;
        if !note_type.is_empty() {
            *self.note_type.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(NoteType::from_xml_str(&note_type));
        }
        Ok(())
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Note(note) = obj else {
            return Err(obj.no_attribute("text"));
        };
        if !self.base.match_substring(0, &note.text.to_string())? {
            return Ok(false);
        }
        let note_type = self
            .note_type
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(note_type) = note_type {
            if note_type.is_custom() && self.base.use_regex {
                let regex = self
                    .base
                    .regex(1)
                    .ok_or_else(|| Error::attribute("NoneType", "search"))?;
                if !regex.is_match(&note.r#type.to_string()) {
                    return Ok(false);
                }
            } else if !note.r#type.eq_type(&note_type) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
