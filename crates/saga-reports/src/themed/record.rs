//! A text document that keeps what a report writes as a tree: paragraphs, tables, pictures and notes. The pages of a theme are composed from it, so that every option, filter and language of a report holds in a themed book as in the others, without a second copy of its rules.

use saga_model::sagatype::SagaType;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::StyledTextTagType;

use crate::docgen::textdoc::{Crop, IndexMark, TextDoc};
use crate::docgen::{BaseDoc, Doc, PaperStyle, StyleSheet};

/// A piece of a paragraph in one style.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub raised: bool,
}

/// A paragraph, with the name of its Gramps style.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Para {
    pub style: String,
    pub leader: Option<String>,
    pub pieces: Vec<Piece>,
    pub marks: Vec<IndexMark>,
    /// Lines to keep as they are (a preformatted note).
    pub fixed: bool,
}

impl Para {
    /// The text, without the numbers of its sources.
    pub fn text(&self) -> String {
        let pieces = self.pieces.iter().filter(|p| !p.raised);
        let text: String = pieces.map(|p| p.text.as_str()).collect();
        text.trim().to_owned()
    }

    /// The numbers of its sources.
    pub fn sources(&self) -> String {
        let pieces = self.pieces.iter().filter(|p| p.raised);
        pieces
            .map(|p| p.text.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The first person it names.
    pub fn person(&self) -> Option<&str> {
        self.marks.iter().find_map(|m| m.handle.as_deref())
    }

    pub fn is_blank(&self) -> bool {
        self.pieces.iter().all(|p| p.text.trim().is_empty())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cell {
    pub style: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table {
    pub name: String,
    pub rows: Vec<Vec<Cell>>,
}

/// What a report writes, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Para(Para),
    Table(Table),
    Picture {
        path: String,
        crop: Option<Crop>,
    },
    /// The object the following blocks are about ([`TextDoc::about`]).
    About {
        kind: &'static str,
        handle: String,
    },
    Break,
    /// The table of contents or the index, under a title.
    Contents(String),
    Index(String),
}

/// The paragraphs of `blocks` and of their tables, in order.
pub fn paras(blocks: &[Block]) -> Vec<&Para> {
    let mut out = Vec::new();
    for block in blocks {
        match block {
            Block::Para(p) => out.push(p),
            Block::Table(t) => {
                for cell in t.rows.iter().flatten() {
                    out.extend(paras(&cell.blocks));
                }
            }
            _ => {}
        }
    }
    out
}

#[derive(Default)]
struct Open {
    table: Table,
    row: Vec<Cell>,
    cell: Option<Cell>,
}

/// The document.
pub struct Recorder {
    base: BaseDoc,
    pub blocks: Vec<Block>,
    tables: Vec<Open>,
    para: Option<Para>,
    bold: usize,
    raised: usize,
    title: String,
    /// What was written between two cells: it goes in the next one.
    waiting: Vec<Block>,
}

impl Recorder {
    pub fn new(styles: &StyleSheet, paper: Option<PaperStyle>) -> Self {
        Recorder {
            base: BaseDoc::new(styles, paper),
            blocks: Vec::new(),
            tables: Vec::new(),
            para: None,
            bold: 0,
            raised: 0,
            title: String::new(),
            waiting: Vec::new(),
        }
    }

    fn push(&mut self, block: Block) {
        match self.tables.last_mut() {
            Some(Open {
                cell: Some(cell), ..
            }) => cell.blocks.push(block),
            Some(_) => self.waiting.push(block),
            None => self.blocks.push(block),
        }
    }

    fn write(&mut self, text: &str, italic: bool, bold: bool) {
        let piece = Piece {
            text: text.to_owned(),
            bold: bold || self.bold > 0,
            italic,
            raised: self.raised > 0,
        };
        if let Some(p) = self.para.as_mut().filter(|_| !text.is_empty()) {
            p.pieces.push(piece);
        }
    }

    fn add_mark(&mut self, mark: Option<&IndexMark>) {
        if let (Some(p), Some(mark)) = (self.para.as_mut(), mark) {
            p.marks.push(mark.clone());
        }
    }
}

impl Doc for Recorder {
    fn base(&self) -> &BaseDoc {
        &self.base
    }
    fn base_mut(&mut self) -> &mut BaseDoc {
        &mut self.base
    }
    fn open(&mut self, _filename: &str) -> std::io::Result<()> {
        Ok(())
    }
    fn close(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl TextDoc for Recorder {
    fn has_saga_look(&self) -> bool {
        true
    }
    fn about(&mut self, kind: &'static str, handle: &str) {
        self.push(Block::About {
            kind,
            handle: handle.to_owned(),
        });
    }
    fn page_break(&mut self) {
        self.push(Block::Break);
    }
    fn start_bold(&mut self) {
        self.bold += 1;
    }
    fn end_bold(&mut self) {
        self.bold = self.bold.saturating_sub(1);
    }
    fn start_superscript(&mut self) {
        self.raised += 1;
    }
    fn end_superscript(&mut self) {
        self.raised = self.raised.saturating_sub(1);
    }
    fn start_paragraph(&mut self, style_name: &str, leader: Option<&str>) {
        self.para = Some(Para {
            style: style_name.to_owned(),
            leader: leader.map(str::to_owned),
            ..Para::default()
        });
    }
    fn end_paragraph(&mut self) {
        if let Some(p) = self.para.take() {
            self.push(Block::Para(p));
        }
    }
    fn start_table(&mut self, name: &str, _style_name: &str) {
        self.tables.push(Open {
            table: Table {
                name: name.to_owned(),
                rows: Vec::new(),
            },
            ..Open::default()
        });
    }
    fn end_table(&mut self) {
        if let Some(open) = self.tables.pop() {
            self.push(Block::Table(open.table));
        }
    }
    fn start_row(&mut self) {
        if let Some(t) = self.tables.last_mut() {
            t.row.clear();
        }
    }
    fn end_row(&mut self) {
        if let Some(t) = self.tables.last_mut() {
            let row = std::mem::take(&mut t.row);
            t.table.rows.push(row);
        }
    }
    fn start_cell(&mut self, style_name: &str, _span: usize) {
        if let Some(t) = self.tables.last_mut() {
            t.cell = Some(Cell {
                style: style_name.to_owned(),
                blocks: std::mem::take(&mut self.waiting),
            });
        }
    }
    fn end_cell(&mut self) {
        if let Some(t) = self.tables.last_mut()
            && let Some(cell) = t.cell.take()
        {
            t.row.push(cell);
        }
    }
    fn write_text(&mut self, text: &str, mark: Option<&IndexMark>, _links: bool) {
        self.add_mark(mark);
        self.write(text, false, false);
    }
    fn write_markup(&mut self, text: &str, s_tags: &[StyledTextTag], mark: Option<&IndexMark>) {
        self.add_mark(mark);
        for (piece, bold, italic) in styled_pieces(text, s_tags) {
            self.write(&piece, italic, bold);
        }
    }
    /// A paragraph for each part between blank lines; the line breaks of a flowed note are spaces.
    fn write_styled_note(
        &mut self,
        styledtext: &StyledText,
        format: i64,
        style_name: &str,
        _contains_html: bool,
        _links: bool,
    ) {
        let mut pieces = styled_pieces(&styledtext.string, &styledtext.tags);
        let fixed = format != 0;
        self.start_paragraph(style_name, None);
        for (text, bold, italic) in pieces.drain(..) {
            for (i, part) in text.split("\n\n").enumerate() {
                if i > 0 {
                    self.end_note_part(fixed);
                    self.start_paragraph(style_name, None);
                }
                let part = if fixed {
                    part.to_owned()
                } else {
                    part.replace('\n', " ")
                };
                self.write(&part, italic, bold);
            }
        }
        self.end_note_part(fixed);
    }
    fn add_media(
        &mut self,
        name: &str,
        _align: &str,
        _w_cm: f64,
        _h_cm: f64,
        _alt: &str,
        _style_name: Option<&str>,
        crop: Option<Crop>,
    ) {
        self.push(Block::Picture {
            path: name.to_owned(),
            crop,
        });
    }
    fn insert_toc(&mut self) {
        let title = std::mem::take(&mut self.title);
        self.push(Block::Contents(title));
    }
    fn insert_index(&mut self) {
        let title = std::mem::take(&mut self.title);
        self.push(Block::Index(title));
    }
    fn set_toc_title(&mut self, title: &str) {
        self.title = title.to_owned();
    }
    fn set_index_title(&mut self, title: &str) {
        self.title = title.to_owned();
    }
}

impl Recorder {
    fn end_note_part(&mut self, fixed: bool) {
        if let Some(mut p) = self.para.take().filter(|p| !p.is_blank()) {
            p.fixed = fixed;
            self.push(Block::Para(p));
        }
    }
}

/// `text` cut where its bold and italic parts start and end.
fn styled_pieces(text: &str, tags: &[StyledTextTag]) -> Vec<(String, bool, bool)> {
    let has = |at: i64, value: i32| {
        tags.iter().any(|t| {
            t.name.value() == value && t.ranges.iter().any(|&(start, end)| start <= at && at < end)
        })
    };
    let mut out: Vec<(String, bool, bool)> = Vec::new();
    for (at, c) in text.chars().enumerate() {
        let style = if tags.is_empty() {
            (false, false)
        } else {
            let at = at as i64;
            (
                has(at, StyledTextTagType::BOLD),
                has(at, StyledTextTagType::ITALIC),
            )
        };
        match out.last_mut() {
            Some((piece, bold, italic)) if (*bold, *italic) == style => piece.push(c),
            _ => out.push((c.to_string(), style.0, style.1)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_is_kept_as_a_tree() {
        let mut doc = Recorder::new(&StyleSheet::new(), None);
        let mut mark = IndexMark::new("Marchand, Henri", 0, 1);
        mark.handle = Some("h1".to_owned());
        doc.start_table("t", "T");
        doc.start_row();
        doc.start_cell("C", 1);
        doc.start_paragraph("P", Some("1."));
        doc.write_text_citation("Henri<super>1a</super>", Some(&mark), false);
        doc.end_paragraph();
        doc.end_cell();
        doc.end_row();
        doc.end_table();
        doc.page_break();
        let [Block::Table(_), Block::Break] = doc.blocks.as_slice() else {
            panic!("{:?}", doc.blocks);
        };
        let all = paras(&doc.blocks);
        assert_eq!(all[0].text(), "Henri");
        assert_eq!(all[0].sources(), "1a");
        assert_eq!(all[0].person(), Some("h1"));
        assert_eq!(all[0].leader.as_deref(), Some("1."));
    }

    #[test]
    fn a_note_is_cut_at_its_blank_lines() {
        let mut doc = Recorder::new(&StyleSheet::new(), None);
        let note = StyledText::new("one\ntwo\n\nthree", Vec::new());
        doc.write_styled_note(&note, 0, "N", false, false);
        let texts: Vec<String> = paras(&doc.blocks).iter().map(|p| p.text()).collect();
        assert_eq!(texts, ["one two", "three"]);
    }
}
