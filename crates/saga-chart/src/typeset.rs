//! Typesetting: a text document laid out on pages.
//!
//! A document is a list of blocks: paragraphs of styled runs, tables, pictures and page breaks. Paragraphs are broken into lines at spaces (a word longer than the line is cut between characters), aligned, justified or not, with a hanging leader (a number before a paragraph); tables take their columns as fractions of their width, a cell may span several columns, and a row is never split between pages. Pages get their number at the foot. Anchors tell on which page a point of the document lands: a place between blocks, a character of a paragraph, a table cell (the page of its row); the text documents find there the pages of their table of contents and index. The text reports of `saga-reports` describe their document in these terms (`port/notes.md`, M8); this module knows nothing of Gramps.
//!
//! Lengths are in millimetres, font sizes in points.

use std::sync::Arc;

use crate::page::{Layer, Margins, Page, Transform};
use crate::scene::{Align, Color, Fill, Image, Item, Link, Path, Point, Rect, Stroke, TextRun};
use crate::text::{self, FontId, MM_PER_PT, ShapedText};

/// The vertical place of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Script {
    #[default]
    Normal,
    Super,
    Sub,
}

/// How a run of text looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunStyle {
    pub font: FontId,
    pub size: f32,
    pub color: Color,
    pub underline: bool,
    pub strike: bool,
    pub script: Script,
    /// A colour behind the text.
    pub highlight: Option<Color>,
    /// Where a click on the text goes.
    pub link: Option<Link>,
}

impl RunStyle {
    pub fn new(font: FontId, size: f32, color: Color) -> RunStyle {
        RunStyle {
            font,
            size,
            color,
            underline: false,
            strike: false,
            script: Script::Normal,
            highlight: None,
            link: None,
        }
    }

    /// The size the glyphs are drawn at: smaller for a superscript or a subscript.
    fn drawn_size(&self) -> f32 {
        match self.script {
            Script::Normal => self.size,
            Script::Super | Script::Sub => self.size * 0.7,
        }
    }

    /// How far the baseline moves, in millimetres, down positive.
    fn rise(&self) -> f32 {
        match self.script {
            Script::Normal => 0.0,
            Script::Super => -self.size * MM_PER_PT * 0.35,
            Script::Sub => self.size * MM_PER_PT * 0.15,
        }
    }
}

/// A piece of text in one style. A `'\n'` breaks the line.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub style: RunStyle,
}

/// The alignment of a paragraph's lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlign {
    #[default]
    Left,
    Right,
    Center,
    /// Lines fill the width, but the last one and those ending in a line break.
    Justify,
}

/// Which sides of a box get a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Borders {
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
    pub left: bool,
}

impl Borders {
    pub fn any(&self) -> bool {
        self.top || self.right || self.bottom || self.left
    }
}

/// A paragraph.
#[derive(Debug, Clone, PartialEq)]
pub struct Paragraph {
    pub runs: Vec<Run>,
    /// The style of an empty line, and of the paragraph's line height when it has no text.
    pub base: RunStyle,
    /// The distance from one line to the next, the text in its middle; that of the fonts without one.
    pub line_height: Option<f32>,
    /// Text set in the first line's indent (a number), the first line itself starting at the left margin.
    pub leader: Option<Run>,
    pub align: TextAlign,
    pub left: f32,
    pub right: f32,
    /// The first line's indent from `left`; negative for a hanging indent.
    pub first: f32,
    pub space_before: f32,
    pub space_after: f32,
    /// Between the text and the borders or background.
    pub padding: f32,
    pub borders: Borders,
    pub background: Option<Color>,
    /// Keep on the page of the next block (a heading).
    pub keep_with_next: bool,
    /// Anchors at character offsets of the text of the runs (the leader not counted): `(offset, anchor)`, in the order of the offsets.
    pub anchors: Vec<(usize, Anchor)>,
}

impl Paragraph {
    pub fn new(base: RunStyle) -> Paragraph {
        Paragraph {
            runs: Vec::new(),
            base,
            line_height: None,
            leader: None,
            align: TextAlign::Left,
            left: 0.0,
            right: 0.0,
            first: 0.0,
            space_before: 0.0,
            space_after: 0.0,
            padding: 0.0,
            borders: Borders::default(),
            background: None,
            keep_with_next: false,
            anchors: Vec::new(),
        }
    }
}

/// A cell of a table.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub content: Vec<Block>,
    /// The number of columns it covers.
    pub span: usize,
    pub padding: f32,
    pub borders: Borders,
    /// A thick bar along the left side.
    pub accent: Option<Color>,
}

/// A table: its width as a fraction of the text width, its columns as fractions of its width, its rows of cells.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub width: f32,
    pub columns: Vec<f32>,
    pub rows: Vec<Vec<Cell>>,
}

/// A picture, `width` by `height`, drawn with the part of the image its region gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub image: Image,
    pub width: f32,
    pub height: f32,
    pub align: TextAlign,
}

/// A short thick line, in the text's left margin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    pub width: f32,
    pub thickness: f32,
    pub color: Color,
    pub space_before: f32,
    pub space_after: f32,
}

/// What the head of a page recalls, on its left and on its right.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Running {
    pub left: String,
    pub right: String,
}

/// A block of a document.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Paragraph(Paragraph),
    Table(Table),
    Picture(Picture),
    PageBreak,
    /// A place of no height between blocks.
    Anchor(Anchor),
    /// A short thick line under a title.
    Bar(Bar),
    /// The running header of the pages after this one (and of this one if nothing is on it yet: none, the title is there).
    Running(Running),
}

/// A point of a document whose page is wanted, named by its user.
pub type Anchor = usize;

/// A document laid out on pages, before the pages get their numbers.
#[derive(Debug, Clone, Default)]
pub struct Pagination {
    /// The items of each page.
    pub pages: Vec<Vec<Item>>,
    /// Each anchor with the index of its page, in the order of the document.
    pub anchors: Vec<(Anchor, usize)>,
}

/// The pages of a document.
#[derive(Debug, Clone, PartialEq)]
pub struct PageSetup {
    pub width: f32,
    pub height: f32,
    pub margins: Margins,
    /// The colour of rules (borders of paragraphs and cells).
    pub rule: Color,
    /// The style of the page numbers at the foot of each page; none without one.
    pub page_numbers: Option<RunStyle>,
    /// A text at the left of the foot of every page, the page numbers being then at its right; none when empty.
    pub footer: String,
}

/// A line laid out: its items relative to its top left, its height.
#[derive(Debug, Clone)]
pub(crate) struct Line {
    pub(crate) items: Vec<Item>,
    pub(crate) height: f32,
    /// The character offset of the paragraph's text where the line starts.
    pub(crate) start: usize,
}

/// A word or a space of a paragraph, its parts shaped.
enum Atom {
    Word(Vec<(ShapedText, RunStyle)>),
    Space(f32),
    Break,
}

/// The number of characters of a word's parts.
fn chars_of(parts: &[(ShapedText, RunStyle)]) -> usize {
    parts.iter().map(|(s, _)| s.text.chars().count()).sum()
}

fn shaped_width(parts: &[(ShapedText, RunStyle)]) -> f32 {
    parts.iter().map(|(s, _)| s.width()).sum()
}

/// The atoms of runs: words (which may change style inside), spaces and line breaks, each with the character offset where it starts.
fn atoms(runs: &[Run]) -> Vec<(usize, Atom)> {
    let mut out = Vec::new();
    let mut word: Vec<(String, RunStyle)> = Vec::new();
    let mut word_start = 0;
    let mut offset = 0;
    let flush = |word: &mut Vec<(String, RunStyle)>, start: usize, out: &mut Vec<(usize, Atom)>| {
        if !word.is_empty() {
            let parts = word
                .drain(..)
                .map(|(t, s)| (text::shape(&t, s.font, s.drawn_size()), s))
                .collect();
            out.push((start, Atom::Word(parts)));
        }
    };
    for run in runs {
        let mut piece = String::new();
        for c in run.text.chars() {
            if c == '\n' || c.is_whitespace() {
                if !piece.is_empty() {
                    word.push((std::mem::take(&mut piece), run.style));
                }
                flush(&mut word, word_start, &mut out);
                if c == '\n' {
                    out.push((offset, Atom::Break));
                } else {
                    out.push((
                        offset,
                        Atom::Space(text::width(" ", run.style.font, run.style.size)),
                    ));
                }
                word_start = offset + 1;
            } else {
                piece.push(c);
            }
            offset += 1;
        }
        if !piece.is_empty() {
            word.push((piece, run.style));
        }
    }
    flush(&mut word, word_start, &mut out);
    out
}

/// A word cut into pieces no wider than `width` (at least one character each).
fn cut_word(parts: &[(ShapedText, RunStyle)], width: f32) -> Vec<Vec<(ShapedText, RunStyle)>> {
    let mut pieces = Vec::new();
    let mut current: Vec<(ShapedText, RunStyle)> = Vec::new();
    let mut used = 0.0;
    for (shaped, style) in parts {
        let mut text = String::new();
        for c in shaped.text.chars() {
            let mut candidate = text.clone();
            candidate.push(c);
            let w = text::width(&candidate, style.font, style.drawn_size());
            if used + w > width && (!text.is_empty() || !current.is_empty()) {
                if !text.is_empty() {
                    current.push((text::shape(&text, style.font, style.drawn_size()), *style));
                }
                pieces.push(std::mem::take(&mut current));
                used = 0.0;
                text = c.to_string();
            } else {
                text = candidate;
            }
        }
        if !text.is_empty() {
            let s = text::shape(&text, style.font, style.drawn_size());
            used += s.width();
            current.push((s, *style));
        }
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    pieces
}

/// One line being filled: its words with the space before each.
#[derive(Default)]
struct Filling {
    words: Vec<(f32, Vec<(ShapedText, RunStyle)>)>,
    width: f32,
    hard_end: bool,
    /// The character offset where the line starts: its first word, or after the line break that opens it.
    start: usize,
}

/// The lines of a paragraph's runs in `width`, the first line `first` narrower (or wider).
/// The lines of a paragraph in `width`, the first one indented by `first`, and the first `beside.0` narrower by `beside.1`.
fn break_lines(p: &Paragraph, width: f32, first: f32, beside: (usize, f32)) -> Vec<Filling> {
    let mut lines: Vec<Filling> = Vec::new();
    let mut line = Filling::default();
    let mut space = 0.0;
    let avail = |lines: &Vec<Filling>| {
        let mut avail = width;
        if lines.is_empty() {
            avail -= first;
        }
        if lines.len() < beside.0 {
            avail -= beside.1;
        }
        avail.max(1.0)
    };
    for (offset, atom) in atoms(&p.runs) {
        match atom {
            Atom::Space(w) => {
                if !line.words.is_empty() {
                    space += w;
                }
            }
            Atom::Break => {
                line.hard_end = true;
                lines.push(std::mem::take(&mut line));
                line.start = offset + 1;
                space = 0.0;
            }
            Atom::Word(parts) => {
                let w = shaped_width(&parts);
                if !line.words.is_empty() && line.width + space + w > avail(&lines) {
                    lines.push(std::mem::take(&mut line));
                    space = 0.0;
                }
                if line.words.is_empty() {
                    line.start = offset;
                }
                if line.words.is_empty() && w > avail(&lines) {
                    let pieces = cut_word(&parts, avail(&lines));
                    let n = pieces.len();
                    let mut piece_start = offset;
                    for (k, piece) in pieces.into_iter().enumerate() {
                        let pw = shaped_width(&piece);
                        let count = chars_of(&piece);
                        line.words.push((0.0, piece));
                        line.width = pw;
                        piece_start += count;
                        if k + 1 < n {
                            lines.push(std::mem::take(&mut line));
                            line.start = piece_start;
                        }
                    }
                } else {
                    line.width += space + w;
                    line.words.push((space, parts));
                }
                space = 0.0;
            }
        }
    }
    if !line.words.is_empty()
        || lines.is_empty()
        || line.hard_end
        || lines.last().is_some_and(|l| l.hard_end)
    {
        lines.push(line);
    }
    lines
}

/// The height and ascent of a line: of its tallest part, or of the paragraph's base style when empty.
fn line_metrics(line: &Filling, base: &RunStyle) -> (f32, f32) {
    let m = text::metrics(base.font, base.size);
    let mut height = m.line_height;
    let mut ascent = m.ascent;
    for (_, parts) in &line.words {
        for (_, style) in parts {
            let m = text::metrics(style.font, style.size);
            height = height.max(m.line_height);
            ascent = ascent.max(m.ascent);
        }
    }
    (height, ascent)
}

/// The items of one styled piece of text at `x` on `baseline`.
fn draw_part(items: &mut Vec<Item>, shaped: &ShapedText, style: &RunStyle, x: f32, baseline: f32) {
    let y = baseline + style.rise();
    let w = shaped.width();
    let size = style.size * MM_PER_PT;
    if let Some(h) = style.highlight {
        let m = text::metrics(style.font, style.size);
        items.push(Item::fill(
            Path::rect(Rect::new(x, baseline - m.ascent, w, m.ascent + m.descent)),
            Fill::solid(h),
        ));
    }
    let mut run = TextRun::at(Point::new(x, y), shaped.clone(), style.color, Align::Start);
    run.link = style.link;
    items.push(Item::Text(run));
    let rule = |items: &mut Vec<Item>, at: f32| {
        let mut path = Path::new();
        path.move_to(Point::new(x, at))
            .line_to(Point::new(x + w, at));
        items.push(Item::stroke(path, Stroke::solid(style.color, size * 0.06)));
    };
    if style.underline {
        rule(items, y + size * 0.12);
    }
    if style.strike {
        rule(items, y - size * 0.28);
    }
}

/// A paragraph's lines in `width` (its margins inside it), each with its items placed from the paragraph's left edge.
pub(crate) fn lay_paragraph(p: &Paragraph, width: f32) -> Vec<Line> {
    lay_narrowed(p, width, (0, 0.0))
}

/// A paragraph whose text runs on the left of something `reserve` wide that goes on for `height` more, then takes the whole width.
fn lay_beside(p: &Paragraph, width: f32, reserve: f32, height: f32) -> Vec<Line> {
    let mut narrow = 0;
    loop {
        let lines = lay_narrowed(p, width, (narrow, reserve));
        let covered: f32 = lines.iter().take(narrow).map(|l| l.height).sum();
        if covered >= height || narrow >= lines.len() {
            return lines;
        }
        narrow += 1;
    }
}

/// [`lay_paragraph`], with the first `beside.0` lines narrower by `beside.1`.
fn lay_narrowed(p: &Paragraph, width: f32, beside: (usize, f32)) -> Vec<Line> {
    let inner = (width - p.left - p.right - 2.0 * p.padding).max(1.0);
    let first = if p.leader.is_some() { 0.0 } else { p.first };
    let fillings = break_lines(p, inner, first, beside);
    let count = fillings.len();
    let mut lines = Vec::with_capacity(count);
    for (k, line) in fillings.iter().enumerate() {
        let (mut height, mut ascent) = line_metrics(line, &p.base);
        if let Some(leading) = p.line_height {
            ascent += (leading - height) / 2.0;
            height = leading;
        }
        let indent = if k == 0 { first } else { 0.0 };
        let taken = if k < beside.0 { beside.1 } else { 0.0 };
        let avail = inner - indent - taken;
        let spaces: f32 = line.words.iter().skip(1).map(|(s, _)| *s).sum();
        let slack = (avail - line.width).max(0.0);
        let gaps = line.words.len().saturating_sub(1);
        let justify = p.align == TextAlign::Justify && k + 1 < count && !line.hard_end && gaps > 0;
        let mut x = p.left
            + p.padding
            + indent
            + match p.align {
                TextAlign::Left | TextAlign::Justify => 0.0,
                TextAlign::Right => slack,
                TextAlign::Center => slack / 2.0,
            };
        let extra = if justify { slack / gaps as f32 } else { 0.0 };
        let _ = spaces;
        let mut items = Vec::new();
        if k == 0
            && let Some(leader) = &p.leader
        {
            let shaped = text::shape(&leader.text, leader.style.font, leader.style.drawn_size());
            draw_part(
                &mut items,
                &shaped,
                &leader.style,
                p.left + p.padding + p.first,
                ascent,
            );
        }
        for (i, (space, parts)) in line.words.iter().enumerate() {
            if i > 0 {
                x += space + extra;
            }
            for (shaped, style) in parts {
                draw_part(&mut items, shaped, style, x, ascent);
                x += shaped.width();
            }
        }
        lines.push(Line {
            items,
            height,
            start: line.start,
        });
    }
    lines
}

/// `blocks` with room for their leaders: where a leader is wider than its paragraph's hanging indent, the text moves right to clear it, by the same amount in the paragraphs of a list (those in a row with a leader and the same indents), so that their texts stay aligned.
fn hang(blocks: &[Block]) -> Vec<Block> {
    let indents = |b: &Block| match b {
        Block::Paragraph(p) if p.leader.is_some() => Some((p.left, p.first)),
        _ => None,
    };
    let mut out = blocks.to_vec();
    for list in out.chunk_by_mut(|a, b| indents(a).is_some() && indents(a) == indents(b)) {
        let mut extra: f32 = 0.0;
        for block in list.iter() {
            if let Block::Paragraph(p) = block
                && let Some(leader) = &p.leader
                && !leader.text.is_empty()
            {
                let style = &leader.style;
                let gap = style.size * MM_PER_PT * 0.5;
                let width = text::width(&leader.text, style.font, style.drawn_size());
                extra = extra.max(p.first + width + gap);
            }
        }
        for block in list {
            if let Block::Paragraph(p) = block {
                p.left += extra;
                p.first -= extra;
            }
        }
    }
    out
}

/// The height of a paragraph's box in `width`, without the space around it.
fn paragraph_height(p: &Paragraph, width: f32) -> f32 {
    let lines: f32 = lay_paragraph(p, width).iter().map(|l| l.height).sum();
    lines + 2.0 * p.padding
}

/// Cells side by side that hold as many paragraphs each, and nothing else, are read across (labels in one, their values in the next): each paragraph gets the height of the tallest one of its rank, so that they stay level when one takes several lines. `cells` are the contents, each with its width.
fn level(cells: &mut [(Vec<Block>, f32)]) {
    let count = cells.first().map_or(0, |(c, _)| c.len());
    let paragraphs = |c: &Vec<Block>| c.iter().all(|b| matches!(b, Block::Paragraph(_)));
    if cells.len() < 2 || count < 2 || !cells.iter().all(|(c, _)| c.len() == count && paragraphs(c))
    {
        return;
    }
    for rank in 0..count {
        let extent = |(content, width): &(Vec<Block>, f32)| match &content[rank] {
            Block::Paragraph(p) => p.space_before + paragraph_height(p, *width) + p.space_after,
            _ => 0.0,
        };
        let tallest = cells.iter().map(extent).fold(0.0, f32::max);
        for cell in cells.iter_mut() {
            let missing = tallest - extent(cell);
            if let Block::Paragraph(p) = &mut cell.0[rank] {
                p.space_after += missing;
            }
        }
    }
}

fn moved(items: Vec<Item>, dx: f32, dy: f32) -> Vec<Item> {
    items
        .into_iter()
        .map(|mut i| {
            crate::scene::translate(&mut i, dx, dy);
            i
        })
        .collect()
}

/// Rules on the chosen sides of `r`.
fn rules(r: Rect, borders: Borders, color: Color) -> Vec<Item> {
    let stroke = Stroke::solid(color, 0.25);
    let mut out = Vec::new();
    let mut side = |on: bool, a: Point, b: Point| {
        if on {
            let mut p = Path::new();
            p.move_to(a).line_to(b);
            out.push(Item::stroke(p, stroke.clone()));
        }
    };
    side(
        borders.top,
        Point::new(r.x, r.y),
        Point::new(r.right(), r.y),
    );
    side(
        borders.right,
        Point::new(r.right(), r.y),
        Point::new(r.right(), r.bottom()),
    );
    side(
        borders.bottom,
        Point::new(r.x, r.bottom()),
        Point::new(r.right(), r.bottom()),
    );
    side(
        borders.left,
        Point::new(r.x, r.y),
        Point::new(r.x, r.bottom()),
    );
    out
}

/// A picture's items in `width`, from the top left.
fn lay_picture(p: &Picture, width: f32) -> (Vec<Item>, f32) {
    let w = p.width.min(width);
    let h = if p.width > 0.0 {
        p.height * w / p.width
    } else {
        p.height
    };
    let x = match p.align {
        TextAlign::Left | TextAlign::Justify => 0.0,
        TextAlign::Right => width - w,
        TextAlign::Center => (width - w) / 2.0,
    };
    let target = Rect::new(x, 0.0, w, h);
    let item = Item::Clip {
        clip: Path::rect(target),
        items: vec![crate::style::cover(&p.image, target)],
    };
    (vec![item], h)
}

/// Blocks stacked in `width` without page breaks (the content of a cell): their items from the top left, and their height.
fn lay_flat(blocks: &[Block], width: f32, rule: Color) -> (Vec<Item>, f32) {
    let mut items = Vec::new();
    let mut y = 0.0;
    for block in &hang(blocks) {
        match block {
            Block::Paragraph(p) => {
                y += p.space_before;
                let top = y;
                let lines = lay_paragraph(p, width);
                let mut body = Vec::new();
                let mut ly = p.padding;
                for line in lines {
                    body.extend(moved(line.items, 0.0, ly));
                    ly += line.height;
                }
                let height = ly + p.padding;
                items.extend(frame(p, width, top, height, rule));
                items.extend(moved(body, 0.0, top));
                y = top + height + p.space_after;
            }
            Block::Picture(pic) => {
                let (pi, h) = lay_picture(pic, width);
                items.extend(moved(pi, 0.0, y));
                y += h;
            }
            Block::Table(t) => {
                for row in lay_rows(t, width, rule) {
                    items.extend(moved(row.items, 0.0, y));
                    y += row.height;
                }
            }
            Block::Bar(bar) => {
                items.extend(moved(vec![bar_item(bar)], 0.0, y));
                y += bar_height(bar);
            }
            Block::PageBreak | Block::Anchor(_) | Block::Running(_) => {}
        }
    }
    (items, y)
}

fn bar_height(bar: &Bar) -> f32 {
    bar.space_before + bar.thickness + bar.space_after
}

fn bar_item(bar: &Bar) -> Item {
    let r = Rect::new(0.0, bar.space_before, bar.width, bar.thickness);
    Item::fill(Path::rect(r), Fill::solid(bar.color))
}

/// `text`, cut with an ellipsis if it is wider than `width`.
fn shortened(text: &str, style: &RunStyle, width: f32) -> ShapedText {
    let whole = text::shape(text, style.font, style.size);
    if whole.width() <= width {
        return whole;
    }
    let mut chars: Vec<char> = text.chars().collect();
    while chars.pop().is_some() {
        let cut = chars.iter().collect::<String>().trim_end().to_owned() + "…";
        let shaped = text::shape(&cut, style.font, style.size);
        if shaped.width() <= width {
            return shaped;
        }
    }
    text::shape("", style.font, style.size)
}

/// The running header, in the top margin; nothing when the margin is too thin for it.
fn running_items(running: &Running, setup: &PageSetup) -> Vec<Item> {
    let Some(style) = &setup.page_numbers else {
        return Vec::new();
    };
    if setup.margins.top < 12.0 {
        return Vec::new();
    }
    let (left, right) = (setup.margins.left, setup.width - setup.margins.right);
    let baseline = setup.margins.top * 0.55;
    let half = (right - left) / 2.0 - 3.0;
    let mut items = Vec::new();
    for (label, x, align) in [
        (&running.left, left, Align::Start),
        (&running.right, right, Align::End),
    ] {
        if !label.is_empty() {
            let shaped = shortened(label, style, half);
            let at = Point::new(x, baseline);
            items.push(Item::Text(TextRun::at(at, shaped, style.color, align)));
        }
    }
    if !items.is_empty() {
        let mut line = Path::new();
        line.move_to(Point::new(left, baseline + 2.0))
            .line_to(Point::new(right, baseline + 2.0));
        items.push(Item::stroke(line, Stroke::solid(setup.rule, 0.25)));
    }
    items
}

/// The background and borders of a paragraph whose box is `height` tall at `top`.
fn frame(p: &Paragraph, width: f32, top: f32, height: f32, rule: Color) -> Vec<Item> {
    let r = Rect::new(p.left, top, width - p.left - p.right, height);
    let mut out = Vec::new();
    if let Some(bg) = p.background {
        out.push(Item::fill(Path::rect(r), Fill::solid(bg)));
    }
    out.extend(rules(r, p.borders, rule));
    out
}

/// The rows of a table in `width`, each laid out whole.
fn lay_rows(t: &Table, width: f32, rule: Color) -> Vec<Line> {
    let table_width = width * t.width.clamp(0.0, 1.0);
    let total: f32 = t.columns.iter().sum::<f32>().max(1e-6);
    let columns: Vec<f32> = t.columns.iter().map(|c| c / total * table_width).collect();
    let mut rows = Vec::new();
    for row in &t.rows {
        let mut places = Vec::new();
        let mut contents = Vec::new();
        let mut col = 0;
        for cell in row {
            let span = cell.span.max(1);
            let x: f32 = columns.iter().take(col).sum();
            let w: f32 = columns.iter().skip(col).take(span).sum::<f32>().max(1.0);
            col += span;
            places.push((x, w));
            contents.push((hang(&cell.content), (w - 2.0 * cell.padding).max(1.0)));
        }
        // A picture or its caption beside the text does not count.
        for group in contents.chunk_by_mut(|(a, _), (b, _)| a.len() == b.len()) {
            level(group);
        }
        let mut cells = Vec::new();
        let mut height: f32 = 0.0;
        for ((cell, (x, w)), (content, inner)) in row.iter().zip(places).zip(contents) {
            let (items, h) = lay_flat(&content, inner, rule);
            height = height.max(h + 2.0 * cell.padding);
            cells.push((x, w, items, cell));
        }
        let mut items = Vec::new();
        for (x, w, content, cell) in cells {
            items.extend(moved(content, x + cell.padding, cell.padding));
            items.extend(rules(Rect::new(x, 0.0, w, height), cell.borders, rule));
            if let Some(color) = cell.accent {
                let bar = Path::rect(Rect::new(x, 0.0, 0.9, height));
                items.push(Item::fill(bar, Fill::solid(color)));
            }
        }
        rows.push(Line {
            items,
            height,
            start: 0,
        });
    }
    rows
}

/// The anchors of blocks, in order, those of tables' cells too.
fn anchors_in(blocks: &[Block], out: &mut Vec<Anchor>) {
    for block in blocks {
        match block {
            Block::Paragraph(p) => out.extend(p.anchors.iter().map(|&(_, a)| a)),
            Block::Table(t) => {
                for cell in t.rows.iter().flatten() {
                    anchors_in(&cell.content, out);
                }
            }
            Block::Anchor(a) => out.push(*a),
            Block::Picture(_) | Block::PageBreak | Block::Bar(_) | Block::Running(_) => {}
        }
    }
}

/// The index of the line of `lines` an offset falls in: the last one starting at or before it.
fn line_of(lines: &[usize], offset: usize) -> usize {
    lines
        .iter()
        .rposition(|&start| start <= offset)
        .unwrap_or(0)
}

/// Pages being filled.
struct Pager<'a> {
    setup: &'a PageSetup,
    pages: Vec<Vec<Item>>,
    items: Vec<Item>,
    y: f32,
    /// Whether an anchor is on the page being filled, which makes it a page even with no items.
    anchored: bool,
    anchors: Vec<(Anchor, usize)>,
    /// The running header of the page being filled, and of the ones after it.
    header: Option<Running>,
    next_header: Option<Running>,
    /// The picture on the right of the page being filled, beside which the text runs.
    float: Option<Float>,
}

/// A picture on the right, with text on its left.
#[derive(Debug, Clone, Copy)]
struct Float {
    /// Where the text may take the whole width again.
    bottom: f32,
    /// The width the text leaves it, their gap included.
    reserve: f32,
    /// Whether no paragraph is beside it yet.
    fresh: bool,
}

/// Between a picture and the text on its left, and under the picture.
const FLOAT_GAP: f32 = 5.0;
const FLOAT_BELOW: f32 = 1.5;
/// The least width of text beside a picture.
const FLOAT_TEXT: f32 = 45.0;

impl Pager<'_> {
    fn top(&self) -> f32 {
        self.setup.margins.top
    }
    fn bottom(&self) -> f32 {
        self.setup.height - self.setup.margins.bottom
    }
    fn at_top(&self) -> bool {
        self.y <= self.top() + 1e-3
    }
    fn room(&self) -> f32 {
        self.bottom() - self.y
    }
    fn new_page(&mut self) {
        let mut items = std::mem::take(&mut self.items);
        if let Some(running) = &self.header {
            items.extend(running_items(running, self.setup));
        }
        self.header = self.next_header.clone();
        self.pages.push(items);
        self.y = self.top();
        self.anchored = false;
        self.float = None;
    }
    /// Go under the picture on the right, if there is one.
    fn clear(&mut self) {
        if let Some(float) = self.float.take() {
            self.y = self.y.max(float.bottom);
        }
    }
    /// The index of the page being filled.
    fn page(&self) -> usize {
        self.pages.len()
    }
    fn anchor(&mut self, anchor: Anchor, page: usize) {
        self.anchors.push((anchor, page));
        if page == self.page() {
            self.anchored = true;
        }
    }
    /// Make room for `height`, on a new page if this one has not enough (and is not empty).
    fn need(&mut self, height: f32) {
        if height > self.room() + 1e-3 && !self.at_top() {
            self.new_page();
        }
    }
    fn place(&mut self, items: Vec<Item>, height: f32) {
        let x = self.setup.margins.left;
        let y = self.y;
        self.items.extend(moved(items, x, y));
        self.y += height;
    }
}

/// The height a block needs at least on the page it starts on: a paragraph's first line, a table's first row, a picture.
fn first_height(block: &Block, width: f32, rule: Color) -> f32 {
    match block {
        Block::Paragraph(p) => {
            p.space_before + p.padding + lay_paragraph(p, width).first().map_or(0.0, |l| l.height)
        }
        Block::Table(t) => lay_rows(t, width, rule).first().map_or(0.0, |r| r.height),
        Block::Picture(pic) => lay_picture(pic, width).1,
        Block::Bar(bar) => bar_height(bar),
        Block::PageBreak | Block::Anchor(_) | Block::Running(_) => 0.0,
    }
}

/// Lay `blocks` out on pages, with their page numbers.
pub fn typeset(blocks: &[Block], setup: &PageSetup) -> Vec<Page> {
    number(paginate(blocks, setup).pages, setup)
}

/// Lay `blocks` out on pages, and find the page of each anchor; the pages get no numbers yet.
pub fn paginate(blocks: &[Block], setup: &PageSetup) -> Pagination {
    let width = setup.width - setup.margins.left - setup.margins.right;
    let mut pager = Pager {
        setup,
        pages: Vec::new(),
        items: Vec::new(),
        y: setup.margins.top,
        anchored: false,
        anchors: Vec::new(),
        header: None,
        next_header: None,
        float: None,
    };
    flow(&mut pager, blocks, width);
    if !pager.items.is_empty() || pager.anchored || pager.pages.is_empty() {
        pager.new_page();
    }
    Pagination {
        pages: pager.pages,
        anchors: pager.anchors,
    }
}

/// Place `blocks` one under the other, over as many pages as they need.
fn flow(pager: &mut Pager, blocks: &[Block], width: f32) {
    let setup = pager.setup;
    let blocks = &hang(blocks);
    for (i, block) in blocks.iter().enumerate() {
        match block {
            Block::PageBreak => pager.new_page(),
            Block::Running(running) => {
                if pager.items.is_empty() {
                    pager.header = None;
                }
                pager.next_header = Some(running.clone());
            }
            Block::Bar(bar) => {
                pager.clear();
                pager.need(bar_height(bar));
                pager.place(vec![bar_item(bar)], bar_height(bar));
            }
            Block::Anchor(a) => {
                let page = pager.page();
                pager.anchor(*a, page);
            }
            Block::Paragraph(p) => {
                // A box, and an entry with its number that the picture does not start, are not beside it.
                let boxed = p.borders.any() || p.background.is_some();
                if boxed || (p.leader.is_some() && pager.float.is_some_and(|f| !f.fresh)) {
                    pager.clear();
                }
                let mut lines = lay_paragraph(p, width);
                let first = lines.first().map_or(0.0, |l| l.height);
                let mut keep = p.space_before + p.padding + first;
                if p.keep_with_next {
                    let all: f32 = lines.iter().map(|l| l.height).sum();
                    keep = p.space_before
                        + 2.0 * p.padding
                        + all
                        + p.space_after
                        + blocks
                            .get(i + 1)
                            .map_or(0.0, |b| first_height(b, width, setup.rule));
                }
                pager.need(keep);
                if !pager.at_top() {
                    pager.y += p.space_before;
                }
                if let Some(float) = &mut pager.float {
                    float.fresh = false;
                    let height = float.bottom - pager.y - p.padding;
                    if height > 0.0 {
                        lines = lay_beside(p, width, float.reserve, height);
                    } else {
                        pager.float = None;
                    }
                }
                // The paragraph's box on each page it runs over: its background and borders around its lines there.
                let mut part_top = pager.y;
                let mut part: Vec<Item> = Vec::new();
                let mut ly = p.padding;
                let close = |pager: &mut Pager, part: &mut Vec<Item>, top: f32, height: f32| {
                    let mut items = frame(p, width, 0.0, height, setup.rule);
                    items.append(part);
                    let y = pager.y;
                    pager.y = top;
                    pager.place(items, 0.0);
                    pager.y = y;
                };
                let starts: Vec<usize> = lines.iter().map(|l| l.start).collect();
                let mut line_pages = Vec::with_capacity(lines.len());
                for line in lines {
                    if part_top + ly + line.height > pager.bottom() + 1e-3
                        && !(part.is_empty() && pager.at_top())
                    {
                        close(pager, &mut part, part_top, ly + p.padding);
                        pager.new_page();
                        part_top = pager.y;
                        ly = p.padding;
                    }
                    line_pages.push(pager.page());
                    part.extend(moved(line.items, 0.0, ly));
                    ly += line.height;
                }
                for &(offset, a) in &p.anchors {
                    let page = line_pages[line_of(&starts, offset)];
                    pager.anchor(a, page);
                }
                close(pager, &mut part, part_top, ly + p.padding);
                pager.y = part_top + ly + p.padding + p.space_after;
            }
            Block::Table(t) => {
                pager.clear();
                for (row, cells) in lay_rows(t, width, setup.rule).into_iter().zip(&t.rows) {
                    if row.height > pager.bottom() - pager.top() {
                        // No page holds the row: what its cells hold follows, one cell under the other, rather than run out of the page.
                        for cell in cells {
                            flow(pager, &cell.content, width);
                        }
                        continue;
                    }
                    pager.need(row.height);
                    let mut anchors = Vec::new();
                    for cell in cells {
                        anchors_in(&cell.content, &mut anchors);
                    }
                    let page = pager.page();
                    for a in anchors {
                        pager.anchor(a, page);
                    }
                    pager.place(row.items, row.height);
                }
            }
            Block::Picture(pic) => {
                pager.clear();
                let (items, h) = lay_picture(pic, width);
                pager.need(h);
                let reserve = pic.width + FLOAT_GAP;
                if pic.align == TextAlign::Right && width - reserve >= FLOAT_TEXT {
                    // Level with the text that comes beside it.
                    let before = match blocks.get(i + 1) {
                        Some(Block::Paragraph(p)) if !pager.at_top() => p.space_before,
                        _ => 0.0,
                    };
                    let before = before.min(pager.room() - h).max(0.0);
                    pager.place(moved(items, 0.0, before), 0.0);
                    pager.float = Some(Float {
                        bottom: pager.y + before + h + FLOAT_BELOW,
                        reserve,
                        fresh: true,
                    });
                } else {
                    pager.place(items, h);
                }
            }
        }
    }
}

/// Pages from the items of each: numbered "n / total" at the foot when there are several and the setup asks for numbers.
pub fn number(pages: Vec<Vec<Item>>, setup: &PageSetup) -> Vec<Page> {
    let total = pages.len();
    pages
        .into_iter()
        .enumerate()
        .map(|(n, mut items)| {
            if let Some(style) = &setup.page_numbers {
                let label = if total > 1 {
                    format!("{} / {total}", n + 1)
                } else {
                    String::new()
                };
                let y = setup.height - setup.margins.bottom / 2.0;
                let right = setup.width - setup.margins.right;
                let (x, align) = if setup.footer.is_empty() {
                    (setup.width / 2.0, Align::Center)
                } else {
                    (right, Align::End)
                };
                for (text, x, align) in [
                    (&setup.footer, setup.margins.left, Align::Start),
                    (&label, x, align),
                ] {
                    if !text.is_empty() {
                        items.push(Item::Text(TextRun::at(
                            Point::new(x, y),
                            text::shape(text, style.font, style.size),
                            style.color,
                            align,
                        )));
                    }
                }
            }
            Page {
                width: setup.width,
                height: setup.height,
                layers: vec![Layer {
                    transform: Transform::IDENTITY,
                    clip: None,
                    items: Arc::new(items),
                }],
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> RunStyle {
        RunStyle::new(FontId::InterRegular, 10.0, Color::BLACK)
    }

    fn para(text: &str) -> Paragraph {
        let mut p = Paragraph::new(style());
        p.runs.push(Run {
            text: text.to_owned(),
            style: style(),
        });
        p
    }

    fn setup() -> PageSetup {
        PageSetup {
            width: 210.0,
            height: 297.0,
            margins: Margins {
                left: 20.0,
                right: 20.0,
                top: 20.0,
                bottom: 20.0,
            },
            rule: Color::BLACK,
            page_numbers: Some(style()),
            footer: String::new(),
        }
    }

    fn texts(page: &Page) -> Vec<(String, Rect)> {
        let mut out = Vec::new();
        fn walk(items: &[Item], out: &mut Vec<(String, Rect)>) {
            for i in items {
                match i {
                    Item::Text(run) => out.push((run.shaped.text.clone(), run.bounds())),
                    Item::Group { items, .. } | Item::Clip { items, .. } => walk(items, out),
                    _ => {}
                }
            }
        }
        walk(&page.layers[0].items, &mut out);
        out
    }

    #[test]
    fn lines_break_at_spaces_within_the_width() {
        let p = para(&"genealogy ".repeat(40));
        let pages = typeset(&[Block::Paragraph(p)], &setup());
        assert_eq!(pages.len(), 1);
        let words = texts(&pages[0]);
        assert_eq!(words.len(), 40);
        let mut lines: Vec<f32> = words.iter().map(|(_, r)| r.y).collect();
        lines.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        assert!(lines.len() > 2, "{lines:?}");
        for (_, r) in &words {
            assert!(r.x >= 20.0 - 1e-3 && r.right() <= 190.0 + 1e-3, "{r:?}");
        }
    }

    #[test]
    fn a_long_paragraph_goes_over_pages_and_pages_get_numbers() {
        let p = para(&"word ".repeat(3000));
        let pages = typeset(&[Block::Paragraph(p)], &setup());
        assert!(pages.len() > 1);
        for (n, page) in pages.iter().enumerate() {
            let t = texts(page);
            assert_eq!(t.last().unwrap().0, format!("{} / {}", n + 1, pages.len()));
            for (word, r) in &t[..t.len() - 1] {
                assert_eq!(word, "word");
                assert!(r.y >= 20.0 - 1e-3 && r.bottom() <= 277.0 + 1e-3, "{r:?}");
            }
        }
    }

    #[test]
    fn alignment_and_justification() {
        let width = 170.0;
        let line_ends = |align| {
            let mut p = para(&"alpha beta gamma delta ".repeat(12));
            p.align = align;
            let lines = lay_paragraph(&p, width);
            lines
                .iter()
                .map(|l| {
                    l.items
                        .iter()
                        .filter_map(|i| match i {
                            Item::Text(r) => Some((r.bounds().x, r.bounds().right())),
                            _ => None,
                        })
                        .fold((f32::INFINITY, 0.0_f32), |a, b| {
                            (a.0.min(b.0), a.1.max(b.1))
                        })
                })
                .collect::<Vec<_>>()
        };
        let right = line_ends(TextAlign::Right);
        assert!(right.iter().all(|(_, e)| (e - width).abs() < 0.01));
        let justified = line_ends(TextAlign::Justify);
        let (last, full) = justified.split_last().unwrap();
        assert!(
            full.iter()
                .all(|(s, e)| s.abs() < 0.01 && (e - width).abs() < 0.01)
        );
        assert!(last.1 < width - 1.0, "the last line is not stretched");
        let center = line_ends(TextAlign::Center);
        let (s, e) = center[center.len() - 1];
        assert!((s - (width - e)).abs() < 0.01);
    }

    #[test]
    fn a_leader_hangs_in_the_first_indent() {
        let mut p = para("Garner, Lewis Anderson");
        p.left = 10.0;
        p.first = -8.0;
        p.leader = Some(Run {
            text: "1.".to_owned(),
            style: style(),
        });
        let lines = lay_paragraph(&p, 170.0);
        let xs: Vec<(String, f32)> = lines[0]
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Text(r) => Some((r.shaped.text.clone(), r.origin.x)),
                _ => None,
            })
            .collect();
        assert_eq!(xs[0], ("1.".to_owned(), 2.0));
        assert_eq!(xs[1].0, "Garner,");
        assert!((xs[1].1 - 10.0).abs() < 1e-3);
    }

    /// The places of the words of a page, by text.
    fn place(page: &Page, word: &str) -> Rect {
        texts(page).into_iter().find(|(t, _)| t == word).unwrap().1
    }

    #[test]
    fn a_list_makes_room_for_its_widest_leader() {
        let entry = |leader: &str, text: &str| {
            let mut p = para(text);
            p.left = 10.0;
            p.first = -8.0;
            p.leader = Some(Run {
                text: leader.to_owned(),
                style: style(),
            });
            Block::Paragraph(p)
        };
        let blocks = [
            entry("i.", "Anna"),
            entry("+ 118 viii.", "Betty"),
            Block::Paragraph(para("between")),
            entry("ii.", "Carl"),
        ];
        let page = &typeset(&blocks, &setup())[0];
        let widest = place(page, "+ 118 viii.");
        assert!(place(page, "Betty").x > widest.right() + 1.0);
        assert_eq!(place(page, "Anna").x, place(page, "Betty").x);
        assert!((widest.x - 22.0).abs() < 1e-3, "the leaders do not move");
        // A list whose leaders fit keeps its indent.
        assert!((place(page, "Carl").x - 30.0).abs() < 0.5);
    }

    #[test]
    fn pages_recall_the_report_after_its_first_one() {
        let running = |right: &str| {
            Block::Running(Running {
                left: "Report".to_owned(),
                right: right.to_owned(),
            })
        };
        let blocks = [
            running("Anna"),
            Block::Paragraph(para("one")),
            Block::PageBreak,
            Block::Paragraph(para("two")),
            Block::PageBreak,
            running("Betty"),
            Block::Paragraph(para("three")),
            Block::PageBreak,
            Block::Paragraph(para("four")),
        ];
        let mut setup = setup();
        setup.footer = "Saga".to_owned();
        let heads: Vec<Vec<String>> = typeset(&blocks, &setup)
            .iter()
            .map(|p| {
                let above = texts(p).into_iter().filter(|(_, r)| r.bottom() < 20.0);
                above.map(|(t, _)| t).collect()
            })
            .collect();
        assert_eq!(heads[0], Vec::<String>::new());
        assert_eq!(heads[1], ["Report", "Anna"]);
        assert_eq!(heads[2], Vec::<String>::new(), "a new report starts there");
        assert_eq!(heads[3], ["Report", "Betty"]);
        let page = &typeset(&blocks, &setup)[1];
        assert!((place(page, "Saga").x - 20.0).abs() < 0.5);
        assert!((place(page, "2 / 4").right() - 190.0).abs() < 0.5);
    }

    #[test]
    fn a_long_running_header_is_cut() {
        let shaped = shortened(&"Garner ".repeat(60), &style(), 60.0);
        assert!(shaped.text.ends_with('…') && shaped.width() <= 60.0);
    }

    #[test]
    fn labels_stay_level_with_their_values() {
        let cell = |texts: &[&str]| Cell {
            content: texts.iter().map(|t| Block::Paragraph(para(t))).collect(),
            span: 1,
            padding: 0.0,
            borders: Borders::default(),
            accent: None,
        };
        let long = "Garner von Zielinski ".repeat(6);
        let table = Table {
            width: 1.0,
            columns: vec![20.0, 40.0, 40.0],
            rows: vec![vec![
                cell(&["Name", "Gender", "Father"]),
                cell(&[&long, "Male", "Robert"]),
                cell(&["caption"]),
            ]],
        };
        let page = &typeset(&[Block::Table(table)], &setup())[0];
        assert!(place(page, "Gender").y > place(page, "Name").y + 5.0);
        for (label, value) in [("Name", "Garner"), ("Gender", "Male"), ("Father", "Robert")] {
            assert!((place(page, label).y - place(page, value).y).abs() < 1e-3);
        }
    }

    #[test]
    fn hard_breaks_and_words_wider_than_the_line() {
        let mut p = para("one\ntwo");
        p.runs.push(Run {
            text: " ".to_owned() + &"x".repeat(200),
            style: style(),
        });
        let lines = lay_paragraph(&p, 50.0);
        assert!(lines.len() >= 4, "{}", lines.len());
        for l in &lines {
            for i in &l.items {
                if let Item::Text(r) = i {
                    assert!(r.bounds().right() <= 50.0 + 1e-3);
                }
            }
        }
    }

    #[test]
    fn table_cells_take_their_columns_and_rows_stay_whole() {
        let cell = |text: &str, span| Cell {
            content: vec![Block::Paragraph(para(text))],
            span,
            padding: 1.0,
            borders: Borders {
                top: true,
                right: true,
                bottom: true,
                left: true,
            },
            accent: None,
        };
        let mut rows = vec![vec![cell("Name", 1), cell("Born", 1), cell("Died", 1)]];
        rows.push(vec![cell("spanning two", 2), cell("1911", 1)]);
        for _ in 0..80 {
            rows.push(vec![cell("Garner", 1), cell("1855", 1), cell("1911", 1)]);
        }
        let table = Table {
            width: 1.0,
            columns: vec![50.0, 25.0, 25.0],
            rows,
        };
        let pages = typeset(&[Block::Table(table)], &setup());
        assert!(pages.len() > 1);
        let first = texts(&pages[0]);
        let born = first.iter().find(|(t, _)| t == "Born").unwrap().1;
        assert!((born.x - (20.0 + 85.0 + 1.0)).abs() < 1e-3, "{born:?}");
        let died = first.iter().find(|(t, _)| t == "1911").unwrap().1;
        assert!(
            (died.x - (20.0 + 127.5 + 1.0)).abs() < 1e-3,
            "spanned cell then {died:?}"
        );
        for page in &pages {
            for (t, r) in texts(page) {
                if !t.contains('/') {
                    assert!(r.bottom() <= 277.0 + 1e-3, "{t} {r:?}");
                }
            }
        }
    }

    /// A picture of 40 by 40 mm.
    fn photo(align: TextAlign) -> Block {
        Block::Picture(Picture {
            image: Image::new(b"\x89PNG not really".to_vec()).unwrap(),
            width: 40.0,
            height: 40.0,
            align,
        })
    }

    /// The text starts level with a picture on the right, on its left, and takes the whole width again under it.
    #[test]
    fn text_runs_beside_a_picture_on_the_right() {
        let text = || Block::Paragraph(para(&"genealogy ".repeat(200)));
        let pages = typeset(&[photo(TextAlign::Right), text()], &setup());
        let words = texts(&pages[0]);
        assert_eq!(words.len(), 200);
        assert!((words[0].1.y - 20.0).abs() < 2.0, "{:?}", words[0]);
        // The picture is from 150 to 190 mm across, and from 20 to 60 mm down.
        let right = |under: bool| {
            let lines = words.iter().filter(|(_, r)| (r.y > 60.0) == under);
            lines.map(|(_, r)| r.right()).fold(0.0, f32::max)
        };
        assert!(right(false) <= 146.0, "{}", right(false));
        assert!(right(true) > 160.0, "{}", right(true));
        // A centred picture stays alone.
        let pages = typeset(&[photo(TextAlign::Center), text()], &setup());
        assert!(texts(&pages[0])[0].1.y >= 59.0);
    }

    /// The next entry of a list, a box or a table is not taken for the text of the picture.
    #[test]
    fn what_follows_the_text_of_a_picture_starts_under_it() {
        let entry = |text: &str| {
            let mut p = para(text);
            p.leader = Some(Run {
                text: "1.".to_owned(),
                style: style(),
            });
            p.left = 10.0;
            p.first = -10.0;
            p
        };
        let mut boxed = para("next");
        boxed.borders.bottom = true;
        for next in [entry("next"), boxed] {
            let blocks = [
                photo(TextAlign::Right),
                Block::Paragraph(entry("short")),
                Block::Paragraph(next),
            ];
            let pages = typeset(&blocks, &setup());
            let y = |word: &str| {
                let words = texts(&pages[0]);
                words.iter().find(|(t, _)| t == word).unwrap().1.y
            };
            assert!(y("short") < 25.0, "{}", y("short"));
            assert!(y("next") >= 59.0, "{}", y("next"));
        }
    }

    #[test]
    fn a_picture_leaves_no_room_taken_on_the_next_page() {
        let text = Block::Paragraph(para(&"genealogy ".repeat(60)));
        let blocks = [photo(TextAlign::Right), Block::PageBreak, text];
        let pages = typeset(&blocks, &setup());
        let widest = texts(&pages[1])
            .iter()
            .map(|(_, r)| r.right())
            .fold(0.0, f32::max);
        assert!(widest > 160.0, "{widest}");
    }

    /// A frame is a row: it is not cut, unless no page holds it.
    #[test]
    fn a_row_taller_than_a_page_loses_nothing() {
        let cell = |name: &str| Cell {
            content: (0..90)
                .map(|n| Block::Paragraph(para(&format!("{name}{n}"))))
                .collect(),
            span: 1,
            padding: 3.0,
            borders: Borders::default(),
            accent: Some(Color::hex(0x3b6ea8)),
        };
        let table = Table {
            width: 1.0,
            columns: vec![50.0, 50.0],
            rows: vec![vec![cell("a"), cell("b")]],
        };
        let pages = typeset(&[Block::Table(table)], &setup());
        let mut words = Vec::new();
        for page in &pages {
            for (t, r) in texts(page).into_iter().filter(|(t, _)| !t.contains('/')) {
                assert!(r.bottom() <= 277.0 + 1e-3, "{t} {r:?}");
                words.push(t);
            }
        }
        assert_eq!(words.len(), 180, "{} pages", pages.len());
    }

    #[test]
    fn a_heading_keeps_with_the_next_paragraph_and_page_breaks_break() {
        // One-line paragraphs leave between one and two lines of room at the foot of the first page.
        let h = lay_paragraph(&para("line"), 170.0)[0].height;
        let n = (257.0 / h).floor() as usize;
        let mut blocks: Vec<Block> = (0..n - 1).map(|_| Block::Paragraph(para("line"))).collect();
        let mut heading = para("Heading");
        heading.keep_with_next = true;
        blocks.push(Block::Paragraph(heading));
        blocks.push(Block::Paragraph(para("text")));
        blocks.push(Block::PageBreak);
        blocks.push(Block::Paragraph(para("after the break")));
        let pages = typeset(&blocks, &setup());
        assert_eq!(pages.len(), 3);
        assert_eq!(texts(&pages[1])[0].0, "Heading");
        assert_eq!(texts(&pages[2])[0].0, "after");
    }

    #[test]
    fn anchors_land_on_the_page_of_their_place() {
        // A paragraph over pages: an anchor on its first word, one on its last word, one past its end.
        let text = "word ".repeat(3000);
        let mut long = para(&text);
        long.anchors = vec![(0, 1), (text.len() - 5, 2), (text.len(), 3)];
        let mut in_cell = para("cell");
        in_cell.anchors = vec![(0, 5)];
        let table = Table {
            width: 1.0,
            columns: vec![1.0],
            rows: vec![vec![Cell {
                content: vec![Block::Paragraph(in_cell)],
                span: 1,
                padding: 0.0,
                borders: Borders::default(),
                accent: None,
            }]],
        };
        let blocks = vec![
            Block::Anchor(0),
            Block::Paragraph(long),
            Block::Anchor(4),
            Block::Table(table),
            Block::PageBreak,
            Block::Anchor(6),
        ];
        let laid = paginate(&blocks, &setup());
        let last_text = laid.pages.len() - 2;
        assert!(last_text > 0);
        assert_eq!(
            laid.anchors,
            vec![
                (0, 0),
                (1, 0),
                (2, last_text),
                (3, last_text),
                (4, last_text),
                (5, last_text),
                (6, last_text + 1)
            ]
        );
        // The page that holds only an anchor is a page.
        assert!(laid.pages.last().unwrap().is_empty());
        assert_eq!(typeset(&blocks, &setup()).len(), laid.pages.len());
    }

    #[test]
    fn lines_know_the_offset_they_start_at() {
        let mut p = para("one\ntwo three");
        p.runs.push(Run {
            text: " ".to_owned() + &"x".repeat(200),
            style: style(),
        });
        let lines = lay_paragraph(&p, 50.0);
        let starts: Vec<usize> = lines.iter().map(|l| l.start).collect();
        assert_eq!(&starts[..2], &[0, 4]);
        // The long word starts a line of its own at its first character, and its pieces follow on.
        assert_eq!(starts[2], 14);
        assert!(
            starts[3] > 14 && starts.windows(2).all(|w| w[0] < w[1]),
            "{starts:?}"
        );
        assert_eq!(line_of(&starts, 3), 0);
        assert_eq!(line_of(&starts, 4), 1);
        assert_eq!(line_of(&starts, 13), 1);
    }
}
