//! Port of gramps/gen/lib/tag.py

use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::baseobj::{BaseObject, FromState, Handle, StateError, read};
use crate::tableobj::TableObject;

/// `Tag`: a tag that primary objects reference by handle, with a name, a colour and a priority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub handle: Option<Handle>,
    pub change: i64,
    /// Gramps `__name`, read through the `name` property.
    pub name: String,
    /// Gramps `__color`, "#rrrrggggbbbb".
    pub color: String,
    /// Gramps `__priority`: the lower, the higher the priority.
    pub priority: i64,
}

impl Default for Tag {
    fn default() -> Self {
        Self {
            handle: None,
            change: 0,
            name: String::new(),
            color: "#000000000000".to_owned(),
            priority: 0,
        }
    }
}

impl Tag {
    /// `Tag()`. `Tag(source)` is `clone`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `is_empty`: no name.
    pub fn is_empty(&self) -> bool {
        self.name.is_empty()
    }

    /// `are_equal`: same name, colour and priority; `None` compares with an empty tag.
    pub fn are_equal(&self, other: Option<&Tag>) -> bool {
        let empty = Tag::new();
        let other = other.unwrap_or(&empty);
        self.name == other.name && self.color == other.color && self.priority == other.priority
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn set_color(&mut self, color: impl Into<String>) {
        self.color = color.into();
    }

    pub fn get_color(&self) -> &str {
        &self.color
    }

    pub fn set_priority(&mut self, priority: i64) {
        self.priority = priority;
    }

    pub fn get_priority(&self) -> i64 {
        self.priority
    }
}

impl BaseObject for Tag {
    fn class_name(&self) -> &'static str {
        "Tag"
    }

    fn serialize(&self) -> Value {
        json!([
            self.handle,
            self.name,
            self.color,
            self.priority,
            self.change
        ])
    }

    /// The instance dictionary (`handle`, `change`), `_class`, then the three private attributes, as Gramps adds them after the base state.
    fn get_object_state(&self) -> Value {
        json!({
            "handle": self.handle,
            "change": self.change,
            "_class": "Tag",
            "name": self.name,
            "color": self.color,
            "priority": self.priority,
        })
    }

    fn get_text_data_list(&self) -> Vec<String> {
        vec![self.name.clone()]
    }
}

impl FromState for Tag {
    const CLASS_NAME: &'static str = "Tag";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 5, "Tag")?;
        let handle = read::opt_string(&items[0], "Tag handle")?;
        let name = read::string(&items[1], "Tag name")?;
        let color = read::string(&items[2], "Tag color")?;
        let priority = read::int(&items[3], "Tag priority")?;
        let change = read::int(&items[4], "Tag change")?;
        *self = Tag {
            handle,
            change,
            name,
            color,
            priority,
        };
        Ok(())
    }

    /// `name`, `color` and `priority` are required, as Gramps pops them; `handle` and `change` are read when present.
    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let required = |key: &str| {
            state
                .get(key)
                .ok_or_else(|| StateError(format!("KeyError: '{key}'")))
        };
        let name = read::string(required("name")?, "Tag name")?;
        let color = read::string(required("color")?, "Tag color")?;
        let priority = read::int(required("priority")?, "Tag priority")?;
        if let Some(v) = state.get("handle") {
            self.handle = read::opt_string(v, "Tag handle")?;
        }
        if let Some(v) = state.get("change") {
            self.change = read::int(v, "Tag change")?;
        }
        self.name = name;
        self.color = color;
        self.priority = priority;
        Ok(())
    }

    fn get_schema() -> Value {
        let tr = glocale();
        json!({
            "type": "object",
            "title": tr.gettext("Tag", ""),
            "properties": {
                "_class": {"enum": ["Tag"]},
                "handle": {
                    "type": "string",
                    "maxLength": 50,
                    "title": tr.gettext("Handle", ""),
                },
                "name": {"type": "string", "title": tr.gettext("Name", "")},
                "color": {
                    "type": "string",
                    "maxLength": 13,
                    "title": tr.gettext("Color", ""),
                },
                "priority": {
                    "type": "integer",
                    "minimum": 0,
                    "title": tr.gettext("Priority", ""),
                },
                "change": {"type": "integer", "title": tr.gettext("Last changed", "")},
            },
        })
    }
}

impl TableObject for Tag {
    fn handle(&self) -> Option<&Handle> {
        self.handle.as_ref()
    }
    fn handle_mut(&mut self) -> &mut Option<Handle> {
        &mut self.handle
    }
    fn change(&self) -> i64 {
        self.change
    }
    fn change_mut(&mut self) -> &mut i64 {
        &mut self.change
    }
}
