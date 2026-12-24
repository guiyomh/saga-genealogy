//! The PDF text document: Saga's own typesetting of a [`TextDoc`], in place of Gramps' `PdfDoc` (`gramps/plugins/docgen/cairodoc.py`, on `gramps/plugins/lib/libcairodoc.py`).
//!
//! The calls of a report build the blocks of [`saga_chart::typeset`] from the report's style sheet, as `libcairodoc` builds its `GtkDocParagraph`s and `GtkDocTable`s: paragraph styles give the alignment, the margins, the first indent, the space above and below, the padding, the borders and the background; table styles the width and the columns; cell styles the padding and the borders. `close` lays the blocks out on the paper and writes the PDF. The look is Saga's: Gramps' sans-serif, serif and monospace faces are all set in Inter, italic in Inter Italic, headings (paragraphs with a header level) in Poppins in fir green, and pages are numbered at the foot (`port/notes.md`, M8).
//!
//! Web addresses are links: those of the text, and those of a link of a styled note; so are the lines of the table of contents and the page numbers of the index, which go to their page. Gramps' PDF has none (`port/notes.md`, M8).
//!
//! The table of contents and the alphabetical index are made as `cairodoc`'s `CairoDocgen.run` makes them: the body is laid out on pages, the index marks of the text found on theirs, then the table of contents and the index are written (`write_toc`, `write_index`) and laid out on pages of their own, which take the place of the page where `insert_toc` and `insert_index` put them; when they take more than one page, the page numbers after them move on and they are written again.

use saga_chart::page::Margins;
use saga_chart::scene::{Color, Image, Link};
use saga_chart::text::FontId;
use saga_chart::typeset::{
    self, Bar, Block, Borders, Cell, PageSetup, Paragraph, Picture, Run, RunStyle, Running, Script,
    Table, TextAlign,
};
use std::collections::BTreeMap;

use saga_chart::scene::Item;
use saga_model::sagatype::SagaType;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::StyleValue;

use super::basedoc::{BaseDoc, Doc};
use super::fontstyle::FontStyle;
use super::paperstyle::PaperStyle;
use super::paragraphstyle::{
    PARA_ALIGN_CENTER, PARA_ALIGN_JUSTIFY, PARA_ALIGN_RIGHT, ParagraphStyle,
};
use super::stylesheet::StyleSheet;
use super::textdoc::{Crop, INDEX_TYPE_ALP, INDEX_TYPE_TOC, IndexMark, TextDoc, url_spans};

/// Fir green, the colour of headings.
const FIR: Color = Color::hex(0x0f6a62);
/// The ink of body text, for Gramps' black.
const INK: Color = Color::hex(0x1d2521);
/// The colour of rules and page numbers.
const MUTED: Color = Color::hex(0x6b7570);

/// The colours of men and women, as the charts have them.
const MALE: Color = Color::hex(0x3b6ea8);
const FEMALE: Color = Color::hex(0xa8456b);
/// The colour of rules in Saga's look.
const LIGHT: Color = Color::hex(0xd5dbd7);

/// What a paragraph of a report is in Saga's look, common to the text reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// The title of a report.
    Title,
    /// A line under the title: the filter, the people included.
    Subtitle,
    /// The title of a part: a generation, "Life events".
    Section,
    /// The text of a report.
    Body,
    /// Not Saga's to change: the cover page and the free text of books.
    Own,
}

/// The role of a style, by the name its report gives it.
fn role(style_name: &str) -> Role {
    if ["SBT-", "CBT-"].iter().any(|p| style_name.starts_with(p)) {
        return Role::Own;
    }
    match style_name {
        "PLC-ReportTitle" => Role::Title,
        "BIR-Text1style" | "BIR-Text2style" | "BIR-Text3style" | "EOL-Subtitle"
        | "REC-Subtitle" | "TR-ReportSubtitle" | "PLC-ReportSubtitle" => Role::Subtitle,
        "DDR-Generation" | "DAR-Generation" | "AHN-Generation" | "EOL-Generation"
        | "Saga-Section" | "IDS-SectionTitle" | "KIN-Subtitle" | "REC-Heading" | "SR-Heading"
        | "TR-Heading" | "BIR-Monthstyle" | "PLC-PlaceTitle" | "Endnotes-Header" => Role::Section,
        name if name.ends_with("-Title") => Role::Title,
        _ => Role::Body,
    }
}

/// The columns of the tables only Saga's look has, in per cent.
fn saga_columns(style_name: &str) -> Option<Vec<f32>> {
    Some(match style_name {
        // The spouses side by side, and the gap between them.
        "Saga-Couple" => vec![48.7, 2.6, 48.7],
        // What, when and where.
        "Saga-Spouse" => vec![30.0, 70.0],
        "Saga-Facts" => vec![20.0, 17.0, 63.0],
        "Saga-Children" => vec![5.0, 95.0],
        "Saga-ChildFacts" => vec![16.0, 18.0, 66.0],
        // A photograph, the gap, and who it shows; a child's is on the other side.
        "Saga-Portrait" => vec![33.0, 4.0, 63.0],
        "Saga-ChildPortrait" => vec![86.0, 14.0],
        // What is in the document, and its page.
        "Saga-Toc" => vec![90.0, 10.0],
        // A day and its events: a symbol, who, the year, the years since.
        "Saga-Days" => vec![8.0, 92.0],
        "Saga-DayEvents" => vec![5.0, 69.0, 12.0, 14.0],
        _ => return None,
    })
}

/// The paragraphs only Saga's look has: their run style, and the space before and after them.
fn saga_paragraph(style_name: &str) -> Option<(RunStyle, f32, f32)> {
    let style = |font, size, color| RunStyle::new(font, size, color);
    Some(match style_name {
        "Saga-Caption" => (style(FontId::PoppinsMedium, 8.5, MUTED), 0.0, 0.0),
        "Saga-Name" => (style(FontId::PoppinsSemiBold, 11.5, INK), 0.0, 1.5),
        "Saga-Label" => (style(FontId::InterRegular, 9.0, MUTED), 0.0, 0.7),
        "Saga-Text" => (style(FontId::InterRegular, 9.0, INK), 0.0, 0.7),
        "Saga-Detail" => (style(FontId::InterRegular, 8.0, MUTED), 0.0, 0.7),
        "Saga-Parents" => (style(FontId::InterRegular, 9.0, INK), 1.0, 0.0),
        "Saga-Index" => (style(FontId::PoppinsSemiBold, 10.0, FIR), 2.0, 0.0),
        "Saga-Child" => (style(FontId::InterSemiBold, 10.0, INK), 2.0, 1.0),
        "Saga-Gap" => (style(FontId::InterRegular, 3.0, INK), 0.0, 0.0),
        "Saga-Legend" => (style(FontId::InterRegular, 9.0, MUTED), 0.0, 1.0),
        "Saga-Day" => (style(FontId::InterSemiBold, 9.5, FIR), 0.9, 0.9),
        "Saga-Birth" => (style(FontId::InterSemiBold, 9.5, FIR), 0.9, 0.9),
        "Saga-Wedding" => (style(FontId::InterSemiBold, 9.5, FEMALE), 0.9, 0.9),
        "Saga-Death" => (style(FontId::InterSemiBold, 9.5, MUTED), 0.9, 0.9),
        "Saga-Who" => (style(FontId::InterRegular, 9.5, INK), 0.9, 0.9),
        "Saga-Holiday" => (style(FontId::InterSemiBold, 9.5, FIR), 0.9, 0.9),
        "Saga-Years" => (style(FontId::InterRegular, 9.5, MUTED), 0.9, 0.9),
        "Saga-RoundYears" => (style(FontId::InterSemiBold, 9.5, FIR), 0.9, 0.9),
        "Saga-TocPart" => (style(FontId::PoppinsSemiBold, 11.0, FIR), 5.0, 1.0),
        "Saga-TocLine" => (style(FontId::PoppinsMedium, 10.0, FIR), 1.1, 1.0),
        "Saga-TocSub" => (style(FontId::InterRegular, 9.5, INK), 1.3, 1.2),
        _ => return None,
    })
}

/// Saga's look on a paragraph set from its style.
fn dress(p: &mut Paragraph, style_name: &str) {
    if let Some((base, before, after)) = saga_paragraph(style_name) {
        *p = Paragraph::new(base);
        (p.space_before, p.space_after) = (before, after);
        p.keep_with_next = matches!(style_name, "Saga-Child" | "Saga-TocPart");
        if matches!(style_name, "Saga-Years" | "Saga-RoundYears") {
            p.align = TextAlign::Right;
        }
        return;
    }
    match role(style_name) {
        Role::Own => {}
        Role::Title => {
            p.base = RunStyle::new(FontId::PoppinsSemiBold, 20.0, FIR);
            p.align = TextAlign::Left;
            p.borders = Borders::default();
            p.space_before = 0.0;
            p.space_after = 0.0;
            p.keep_with_next = true;
        }
        Role::Subtitle => {
            p.base = RunStyle::new(FontId::InterRegular, 9.5, MUTED);
            p.align = TextAlign::Left;
        }
        Role::Section => {
            p.base = RunStyle::new(FontId::PoppinsSemiBold, 12.0, FIR);
            p.align = TextAlign::Left;
            p.borders = Borders {
                bottom: true,
                ..Borders::default()
            };
            p.space_before = 4.0;
            p.space_after = 2.0;
            p.keep_with_next = true;
        }
        Role::Body => {
            if p.base.size >= 12.0 {
                p.base.size = 10.5;
            } else if p.base.size >= 10.0 {
                p.base.size = 9.5;
            }
        }
    }
    match style_name {
        // The name, then the text about the person, in a paragraph of its own.
        "DDR-First-Entry" => p.space_after = 0.5,
        "DDR-Entry" => p.space_before = 0.0,
        "BIR-Daystyle" => p.keep_with_next = true,
        // The cells of a table: no hanging indent, and room before the next column.
        "TR-Normal" | "TR-Note" => {
            (p.left, p.first, p.right) = (0.0, 0.0, 2.0);
        }
        "TR-Normal-Bold" => {
            (p.left, p.first) = (0.0, 0.0);
            p.base.size = 8.5;
            p.base.color = MUTED;
        }
        _ => {}
    }
}

/// The style of the number before a paragraph in Saga's look.
fn leader_style(style_name: &str, base: RunStyle) -> RunStyle {
    match style_name {
        "DDR-First-Entry" | "DAR-First-Entry" | "AHN-Entry" => {
            RunStyle::new(FontId::PoppinsSemiBold, base.size, FIR)
        }
        _ => RunStyle {
            color: MUTED,
            ..base
        },
    }
}

/// What the report being written is, and is about (`TextDoc::set_heading`).
#[derive(Debug, Clone, Default)]
struct Heading {
    kind: String,
    subject: String,
}

fn mm(cm: f64) -> f32 {
    (cm * 10.0) as f32
}

/// The run style of a paragraph's font.
fn run_style(font: &FontStyle, heading: bool) -> RunStyle {
    let (r, g, b) = font.get_color();
    let black = (r, g, b) == (0, 0, 0);
    let color = match (black, heading) {
        (true, true) => FIR,
        (true, false) => INK,
        (false, _) => Color { r, g, b },
    };
    let bold = font.get_bold() != 0;
    let face = match (heading, bold) {
        (true, _) => FontId::PoppinsSemiBold,
        (false, true) => FontId::InterSemiBold,
        (false, false) => FontId::InterRegular,
    };
    let face = if font.get_italic() != 0 {
        italic(face)
    } else {
        face
    };
    let mut style = RunStyle::new(face, font.get_size() as f32, color);
    style.underline = font.get_underline() != 0;
    style
}

fn bolder(font: FontId) -> FontId {
    match font {
        FontId::InterRegular => FontId::InterSemiBold,
        FontId::InterItalic => FontId::InterSemiBoldItalic,
        FontId::PoppinsMedium => FontId::PoppinsSemiBold,
        other => other,
    }
}

/// The italic of a font. Poppins has no italic embedded: an italic heading is Inter Italic at Poppins' weight.
fn italic(font: FontId) -> FontId {
    match font {
        FontId::InterRegular | FontId::PoppinsMedium => FontId::InterItalic,
        FontId::InterSemiBold | FontId::PoppinsSemiBold => FontId::InterSemiBoldItalic,
        other => other,
    }
}

fn parse_color(value: &str) -> Option<Color> {
    let hex = value.strip_prefix('#')?;
    let v = u32::from_str_radix(hex.get(..6)?, 16).ok()?;
    Some(Color::hex(v))
}

/// A paragraph set from its style.
fn paragraph(style: &ParagraphStyle) -> Paragraph {
    let heading = style.get_header_level() > 0;
    let base = run_style(style.get_font(), heading);
    let mut p = Paragraph::new(base);
    p.align = match style.get_alignment() {
        PARA_ALIGN_CENTER => TextAlign::Center,
        PARA_ALIGN_RIGHT => TextAlign::Right,
        PARA_ALIGN_JUSTIFY => TextAlign::Justify,
        _ => TextAlign::Left,
    };
    p.left = mm(style.get_left_margin());
    p.right = mm(style.get_right_margin());
    p.first = mm(style.get_first_indent());
    p.space_before = mm(style.get_top_margin());
    p.space_after = mm(style.get_bottom_margin());
    p.padding = mm(style.get_padding());
    p.borders = Borders {
        top: style.get_top_border() != 0,
        right: style.get_right_border() != 0,
        bottom: style.get_bottom_border() != 0,
        left: style.get_left_border() != 0,
    };
    let bg = style.get_background_color();
    if bg != (255, 255, 255) {
        p.background = Some(Color {
            r: bg.0,
            g: bg.1,
            b: bg.2,
        });
    }
    p.keep_with_next = heading;
    p
}

/// What an anchor of the document stands for: an index mark of the text, the place of the table of contents or of the index (`libcairodoc`'s `GtkDocTableOfContents`, `GtkDocAlphabeticalIndex`).
#[derive(Debug, Clone, PartialEq)]
enum Anchored {
    Mark(IndexMark),
    Toc,
    Index,
}

/// The table of contents: each mark with its page number (from 1).
pub type Toc = Vec<(IndexMark, usize)>;
/// The alphabetical index: each key with its page numbers (from 1).
pub type Index = BTreeMap<String, Vec<usize>>;

/// A table being filled.
struct OpenTable {
    table: Table,
    row: Vec<Cell>,
    cell: Option<Cell>,
    /// Whether the first cell of its rows names what the others hold.
    labels: bool,
}

/// `PdfDoc`: a text document written as PDF.
pub struct PdfDoc {
    base: BaseDoc,
    filename: String,
    blocks: Vec<Block>,
    tables: Vec<OpenTable>,
    paragraph: Option<Paragraph>,
    /// Saga's look, on the reports' default styles; a style sheet the user chose is followed as it is.
    look: bool,
    /// The name of the open paragraph's style.
    style_name: String,
    heading: Heading,
    footer: String,
    bold: usize,
    superscript: usize,
    underline: usize,
    /// What each anchor of the blocks stands for, by its number.
    anchors: Vec<Anchored>,
    /// The addresses the links of the text name (`Link::Url`).
    urls: Vec<String>,
    /// The address of the open `start_link`, if it is one a reader opens.
    link: Option<Link>,
    /// `toc_title`, which the table of contents report sets.
    pub toc_title: String,
    /// `index_title`, which the alphabetical index report sets.
    pub index_title: String,
}

impl PdfDoc {
    pub fn new(styles: &StyleSheet, paper_style: Option<PaperStyle>) -> Self {
        PdfDoc {
            base: BaseDoc::new(styles, paper_style),
            filename: String::new(),
            blocks: Vec::new(),
            tables: Vec::new(),
            paragraph: None,
            look: matches!(styles.get_name(), "" | "default"),
            style_name: String::new(),
            heading: Heading::default(),
            footer: String::new(),
            bold: 0,
            superscript: 0,
            underline: 0,
            anchors: Vec::new(),
            urls: Vec::new(),
            link: None,
            toc_title: String::new(),
            index_title: String::new(),
        }
    }

    /// The page setup of the paper: A4 with 2 cm margins when the document has no paper.
    fn setup(&self) -> PageSetup {
        let (width, height, margins) = match &self.base.paper {
            Some(paper) => (
                mm(paper.get_size().get_width()),
                mm(paper.get_size().get_height()),
                Margins {
                    left: mm(paper.get_left_margin()),
                    right: mm(paper.get_right_margin()),
                    top: mm(paper.get_top_margin()),
                    bottom: mm(paper.get_bottom_margin()),
                },
            ),
            None => (
                210.0,
                297.0,
                Margins {
                    left: 20.0,
                    right: 20.0,
                    top: 20.0,
                    bottom: 20.0,
                },
            ),
        };
        PageSetup {
            width,
            height,
            margins,
            rule: if self.look { LIGHT } else { MUTED },
            page_numbers: Some(RunStyle::new(FontId::InterRegular, 8.0, MUTED)),
            footer: self.footer.clone(),
        }
    }

    /// The pages of the document as it stands, with its table of contents and index: `CairoDocgen.run` without the drawing.
    pub fn pages(&self) -> Vec<saga_chart::page::Page> {
        let setup = self.setup();
        // paginate the document
        let laid = typeset::paginate(&self.blocks, &setup);
        let mut body_pages = laid.pages;

        // build the table of contents and alphabetical index
        let mut toc_page: Option<usize> = None;
        let mut index_page: Option<usize> = None;
        let mut toc: Toc = Vec::new();
        let mut index: Index = BTreeMap::new();
        for &(anchor, page_nr) in &laid.anchors {
            match &self.anchors[anchor] {
                Anchored::Toc => toc_page = Some(page_nr),
                Anchored::Index => index_page = Some(page_nr),
                Anchored::Mark(mark) if mark.r#type == INDEX_TYPE_ALP => {
                    let pages = index.entry(mark.key.clone()).or_default();
                    if !pages.contains(&(page_nr + 1)) {
                        pages.push(page_nr + 1);
                    }
                }
                Anchored::Mark(mark) if mark.r#type == INDEX_TYPE_TOC => {
                    toc.push((mark.clone(), page_nr + 1));
                }
                Anchored::Mark(_) => {}
            }
        }

        // paginate the table of contents
        let mut rebuild_required = false;
        let mut toc_pages = Vec::new();
        if let Some(tp) = toc_page {
            toc_pages = self.generate(|doc| write_toc(&toc, doc));
            let offset = toc_pages.len() - 1;
            if offset > 0 {
                increment_pages(&mut toc, &mut index, tp, offset);
                rebuild_required = true;
            }
            if let Some(ip) = index_page.as_mut()
                && tp < *ip
            {
                *ip += offset;
            }
        }

        // paginate the index
        let mut index_pages = Vec::new();
        if let Some(ip) = index_page {
            index_pages = self.generate(|doc| write_index(&index, doc));
            let offset = index_pages.len() - 1;
            if offset > 0 {
                increment_pages(&mut toc, &mut index, ip, offset);
                rebuild_required = true;
            }
            if let Some(tp) = toc_page.as_mut()
                && *tp > ip
            {
                *tp += offset;
            }
        }

        // rebuild the table of contents and index if required
        if rebuild_required {
            if toc_page.is_some() {
                toc_pages = self.generate(|doc| write_toc(&toc, doc));
            }
            if index_page.is_some() {
                index_pages = self.generate(|doc| write_index(&index, doc));
            }
        }

        // put them in the place of their pages; an index before the table of contents goes in first, as its page is not moved by the table of contents (`port/notes.md`, M8)
        let index_first = matches!((toc_page, index_page), (Some(tp), Some(ip)) if tp > ip);
        let splice = |pages: &mut Vec<Vec<Item>>, at: Option<usize>, with: Vec<Vec<Item>>| {
            if let Some(at) = at {
                let at = at.min(pages.len());
                let end = (at + 1).min(pages.len());
                pages.splice(at..end, with);
            }
        };
        if index_first {
            splice(&mut body_pages, index_page, index_pages);
            splice(&mut body_pages, toc_page, toc_pages);
        } else {
            splice(&mut body_pages, toc_page, toc_pages);
            splice(&mut body_pages, index_page, index_pages);
        }
        typeset::number(body_pages, &setup)
    }

    /// The pages of what `write` writes in a new document of the same styles and paper: `__generate_toc`, `__generate_index`.
    fn generate(&self, write: impl FnOnce(&mut PdfDoc)) -> Vec<Vec<Item>> {
        let mut doc = PdfDoc::new(&self.base.get_style_sheet(), self.base.paper.clone());
        // The copy of the style sheet has lost its name.
        doc.look = self.look;
        doc.toc_title = self.toc_title.clone();
        doc.index_title = self.index_title.clone();
        write(&mut doc);
        typeset::paginate(&doc.blocks, &self.setup()).pages
    }

    /// An index mark at the place text is written now, in the open paragraph (`GtkDocParagraph.add_mark`).
    fn add_mark(&mut self, mark: Option<&IndexMark>) {
        let Some(mark) = mark else {
            return;
        };
        let anchor = self.anchors.len();
        if let Some(p) = self.paragraph.as_mut() {
            let offset = p.runs.iter().map(|r| r.text.chars().count()).sum();
            p.anchors.push((offset, anchor));
            self.anchors.push(Anchored::Mark(mark.clone()));
        }
    }

    /// An anchor between blocks for the table of contents or the index, at the top level of the document as `libcairodoc` adds them.
    fn insert_anchor(&mut self, what: Anchored) {
        let anchor = self.anchors.len();
        self.anchors.push(what);
        self.blocks.push(Block::Anchor(anchor));
    }

    /// The blocks written so far.
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// Where a finished block goes: the open cell, else the document.
    fn push_block(&mut self, block: Block) {
        if let Some(cell) = self.tables.last_mut().and_then(|t| t.cell.as_mut()) {
            cell.content.push(block);
        } else {
            self.blocks.push(block);
        }
    }

    /// The title of a report in Saga's look: what the report is, small, over who it is about, then a bar. The complete individual report writes them as two titles, the others as one sentence, which the two replace; a report about nobody keeps its title.
    fn push_title(&mut self, mut p: Paragraph) {
        let Heading { kind, subject } = self.heading.clone();
        let small = RunStyle::new(FontId::PoppinsMedium, 9.5, MUTED);
        let written: String = p.runs.iter().map(|r| r.text.as_str()).collect();
        let set = |p: &mut Paragraph, text: &str, style: RunStyle| {
            p.runs = vec![Run {
                text: text.to_owned(),
                style,
            }];
        };
        if !subject.is_empty() && written != subject {
            let mut line = p.clone();
            line.base = small;
            set(&mut line, &kind, small);
            // The marks of the table of contents go with the first line.
            line.anchors.iter_mut().for_each(|a| a.0 = 0);
            p.anchors.clear();
            self.push_block(Block::Paragraph(line));
            if written == kind {
                return;
            }
            let base = p.base;
            set(&mut p, &subject, base);
        }
        self.push_block(Block::Paragraph(p));
        self.push_block(Block::Bar(Bar {
            width: 14.0,
            thickness: 0.6,
            color: FIR,
            space_before: 2.5,
            space_after: 4.0,
        }));
    }

    /// The style of text written now in the open paragraph.
    fn current_style(&self) -> Option<RunStyle> {
        let p = self.paragraph.as_ref()?;
        let mut style = p.base;
        if self.bold > 0 {
            style.font = bolder(style.font);
        }
        if self.superscript > 0 {
            style.script = Script::Super;
        }
        if self.underline > 0 {
            style.underline = true;
        }
        if self.link.is_some() {
            style.color = FIR;
            style.link = self.link;
        }
        Some(style)
    }

    /// The link to `url`; `None` for what is not a web or mail address (a `gramps://` link goes to an object of the tree, which a PDF does not hold).
    fn link_to(&mut self, url: &str) -> Option<Link> {
        let url = url.trim();
        let (_, rest) = ["https:", "http:", "mailto:"]
            .iter()
            .find_map(|s| Some((s, url.strip_prefix(s)?)))?;
        if rest.trim_start_matches('/').is_empty() {
            return None;
        }
        let n = self.urls.iter().position(|u| u == url).unwrap_or_else(|| {
            self.urls.push(url.to_owned());
            self.urls.len() - 1
        });
        Some(Link::Url(n))
    }

    /// The addresses of a text without a link of its own, by character: `(start, end, link)`. The punctuation that ends a sentence is not part of an address, though `URL_PATTERN` takes it.
    fn addresses(&mut self, text: &str) -> Vec<(usize, usize, Link)> {
        let mut out = Vec::new();
        for span in url_spans(text) {
            let line = text[span.clone()].split(char::is_whitespace).next();
            let url = without_punctuation(line.unwrap_or_default());
            if let Some(link) = self.link_to(url) {
                let start = text[..span.start].chars().count();
                out.push((start, start + url.chars().count(), link));
            }
        }
        out
    }

    /// Text that goes to a page of the document, in the open paragraph.
    fn write_page_link(&mut self, text: &str, page_nr: usize) {
        if let Some(mut style) = self.current_style() {
            style.link = page_nr.checked_sub(1).map(Link::Page);
            self.push_run(text, style);
        }
    }

    fn push_run(&mut self, text: &str, style: RunStyle) {
        if text.is_empty() {
            return;
        }
        if let Some(p) = self.paragraph.as_mut() {
            match p.runs.last_mut() {
                Some(last) if last.style == style => last.text.push_str(text),
                _ => p.runs.push(Run {
                    text: text.to_owned(),
                    style,
                }),
            }
        }
    }

    /// Text with the tags of a styled text: each piece in the style its tags give.
    fn write_tagged(&mut self, text: &str, tags: &[StyledTextTag]) {
        let Some(base) = self.current_style() else {
            return;
        };
        let chars: Vec<char> = text.chars().collect();
        let addresses = if base.link.is_none() {
            self.addresses(text)
        } else {
            Vec::new()
        };
        let mut cuts = vec![0, chars.len()];
        for &(s, e, _) in &addresses {
            cuts.extend([s, e]);
        }
        for tag in tags {
            for &(s, e) in &tag.ranges {
                cuts.push((s.max(0) as usize).min(chars.len()));
                cuts.push((e.max(0) as usize).min(chars.len()));
            }
        }
        cuts.sort_unstable();
        cuts.dedup();
        for w in cuts.windows(2) {
            let (s, e) = (w[0], w[1]);
            if s == e {
                continue;
            }
            let mut style = base;
            if let Some(&(_, _, link)) = addresses.iter().find(|a| a.0 <= s && e <= a.1) {
                style.underline = true;
                style.color = FIR;
                style.link = Some(link);
            }
            for tag in tags {
                if !tag
                    .ranges
                    .iter()
                    .any(|&(a, b)| (a.max(0) as usize) <= s && e <= (b.max(0) as usize))
                {
                    continue;
                }
                let value = tag.value.as_ref();
                match tag.name.value() {
                    0 => style.font = bolder(style.font),
                    1 => style.font = italic(style.font),
                    2 => style.underline = true,
                    4 => {
                        if let Some(StyleValue::Int(size)) = value {
                            style.size = *size as f32;
                        }
                    }
                    5 => {
                        if let Some(StyleValue::Str(c)) = value
                            && let Some(c) = parse_color(c)
                        {
                            style.color = c;
                        }
                    }
                    6 => {
                        if let Some(StyleValue::Str(c)) = value {
                            style.highlight = parse_color(c);
                        }
                    }
                    7 => style.script = Script::Super,
                    8 => {
                        style.underline = true;
                        style.color = FIR;
                        if let Some(StyleValue::Str(url)) = value
                            && let Some(link) = self.link_to(url)
                        {
                            style.link = Some(link);
                        }
                    }
                    9 => style.strike = true,
                    10 => style.script = Script::Sub,
                    _ => {}
                }
            }
            let piece: String = chars[s..e].iter().collect();
            self.push_run(&piece, style);
        }
    }
}

impl Doc for PdfDoc {
    fn base(&self) -> &BaseDoc {
        &self.base
    }
    fn base_mut(&mut self) -> &mut BaseDoc {
        &mut self.base
    }
    fn open(&mut self, filename: &str) -> std::io::Result<()> {
        self.filename = if filename.ends_with(".pdf") {
            filename.to_owned()
        } else {
            format!("{filename}.pdf")
        };
        Ok(())
    }
    fn close(&mut self) -> std::io::Result<()> {
        let bytes = saga_chart::pdf::write_linked(&self.pages(), &self.urls)
            .map_err(std::io::Error::other)?;
        std::fs::write(&self.filename, bytes)
    }
}

impl TextDoc for PdfDoc {
    fn page_break(&mut self) {
        self.push_block(Block::PageBreak);
    }
    fn start_bold(&mut self) {
        self.bold += 1;
    }
    fn end_bold(&mut self) {
        self.bold = self.bold.saturating_sub(1);
    }
    fn start_superscript(&mut self) {
        self.superscript += 1;
    }
    fn end_superscript(&mut self) {
        self.superscript = self.superscript.saturating_sub(1);
    }
    fn start_paragraph(&mut self, style_name: &str, leader: Option<&str>) {
        let style = self
            .base
            .get_style_sheet()
            .get_paragraph_style(style_name)
            .unwrap_or_default();
        let mut p = paragraph(&style);
        if self.look {
            dress(&mut p, style_name);
        }
        if let Some(leader) = leader {
            p.leader = Some(Run {
                text: leader.to_owned(),
                style: if self.look {
                    leader_style(style_name, p.base)
                } else {
                    p.base
                },
            });
        }
        self.style_name = style_name.to_owned();
        self.paragraph = Some(p);
    }
    fn end_paragraph(&mut self) {
        if let Some(p) = self.paragraph.take() {
            if self.look && role(&self.style_name) == Role::Title {
                self.push_title(p);
            } else {
                self.push_block(Block::Paragraph(p));
            }
        }
    }
    fn start_table(&mut self, _name: &str, style_name: &str) {
        let style = self
            .base
            .get_style_sheet()
            .get_table_style(style_name)
            .unwrap_or_default();
        let columns = (0..style.get_columns())
            .map(|i| style.get_column_width(i) as f32)
            .collect();
        // Gramps' first column is too narrow for its title in French ("Identifiant").
        let columns = if self.look && style_name == "TR-Table" {
            vec![13.0, 29.0, 29.0, 29.0]
        } else {
            columns
        };
        let saga = saga_columns(style_name).filter(|_| self.look);
        let width = if saga.is_some() {
            100.0
        } else {
            style.get_width() as f32
        };
        let columns = saga.unwrap_or(columns);
        self.tables.push(OpenTable {
            table: Table {
                width: width / 100.0,
                columns,
                rows: Vec::new(),
            },
            row: Vec::new(),
            cell: None,
            labels: self.look
                && matches!(
                    style_name,
                    "IDS-IndTable" | "IDS-PersonTable" | "IDS-PersonTable2"
                ),
        });
    }
    fn end_table(&mut self) {
        if let Some(open) = self.tables.pop() {
            self.push_block(Block::Table(open.table));
        }
    }
    fn start_row(&mut self) {
        if let Some(t) = self.tables.last_mut() {
            t.row.clear();
        }
    }
    fn end_row(&mut self) {
        if let Some(t) = self.tables.last_mut() {
            let mut row = std::mem::take(&mut t.row);
            if t.labels && row.len() > 1 {
                for block in &mut row[0].content {
                    if let Block::Paragraph(p) = block {
                        for run in p.runs.iter_mut().filter(|r| r.style.color == INK) {
                            run.style.color = MUTED;
                        }
                    }
                }
            }
            t.table.rows.push(row);
        }
    }
    fn start_cell(&mut self, style_name: &str, span: usize) {
        let style = self
            .base
            .get_style_sheet()
            .get_cell_style(style_name)
            .unwrap_or_default();
        // The parts' titles have their own rule.
        let accent = match style_name {
            "Saga-Male" => Some(MALE),
            "Saga-Female" => Some(FEMALE),
            "Saga-Partner" => Some(MUTED),
            _ => None,
        };
        let line = matches!(style_name, "Saga-ChildRow" | "Saga-TocRow" | "Saga-DayRow");
        let bare = self.look && matches!(style_name, "IDS-TableHead" | "EOL_GenerationCell");
        if let Some(t) = self.tables.last_mut() {
            t.cell = Some(Cell {
                content: Vec::new(),
                span: span.max(1),
                accent,
                padding: if accent.is_some() {
                    3.2
                } else {
                    mm(style.get_padding())
                },
                borders: Borders {
                    top: accent.is_some() || style.get_top_border() != 0 && !bare,
                    right: accent.is_some() || style.get_right_border() != 0,
                    bottom: accent.is_some() || line || style.get_bottom_border() != 0 && !bare,
                    left: accent.is_some() || style.get_left_border() != 0,
                },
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
        self.write_tagged(text, &[]);
    }
    fn write_markup(&mut self, text: &str, s_tags: &[StyledTextTag], mark: Option<&IndexMark>) {
        self.add_mark(mark);
        self.write_tagged(text, s_tags);
    }
    /// As `libcairodoc`: a paragraph for each part between blank lines; flowed text has its runs of spaces made one, its line breaks kept.
    fn write_styled_note(
        &mut self,
        styledtext: &StyledText,
        format: i64,
        style_name: &str,
        _contains_html: bool,
        _links: bool,
    ) {
        let text = &styledtext.string;
        let mut start = 0usize;
        let mut parts = Vec::new();
        for piece in text.split("\n\n") {
            let len = piece.chars().count();
            parts.push((start, piece.to_owned()));
            start += len + 2;
        }
        for (offset, piece) in parts {
            let len = piece.chars().count() as i64;
            let tags: Vec<StyledTextTag> = styledtext
                .tags
                .iter()
                .map(|t| {
                    let ranges = t
                        .ranges
                        .iter()
                        .map(|&(s, e)| (s - offset as i64, e - offset as i64))
                        .filter(|&(s, e)| e > 0 && s < len)
                        .map(|(s, e)| (s.max(0), e.min(len)))
                        .collect();
                    StyledTextTag::new(t.name.clone(), t.value.clone(), ranges)
                })
                .collect();
            self.start_paragraph(style_name, None);
            if format == 0 {
                // Flowed: within each line, runs of white space become one space, as `" ".join(line.split())`; tags follow the characters kept.
                let (flowed, map) = flow(&piece);
                let tags: Vec<StyledTextTag> = tags
                    .into_iter()
                    .map(|t| {
                        let ranges = t
                            .ranges
                            .iter()
                            .map(|&(s, e)| (map[s as usize], map[e as usize]))
                            .collect();
                        StyledTextTag::new(t.name, t.value, ranges)
                    })
                    .collect();
                self.write_tagged(&flowed, &tags);
            } else {
                self.write_tagged(&piece, &tags);
            }
            self.end_paragraph();
        }
    }
    fn add_media(
        &mut self,
        name: &str,
        align: &str,
        w_cm: f64,
        h_cm: f64,
        _alt: &str,
        _style_name: Option<&str>,
        crop: Option<Crop>,
    ) {
        let Some(mut image) = std::fs::read(name).ok().and_then(Image::new) else {
            return;
        };
        image.region = crop.map(|c| [c[0] as i32, c[1] as i32, c[2] as i32, c[3] as i32]);
        // As `libcairodoc`: the picture keeps the proportions of the image (or of its crop), within `w_cm` by `h_cm`.
        let (pw, ph) = image.pixel_size().unwrap_or((1, 1));
        let (mut iw, mut ih) = (pw.max(1) as f32, ph.max(1) as f32);
        if let Some([l, t, r, b]) = image.region
            && r > l
            && b > t
        {
            iw *= (r - l) as f32 / 100.0;
            ih *= (b - t) as f32 / 100.0;
        }
        let (bw, bh) = (mm(w_cm), mm(h_cm));
        let scale = (bw / iw).min(bh / ih);
        let picture = Picture {
            image,
            width: iw * scale,
            height: ih * scale,
            align: match align {
                "right" => TextAlign::Right,
                "center" => TextAlign::Center,
                _ => TextAlign::Left,
            },
        };
        // A picture written inside a paragraph comes before it, as Gramps' cairo document places it as a block of its own.
        self.push_block(Block::Picture(picture));
    }
    fn start_link(&mut self, link: &str) {
        self.underline += 1;
        self.link = self.link_to(link);
    }
    fn stop_link(&mut self) {
        self.link = None;
        self.underline = self.underline.saturating_sub(1);
    }
    fn start_underline(&mut self) {
        self.underline += 1;
    }
    fn stop_underline(&mut self) {
        self.underline = self.underline.saturating_sub(1);
    }
    fn has_saga_look(&self) -> bool {
        self.look
    }
    fn set_heading(&mut self, kind: &str, subject: &str, footer: &str) {
        self.heading = Heading {
            kind: kind.to_owned(),
            subject: subject.to_owned(),
        };
        if self.look {
            self.footer = footer.to_owned();
            self.push_block(Block::Running(Running {
                left: kind.to_owned(),
                right: subject.to_owned(),
            }));
        }
    }
    fn insert_toc(&mut self) {
        self.insert_anchor(Anchored::Toc);
    }
    fn insert_index(&mut self) {
        self.insert_anchor(Anchored::Index);
    }
    fn set_toc_title(&mut self, title: &str) {
        self.toc_title = title.to_owned();
    }
    fn set_index_title(&mut self, title: &str) {
        self.index_title = title.to_owned();
    }
}

/// `CairoDocgen.__increment_pages`: the page numbers after `start_page` (an index from 0) moved on by `offset`.
fn increment_pages(toc: &mut Toc, index: &mut Index, start_page: usize, offset: usize) {
    let start_page = start_page + 1; // toc/index numbers start at 1
    for entry in toc.iter_mut() {
        if entry.1 > start_page {
            entry.1 += offset;
        }
    }
    for pages in index.values_mut() {
        for page_nr in pages.iter_mut() {
            if *page_nr > start_page {
                *page_nr += offset;
            }
        }
    }
}

/// The table of contents in Saga's look: a part in fir green, its entries under it, each over a thin rule with its page at the right margin. A part whose first entry is on its page has no number, and is written once when it comes again (several family sheets).
fn compose_toc(toc: &Toc, doc: &mut PdfDoc) {
    let mut part = None;
    let mut open = false;
    for (index, (mark, page_nr)) in toc.iter().enumerate() {
        let heads = mark.level == 1
            && toc
                .get(index + 1)
                .is_some_and(|(next, nr)| next.level > 1 && nr == page_nr);
        if heads {
            if part == Some(&mark.key) {
                continue;
            }
            if std::mem::take(&mut open) {
                doc.end_table();
            }
            part = Some(&mark.key);
            doc.start_paragraph("Saga-TocPart", None);
            doc.write_page_link(&mark.key, *page_nr);
            doc.end_paragraph();
            continue;
        }
        if !std::mem::replace(&mut open, true) {
            doc.start_table("toc", "Saga-Toc");
        }
        let style_name = if mark.level == 1 {
            part = None;
            "Saga-TocLine"
        } else {
            "Saga-TocSub"
        };
        doc.start_row();
        doc.start_cell("Saga-TocRow", 1);
        doc.start_paragraph(style_name, None);
        if let Some(p) = doc.paragraph.as_mut() {
            p.left = 4.0 * (mark.level.clamp(1, 3) - 1) as f32;
        }
        doc.write_page_link(&mark.key, *page_nr);
        doc.end_paragraph();
        doc.end_cell();
        doc.start_cell("Saga-TocRow", 1);
        // In the type of the entry, so that both are on one line.
        doc.start_paragraph(style_name, None);
        if let Some(p) = doc.paragraph.as_mut() {
            p.align = TextAlign::Right;
        }
        doc.write_page_link(&page_nr.to_string(), *page_nr);
        doc.end_paragraph();
        doc.end_cell();
        doc.end_row();
    }
    if open {
        doc.end_table();
    }
}

/// `write_toc`: the table of contents.
pub fn write_toc(toc: &Toc, doc: &mut PdfDoc) {
    if toc.is_empty() {
        return;
    }

    doc.start_paragraph("TOC-Title", None);
    let title = doc.toc_title.clone();
    doc.write_text(&title, None, false);
    doc.end_paragraph();

    if doc.look {
        return compose_toc(toc, doc);
    }
    doc.start_table("toc", "TOC-Table");
    for (mark, page_nr) in toc {
        doc.start_row();
        doc.start_cell("TOC-Cell", 1);
        let style_name = match mark.level {
            1 => "TOC-Heading1",
            2 => "TOC-Heading2",
            _ => "TOC-Heading3",
        };
        doc.start_paragraph(style_name, None);
        doc.write_page_link(&mark.key, *page_nr);
        doc.end_paragraph();
        doc.end_cell();
        doc.start_cell("TOC-Cell", 1);
        doc.start_paragraph(style_name, None);
        doc.write_page_link(&page_nr.to_string(), *page_nr);
        doc.end_paragraph();
        doc.end_cell();
        doc.end_row();
    }
    doc.end_table();
}

/// `write_index`: the alphabetical index, its keys sorted.
pub fn write_index(index: &Index, doc: &mut PdfDoc) {
    if index.is_empty() {
        return;
    }

    doc.start_paragraph("IDX-Title", None);
    let title = doc.index_title.clone();
    doc.write_text(&title, None, false);
    doc.end_paragraph();

    doc.start_table("index", "IDX-Table");
    for (key, pages) in index {
        doc.start_row();
        doc.start_cell("IDX-Cell", 1);
        doc.start_paragraph("IDX-Entry", None);
        doc.write_text(key, None, false);
        doc.end_paragraph();
        doc.end_cell();
        doc.start_cell("IDX-Cell", 1);
        doc.start_paragraph("IDX-Entry", None);
        // The comma goes with the number before it.
        for (i, page_nr) in pages.iter().enumerate() {
            let last = i + 1 == pages.len();
            doc.write_page_link(
                &format!("{page_nr}{}", if last { "" } else { "," }),
                *page_nr,
            );
            if !last {
                doc.write_text(" ", None, false);
            }
        }
        doc.end_paragraph();
        doc.end_cell();
        doc.end_row();
    }
    doc.end_table();
}

/// An address without the punctuation after it: the marks that end a sentence, a closing quote, and a closing bracket the address does not open.
fn without_punctuation(url: &str) -> &str {
    let mut url = url;
    while let Some(c) = url.chars().next_back() {
        let unopened = |open: char| url.matches(open).count() < url.matches(c).count();
        let cut = match c {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '’' | '”' | '»' | '>' | '…' => true,
            ')' => unopened('('),
            ']' => unopened('['),
            _ => false,
        };
        if !cut {
            break;
        }
        url = &url[..url.len() - c.len_utf8()];
    }
    url
}

/// The text of a flowed note part, and for each character offset of the part (and its end) the offset in the result.
fn flow(part: &str) -> (String, Vec<i64>) {
    let mut out = String::new();
    let mut map = Vec::new();
    let mut count: i64 = 0;
    let lines: Vec<&str> = part.split('\n').collect();
    for (li, line) in lines.iter().enumerate() {
        let mut pending_space = false;
        let mut started = false;
        for c in line.chars() {
            if c.is_whitespace() {
                map.push(count);
                pending_space = started;
            } else {
                if pending_space {
                    out.push(' ');
                    count += 1;
                    pending_space = false;
                }
                map.push(count);
                out.push(c);
                count += 1;
                started = true;
            }
        }
        if li + 1 < lines.len() {
            map.push(count);
            out.push('\n');
            count += 1;
        }
    }
    map.push(count);
    (out, map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docgen::fontstyle::FONT_SANS_SERIF;
    use crate::docgen::replay::replay;
    use crate::docgen::tablestyle::{TableCellStyle, TableStyle};
    use crate::docgen::textdoc::{INDEX_TYPE_ALP, INDEX_TYPE_TOC};
    use serde_json::json;

    fn sheet() -> StyleSheet {
        let mut sheet = StyleSheet::new();
        let mut font = FontStyle::new();
        font.set_size(10.0);
        font.set_type_face(FONT_SANS_SERIF);
        let mut normal = ParagraphStyle::new();
        normal.set_font(&font);
        normal.set_bottom_margin(0.2);
        sheet.add_paragraph_style("Normal", &normal);
        let mut title = ParagraphStyle::new();
        let mut tfont = font.clone();
        tfont.set_size(16.0);
        tfont.set_bold(1);
        title.set_font(&tfont);
        title.set_header_level(1);
        title.set_alignment(PARA_ALIGN_CENTER);
        sheet.add_paragraph_style("Title", &title);
        let mut table = TableStyle::new();
        table.set_width(100);
        table.set_columns(2);
        table.set_column_width(0, 30);
        table.set_column_width(1, 70);
        sheet.add_table_style("Table", &table);
        let mut cell = TableCellStyle::new();
        cell.set_padding(0.1);
        sheet.add_cell_style("Cell", &cell);
        sheet
    }

    fn texts(doc: &PdfDoc) -> Vec<(String, FontId, Color)> {
        let mut out = Vec::new();
        for page in doc.pages() {
            for item in page.layers[0].items.iter() {
                if let saga_chart::scene::Item::Text(run) = item {
                    out.push((run.shaped.text.clone(), run.shaped.font, run.color));
                }
            }
        }
        out
    }

    /// A report about a person in the document of `sheet`: its title, a part and a page more.
    fn person_report(sheet: &StyleSheet) -> PdfDoc {
        let mut doc = PdfDoc::new(sheet, None);
        doc.set_heading("Descendant Report", "Garner", "Produced with Saga");
        for (style, text) in [
            ("DR-Title", "Descendants of Garner"),
            ("DDR-Generation", "Generation1"),
        ] {
            doc.start_paragraph(style, None);
            doc.write_text(text, None, false);
            doc.end_paragraph();
        }
        doc.page_break();
        doc.start_paragraph("Normal", None);
        doc.write_text("Text", None, false);
        doc.end_paragraph();
        doc
    }

    #[test]
    fn a_title_sets_the_report_apart_from_the_person() {
        let t = texts(&person_report(&sheet()));
        let words: Vec<&str> = t.iter().map(|(w, _, _)| w.as_str()).collect();
        assert_eq!(
            words,
            [
                "Descendant",
                "Report",
                "Garner",
                "Generation1",
                "Produced with Saga",
                "1 / 2",
                "Text",
                "Descendant Report",
                "Garner",
                "Produced with Saga",
                "2 / 2"
            ]
        );
        assert_eq!((t[0].1, t[0].2), (FontId::PoppinsMedium, MUTED));
        assert_eq!((t[2].1, t[2].2), (FontId::PoppinsSemiBold, FIR));
        assert_eq!((t[3].1, t[3].2), (FontId::PoppinsSemiBold, FIR));
    }

    /// The complete individual report writes the report and the person as two titles, a report about nobody a single one.
    #[test]
    fn titles_are_not_written_twice() {
        let words = |subject: &str, titles: &[&str]| {
            let mut doc = PdfDoc::new(&sheet(), None);
            doc.set_heading("Report", subject, "");
            for title in titles {
                doc.start_paragraph("IDS-Title", None);
                doc.write_text(title, None, false);
                doc.end_paragraph();
            }
            let t = texts(&doc);
            t.into_iter().map(|(w, _, _)| w).collect::<Vec<_>>()
        };
        assert_eq!(words("Garner", &["Report", "Garner"]), ["Report", "Garner"]);
        assert_eq!(words("Garner", &["Garner"]), ["Garner"]);
        assert_eq!(words("", &["Records"]), ["Records"]);
    }

    #[test]
    fn a_chosen_style_sheet_is_followed() {
        let mut own = sheet();
        own.set_name("mine");
        let t = texts(&person_report(&own));
        let words: Vec<&str> = t.iter().map(|(w, _, _)| w.as_str()).collect();
        assert_eq!(&words[..4], ["Descendants", "of", "Garner", "Generation1"]);
        assert!(!words.contains(&"Produced with Saga"));
    }

    #[test]
    fn headings_body_bold_and_tables_take_their_styles() {
        let mut doc = PdfDoc::new(&sheet(), None);
        let calls = vec![
            json!(["start_paragraph", "Title", null]),
            json!(["write_text", "Ancestors", null, false]),
            json!(["end_paragraph"]),
            json!(["start_paragraph", "Normal", "1."]),
            json!(["write_text", "Garner ", null, false]),
            json!(["start_bold"]),
            json!(["write_text", "Lewis", null, false]),
            json!(["end_bold"]),
            json!(["end_paragraph"]),
            json!(["start_table", "t", "Table"]),
            json!(["start_row"]),
            json!(["start_cell", "Cell", 1]),
            json!(["start_paragraph", "Normal", null]),
            json!(["write_text", "Born", null, false]),
            json!(["end_paragraph"]),
            json!(["end_cell"]),
            json!(["start_cell", "Cell", 1]),
            json!(["start_paragraph", "Normal", null]),
            json!(["write_text", "1855", null, false]),
            json!(["end_paragraph"]),
            json!(["end_cell"]),
            json!(["end_row"]),
            json!(["end_table"]),
        ];
        replay(&mut doc, &calls).unwrap();
        assert_eq!(doc.blocks().len(), 3);
        let t = texts(&doc);
        assert_eq!(t[0], ("Ancestors".to_owned(), FontId::PoppinsSemiBold, FIR));
        assert_eq!(t[1].0, "1.");
        assert_eq!(t[2], ("Garner".to_owned(), FontId::InterRegular, INK));
        assert_eq!(t[3], ("Lewis".to_owned(), FontId::InterSemiBold, INK));
        let Block::Table(table) = &doc.blocks()[2] else {
            panic!("a table");
        };
        assert_eq!(table.columns, vec![30.0, 70.0]);
        assert_eq!(table.rows[0].len(), 2);
        assert!((table.rows[0][0].padding - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_styled_note_makes_a_paragraph_per_blank_line_with_its_tags() {
        let mut doc = PdfDoc::new(&sheet(), None);
        let note = json!({
            "_class": "StyledText",
            "string": "first   part  bold\n\nsecond",
            "tags": [{"_class": "StyledTextTag", "name": {"_class": "StyledTextTagType", "value": 0, "string": ""}, "value": null, "ranges": [[14, 18]]}]
        });
        replay(
            &mut doc,
            &[json!([
                "write_styled_note",
                note,
                0,
                "Normal",
                false,
                false
            ])],
        )
        .unwrap();
        assert_eq!(doc.blocks().len(), 2);
        let Block::Paragraph(p) = &doc.blocks()[0] else {
            panic!("a paragraph");
        };
        let runs: Vec<(&str, FontId)> = p
            .runs
            .iter()
            .map(|r| (r.text.as_str(), r.style.font))
            .collect();
        assert_eq!(
            runs,
            vec![
                ("first part ", FontId::InterRegular),
                ("bold", FontId::InterSemiBold)
            ]
        );
    }

    #[test]
    fn italic_styles_and_tags_are_inter_italic() {
        let mut sheet = sheet();
        let mut font = FontStyle::new();
        font.set_size(10.0);
        font.set_italic(1);
        let mut quote = ParagraphStyle::new();
        quote.set_font(&font);
        sheet.add_paragraph_style("Quote", &quote);
        let mut heading = ParagraphStyle::new();
        font.set_bold(1);
        heading.set_font(&font);
        heading.set_header_level(2);
        sheet.add_paragraph_style("Heading", &heading);
        let mut doc = PdfDoc::new(&sheet, None);
        let tag = |value: i64, s: i64, e: i64| json!({"_class": "StyledTextTag", "name": {"_class": "StyledTextTagType", "value": value, "string": ""}, "value": null, "ranges": [[s, e]]});
        let note = json!({
            "_class": "StyledText",
            "string": "plain slanted both",
            "tags": [tag(1, 6, 18), tag(0, 14, 18)]
        });
        let calls = vec![
            json!(["start_paragraph", "Heading", null]),
            json!(["write_text", "Sources", null, false]),
            json!(["end_paragraph"]),
            json!(["start_paragraph", "Quote", null]),
            json!(["write_text", "Quoted ", null, false]),
            json!(["start_bold"]),
            json!(["write_text", "loud", null, false]),
            json!(["end_bold"]),
            json!(["end_paragraph"]),
            json!(["write_styled_note", note, 0, "Normal", false, false]),
        ];
        replay(&mut doc, &calls).unwrap();
        let fonts: Vec<Vec<(&str, FontId)>> = doc
            .blocks()
            .iter()
            .map(|b| {
                let Block::Paragraph(p) = b else {
                    panic!("a paragraph");
                };
                p.runs
                    .iter()
                    .map(|r| (r.text.as_str(), r.style.font))
                    .collect()
            })
            .collect();
        assert_eq!(
            fonts,
            vec![
                vec![("Sources", FontId::InterSemiBoldItalic)],
                vec![
                    ("Quoted ", FontId::InterItalic),
                    ("loud", FontId::InterSemiBoldItalic)
                ],
                vec![
                    ("plain ", FontId::InterRegular),
                    ("slanted ", FontId::InterItalic),
                    ("both", FontId::InterSemiBoldItalic)
                ],
            ]
        );
    }

    #[test]
    fn flowing_collapses_spaces_and_keeps_line_breaks() {
        let (text, map) = flow("  a  b \nc");
        assert_eq!(text, "a b\nc");
        assert_eq!(map.len(), "  a  b \nc".chars().count() + 1);
        assert_eq!(map[2], 0);
        assert_eq!(map[5], 2);
        assert_eq!(*map.last().unwrap(), 5);
    }

    #[test]
    fn the_document_writes_a_pdf() {
        let dir = std::env::temp_dir().join(format!("saga-pdfdoc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("report");
        let mut doc = PdfDoc::new(&sheet(), None);
        doc.open(path.to_str().unwrap()).unwrap();
        doc.start_paragraph("Normal", None);
        doc.write_text("Garner", None, false);
        doc.end_paragraph();
        doc.close().unwrap();
        let bytes = std::fs::read(dir.join("report.pdf")).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The style sheet with the styles of the table of contents and the index, the headings of each level further in.
    fn toc_sheet() -> StyleSheet {
        let mut sheet = sheet();
        let mut font = FontStyle::new();
        font.set_size(10.0);
        let para = |left: f64| {
            let mut p = ParagraphStyle::new();
            p.set_font(&font);
            p.set_left_margin(left);
            p
        };
        sheet.add_paragraph_style("TOC-Title", &para(0.0));
        sheet.add_paragraph_style("TOC-Heading1", &para(0.0));
        sheet.add_paragraph_style("TOC-Heading2", &para(1.0));
        sheet.add_paragraph_style("TOC-Heading3", &para(2.0));
        sheet.add_paragraph_style("IDX-Title", &para(0.0));
        sheet.add_paragraph_style("IDX-Entry", &para(0.0));
        let mut table = TableStyle::new();
        table.set_width(100);
        table.set_columns(2);
        table.set_column_width(0, 80);
        table.set_column_width(1, 20);
        sheet.add_table_style("TOC-Table", &table);
        sheet.add_table_style("IDX-Table", &table);
        sheet.add_cell_style("TOC-Cell", &TableCellStyle::new());
        sheet.add_cell_style("IDX-Cell", &TableCellStyle::new());
        sheet
    }

    /// The lines of text of each page, top to bottom, their words joined by a space, with the left of each line.
    fn page_lines(doc: &PdfDoc) -> Vec<Vec<(String, f32)>> {
        doc.pages()
            .iter()
            .map(|page| {
                let mut words: Vec<(f32, f32, String)> = page.layers[0]
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        saga_chart::scene::Item::Text(run) => {
                            Some((run.origin.y, run.bounds().x, run.shaped.text.clone()))
                        }
                        _ => None,
                    })
                    .collect();
                words.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
                let mut lines: Vec<(f32, String, f32)> = Vec::new();
                for (y, x, w) in words {
                    match lines.last_mut() {
                        Some(line) if (line.0 - y).abs() < 0.5 => {
                            line.1.push(' ');
                            line.1.push_str(&w);
                        }
                        _ => lines.push((y, w, x)),
                    }
                }
                lines.into_iter().map(|(_, t, x)| (t, x)).collect()
            })
            .collect()
    }

    fn texts_of(lines: &[Vec<(String, f32)>]) -> Vec<Vec<String>> {
        lines
            .iter()
            .map(|page| page.iter().map(|(t, _)| t.clone()).collect())
            .collect()
    }

    fn marked(doc: &mut PdfDoc, text: &str, itype: i64, level: i64) {
        doc.start_paragraph("Normal", None);
        doc.write_text(text, Some(&IndexMark::new(text, itype, level)), false);
        doc.end_paragraph();
    }

    /// The linked texts of the document, page by page: the text and its link.
    fn links(doc: &PdfDoc) -> Vec<Vec<(String, Link)>> {
        doc.pages()
            .iter()
            .map(|page| {
                page.layers[0]
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Text(run) => Some((run.shaped.text.clone(), run.link?)),
                        _ => None,
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn web_addresses_are_links() {
        let mut doc = PdfDoc::new(&sheet(), None);
        doc.start_paragraph("Normal", None);
        doc.write_text(
            "See https://archives.example.org/reg?id=1#v2, (http://a.example/x_(y)) or mailto:me@a.example. Not http: alone.",
            None,
            false,
        );
        doc.end_paragraph();
        let words: Vec<(String, Link)> = links(&doc).concat();
        assert_eq!(
            words,
            vec![
                (
                    "https://archives.example.org/reg?id=1#v2".to_owned(),
                    Link::Url(0)
                ),
                ("http://a.example/x_(y)".to_owned(), Link::Url(1)),
                ("mailto:me@a.example".to_owned(), Link::Url(2)),
            ]
        );
        assert_eq!(doc.urls[1], "http://a.example/x_(y)");
    }

    #[test]
    fn the_links_of_a_styled_note_go_to_their_address() {
        let mut doc = PdfDoc::new(&sheet(), None);
        let link = |value: &str, from: i64, to: i64| json!({"_class": "StyledTextTag", "name": {"_class": "StyledTextTagType", "value": 8, "string": ""}, "value": value, "ranges": [[from, to]]});
        // The second link goes to an object of the tree, which the document does not hold.
        let note = json!({
            "_class": "StyledText",
            "string": "the parish register of Lewis",
            "tags": [link("https://archives.example.org/é 1", 4, 19), link("gramps://Person/handle/x", 23, 28)]
        });
        replay(
            &mut doc,
            &[json!([
                "write_styled_note",
                note,
                0,
                "Normal",
                false,
                false
            ])],
        )
        .unwrap();
        let words: Vec<(String, Link)> = links(&doc).concat();
        assert_eq!(
            words,
            vec![
                ("parish".to_owned(), Link::Url(0)),
                ("register".to_owned(), Link::Url(0))
            ]
        );
        let bytes = saga_chart::pdf::write_linked(&doc.pages(), &doc.urls).unwrap();
        let count = |what: &str| {
            bytes
                .windows(what.len())
                .filter(|w| *w == what.as_bytes())
                .count()
        };
        // One annotation for the two words, its address in ASCII.
        assert_eq!(count("/Subtype/Link"), 1);
        assert_eq!(count("(https://archives.example.org/%C3%A9%201)"), 1);
    }

    #[test]
    fn the_table_of_contents_and_the_index_go_to_their_pages() {
        let mut doc = PdfDoc::new(&toc_sheet(), None);
        doc.set_toc_title("Contents");
        doc.set_index_title("Index");
        doc.insert_toc();
        doc.page_break();
        marked(&mut doc, "Alpha", INDEX_TYPE_TOC, 1);
        marked(&mut doc, "Lewis", INDEX_TYPE_ALP, 1);
        doc.page_break();
        marked(&mut doc, "Beta", INDEX_TYPE_TOC, 1);
        marked(&mut doc, "Lewis", INDEX_TYPE_ALP, 1);
        doc.page_break();
        doc.insert_index();
        let pages = links(&doc);
        assert_eq!(
            pages[0],
            vec![
                ("Alpha".to_owned(), Link::Page(1)),
                ("2".to_owned(), Link::Page(1)),
                ("Beta".to_owned(), Link::Page(2)),
                ("3".to_owned(), Link::Page(2)),
            ]
        );
        assert_eq!(
            pages[3],
            vec![
                ("2,".to_owned(), Link::Page(1)),
                ("3".to_owned(), Link::Page(2))
            ]
        );
    }

    /// Several family sheets: their title once, then a line for each, its page at the right margin.
    #[test]
    fn the_table_of_contents_in_sagas_look_groups_the_sheets_of_a_report() {
        let mut doc = PdfDoc::new(&toc_sheet(), None);
        doc.set_toc_title("Contents");
        doc.insert_toc();
        for couple in ["Alpha", "Beta"] {
            doc.page_break();
            marked(&mut doc, "Sheet", INDEX_TYPE_TOC, 1);
            marked(&mut doc, couple, INDEX_TYPE_TOC, 2);
        }
        doc.page_break();
        marked(&mut doc, "Tree", INDEX_TYPE_TOC, 1);
        // A part that begins before its first entry keeps its number.
        doc.page_break();
        marked(&mut doc, "Records", INDEX_TYPE_TOC, 1);
        doc.page_break();
        marked(&mut doc, "Oldest", INDEX_TYPE_TOC, 2);
        let texts = texts_of(&page_lines(&doc));
        assert_eq!(
            texts[0],
            vec![
                "Contents",
                "Sheet",
                "Alpha 2",
                "Beta 3",
                "Tree 4",
                "Records 5",
                "Oldest 6",
                "1 / 6"
            ]
        );
        for item in doc.pages()[0].layers[0].items.iter() {
            if let Item::Text(run) = item
                && run.shaped.text.parse::<usize>().is_ok()
                && run.link.is_some()
            {
                let bounds = run.bounds();
                assert!((bounds.x + bounds.width - 190.0).abs() < 1.0, "{bounds:?}");
            }
        }
    }

    /// With a style sheet of the user's: its styles.
    #[test]
    fn the_table_of_contents_gives_each_mark_its_level_and_page() {
        let mut sheet = toc_sheet();
        sheet.set_name("mine");
        let mut doc = PdfDoc::new(&sheet, None);
        doc.set_toc_title("Contents");
        doc.insert_toc();
        for (key, level) in [("Alpha", 1), ("Beta", 2), ("Gamma", 3), ("Delta", 4)] {
            doc.page_break();
            marked(&mut doc, key, INDEX_TYPE_TOC, level);
            // An index mark is not in the table of contents.
            marked(&mut doc, "Other", INDEX_TYPE_ALP, 1);
        }
        let lines = page_lines(&doc);
        let texts = texts_of(&lines);
        assert_eq!(texts.len(), 5);
        assert_eq!(
            texts[0],
            vec![
                "Contents", "Alpha 2", "Beta 3", "Gamma 4", "Delta 5", "1 / 5"
            ]
        );
        assert_eq!(texts[2][0], "Beta");
        // Levels 1, 2 and 3 have their heading styles; deeper levels take the third.
        let x: Vec<f32> = lines[0][1..5].iter().map(|(_, x)| *x).collect();
        assert!((x[1] - x[0] - 10.0).abs() < 1e-3, "{x:?}");
        assert!((x[2] - x[0] - 20.0).abs() < 1e-3, "{x:?}");
        assert!((x[3] - x[2]).abs() < 1e-3, "{x:?}");
    }

    #[test]
    fn the_index_sorts_its_keys_and_joins_their_pages() {
        let mut doc = PdfDoc::new(&toc_sheet(), None);
        doc.set_index_title("Index");
        marked(&mut doc, "Smith", INDEX_TYPE_ALP, 1);
        marked(&mut doc, "Émile", INDEX_TYPE_ALP, 1);
        marked(&mut doc, "Adams", INDEX_TYPE_ALP, 1);
        doc.page_break();
        // Twice on a page, once in the index; a mark inside a paragraph and in a table cell.
        doc.start_paragraph("Normal", None);
        doc.write_text("Then ", None, false);
        doc.write_text(
            "Smith",
            Some(&IndexMark::new("Smith", INDEX_TYPE_ALP, 1)),
            false,
        );
        doc.write_markup(
            " and Smith",
            &[],
            Some(&IndexMark::new("Smith", INDEX_TYPE_ALP, 1)),
        );
        doc.end_paragraph();
        doc.page_break();
        doc.start_table("t", "Table");
        doc.start_row();
        doc.start_cell("Cell", 1);
        marked(&mut doc, "Brown", INDEX_TYPE_ALP, 1);
        doc.end_cell();
        doc.end_row();
        doc.end_table();
        doc.page_break();
        doc.insert_index();
        let texts = texts_of(&page_lines(&doc));
        assert_eq!(texts.len(), 4);
        // Keys sort by code point, as Python's `sorted`: "Émile" after "Smith".
        assert_eq!(
            texts[3],
            vec![
                "Index",
                "Adams 1",
                "Brown 3",
                "Smith 1, 2",
                "Émile 1",
                "4 / 4"
            ]
        );
    }

    #[test]
    fn a_mark_counts_on_the_page_its_text_is_on() {
        // A mark at the end of a paragraph that runs over pages is on its last page.
        let mut doc = PdfDoc::new(&toc_sheet(), None);
        doc.set_index_title("Index");
        doc.start_paragraph("Normal", None);
        doc.write_text(
            "Early",
            Some(&IndexMark::new("Early", INDEX_TYPE_ALP, 1)),
            false,
        );
        doc.write_text(&" word".repeat(3000), None, false);
        doc.write_text(
            " Late",
            Some(&IndexMark::new("Late", INDEX_TYPE_ALP, 1)),
            false,
        );
        doc.end_paragraph();
        doc.page_break();
        doc.insert_index();
        let texts = texts_of(&page_lines(&doc));
        let late = texts
            .iter()
            .position(|page| page.iter().any(|l| l.ends_with("Late")))
            .unwrap();
        assert!(late > 0);
        let index = texts.last().unwrap();
        assert_eq!(index[1], "Early 1");
        assert_eq!(index[2], format!("Late {}", late + 1));
    }

    #[test]
    fn nothing_is_written_without_marks() {
        let mut doc = PdfDoc::new(&toc_sheet(), None);
        doc.set_toc_title("Contents");
        doc.set_index_title("Index");
        doc.insert_toc();
        doc.page_break();
        doc.start_paragraph("Normal", None);
        doc.write_text("Body", None, false);
        doc.end_paragraph();
        doc.page_break();
        doc.insert_index();
        // Their pages stay, empty, as the empty documents Gramps paginates in their place.
        let texts = texts_of(&page_lines(&doc));
        assert_eq!(
            texts,
            vec![vec!["1 / 3"], vec!["Body", "2 / 3"], vec!["3 / 3"]]
        );
        // Marks without a table of contents or an index change nothing.
        let mut doc = PdfDoc::new(&toc_sheet(), None);
        marked(&mut doc, "Alpha", INDEX_TYPE_TOC, 1);
        marked(&mut doc, "Beta", INDEX_TYPE_ALP, 1);
        assert_eq!(texts_of(&page_lines(&doc)), vec![vec!["Alpha", "Beta"]]);
    }

    #[test]
    fn a_table_of_contents_over_two_pages_moves_the_pages_after_it() {
        let mut doc = PdfDoc::new(&toc_sheet(), None);
        doc.set_toc_title("Contents");
        doc.set_index_title("Index");
        doc.insert_toc();
        for k in 1..=60 {
            doc.page_break();
            marked(&mut doc, &format!("S{k}"), INDEX_TYPE_TOC, 1);
        }
        marked(&mut doc, "Last", INDEX_TYPE_ALP, 1);
        doc.page_break();
        doc.insert_index();
        let texts = texts_of(&page_lines(&doc));
        // Body pages: the table of contents, 60 sections, the index. The table of contents takes two pages: every page after it moves on by one, the index's numbers too.
        assert_eq!(texts.len(), 63);
        assert_eq!(texts[0][0], "Contents");
        assert_eq!(texts[0][1], "S1 3");
        assert!(texts[1][0].starts_with('S'), "{:?}", texts[1]);
        for page in &texts[..2] {
            for line in page.iter().filter(|l| l.starts_with('S')) {
                let (key, nr) = line.split_once(' ').unwrap();
                let nr: usize = nr.parse().unwrap();
                assert_eq!(texts[nr - 1][0], key, "{line}");
            }
        }
        assert_eq!(texts[61][..2], ["S60", "Last"]);
        assert_eq!(texts[62][..2], ["Index", "Last 62"]);
    }

    #[test]
    fn an_index_before_the_table_of_contents_leaves_it_in_its_place() {
        let mut doc = PdfDoc::new(&toc_sheet(), None);
        doc.set_toc_title("Contents");
        doc.set_index_title("Index");
        doc.insert_index();
        doc.page_break();
        doc.insert_toc();
        doc.page_break();
        marked(&mut doc, "Start", INDEX_TYPE_TOC, 1);
        doc.start_paragraph("Normal", None);
        for k in 0..150 {
            let key = format!("K{k:03}");
            doc.write_text(
                &format!("{key} "),
                Some(&IndexMark::new(&key, INDEX_TYPE_ALP, 1)),
                false,
            );
        }
        doc.end_paragraph();
        let texts = texts_of(&page_lines(&doc));
        let n = texts.iter().position(|page| page[0] == "Contents").unwrap();
        assert!(n >= 2, "the index takes several pages");
        assert!(
            texts[..n]
                .iter()
                .all(|page| page[0] == "Index" || page[0].starts_with('K'))
        );
        assert_eq!(texts[n][1], format!("Start {}", n + 2));
        assert_eq!(texts[n + 1][0], "Start");
        assert_eq!(texts[0][1], format!("K000 {}", n + 2));
        assert_eq!(texts.len(), n + 2);
    }
}
