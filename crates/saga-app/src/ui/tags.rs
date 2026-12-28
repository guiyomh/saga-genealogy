//! What sets the tags of a page.

use gpui::{AnyElement, prelude::*};

use crate::i18n::tr;
use crate::ui::click::Navigate;
use crate::ui::text::text_action;

/// What sets the tags of a sheet: "+ Tag", and the open tag form (`Workspace::render_tag_form`), which takes its place.
#[derive(Default)]
pub struct TagMarks {
    pub add: Option<Navigate>,
    pub form: Option<AnyElement>,
}

impl TagMarks {
    /// "+ Tag" while the form is closed, then the form: `prefix` names them ("sheet-add-tag").
    pub fn elements(self, prefix: &str) -> Vec<AnyElement> {
        match (self.form, self.add) {
            (Some(form), _) => vec![form],
            (None, Some(add)) => {
                vec![text_action(format!("{prefix}-add-tag"), tr("+ Tag"), add).into_any_element()]
            }
            (None, None) => Vec::new(),
        }
    }
}
