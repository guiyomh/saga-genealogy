//! Port of gramps/gen/plug/docgen/textdoc.py.

use saga_model::styledtext::StyledText;

use super::basedoc::Doc;

/// `URL_PATTERN`.
pub const URL_PATTERN: &str =
    r#"(((https?|mailto):)(//([^ /?#"]*))?([^ ?#"]*)(\?([^ #"]*))?(#([^ "]*))?)"#;

/// The byte ranges of `text` that `URL_PATTERN` matches, found by hand: a scheme `http:`, `https:` or `mailto:`, an optional `//` and host, a path, an optional query and an optional fragment.
pub fn url_spans(text: &str) -> Vec<std::ops::Range<usize>> {
    let b = text.as_bytes();
    let n = b.len();
    let span = |mut j: usize, stop: &[u8]| {
        while j < n && !stop.contains(&b[j]) {
            j += 1;
        }
        j
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        let rest = &b[i..];
        let scheme = if rest.starts_with(b"https:") {
            6
        } else if rest.starts_with(b"http:") {
            5
        } else if rest.starts_with(b"mailto:") {
            7
        } else {
            i += 1;
            continue;
        };
        let mut j = i + scheme;
        if b[j..].starts_with(b"//") {
            j = span(j + 2, b" /?#\"");
        }
        j = span(j, b" ?#\"");
        if j < n && b[j] == b'?' {
            j = span(j + 1, b" #\"");
        }
        if j < n && b[j] == b'#' {
            j = span(j + 1, b" \"");
        }
        out.push(i..j);
        i = j;
    }
    out
}

/// Alphabetical index.
pub const INDEX_TYPE_ALP: i64 = 0;
/// Table of contents.
pub const INDEX_TYPE_TOC: i64 = 1;
/// Internal link source.
pub const LOCAL_HYPERLINK: i64 = 2;
/// Internal link destination.
pub const LOCAL_TARGET: i64 = 3;

/// `IndexMark`: an entry of the index or the table of contents, or an internal link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexMark {
    pub key: String,
    pub r#type: i64,
    pub level: i64,
    /// The person an entry of the index is about: Saga's own, for the pages of a themed book.
    pub handle: Option<String>,
}

impl IndexMark {
    /// `IndexMark(key, itype, level)`.
    pub fn new(key: &str, itype: i64, level: i64) -> Self {
        IndexMark {
            key: key.to_owned(),
            r#type: itype,
            level,
            handle: None,
        }
    }
}

impl Default for IndexMark {
    fn default() -> Self {
        IndexMark::new("", INDEX_TYPE_ALP, 1)
    }
}

/// The crop of a media reference: `(left, top, right, bottom)` in percent.
pub type Crop = [i64; 4];

/// `TextDoc`: what a text report writes. Gramps' default methods are default methods here.
pub trait TextDoc: Doc {
    fn page_break(&mut self);
    fn start_bold(&mut self);
    fn end_bold(&mut self);
    fn start_superscript(&mut self);
    fn end_superscript(&mut self);
    /// `start_paragraph(style_name, leader=None)`.
    fn start_paragraph(&mut self, style_name: &str, leader: Option<&str>);
    fn end_paragraph(&mut self);
    fn start_table(&mut self, name: &str, style_name: &str);
    fn end_table(&mut self);
    fn start_row(&mut self);
    fn end_row(&mut self);
    /// `start_cell(style_name, span=1)`.
    fn start_cell(&mut self, style_name: &str, span: usize);
    fn end_cell(&mut self);
    /// `write_text(text, mark=None, links=False)`.
    fn write_text(&mut self, text: &str, mark: Option<&IndexMark>, links: bool);

    /// `write_markup(text, s_tags, mark=None)`: by default the text without its tags.
    fn write_markup(
        &mut self,
        text: &str,
        _s_tags: &[saga_model::styledtexttag::StyledTextTag],
        mark: Option<&IndexMark>,
    ) {
        self.write_text(text, mark, false);
    }

    /// `write_styled_note(styledtext, format, style_name, contains_html=False, links=False)`. Gramps' default calls a `write_note` that `TextDoc` does not define, so every document overrides it; here it has no default.
    fn write_styled_note(
        &mut self,
        styledtext: &StyledText,
        format: i64,
        style_name: &str,
        contains_html: bool,
        links: bool,
    );

    /// `write_text_citation(text, mark=None, links=None)`: the text with `<super>` parts as superscripts, the mark on the first plain part.
    fn write_text_citation(&mut self, text: &str, mark: Option<&IndexMark>, links: bool) {
        if text.is_empty() {
            return;
        }
        let mut markset = false;
        for piece in text.split("<super>") {
            if piece.is_empty() {
                continue;
            }
            let piecesplit: Vec<&str> = piece.split("</super>").collect();
            if piecesplit.len() == 2 {
                self.start_superscript();
                self.write_text(piecesplit[0], None, links);
                self.end_superscript();
                if piecesplit[1].is_empty() {
                    continue;
                }
                if !markset {
                    self.write_text(piecesplit[1], mark, links);
                    markset = true;
                } else {
                    self.write_text(piecesplit[1], None, links);
                }
            } else if !markset {
                self.write_text(piece, mark, links);
                markset = true;
            } else {
                self.write_text(piece, None, links);
            }
        }
    }

    /// `add_media(name, align, w_cm, h_cm, alt="", style_name=None, crop=None)`.
    #[allow(clippy::too_many_arguments)]
    fn add_media(
        &mut self,
        name: &str,
        align: &str,
        w_cm: f64,
        h_cm: f64,
        alt: &str,
        style_name: Option<&str>,
        crop: Option<Crop>,
    );

    /// `start_link(link)`: underline by default.
    fn start_link(&mut self, _link: &str) {
        self.start_underline();
    }
    /// `stop_link()`.
    fn stop_link(&mut self) {
        self.stop_underline();
    }
    fn start_underline(&mut self) {}
    fn stop_underline(&mut self) {}
    /// What the report about to be written is (its name) and is about (a person, or nothing), and the line for the foot of its pages; the reports say it before their title. Saga's own, for the PDF, which sets them apart in the title and recalls them on the next pages; the other formats ignore it.
    fn set_heading(&mut self, _kind: &str, _subject: &str, _footer: &str) {}
    /// The object ("person", "family" or "event") the report writes about from here on. Saga's own, for the pages of a themed book; the other documents ignore it.
    fn about(&mut self, _kind: &'static str, _handle: &str) {}
    /// Whether the document has Saga's look and draws the styles named `Saga-…`, which no style sheet holds: a report may then compose its content for it (the family group report does); otherwise it writes Gramps' calls.
    fn has_saga_look(&self) -> bool {
        false
    }
    fn insert_toc(&mut self) {}
    fn insert_index(&mut self) {}
    /// `doc.toc_title = title`: the title the table of contents is written under. Gramps sets it as an attribute, which only the documents that write a table of contents read (`cairodoc.write_toc`, `odfdoc.insert_toc`).
    fn set_toc_title(&mut self, _title: &str) {}
    /// `doc.index_title = title`: the title the alphabetical index is written under, as [`TextDoc::set_toc_title`].
    fn set_index_title(&mut self, _title: &str) {}
}
