//! Boxes: columns, rows, texts and drawings nested in each other and laid out on pages.
//!
//! The pages of the themed books (`saga_reports::themed`) are described as a web page would be: a column stacks its children, a row puts them side by side and shares the width left among those that stretch ([`Node::flex`]), and any box may have a padding, a background, a border and rounded corners. [`paginate`] places the boxes of a [`Sheet`] one under the other over as many pages as they need: a column and a text go on to the next page, a row and a drawing do not, unless no page holds them.
//!
//! Marks ([`Node::mark`]) tell on which page a box landed, by a name its user chose: the caller lays its document out again once it knows the numbers to print.
//!
//! Lengths are in units of the caller's choice, the size of the fonts included ([`Span::size`]); the page's transform gives them their size on paper.

use std::rc::Rc;

use crate::scene::{Color, Fill, Image, Item, Link, Path, Point, Rect, Stroke, translate};
use crate::text::{FontId, MM_PER_PT};
pub use crate::typeset::TextAlign;
use crate::typeset::{Line, Paragraph, Run, RunStyle, Script, lay_paragraph};

/// A piece of text in one style.
#[derive(Debug, Clone)]
pub struct Span {
    pub text: String,
    pub font: FontId,
    pub size: f32,
    pub color: Color,
    /// Raised and smaller: the number of a source.
    pub raised: bool,
    pub link: Option<Link>,
}

/// Where the children of a row stand across it, or those of a column across the width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Place {
    #[default]
    Start,
    Center,
    End,
}

/// What draws a box of a given width and height, from its top left.
pub type Draw = Rc<dyn Fn(f32, f32) -> Vec<Item>>;

#[derive(Clone)]
enum Kind {
    Column(Vec<Node>),
    Row(Vec<Node>),
    Text(Rc<Paragraph>),
    /// Lines already laid out: what a page break leaves of a text.
    Lines(Vec<Line>),
    Draw(Draw),
    /// Boxes at places of their own.
    Free(Vec<(f32, f32, Node)>),
}

/// The sides of a border.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sides {
    All,
    Top,
    Bottom,
    Left,
    Right,
}

/// A box.
#[derive(Clone)]
pub struct Node {
    kind: Kind,
    width: Option<f32>,
    height: Option<f32>,
    min_height: f32,
    flex: f32,
    gap: f32,
    /// Top, right, bottom, left.
    pad: [f32; 4],
    margin: [f32; 4],
    background: Option<Color>,
    radius: f32,
    border: Option<(Sides, Stroke)>,
    place: Place,
    justify: Place,
    between: bool,
    itself: Option<Place>,
    whole: bool,
    apart: bool,
    with_next: bool,
    page_wide: bool,
    marks: Vec<String>,
}

/// A box laid out: its items from its top left (margins not counted), its height, and its marks with their distance from its top.
#[derive(Default)]
struct Laid {
    items: Vec<Item>,
    height: f32,
    marks: Vec<(String, f32)>,
}

impl Laid {
    fn add(&mut self, mut other: Laid, dx: f32, dy: f32) {
        for item in &mut other.items {
            translate(item, dx, dy);
        }
        self.items.append(&mut other.items);
        self.marks
            .extend(other.marks.into_iter().map(|(m, y)| (m, y + dy)));
    }
}

fn node(kind: Kind) -> Node {
    Node {
        kind,
        width: None,
        height: None,
        min_height: 0.0,
        flex: 0.0,
        gap: 0.0,
        pad: [0.0; 4],
        margin: [0.0; 4],
        background: None,
        radius: 0.0,
        border: None,
        place: Place::Start,
        justify: Place::Start,
        between: false,
        itself: None,
        whole: false,
        apart: false,
        with_next: false,
        page_wide: false,
        marks: Vec::new(),
    }
}

/// Children one under the other.
pub fn column(children: Vec<Node>) -> Node {
    node(Kind::Column(children))
}

/// Children side by side: those with a width take it, the others that of their text, and those that stretch what is left.
pub fn row(children: Vec<Node>) -> Node {
    node(Kind::Row(children))
}

/// Rows of `columns` children of the same width, `gap_x` and `gap_y` apart.
pub fn grid(columns: usize, gap_x: f32, gap_y: f32, children: Vec<Node>) -> Node {
    let columns = columns.max(1);
    let mut rows = Vec::new();
    let mut children = children.into_iter().peekable();
    while children.peek().is_some() {
        let mut cells: Vec<Node> = children
            .by_ref()
            .take(columns)
            .map(|c| c.flex(1.0))
            .collect();
        while cells.len() < columns {
            cells.push(space(0.0, 0.0).flex(1.0));
        }
        rows.push(row(cells).gap(gap_x));
    }
    column(rows).gap(gap_y)
}

/// Room left empty.
pub fn space(width: f32, height: f32) -> Node {
    column(Vec::new()).width(width).height(height)
}

/// A drawing, `width` by `height`; it stretches with its box.
pub fn draw(width: f32, height: f32, f: impl Fn(f32, f32) -> Vec<Item> + 'static) -> Node {
    node(Kind::Draw(Rc::new(f))).width(width).height(height)
}

/// Boxes at `(x, y)` of a box `width` by `height`; each has its own width.
pub fn free(width: f32, height: f32, boxes: Vec<(f32, f32, Node)>) -> Node {
    node(Kind::Free(boxes)).width(width).height(height)
}

/// A text, its lines `line_height` apart.
pub fn text(spans: Vec<Span>, line_height: f32) -> Node {
    let style = |s: &Span| {
        let mut style = RunStyle::new(s.font, s.size / MM_PER_PT, s.color);
        if s.raised {
            style.script = Script::Super;
        }
        style.link = s.link;
        style
    };
    let base = spans.first().map_or_else(
        || RunStyle::new(FontId::InterRegular, 10.0, Color::BLACK),
        &style,
    );
    let mut p = Paragraph::new(base);
    p.line_height = Some(line_height);
    p.runs = spans
        .iter()
        .map(|s| Run {
            text: s.text.clone(),
            style: style(s),
        })
        .collect();
    node(Kind::Text(Rc::new(p)))
}

/// The part of `image` that covers a box, cut to `clip`, which is given the box's rectangle.
pub fn picture(
    image: Image,
    width: f32,
    height: f32,
    clip: impl Fn(Rect) -> Path + 'static,
) -> Node {
    draw(width, height, move |w, h| {
        let r = Rect::new(0.0, 0.0, w, h);
        vec![Item::Clip {
            clip: clip(r),
            items: vec![crate::style::cover(&image, r)],
        }]
    })
}

/// The whole of `image`, as large as `width` by `height` allows, at the middle of that width.
pub fn whole_picture(image: Image, width: f32, height: f32, frame: Option<Stroke>) -> Node {
    let (iw, ih) = shown_size(&image);
    let scale = (width / iw).min(height / ih);
    let (w, h) = (iw * scale, ih * scale);
    draw(w, h, move |w, h| {
        let r = Rect::new(0.0, 0.0, w, h);
        let mut items = vec![Item::Clip {
            clip: Path::rect(r),
            items: vec![crate::style::cover(&image, r)],
        }];
        if let Some(stroke) = &frame {
            items.push(Item::stroke(Path::rect(r), stroke.clone()));
        }
        items
    })
}

/// The width and height, in pixels, of the part of `image` that is shown.
pub fn shown_size(image: &Image) -> (f32, f32) {
    let (w, h) = image.pixel_size().unwrap_or((1, 1));
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    match image.region {
        Some([l, t, r, b]) if r > l && b > t => {
            (w * (r - l) as f32 / 100.0, h * (b - t) as f32 / 100.0)
        }
        _ => (w, h),
    }
}

impl Node {
    pub fn width(mut self, width: f32) -> Node {
        self.width = Some(width);
        self
    }
    /// The height, whatever the content.
    pub fn height(mut self, height: f32) -> Node {
        self.height = Some(height);
        self
    }
    pub fn min_height(mut self, height: f32) -> Node {
        self.min_height = height;
        self
    }
    /// Take this share of the width left in a row, or of the height left in a column of a known height.
    pub fn flex(mut self, share: f32) -> Node {
        self.flex = share;
        self
    }
    /// The room between two children.
    pub fn gap(mut self, gap: f32) -> Node {
        self.gap = gap;
        self
    }
    /// The room inside, at the top and bottom, then at the left and right.
    pub fn pad(self, y: f32, x: f32) -> Node {
        self.pads(y, x, y, x)
    }
    pub fn pads(mut self, top: f32, right: f32, bottom: f32, left: f32) -> Node {
        self.pad = [top, right, bottom, left];
        self
    }
    /// The room outside.
    pub fn top(mut self, y: f32) -> Node {
        self.margin[0] = y;
        self
    }
    pub fn right(mut self, x: f32) -> Node {
        self.margin[1] = x;
        self
    }
    pub fn bottom(mut self, y: f32) -> Node {
        self.margin[2] = y;
        self
    }
    pub fn left(mut self, x: f32) -> Node {
        self.margin[3] = x;
        self
    }
    pub fn background(mut self, color: Color) -> Node {
        self.background = Some(color);
        self
    }
    pub fn radius(mut self, radius: f32) -> Node {
        self.radius = radius;
        self
    }
    pub fn border(mut self, sides: Sides, stroke: Stroke) -> Node {
        self.border = Some((sides, stroke));
        self
    }
    /// Where the children stand across the box.
    pub fn place(mut self, place: Place) -> Node {
        self.place = place;
        self
    }
    /// Where the children stand along the box, when it is larger than they are.
    pub fn justify(mut self, place: Place) -> Node {
        self.justify = place;
        self
    }
    /// Share the room left between the children.
    pub fn between(mut self) -> Node {
        self.between = true;
        self
    }
    /// Where the box itself stands across its parent, at its own size.
    pub fn itself(mut self, place: Place) -> Node {
        self.itself = Some(place);
        self
    }
    /// Never cut between two pages, unless no page holds it.
    pub fn whole(mut self) -> Node {
        self.whole = true;
        self
    }
    /// A row whose children go over a page break each on its own: two lists side by side.
    pub fn apart(mut self) -> Node {
        self.apart = true;
        self
    }
    /// Stay on the page of the next box: a heading.
    pub fn with_next(mut self) -> Node {
        self.with_next = true;
        self
    }
    /// From one edge of the page to the other, at the top of a sheet.
    pub fn page_wide(mut self) -> Node {
        self.page_wide = true;
        self
    }
    /// Remember the page the box lands on, under this name.
    pub fn mark(mut self, name: impl Into<String>) -> Node {
        self.marks.push(name.into());
        self
    }

    /// The text at the left, the right or the middle.
    pub fn align(mut self, align: TextAlign) -> Node {
        if let Kind::Text(p) = &mut self.kind {
            Rc::make_mut(p).align = align;
        }
        self
    }
    /// The indent of the first line of a text.
    pub fn indent(mut self, first: f32) -> Node {
        if let Kind::Text(p) = &mut self.kind {
            Rc::make_mut(p).first = first;
        }
        self
    }

    /// The height the box takes in `width`, its margins counted.
    pub fn height_in(&self, width: f32) -> f32 {
        let width = self.width.unwrap_or(width - self.outer().0);
        self.lay(width, None).height + self.outer().1
    }

    fn outer(&self) -> (f32, f32) {
        (
            self.margin[1] + self.margin[3],
            self.margin[0] + self.margin[2],
        )
    }

    /// The width the box takes when nothing limits it, margins not counted.
    fn natural(&self) -> f32 {
        if let Some(width) = self.width {
            return width;
        }
        let inner = match &self.kind {
            Kind::Column(children) => children
                .iter()
                .map(|c| c.natural() + c.outer().0)
                .fold(0.0, f32::max),
            Kind::Row(children) => {
                let widths: f32 = children.iter().map(|c| c.natural() + c.outer().0).sum();
                widths + self.gap * children.len().saturating_sub(1) as f32
            }
            Kind::Text(p) => {
                let lines = lay_paragraph(p, 1.0e6);
                let left = Paragraph {
                    align: TextAlign::Left,
                    ..(**p).clone()
                };
                let lines = if p.align == TextAlign::Left {
                    lines
                } else {
                    lay_paragraph(&left, 1.0e6)
                };
                lines
                    .iter()
                    .flat_map(|l| &l.items)
                    .filter_map(Item::bounds)
                    .map(|b| b.right())
                    .fold(0.0, f32::max)
                    + 0.05
            }
            Kind::Lines(lines) => lines
                .iter()
                .flat_map(|l| &l.items)
                .filter_map(Item::bounds)
                .map(|b| b.right())
                .fold(0.0, f32::max),
            Kind::Draw(_) | Kind::Free(_) => 0.0,
        };
        inner + self.pad[1] + self.pad[3]
    }

    /// The width given to each child of a row that has `avail` for them.
    fn shares(children: &[Node], gap: f32, avail: f32) -> Vec<f32> {
        let gaps = gap * children.len().saturating_sub(1) as f32;
        let margins: f32 = children.iter().map(|c| c.outer().0).sum();
        let room = avail - gaps - margins;
        let mut widths: Vec<f32> = children
            .iter()
            .map(|c| if c.flex > 0.0 { 0.0 } else { c.natural() })
            .collect();
        let taken: f32 = widths.iter().sum();
        let flex: f32 = children.iter().map(|c| c.flex).sum();
        if flex > 0.0 {
            // What stretches keeps a fourth of the row at least, unless it is only drawn: the dots of a line.
            let drawn = |c: &Node| c.flex <= 0.0 || matches!(c.kind, Kind::Draw(_));
            let least = if children.iter().all(drawn) {
                0.0
            } else if taken > room * 0.75 {
                room * 0.25
            } else {
                0.0
            };
            let left = (room - taken).max(least);
            for (w, c) in widths.iter_mut().zip(children) {
                if c.flex > 0.0 {
                    *w = left * c.flex / flex;
                }
            }
        }
        let total: f32 = widths.iter().sum();
        if total > room + 0.01 {
            // Too narrow: the texts give way, not the boxes with a width of their own.
            let fixed: f32 = children
                .iter()
                .zip(&widths)
                .filter(|(c, _)| c.width.is_some() || c.flex > 0.0)
                .map(|(_, w)| w)
                .sum();
            let soft = total - fixed;
            if soft > 0.0 {
                let scale = ((room - fixed) / soft).max(0.1);
                for (w, c) in widths.iter_mut().zip(children) {
                    if c.width.is_none() && c.flex <= 0.0 {
                        *w *= scale;
                    }
                }
            }
        }
        widths
    }

    /// Whether the box shows how tall it is.
    fn stretches(&self) -> bool {
        self.height.is_none()
            && (self.background.is_some()
                || self.border.is_some()
                || self.justify != Place::Start
                || self.between
                || match &self.kind {
                    Kind::Column(c) => c.iter().any(|c| c.flex > 0.0 || c.stretches()),
                    Kind::Row(c) => self.place != Place::Start || c.iter().any(Node::stretches),
                    _ => false,
                })
    }

    /// The box laid out in `width`, `height` tall if its parent stretches it.
    fn lay(&self, width: f32, height: Option<f32>) -> Laid {
        let height = self.height.or(height);
        let inner = (width - self.pad[1] - self.pad[3]).max(1.0);
        let inside = height.map(|h| (h - self.pad[0] - self.pad[2]).max(0.0));
        let mut content = match &self.kind {
            Kind::Column(children) => self.lay_column(children, inner, inside),
            Kind::Row(children) => self.lay_row(children, inner, inside),
            Kind::Text(p) => lines_laid(&lay_paragraph(p, inner)),
            Kind::Lines(lines) => lines_laid(lines),
            Kind::Draw(f) => {
                let h = inside.unwrap_or(0.0);
                Laid {
                    items: f(inner, h),
                    height: h,
                    marks: Vec::new(),
                }
            }
            Kind::Free(boxes) => {
                let mut out = Laid {
                    height: inside.unwrap_or(0.0),
                    ..Laid::default()
                };
                for (x, y, b) in boxes {
                    let w = b.width.unwrap_or_else(|| b.natural());
                    out.add(b.lay(w, None), *x, *y);
                }
                out
            }
        };
        if let Some(inside) = inside
            && matches!(self.kind, Kind::Text(_) | Kind::Lines(_))
            && self.justify != Place::Start
        {
            let slack = (inside - content.height).max(0.0);
            let dy = if self.justify == Place::End {
                slack
            } else {
                slack / 2.0
            };
            let mut moved = Laid::default();
            moved.add(content, 0.0, dy);
            moved.height = inside;
            content = moved;
        }
        let tall = height.unwrap_or(content.height + self.pad[0] + self.pad[2]);
        if height.is_none() && tall < self.min_height {
            // The children stand in the whole of the least height.
            return self.lay(width, Some(self.min_height));
        }
        let mut out = Laid {
            height: tall,
            ..Laid::default()
        };
        let r = Rect::new(0.0, 0.0, width, tall);
        if let Some(color) = self.background {
            out.items.push(Item::fill(
                Path::rounded_rect(r, self.radius),
                Fill::solid(color),
            ));
        }
        out.marks
            .extend(self.marks.iter().map(|m| (m.clone(), 0.0)));
        out.add(content, self.pad[3], self.pad[0]);
        if let Some((sides, stroke)) = &self.border {
            out.items.push(border(r, *sides, stroke, self.radius));
        }
        out
    }

    fn lay_column(&self, children: &[Node], width: f32, height: Option<f32>) -> Laid {
        let mut laid: Vec<(Laid, f32)> = Vec::new();
        for c in children {
            let avail = width - c.outer().0;
            let alone = c.itself.or(match self.place {
                Place::Start => None,
                place => Some(place),
            });
            let (w, x) = match alone {
                // A text takes the whole width, where it aligns itself.
                None => (c.width.unwrap_or(avail), 0.0),
                Some(place) => {
                    let w = c.natural().min(avail);
                    let slack = avail - w;
                    let x = match place {
                        Place::Start => 0.0,
                        Place::Center => slack / 2.0,
                        Place::End => slack,
                    };
                    (w, x)
                }
            };
            laid.push((c.lay(w, None), x + c.margin[3]));
        }
        let gaps = self.gap * children.len().saturating_sub(1) as f32;
        let used: f32 = laid
            .iter()
            .zip(children)
            .map(|((l, _), c)| l.height + c.outer().1)
            .sum::<f32>()
            + gaps;
        let mut slack = height.map_or(0.0, |h| (h - used).max(0.0));
        let flex: f32 = children.iter().map(|c| c.flex).sum();
        if slack > 0.0 && flex > 0.0 {
            for ((l, _), c) in laid.iter_mut().zip(children) {
                if c.flex > 0.0 {
                    let tall = l.height + slack * c.flex / flex;
                    let w = c.width.unwrap_or(width - c.outer().0);
                    *l = c.lay(w, Some(tall));
                    l.height = tall;
                }
            }
            slack = 0.0;
        }
        let (mut y, extra) = spread(self.justify, self.between, slack, children.len());
        let mut out = Laid::default();
        for (i, ((l, x), c)) in laid.into_iter().zip(children).enumerate() {
            if i > 0 {
                y += self.gap + extra;
            }
            y += c.margin[0];
            let h = l.height;
            out.add(l, x, y);
            y += h + c.margin[2];
        }
        out.height = height.unwrap_or(y).max(y);
        out
    }

    fn lay_row(&self, children: &[Node], width: f32, height: Option<f32>) -> Laid {
        let widths = Node::shares(children, self.gap, width);
        let mut laid: Vec<Laid> = children
            .iter()
            .zip(&widths)
            .map(|(c, w)| c.lay(*w, None))
            .collect();
        let tallest = laid
            .iter()
            .zip(children)
            .map(|(l, c)| l.height + c.outer().1)
            .fold(height.unwrap_or(0.0), f32::max);
        for ((l, c), w) in laid.iter_mut().zip(children).zip(&widths) {
            let tall = tallest - c.outer().1;
            let place = c.itself.unwrap_or(self.place);
            if place == Place::Start && l.height + 0.01 < tall && c.stretches() {
                *l = c.lay(*w, Some(tall));
            }
        }
        let used: f32 = widths.iter().sum::<f32>()
            + children.iter().map(|c| c.outer().0).sum::<f32>()
            + self.gap * children.len().saturating_sub(1) as f32;
        let (mut x, extra) = spread(
            self.justify,
            self.between,
            (width - used).max(0.0),
            children.len(),
        );
        let mut out = Laid::default();
        for (i, ((l, c), w)) in laid.into_iter().zip(children).zip(&widths).enumerate() {
            if i > 0 {
                x += self.gap + extra;
            }
            let slack = tallest - l.height - c.outer().1;
            let y = c.margin[0]
                + match c.itself.unwrap_or(self.place) {
                    Place::Start => 0.0,
                    Place::Center => slack / 2.0,
                    Place::End => slack,
                };
            out.add(l, x + c.margin[3], y);
            x += c.outer().0 + w;
        }
        out.height = tallest;
        out
    }

    /// The box cut in two so that the first part is at most `room` tall; `None` when it cannot be cut there. `page` is the height of a whole page: a row is cut only when it is taller.
    fn cut(&self, width: f32, room: f32, page: f32) -> Option<(Node, Node)> {
        let tall = self.lay(width, None).height;
        if self.height.is_some() || (self.whole && tall <= page) {
            return None;
        }
        let inner = (width - self.pad[1] - self.pad[3]).max(1.0);
        let room = room - self.pad[0] - self.pad[2];
        let with = |kind: Kind| Node {
            kind,
            min_height: 0.0,
            ..self.clone()
        };
        let halves = |first: Kind, second: Kind| {
            let mut second = with(second);
            second.marks.clear();
            second.margin[0] = 0.0;
            Some((with(first), second))
        };
        match &self.kind {
            Kind::Column(children) => {
                let mut y = 0.0;
                let mut kept = Vec::new();
                for (i, c) in children.iter().enumerate() {
                    let w = c.width.unwrap_or(inner - c.outer().0);
                    let gap = if i > 0 { self.gap } else { 0.0 };
                    let h = c.lay(w, None).height;
                    if y + gap + c.margin[0] + h <= room + 0.01 {
                        y += gap + c.outer().1 + h;
                        kept.push(c.clone());
                        continue;
                    }
                    let mut rest: Vec<Node> = children[i + 1..].to_vec();
                    match c.cut(w, room - y - gap - c.margin[0], page) {
                        Some((a, b)) => {
                            kept.push(a);
                            rest.insert(0, b);
                        }
                        None => {
                            rest.insert(0, c.clone());
                            while kept.last().is_some_and(|k| k.with_next) {
                                if let Some(k) = kept.pop() {
                                    rest.insert(0, k);
                                }
                            }
                        }
                    }
                    if kept.is_empty() {
                        return None;
                    }
                    return halves(Kind::Column(kept), Kind::Column(rest));
                }
                None
            }
            Kind::Row(children) => {
                if tall <= page && !self.apart {
                    return None;
                }
                let widths = Node::shares(children, self.gap, inner);
                let (mut firsts, mut seconds) = (Vec::new(), Vec::new());
                for (c, w) in children.iter().zip(widths) {
                    let blank = space(w, 0.0);
                    let c = c.clone().width(w);
                    if c.lay(w, None).height + c.outer().1 <= room {
                        firsts.push(c);
                        seconds.push(blank);
                    } else {
                        match c.cut(w, room - c.margin[0], page) {
                            Some((a, b)) => {
                                firsts.push(a);
                                seconds.push(b);
                            }
                            None if self.apart => {
                                firsts.push(blank);
                                seconds.push(c);
                            }
                            None => return None,
                        }
                    }
                }
                if firsts.iter().all(|f| f.lay(1.0, None).items.is_empty()) {
                    return None;
                }
                halves(Kind::Row(firsts), Kind::Row(seconds))
            }
            Kind::Text(p) => cut_lines(&lay_paragraph(p, inner), room)
                .and_then(|(a, b)| halves(Kind::Lines(a), Kind::Lines(b))),
            Kind::Lines(lines) => {
                cut_lines(lines, room).and_then(|(a, b)| halves(Kind::Lines(a), Kind::Lines(b)))
            }
            Kind::Draw(_) | Kind::Free(_) => None,
        }
    }
}

/// Where the first child starts, and the room added between two.
fn spread(justify: Place, between: bool, slack: f32, count: usize) -> (f32, f32) {
    if between && count > 1 {
        return (0.0, slack / (count - 1) as f32);
    }
    let start = match justify {
        Place::Start => 0.0,
        Place::Center => slack / 2.0,
        Place::End => slack,
    };
    (start, 0.0)
}

fn lines_laid(lines: &[Line]) -> Laid {
    let mut out = Laid::default();
    let mut y = 0.0;
    for line in lines {
        let l = Laid {
            items: line.items.clone(),
            ..Laid::default()
        };
        out.add(l, 0.0, y);
        y += line.height;
    }
    out.height = y;
    out
}

/// Lines cut so that the first ones fit in `room`, no line left alone on either page.
fn cut_lines(lines: &[Line], room: f32) -> Option<(Vec<Line>, Vec<Line>)> {
    let mut y = 0.0;
    let mut n = lines
        .iter()
        .take_while(|l| {
            y += l.height;
            y <= room + 0.01
        })
        .count();
    if n + 1 == lines.len() {
        n -= n.min(1);
    }
    (n >= 2 && n < lines.len()).then(|| (lines[..n].to_vec(), lines[n..].to_vec()))
}

fn border(r: Rect, sides: Sides, stroke: &Stroke, radius: f32) -> Item {
    let d = stroke.width / 2.0;
    let mut path = Path::new();
    let (a, b) = match sides {
        Sides::All => {
            let inside = Rect::new(r.x + d, r.y + d, r.width - 2.0 * d, r.height - 2.0 * d);
            return Item::stroke(Path::rounded_rect(inside, radius), stroke.clone());
        }
        Sides::Top => (Point::new(r.x, r.y + d), Point::new(r.right(), r.y + d)),
        Sides::Bottom => (
            Point::new(r.x, r.bottom() - d),
            Point::new(r.right(), r.bottom() - d),
        ),
        Sides::Left => (Point::new(r.x + d, r.y), Point::new(r.x + d, r.bottom())),
        Sides::Right => (
            Point::new(r.right() - d, r.y),
            Point::new(r.right() - d, r.bottom()),
        ),
    };
    path.move_to(a).line_to(b);
    Item::stroke(path, stroke.clone())
}

/// What repeats on the pages of a sheet: given the index of the page in the document, the box of its head or of its foot.
pub type Repeat = Rc<dyn Fn(usize) -> Node>;

/// Boxes that start on a page of their own, and the pages they are laid on.
#[derive(Clone)]
pub struct Sheet {
    /// Top, right, bottom, left.
    pub margins: [f32; 4],
    pub background: Option<Color>,
    pub body: Vec<Node>,
    /// Above the body of every page, but the first one when it starts with a box as wide as the page.
    pub head: Option<Repeat>,
    /// At the bottom of every page, above the bottom margin.
    pub foot: Option<Repeat>,
}

/// The pages of `sheets`, `width` by `height`, and the index of the page of every mark, in the order of the document.
pub fn paginate(
    sheets: &[Sheet],
    width: f32,
    height: f32,
) -> (Vec<Vec<Item>>, Vec<(String, usize)>) {
    let mut pages: Vec<Vec<Item>> = Vec::new();
    let mut marks = Vec::new();
    for sheet in sheets {
        let [top, right, bottom, left] = sheet.margins;
        let inner = width - left - right;
        let mut rest: Vec<Node> = sheet.body.clone();
        loop {
            let index = pages.len();
            let mut page = Laid::default();
            if let Some(color) = sheet.background {
                let all = Rect::new(0.0, 0.0, width, height);
                page.items
                    .push(Item::fill(Path::rect(all), Fill::solid(color)));
            }
            let mut floor = height - bottom;
            if let Some(foot) = &sheet.foot {
                let laid = foot(index).lay(inner, None);
                floor -= laid.height;
                page.add(laid, left, floor);
                floor -= 14.0;
            }
            let mut y = top;
            if rest.first().is_some_and(|n| n.page_wide) {
                let wide = rest.remove(0);
                let laid = wide.lay(width, None);
                y = laid.height + wide.margin[2];
                page.add(laid, 0.0, 0.0);
            } else if let Some(head) = &sheet.head {
                let head = head(index);
                let laid = head.lay(inner, None);
                y += laid.height + head.margin[2];
                page.add(laid, left, top);
            }
            let start = y;
            // The margin above the first box of a page that goes on is not wanted.
            let mut placed = 0;
            // A run of headings no page holds is cut as late as possible.
            let mut loose = false;
            while !rest.is_empty() {
                let n = &rest[0];
                let w = n.width.unwrap_or(inner - n.outer().0);
                let above = if placed == 0 && y == top {
                    0.0
                } else {
                    n.margin[0]
                };
                let laid = n.lay(w, None);
                // The headings that follow, then the start of what they are the title of: the whole of it when it is never cut.
                let mut next = 0.0;
                let mut at = 0;
                while rest[at].with_next && at + 1 < rest.len() {
                    next += rest[at].margin[2];
                    at += 1;
                    let f = &rest[at];
                    let tall = f.lay(f.width.unwrap_or(inner), None).height;
                    let shown = if f.with_next || (f.whole && tall < (floor - top) * 0.7) {
                        tall
                    } else {
                        tall.min(90.0)
                    };
                    next += f.margin[0] + shown;
                }
                let fits = y + above + laid.height <= floor + 0.01;
                loose |= placed == 0 && fits;
                if loose {
                    next = 0.0;
                }
                loose &= n.with_next;
                if y + above + laid.height + next <= floor + 0.01 {
                    let x = left
                        + n.margin[3]
                        + match n.itself {
                            Some(Place::Center) => (inner - n.natural()).max(0.0) / 2.0,
                            Some(Place::End) => (inner - n.natural()).max(0.0),
                            _ => 0.0,
                        };
                    let h = laid.height;
                    page.add(laid, x, y + above);
                    y += above + h + n.margin[2];
                    rest.remove(0);
                    placed += 1;
                    continue;
                }
                // A heading that fits, but not what follows it, goes on with it: there is nothing to cut.
                let cut = if fits && placed > 0 {
                    None
                } else {
                    n.cut(w, floor - y - above, floor - start)
                };
                match cut {
                    Some((a, b)) => {
                        page.add(a.lay(w, None), left + a.margin[3], y + above);
                        rest[0] = b;
                    }
                    // No page holds it: it is placed as it is.
                    None if placed == 0 => {
                        page.add(laid, left + n.margin[3], y);
                        rest.remove(0);
                    }
                    None => {}
                }
                break;
            }
            marks.extend(page.marks.into_iter().map(|(m, _)| (m, index)));
            pages.push(page.items);
            // The room left after the last box does not open a page.
            while let Some(n) = rest.first() {
                let laid = n.lay(n.width.unwrap_or(inner), None);
                if !laid.items.is_empty() || !laid.marks.is_empty() {
                    break;
                }
                rest.remove(0);
            }
            if rest.is_empty() {
                break;
            }
        }
    }
    (pages, marks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text_: &str) -> Node {
        let span = Span {
            text: text_.to_owned(),
            font: FontId::InterRegular,
            size: 10.0,
            color: Color::BLACK,
            raised: false,
            link: None,
        };
        text(vec![span], 20.0)
    }

    fn sheet(body: Vec<Node>) -> Sheet {
        Sheet {
            margins: [10.0; 4],
            background: None,
            body,
            head: None,
            foot: None,
        }
    }

    #[test]
    fn a_row_shares_the_width_left() {
        let children = [space(30.0, 5.0), line("a").flex(1.0), line("b").flex(3.0)];
        let widths = Node::shares(&children, 10.0, 130.0);
        assert_eq!(widths, vec![30.0, 20.0, 60.0]);
    }

    #[test]
    fn a_column_goes_on_to_the_next_page_and_keeps_every_line() {
        let lines = (0..10).map(|i| line(&i.to_string()).mark(i.to_string()));
        let (pages, marks) = paginate(&[sheet(vec![column(lines.collect())])], 100.0, 100.0);
        // Four lines of 20 in a page of 80.
        assert_eq!(pages.len(), 3);
        let on = |m: &str| marks.iter().find(|(n, _)| n == m).map(|(_, p)| *p);
        assert_eq!((on("3"), on("4"), on("9")), (Some(0), Some(1), Some(2)));
        assert_eq!(marks.len(), 10);
    }

    #[test]
    fn a_heading_stays_with_what_follows() {
        let body = vec![
            space(10.0, 50.0),
            line("title").with_next().mark("title"),
            space(10.0, 40.0),
        ];
        let (pages, marks) = paginate(&[sheet(body)], 100.0, 100.0);
        assert_eq!(pages.len(), 2);
        assert_eq!(marks, vec![("title".to_owned(), 1)]);
    }

    #[test]
    fn the_room_after_the_last_box_opens_no_page() {
        let full = || column(vec![space(10.0, 90.0)]).background(Color::BLACK);
        let sheet = Sheet {
            margins: [5.0; 4],
            background: None,
            body: vec![full(), space(1.0, 30.0)],
            head: None,
            foot: None,
        };
        assert_eq!(paginate(&[sheet], 100.0, 100.0).0.len(), 1);
    }

    #[test]
    fn a_run_no_page_holds_is_cut_as_late_as_possible() {
        let part = || {
            let part = column(vec![space(10.0, 30.0)]);
            part.background(Color::BLACK).whole().with_next()
        };
        let sheet = Sheet {
            margins: [5.0; 4],
            background: None,
            body: (0..4).map(|i| part().mark(i.to_string())).collect(),
            head: None,
            foot: None,
        };
        let (pages, marks) = paginate(&[sheet], 100.0, 100.0);
        assert_eq!(pages.len(), 2);
        let at: Vec<usize> = marks.iter().map(|(_, page)| *page).collect();
        assert_eq!(at, [0, 0, 0, 1]);
    }

    #[test]
    fn two_lists_side_by_side_go_on_over_a_page_break() {
        let list = |n: usize| {
            let item = || column(vec![space(10.0, 30.0)]).background(Color::BLACK);
            column((0..n).map(|_| item()).collect()).width(20.0)
        };
        let both = row(vec![list(3), list(1)]);
        assert!(both.cut(50.0, 70.0, 100.0).is_none());
        let (a, b) = both.apart().cut(50.0, 70.0, 100.0).unwrap();
        assert_eq!(a.height_in(50.0), 60.0);
        assert_eq!(b.height_in(50.0), 30.0);
    }

    #[test]
    fn the_dots_of_a_line_leave_the_room_to_the_texts() {
        let cells = [
            space(80.0, 1.0),
            draw(1.0, 1.0, |_, _| Vec::new()).flex(1.0),
            space(15.0, 1.0),
        ];
        assert_eq!(Node::shares(&cells, 0.0, 100.0), [80.0, 5.0, 15.0]);
    }

    #[test]
    fn a_heading_is_not_cut_from_what_follows() {
        let body = vec![
            space(10.0, 40.0),
            line("title").bottom(20.0).with_next().mark("title"),
            space(10.0, 25.0).whole().mark("figure"),
        ];
        let (pages, marks) = paginate(&[sheet(body)], 100.0, 100.0);
        assert_eq!(pages.len(), 2);
        assert!(marks.iter().all(|(_, page)| *page == 1), "{marks:?}");
    }

    #[test]
    fn a_box_taller_than_a_page_does_not_stop_the_document() {
        let body = vec![space(10.0, 500.0), line("after").mark("after")];
        let (pages, marks) = paginate(&[sheet(body)], 100.0, 100.0);
        assert_eq!(pages.len(), 2);
        assert_eq!(marks, vec![("after".to_owned(), 1)]);
    }

    #[test]
    fn a_long_text_is_cut_between_lines() {
        let words = "word ".repeat(200);
        let (pages, _) = paginate(&[sheet(vec![line(&words)])], 100.0, 100.0);
        assert!(pages.len() > 2);
        for page in &pages {
            let bottom = page
                .iter()
                .filter_map(Item::bounds)
                .map(|b| b.bottom())
                .fold(0.0, f32::max);
            assert!(bottom <= 91.0, "{bottom}");
        }
    }
}
