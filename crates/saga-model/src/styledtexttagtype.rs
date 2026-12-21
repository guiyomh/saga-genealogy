//! Port of gramps/gen/lib/styledtexttagtype.py

use crate::gramps_type;

gramps_type! {
    /// Gramps `StyledTextTagType`: text formatting tag type definition.
    pub enum StyledTextTagType: "StyledTextTagType" {
        Bold = BOLD = 0,
        Italic = ITALIC = 1,
        Underline = UNDERLINE = 2,
        Fontface = FONTFACE = 3,
        Fontsize = FONTSIZE = 4,
        Fontcolor = FONTCOLOR = 5,
        Highlight = HIGHLIGHT = 6,
        Superscript = SUPERSCRIPT = 7,
        Link = LINK = 8,
        Strikethrough = STRIKETHROUGH = 9,
        Subscript = SUBSCRIPT = 10,
    }
    custom: NONE_TYPE = -1;
    default: NONE_TYPE;
    datamap: [
        (BOLD, "Bold", "bold"),
        (ITALIC, "Italic", "italic"),
        (UNDERLINE, "Underline", "underline"),
        (FONTFACE, "Fontface", "fontface"),
        (FONTSIZE, "Fontsize", "fontsize"),
        (FONTCOLOR, "Fontcolor", "fontcolor"),
        (HIGHLIGHT, "Highlight", "highlight"),
        (SUPERSCRIPT, "Superscript", "superscript"),
        (LINK, "Link", "link"),
        (STRIKETHROUGH, "Strikethrough", "strikethrough"),
        (SUBSCRIPT, "Subscript", "subscript"),
    ];
}

/// The kind of value a style tag carries (Gramps `STYLE_TYPE`, a Python type).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleKind {
    /// Python `bool`.
    Bool,
    /// Python `str`.
    Str,
    /// Python `int`.
    Int,
}

/// A style tag value (the values of Gramps `STYLE_DEFAULT`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StyleValue {
    /// A flag.
    Bool(bool),
    /// A text: font face, colour or link.
    Str(String),
    /// A number: font size.
    Int(i64),
}

impl StyledTextTagType {
    /// Gramps `STYLE_TYPE`, in Gramps order.
    pub const STYLE_TYPE: &'static [(i32, StyleKind)] = &[
        (Self::BOLD, StyleKind::Bool),
        (Self::ITALIC, StyleKind::Bool),
        (Self::UNDERLINE, StyleKind::Bool),
        (Self::FONTCOLOR, StyleKind::Str),
        (Self::HIGHLIGHT, StyleKind::Str),
        (Self::FONTFACE, StyleKind::Str),
        (Self::FONTSIZE, StyleKind::Int),
        (Self::SUPERSCRIPT, StyleKind::Bool),
        (Self::LINK, StyleKind::Str),
        (Self::STRIKETHROUGH, StyleKind::Bool),
        (Self::SUBSCRIPT, StyleKind::Bool),
    ];

    /// Gramps `STYLE_DEFAULT`, in Gramps order.
    pub fn style_default() -> Vec<(i32, StyleValue)> {
        vec![
            (Self::BOLD, StyleValue::Bool(false)),
            (Self::ITALIC, StyleValue::Bool(false)),
            (Self::UNDERLINE, StyleValue::Bool(false)),
            (Self::FONTCOLOR, StyleValue::Str("#000000".to_owned())),
            (Self::HIGHLIGHT, StyleValue::Str("#FFFFFF".to_owned())),
            (Self::FONTFACE, StyleValue::Str("Sans".to_owned())),
            (Self::FONTSIZE, StyleValue::Int(10)),
            (Self::SUPERSCRIPT, StyleValue::Bool(false)),
            (Self::LINK, StyleValue::Str(String::new())),
            (Self::STRIKETHROUGH, StyleValue::Bool(false)),
            (Self::SUBSCRIPT, StyleValue::Bool(false)),
        ]
    }
}
