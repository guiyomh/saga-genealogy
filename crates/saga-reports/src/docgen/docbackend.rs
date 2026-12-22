//! Port of gramps/gen/plug/docbackend/docbackend.py.
//!
//! Gramps' `DocBackend` is a class its backends subclass, overriding class attributes (`SUPPORTED_MARKUP`, `STYLETAG_MARKUP`, `ESCAPE_FUNC`) and methods (`_create_xmltag`, `format_link`, `_checkfilename`). Here [`DocBackend`] is the state every backend holds (the file and its name, the cache of created tags) and [`Backend`] the methods, with what a subclass overrides as methods it may redefine.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Write};

use saga_model::grampstype::GrampsType;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleKind, StyleValue, StyledTextTagType};

use crate::tr;

/// The markup of a style tag: its opening and closing strings.
pub type Markup = (String, String);

/// `noescape`: the text unchanged, the default of backends.
pub fn noescape(text: &str) -> String {
    text.to_owned()
}

/// `DocBackendError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocBackendError(pub String);

impl std::fmt::Display for DocBackendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DocBackendError {}

impl From<DocBackendError> for std::io::Error {
    fn from(e: DocBackendError) -> Self {
        std::io::Error::other(e.0)
    }
}

/// `DocBackend.BOLD` … `SUBSCRIPT`: the backend's own markup types.
pub const BOLD: i32 = 0;
pub const ITALIC: i32 = 1;
pub const UNDERLINE: i32 = 2;
pub const FONTFACE: i32 = 3;
pub const FONTSIZE: i32 = 4;
pub const FONTCOLOR: i32 = 5;
pub const HIGHLIGHT: i32 = 6;
pub const SUPERSCRIPT: i32 = 7;
pub const LINK: i32 = 8;
pub const STRIKETHROUGH: i32 = 9;
pub const SUBSCRIPT: i32 = 10;

/// `STYLETYPE_MAP`: a `StyledTextTagType` value to the backend's markup type. Gramps fills it the first time a tag is looked up; the map is the identity on the eleven types.
pub fn styletype_map(typeval: i32) -> Option<i32> {
    match typeval {
        StyledTextTagType::BOLD => Some(BOLD),
        StyledTextTagType::ITALIC => Some(ITALIC),
        StyledTextTagType::UNDERLINE => Some(UNDERLINE),
        StyledTextTagType::FONTFACE => Some(FONTFACE),
        StyledTextTagType::FONTSIZE => Some(FONTSIZE),
        StyledTextTagType::FONTCOLOR => Some(FONTCOLOR),
        StyledTextTagType::HIGHLIGHT => Some(HIGHLIGHT),
        StyledTextTagType::SUPERSCRIPT => Some(SUPERSCRIPT),
        StyledTextTagType::LINK => Some(LINK),
        StyledTextTagType::STRIKETHROUGH => Some(STRIKETHROUGH),
        StyledTextTagType::SUBSCRIPT => Some(SUBSCRIPT),
        _ => None,
    }
}

/// `DocBackend.STYLETAG_MARKUP` of the base class: empty markup for the flags and links.
pub fn base_styletag_markup(tag: i32) -> Option<Markup> {
    match tag {
        BOLD | ITALIC | UNDERLINE | SUPERSCRIPT | LINK | STRIKETHROUGH | SUBSCRIPT => {
            Some((String::new(), String::new()))
        }
        _ => None,
    }
}

/// The state of `DocBackend`: the file name, the open file, and the tags created so far (the string keys Gramps adds to `STYLETAG_MARKUP`).
#[derive(Debug, Default)]
pub struct DocBackend {
    file: Option<BufWriter<File>>,
    pub filename: Option<String>,
    created: HashMap<String, Option<Markup>>,
}

impl DocBackend {
    /// `DocBackend(filename=None)`.
    pub fn new(filename: Option<&str>) -> Self {
        DocBackend {
            file: None,
            filename: filename.map(str::to_owned),
            created: HashMap::new(),
        }
    }

    /// `getf`.
    pub fn getf(&self) -> Option<&str> {
        self.filename.as_deref()
    }

    /// `setf`: only while no file is open.
    pub fn setf(&mut self, value: &str) -> Result<(), DocBackendError> {
        if self.file.is_some() {
            return Err(DocBackendError(tr("Close file first")));
        }
        self.filename = Some(value.to_owned());
        Ok(())
    }

    /// Whether the file is open.
    pub fn is_open(&self) -> bool {
        self.file.is_some()
    }
}

/// Python's slice `text[a:b]` on characters.
fn slice(text: &[char], a: i64, b: i64) -> String {
    let n = text.len() as i64;
    let fix = |i: i64| if i < 0 { (n + i).max(0) } else { i.min(n) };
    let (a, b) = (fix(a), fix(b));
    if a >= b {
        return String::new();
    }
    text[a as usize..b as usize].iter().collect()
}

/// Python's `text[a:b].find(sub)`, as an offset from `a`, or -1.
fn find_in(text: &[char], a: i64, b: i64, sub: &[char]) -> i64 {
    let piece: Vec<char> = slice(text, a, b).chars().collect();
    if sub.is_empty() {
        return 0;
    }
    piece
        .windows(sub.len())
        .position(|w| w == sub)
        .map_or(-1, |p| p as i64)
}

/// The methods of `DocBackend`; a backend overrides the class attributes and methods Gramps' subclasses override.
pub trait Backend {
    fn backend(&self) -> &DocBackend;
    fn backend_mut(&mut self) -> &mut DocBackend;

    /// `SUPPORTED_MARKUP`.
    fn supported_markup(&self) -> &'static [i32] {
        &[]
    }

    /// `STYLETAG_MARKUP[tag]` for the backend's markup types (not the created string keys).
    fn styletag_markup(&self, tag: i32) -> Option<Markup> {
        base_styletag_markup(tag)
    }

    /// `ESCAPE_FUNC()`.
    fn escape_func(&self) -> fn(&str) -> String {
        noescape
    }

    /// `escape(preformatted=False)`.
    fn escape(&self, _preformatted: bool) -> fn(&str) -> String {
        self.escape_func()
    }

    /// `_checkfilename`.
    fn checkfilename(&mut self) {}

    /// `open()`.
    fn open(&mut self) -> Result<(), DocBackendError> {
        let Some(filename) = self.backend().filename.clone() else {
            return Err(DocBackendError(tr("No filename given")));
        };
        if self.backend().file.is_some() {
            return Err(DocBackendError(
                tr("File %s already open, close it first.").replacen("%s", &filename, 1),
            ));
        }
        self.checkfilename();
        let filename = self.backend().filename.clone().unwrap_or_default();
        match File::create(&filename) {
            Ok(file) => {
                self.backend_mut().file = Some(BufWriter::new(file));
                Ok(())
            }
            Err(msg) => Err(DocBackendError(format!(
                "{}\n{msg}",
                tr("Could not create %s").replacen("%s", &filename, 1)
            ))),
        }
    }

    /// `close()`.
    fn close(&mut self) -> std::io::Result<()> {
        match self.backend_mut().file.take() {
            Some(mut file) => file.flush(),
            None => Err(std::io::Error::other("No file open")),
        }
    }

    /// `write(string)`.
    fn write_str(&mut self, string: &str) -> std::io::Result<()> {
        match self.backend_mut().file.as_mut() {
            Some(file) => file.write_all(string.as_bytes()),
            None => Err(std::io::Error::other("No file open")),
        }
    }

    /// `writelines(sequence)`.
    fn writelines(&mut self, sequence: &[&str]) -> std::io::Result<()> {
        for s in sequence {
            self.write_str(s)?;
        }
        Ok(())
    }

    /// `_create_xmltag(tagtype, value)`.
    fn create_xmltag(&self, tagtype: i32, _value: Option<&StyleValue>) -> Option<Markup> {
        if !self.supported_markup().contains(&tagtype) {
            return None;
        }
        Some((String::new(), String::new()))
    }

    /// `format_link(value)`: underline by default.
    fn format_link(&self, _value: &str) -> Option<Markup> {
        self.styletag_markup(UNDERLINE)
    }

    /// `find_tag_by_stag(s_tag)`: the markup of a style tag, created and kept on first use. A tag type Gramps does not know (where Python raises `KeyError`) has none.
    fn find_tag_by_stag(&mut self, s_tag: &StyledTextTag) -> Option<Markup> {
        let typeval = s_tag.name.value();
        if typeval == StyledTextTagType::LINK {
            let value = match &s_tag.value {
                Some(StyleValue::Str(s)) => s.clone(),
                Some(other) => value_str(Some(other)),
                None => "None".to_owned(),
            };
            return self.format_link(&value);
        }
        let kind = StyledTextTagType::STYLE_TYPE
            .iter()
            .find(|(t, _)| *t == typeval)
            .map(|(_, k)| *k)?;
        let tag_name = match kind {
            StyleKind::Bool => return self.styletag_markup(styletype_map(typeval)?),
            StyleKind::Str => format!("{typeval} {}", value_str(s_tag.value.as_ref())),
            StyleKind::Int => format!("{typeval} {}", value_int(s_tag.value.as_ref())),
        };
        if let Some(Some(tags)) = self.backend().created.get(&tag_name) {
            return Some(tags.clone());
        }
        let tags = self.create_xmltag(styletype_map(typeval)?, s_tag.value.as_ref());
        self.backend_mut().created.insert(tag_name, tags.clone());
        tags
    }

    /// `add_markup_from_styled(text, s_tags, split="", escape=True)`: the text with the markup of its tags, escaped by the backend's escape function (unless `escape` is false). With `split`, the tags are closed before and opened again after each occurrence of it, so that the text can be cut there. Tags may not overlap: `<b>a<i>b</b>c</i>` is written `<b>a</b><i><b>b</b>c</i>`.
    fn add_markup_from_styled(
        &mut self,
        text: &str,
        s_tags: &[StyledTextTag],
        split: &str,
        escape: bool,
    ) -> String {
        let esc: fn(&str) -> String = if escape { self.escape_func() } else { noescape };
        let text: Vec<char> = text.chars().collect();
        const FIRST: bool = true;
        const LAST: bool = false;
        let mut tagspos: HashMap<i64, Vec<(Markup, bool)>> = HashMap::new();
        for s_tag in s_tags {
            if let Some(tag) = self.find_tag_by_stag(s_tag) {
                for &(start, end) in &s_tag.ranges {
                    tagspos.entry(start).or_default().push((tag.clone(), FIRST));
                    tagspos
                        .entry(end)
                        .or_default()
                        .insert(0, (tag.clone(), LAST));
                }
            }
        }
        let len = text.len() as i64;
        let mut start: i64 = 0;
        let end = len;
        let mut keylist: Vec<i64> = tagspos.keys().copied().collect();
        keylist.sort_unstable();
        keylist.retain(|&x| x <= len);
        let mut opentags: Vec<Markup> = Vec::new();
        let mut otext = String::new();
        let split_chars: Vec<char> = split.chars().collect();
        let lensplit = split_chars.len() as i64;

        let write_upto = |otext: &mut String, start: &mut i64, pos: i64, opentags: &[Markup]| {
            if !split.is_empty() {
                let mut splitpos = find_in(&text, *start, pos, &split_chars);
                while splitpos != -1 {
                    otext.push_str(&esc(&slice(&text, *start, *start + splitpos)));
                    for opentag in opentags.iter().rev() {
                        otext.push_str(&opentag.1);
                    }
                    otext.push_str(&esc(split));
                    for opentag in opentags {
                        otext.push_str(&opentag.0);
                    }
                    *start += splitpos + lensplit;
                    splitpos = find_in(&text, *start, pos, &split_chars);
                }
            }
            otext.push_str(&esc(&slice(&text, *start, pos)));
        };

        for pos in keylist {
            if pos > start {
                write_upto(&mut otext, &mut start, pos, &opentags);
            }
            for (tag, kind) in &tagspos[&pos] {
                for opentag in opentags.iter().rev() {
                    otext.push_str(&opentag.1);
                }
                if *kind == FIRST {
                    opentags.insert(0, tag.clone());
                } else {
                    opentags.retain(|x| x != tag);
                }
                for opentag in &opentags {
                    otext.push_str(&opentag.0);
                }
            }
            start = pos;
        }
        if !opentags.is_empty() {
            // Gramps prints a warning here: more style tags than the text is long; the tags are kept open to the end.
            let pos = len;
            if pos > start {
                write_upto(&mut otext, &mut start, pos, &opentags);
            }
            for opentag in opentags.iter().rev() {
                otext.push_str(&opentag.1);
            }
        } else {
            otext.push_str(&esc(&slice(&text, start, end)));
        }
        otext
    }
}

/// Python's `"%s" % value` of a tag value.
fn value_str(value: Option<&StyleValue>) -> String {
    match value {
        None => "None".to_owned(),
        Some(StyleValue::Str(s)) => s.clone(),
        Some(StyleValue::Int(i)) => i.to_string(),
        Some(StyleValue::Bool(true)) => "True".to_owned(),
        Some(StyleValue::Bool(false)) => "False".to_owned(),
    }
}

/// Python's `int(value)` of a tag value (0 where Python would raise).
fn value_int(value: Option<&StyleValue>) -> i64 {
    match value {
        Some(StyleValue::Int(i)) => *i,
        Some(StyleValue::Bool(b)) => i64::from(*b),
        Some(StyleValue::Str(s)) => s.trim().parse().unwrap_or(0),
        None => 0,
    }
}

/// A plain `DocBackend`, as Gramps instantiates the base class.
#[derive(Debug, Default)]
pub struct PlainBackend(pub DocBackend);

impl Backend for PlainBackend {
    fn backend(&self) -> &DocBackend {
        &self.0
    }
    fn backend_mut(&mut self) -> &mut DocBackend {
        &mut self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noescape_keeps_the_text() {
        assert_eq!(noescape("<a & b>"), "<a & b>");
    }

    #[test]
    fn a_plain_backend_writes_no_markup() {
        let tag = StyledTextTag::new(
            StyledTextTagType::from_value(StyledTextTagType::BOLD),
            None,
            vec![(0, 2)],
        );
        let mut b = PlainBackend::default();
        assert_eq!(b.add_markup_from_styled("ab<c", &[tag], "", true), "ab<c");
    }

    #[test]
    fn open_needs_a_filename() {
        let mut b = PlainBackend::default();
        assert_eq!(b.open().unwrap_err().0, "No filename given");
    }
}
