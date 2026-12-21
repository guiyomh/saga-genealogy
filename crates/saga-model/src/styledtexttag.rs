//! Port of gramps/gen/lib/styledtexttag.py

use std::cmp::Ordering;

use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::baseobj::{BaseObject, FromState, StateError, read};
use crate::grampstype::GrampsType;
use crate::styledtexttagtype::{StyleValue, StyledTextTagType};

/// `StyledTextTag`: one formatting tag of a [`StyledText`](crate::styledtext::StyledText), with the ranges of the string where it applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledTextTag {
    /// The type of the tag (bold, font colour, link…).
    pub name: StyledTextTagType,
    /// The value of the tag: `None`, a flag, a text (colour, font, link) or a number (font size). The schema lists only null, string and integer, but Gramps writes `True` for bold and italic tags (`welcomegramplet.py`, `testcasegenerator.py`).
    pub value: Option<StyleValue>,
    /// (start, end) character offsets into the string.
    pub ranges: Vec<(i64, i64)>,
}

impl Default for StyledTextTag {
    fn default() -> Self {
        Self::new(StyledTextTagType::new(), None, Vec::new())
    }
}

impl StyledTextTag {
    /// `StyledTextTag(name, value, ranges)`.
    pub fn new(
        name: StyledTextTagType,
        value: Option<StyleValue>,
        ranges: Vec<(i64, i64)>,
    ) -> Self {
        Self {
            name,
            value,
            ranges,
        }
    }

    /// The order of the serialized tuples, `((value, string), value, ranges)`, as Python `sort` compares them in `StyledText.serialize`. Python raises `TypeError` when two tags of the same type have values of different kinds (`None`, number, text); Saga orders them `None`, then numbers, then texts. See `port/notes.md`, M2.
    pub fn serial_cmp(&self, other: &Self) -> Ordering {
        (self.name.value(), self.name.custom_string())
            .cmp(&(other.name.value(), other.name.custom_string()))
            .then_with(|| value_cmp(self.value.as_ref(), other.value.as_ref()))
            .then_with(|| self.ranges.cmp(&other.ranges))
    }
}

/// Python comparison of two tag values; `True` equals 1 as in Python.
fn value_cmp(a: Option<&StyleValue>, b: Option<&StyleValue>) -> Ordering {
    fn key(v: Option<&StyleValue>) -> (u8, i64, &str) {
        match v {
            None => (0, 0, ""),
            Some(StyleValue::Bool(b)) => (1, i64::from(*b), ""),
            Some(StyleValue::Int(i)) => (1, *i, ""),
            Some(StyleValue::Str(s)) => (2, 0, s.as_str()),
        }
    }
    key(a).cmp(&key(b))
}

/// A tag value as JSON.
pub fn value_to_json(value: Option<&StyleValue>) -> Value {
    match value {
        None => Value::Null,
        Some(StyleValue::Bool(b)) => json!(b),
        Some(StyleValue::Int(i)) => json!(i),
        Some(StyleValue::Str(s)) => json!(s),
    }
}

/// A tag value read from JSON.
pub fn value_from_json(value: &Value) -> Result<Option<StyleValue>, StateError> {
    match value {
        Value::Null => Ok(None),
        Value::Bool(b) => Ok(Some(StyleValue::Bool(*b))),
        Value::String(s) => Ok(Some(StyleValue::Str(s.clone()))),
        Value::Number(n) => n
            .as_i64()
            .map(|i| Some(StyleValue::Int(i)))
            .ok_or_else(|| StateError(format!("StyledTextTag value: integer expected, got {n}"))),
        other => Err(StateError(format!(
            "StyledTextTag value: null, boolean, string or integer expected, got {other}"
        ))),
    }
}

fn ranges_to_json(ranges: &[(i64, i64)]) -> Value {
    Value::Array(ranges.iter().map(|(s, e)| json!([s, e])).collect())
}

fn ranges_from_json(value: &Value) -> Result<Vec<(i64, i64)>, StateError> {
    read::array(value, "StyledTextTag ranges")?
        .iter()
        .map(|pair| {
            let items = read::tuple(pair, 2, "StyledTextTag range")?;
            Ok((
                read::int(&items[0], "StyledTextTag range")?,
                read::int(&items[1], "StyledTextTag range")?,
            ))
        })
        .collect()
}

fn type_from_serial(data: &Value) -> Result<StyledTextTagType, StateError> {
    let items = read::tuple(data, 2, "StyledTextTagType")?;
    let value = read::int(&items[0], "StyledTextTagType value")?;
    let value = i32::try_from(value)
        .map_err(|_| StateError(format!("StyledTextTagType value out of range: {value}")))?;
    let string = read::string(&items[1], "StyledTextTagType string")?;
    Ok(StyledTextTagType::unserialize((value, &string)))
}

impl BaseObject for StyledTextTag {
    fn class_name(&self) -> &'static str {
        "StyledTextTag"
    }

    fn serialize(&self) -> Value {
        let (value, string) = GrampsType::serialize(&self.name);
        json!([
            [value, string],
            value_to_json(self.value.as_ref()),
            ranges_to_json(&self.ranges)
        ])
    }

    /// The Gramps state is the instance dictionary followed by `_class`.
    fn get_object_state(&self) -> Value {
        json!({
            "name": GrampsType::get_object_state(&self.name),
            "value": value_to_json(self.value.as_ref()),
            "ranges": ranges_to_json(&self.ranges),
            "_class": "StyledTextTag",
        })
    }
}

impl FromState for StyledTextTag {
    const CLASS_NAME: &'static str = "StyledTextTag";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 3, "StyledTextTag")?;
        let name = type_from_serial(&items[0])?;
        self.value = value_from_json(&items[1])?;
        self.ranges = ranges_from_json(&items[2])?;
        self.name = name;
        Ok(())
    }

    /// `ranges` is required, as Gramps reads `attr_dict["ranges"]`; `name` and `value` are read when present.
    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let ranges = state
            .get("ranges")
            .ok_or_else(|| StateError("KeyError: 'ranges'".to_owned()))?;
        self.ranges = ranges_from_json(ranges)?;
        if let Some(name) = state.get("name") {
            self.name = StyledTextTagType::from_object_state(name).ok_or_else(|| {
                StateError(format!("StyledTextTag name: type expected, got {name}"))
            })?;
        }
        if let Some(value) = state.get("value") {
            self.value = value_from_json(value)?;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let tr = glocale();
        json!({
            "type": "object",
            "title": tr.gettext("Tag", ""),
            "properties": {
                "_class": {"enum": ["StyledTextTag"]},
                "name": StyledTextTagType::get_schema(),
                "value": {
                    "type": ["null", "string", "integer"],
                    "title": tr.gettext("Value", ""),
                },
                "ranges": {
                    "type": "array",
                    "items": {
                        "type": "array",
                        "items": {"type": "integer"},
                        "minItems": 2,
                        "maxItems": 2,
                    },
                    "title": tr.gettext("Ranges", ""),
                },
            },
        })
    }
}
