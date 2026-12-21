//! Port of gramps/gen/utils/cast.py.
//!
//! Converts the text of a preference or an option to the type of a value, as the command line (`-c`) and the report options do.
//!
//! Deviation (`port/notes.md`, M6): where Gramps returns `None` as the converter of a type it does not know (a `dict`, `None`), calling it raises `TypeError`; [`convert`] returns [`ConfigError::Type`].

use saga_i18n::glocale;

use crate::configmanager::{ConfigError, py_float, py_int};
use crate::pyvalue::{PyType, PyValue};

/// `cast_to_bool`.
pub fn cast_to_bool(val: &str) -> bool {
    let tr = glocale();
    val == "True"
        || val == "true"
        || val == tr.gettext("True", "")
        || val == tr.gettext("true", "")
        || val == "1"
}

/// The converters `get_type_converter` and `get_type_converter_by_name` return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Converter {
    /// `str`.
    Str,
    /// `int`.
    Int,
    /// `float`.
    Float,
    /// `cast_to_bool`.
    Bool,
    /// `list`: the list of the text's characters.
    List,
}

impl Converter {
    /// Apply the converter to `text`.
    pub fn apply(self, text: &str) -> Result<PyValue, ConfigError> {
        Ok(match self {
            Converter::Str => PyValue::Str(text.to_owned()),
            Converter::Int => PyValue::Int(py_int(text)?),
            Converter::Float => PyValue::Float(py_float(text)?),
            Converter::Bool => PyValue::Bool(cast_to_bool(text)),
            Converter::List => {
                PyValue::List(text.chars().map(|c| PyValue::Str(c.to_string())).collect())
            }
        })
    }
}

/// `get_type_converter`: the function that converts a text into the type of `val`; `None` for other types.
pub fn get_type_converter(val: &PyValue) -> Option<Converter> {
    match val.py_type() {
        PyType::Str => Some(Converter::Str),
        PyType::Int => Some(Converter::Int),
        PyType::Float => Some(Converter::Float),
        PyType::Bool => Some(Converter::Bool),
        PyType::List | PyType::Tuple => Some(Converter::List),
        _ => None,
    }
}

/// `get_type_converter(val)(text)`.
pub fn convert(val: &PyValue, text: &str) -> Result<PyValue, ConfigError> {
    get_type_converter(val)
        .ok_or_else(|| ConfigError::Type("'NoneType' object is not callable".to_owned()))?
        .apply(text)
}

/// `type_name`: "int", "float", "bool", else "unicode".
pub fn type_name(val: &PyValue) -> &'static str {
    match val.py_type() {
        PyType::Int => "int",
        PyType::Float => "float",
        PyType::Bool => "bool",
        _ => "unicode",
    }
}

/// `get_type_converter_by_name`.
pub fn get_type_converter_by_name(val_str: &str) -> Converter {
    match val_str {
        "int" => Converter::Int,
        "float" => Converter::Float,
        "bool" => Converter::Bool,
        _ => Converter::Str,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converters_follow_python() {
        assert!(
            convert(&PyValue::Int(1), " 12 ")
                .unwrap()
                .py_eq(&PyValue::Int(12))
        );
        assert!(convert(&PyValue::Int(1), "1.5").is_err());
        assert!(
            convert(&PyValue::Bool(false), "1")
                .unwrap()
                .py_eq(&PyValue::Bool(true))
        );
        assert!(
            convert(&PyValue::Bool(false), "yes")
                .unwrap()
                .py_eq(&PyValue::Bool(false))
        );
        assert!(
            convert(&PyValue::List(vec![]), "ab")
                .unwrap()
                .py_eq(&PyValue::str_list(&["a", "b"]))
        );
        assert!(convert(&PyValue::None, "x").is_err());
        assert_eq!(type_name(&PyValue::from("x")), "unicode");
    }
}
