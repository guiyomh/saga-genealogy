//! What the pages of every theme are made with: texts, portraits, drawings, the map of a life, and the numbers of the pages.

use std::collections::HashMap;

use saga_calc::tilemap::{TILE, fit_within, tiles_around};
use saga_chart::boxes::{Node, Span, draw, text};
use saga_chart::scene::{Color, Fill, Image, Item, Link, Path, Point, Rect, Stroke};
use saga_chart::text::{FontId, MM_PER_PT, width};

use super::model::Stop;
use super::people::{Gender, Person, Photo};
use super::record::Para;
use super::words::Words;
use super::{BookLook, Chapter};

/// A name of the index and the pages that mention it, from 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Mention {
    pub name: String,
    /// The years of the life, when another person has the same name.
    pub years: Option<String>,
    pub pages: Vec<usize>,
}

/// What a page may ask of the book around it.
#[derive(Clone, Copy)]
pub(super) struct Cx<'a> {
    pub words: Words<'a>,
    /// The title of the book.
    pub book: &'a str,
    pub look: BookLook,
    /// The size of the page, in pixels of the drawings the themes come from (96 to the inch).
    pub width: f32,
    pub height: f32,
    pub chapters: &'a [Chapter],
    /// The page of each mark, from 0, as the last layout had them.
    pub marks: &'a HashMap<String, usize>,
    /// The names of the index with their pages, from 0.
    pub index: &'a [Mention],
    pub tile: &'a dyn Fn(u8, u32, u32) -> Option<std::path::PathBuf>,
}

impl Cx<'_> {
    /// The page where the book tells the most about a person, from 0.
    pub(super) fn page_of(&self, handle: &str) -> Option<usize> {
        ["s", "f", "d"]
            .iter()
            .find_map(|kind| self.marks.get(&format!("{kind}:{handle}")).copied())
    }

    /// "page 23"; empty for someone who has no page.
    pub(super) fn page_text(&self, person: &Person) -> String {
        self.page_of(&person.handle).map_or(String::new(), |page| {
            self.words.with("page %s", &(page + 1).to_string())
        })
    }

    /// "47,26° nord · 0,08° ouest".
    pub(super) fn coordinates(&self, (lat, long): (f64, f64)) -> String {
        let w = &self.words;
        let of = |v: f64, plus: &str, minus: &str| {
            let sep = if w.code.starts_with("en") { "." } else { "," };
            let number = format!("{:.2}", v.abs()).replace('.', sep);
            format!("{number}° {}", w.t(if v < 0.0 { minus } else { plus }))
        };
        format!(
            "{} · {}",
            of(lat, "north", "south"),
            of(long, "east", "west")
        )
    }

    pub(super) fn link_to(&self, person: &Person) -> Option<Link> {
        self.page_of(&person.handle).map(Link::Page)
    }
}

/// The node, with the person in the index.
pub(super) fn indexed(node: Node, person: &Person) -> Node {
    if person.key.is_empty() {
        node
    } else {
        node.mark(format!("i:{}|{}", person.key, person.years()))
    }
}

/// How a text looks: its font, its size, its colour and the height of its lines.
#[derive(Debug, Clone, Copy)]
pub(super) struct Type {
    pub font: FontId,
    pub size: f32,
    pub color: Color,
    /// The height of a line, in sizes.
    pub line: f32,
}

impl Type {
    pub(super) const fn new(font: FontId, size: f32, color: Color, line: f32) -> Type {
        Type {
            font,
            size,
            color,
            line,
        }
    }

    pub(super) fn span(&self, text: &str) -> Span {
        Span {
            text: text.to_owned(),
            font: self.font,
            size: self.size,
            color: self.color,
            raised: false,
            link: None,
        }
    }

    /// `content` in a cell of `room`, smaller when it is too long for one line.
    pub(super) fn on_one_line(self, content: &str, room: f32) -> Node {
        self.fitted(content, room, 1).t(content).width(room)
    }

    pub(super) fn t(&self, content: &str) -> Node {
        self.linked(content, None)
    }

    pub(super) fn linked(&self, content: &str, link: Option<Link>) -> Node {
        let mut span = self.span(content);
        span.link = link;
        text(vec![span], self.size * self.line)
    }

    pub(super) fn spans(&self, spans: Vec<Span>) -> Node {
        text(spans, self.size * self.line)
    }

    pub(super) fn color(mut self, color: Color) -> Type {
        self.color = color;
        self
    }

    pub(super) fn size(mut self, size: f32) -> Type {
        self.size = size;
        self
    }

    /// The size, made smaller until `content` holds in `lines` lines of `room`.
    pub(super) fn fitted(mut self, content: &str, room: f32, lines: usize) -> Type {
        let least = self.size * 0.4;
        while self.size > least {
            let words = content.split_whitespace();
            let widest = words.map(|w| self.measure(w)).fold(0.0, f32::max);
            let count = saga_chart::text::wrap(content, self.font, self.size / MM_PER_PT, room);
            if widest <= room && count.len() <= lines {
                break;
            }
            self.size -= 1.0;
        }
        self
    }

    pub(super) fn measure(&self, content: &str) -> f32 {
        width(content, self.font, self.size / MM_PER_PT)
    }
}

/// The three cuts of a running text, and the colour of the numbers of its sources.
#[derive(Debug, Clone, Copy)]
pub(super) struct Prose {
    pub plain: Type,
    pub bold: FontId,
    pub italic: FontId,
    pub note: Color,
}

impl Prose {
    pub(super) fn spans(&self, p: &Para) -> Vec<Span> {
        let mut spans: Vec<Span> = p
            .pieces
            .iter()
            .filter(|piece| !piece.text.is_empty())
            .map(|piece| {
                let mut span = self.plain.span(&piece.text);
                if piece.bold {
                    span.font = self.bold;
                } else if piece.italic {
                    span.font = self.italic;
                }
                if piece.raised {
                    span.raised = true;
                    span.color = self.note;
                }
                span
            })
            .collect();
        if let Some(last) = spans.last_mut().filter(|s| !s.raised) {
            last.text.truncate(last.text.trim_end().len());
        }
        spans
    }

    pub(super) fn p(&self, p: &Para) -> Node {
        self.plain.spans(self.spans(p))
    }

    /// The text followed by the numbers of its sources.
    pub(super) fn cited(&self, content: &str, sources: &str) -> Vec<Span> {
        let mut spans = vec![self.plain.span(content)];
        if !sources.is_empty() {
            let mut span = self.plain.span(sources);
            span.raised = true;
            // Beside a title, the numbers stay small.
            span.size = span.size.min(30.0);
            span.color = self.note;
            spans.push(span);
        }
        spans
    }
}

/// The nodes in rows of `columns`, a row at a time so that a long list goes on over the pages.
pub(super) fn rows(columns: usize, gap_x: f32, gap_y: f32, nodes: Vec<Node>) -> Vec<Node> {
    let mut out = Vec::new();
    let mut nodes = nodes.into_iter().peekable();
    while nodes.peek().is_some() {
        let cells = nodes.by_ref().take(columns).collect();
        let last = nodes.peek().is_none();
        let row = saga_chart::boxes::grid(columns, gap_x, 0.0, cells).whole();
        out.push(row.bottom(if last { 0.0 } else { gap_y }));
    }
    out
}

/// The shape a picture is cut to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Shape {
    Round(f32),
    Oval,
}

impl Shape {
    pub(super) fn path(self, r: Rect) -> Path {
        match self {
            Shape::Round(0.0) => Path::rect(r),
            Shape::Round(radius) => Path::rounded_rect(r, radius),
            Shape::Oval => Path::ellipse(r),
        }
    }
}

/// The photograph, covering `r`.
pub(super) fn cover(photo: &Photo, r: Rect) -> Item {
    let (left, top, w, h) = photo.shown();
    let scale = (r.width / w.max(1.0)).max(r.height / h.max(1.0));
    let x = r.x + r.width / 2.0 - (left + w / 2.0) * scale;
    // A tall photograph keeps its upper part, where the faces are.
    let spare = h * scale - r.height;
    let y = r.y - top * scale - spare * 0.3;
    Item::Image {
        rect: Rect::new(x, y, photo.size.0 * scale, photo.size.1 * scale),
        image: photo.image.clone(),
    }
}

/// The photograph, covering a box.
pub(super) fn photo(photo: &Photo, w: f32, h: f32, shape: Shape) -> Node {
    let photo = photo.clone();
    draw(w, h, move |w, h| {
        let r = Rect::new(0.0, 0.0, w, h);
        vec![Item::Clip {
            clip: shape.path(r),
            items: vec![cover(&photo, r)],
        }]
    })
}

/// The whole photograph, as large as a box allows, at its left.
pub(super) fn whole(photo: &Photo, w: f32, h: f32, radius: f32, frame: Option<Color>) -> Node {
    let (_, _, iw, ih) = photo.shown();
    let scale = (w / iw.max(1.0)).min(h / ih.max(1.0));
    let photo = photo.clone();
    draw(iw * scale, ih * scale, move |w, h| {
        let r = Rect::new(0.0, 0.0, w, h);
        let mut items = vec![Item::Clip {
            clip: Shape::Round(radius).path(r),
            items: vec![cover(&photo, r)],
        }];
        if let Some(color) = frame {
            items.push(Item::stroke(
                Shape::Round(radius).path(r),
                Stroke::solid(color, 1.0),
            ));
        }
        items
    })
}

fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}

/// What is behind a drawn portrait: a colour of its own, or that of the page.
#[derive(Debug, Clone, Copy)]
pub(super) enum Ground {
    Filled(Color),
    On(Color),
}

/// A drawn portrait, for someone without a photograph: 100 wide, its head at 42.
pub(super) fn silhouette(
    r: Rect,
    gender: Gender,
    shape: Shape,
    ground: Ground,
    ink: Color,
) -> Item {
    // A box wider than a portrait keeps the figure at its middle, seen to the shoulders.
    let k = (r.width / 100.0).min(r.height / 104.0);
    let left = r.x + (r.width - 100.0 * k) / 2.0;
    let at = |x: f32, y: f32| pt(left + x * k, r.y + y * k);
    let (Ground::Filled(back) | Ground::On(back)) = ground;
    let mut body = Path::new();
    body.move_to(at(8.0, 140.0))
        .cubic_to(at(8.0, 94.0), at(24.0, 78.0), at(42.0, 74.0))
        .line_to(at(42.0, 60.0))
        .line_to(at(58.0, 60.0))
        .line_to(at(58.0, 74.0))
        .cubic_to(at(76.0, 78.0), at(92.0, 94.0), at(92.0, 140.0))
        .line_to(at(92.0, 440.0))
        .line_to(at(8.0, 440.0))
        .close();
    let mut hair = Path::new();
    if gender == Gender::Female {
        hair.move_to(at(30.0, 62.0))
            .cubic_to(at(24.0, 32.0), at(30.0, 12.0), at(50.0, 12.0))
            .cubic_to(at(70.0, 12.0), at(76.0, 32.0), at(70.0, 62.0))
            .cubic_to(at(66.0, 66.0), at(62.0, 64.0), at(62.0, 60.0))
            .line_to(at(62.0, 38.0))
            .cubic_to(at(54.0, 38.0), at(44.0, 36.0), at(39.0, 31.0))
            .cubic_to(at(37.0, 40.0), at(38.0, 51.0), at(38.0, 60.0))
            .cubic_to(at(38.0, 64.0), at(33.0, 66.0), at(30.0, 62.0))
            .close();
    } else {
        hair.move_to(at(33.0, 38.0))
            .cubic_to(at(31.0, 20.0), at(41.0, 13.0), at(51.0, 13.0))
            .cubic_to(at(61.0, 13.0), at(70.0, 20.0), at(67.0, 38.0))
            .cubic_to(at(64.0, 29.0), at(59.0, 26.0), at(50.0, 26.0))
            .cubic_to(at(41.0, 26.0), at(36.0, 29.0), at(33.0, 38.0))
            .close();
    }
    let top = at(34.0, 22.0);
    let head = Path::ellipse(Rect::new(top.x, top.y, 32.0 * k, 40.0 * k));
    let mut items = Vec::new();
    if matches!(ground, Ground::Filled(_)) {
        items.push(Item::fill(Path::rect(r), Fill::solid(back)));
    }
    items.extend([
        Item::fill(body, Fill::solid(ink.mix(back, 0.2))),
        Item::fill(head, Fill::solid(ink.mix(back, 0.45))),
        Item::fill(hair, Fill::solid(ink)),
    ]);
    Item::Clip {
        clip: shape.path(r),
        items,
    }
}

/// How a theme shows someone.
#[derive(Debug, Clone, Copy)]
pub(super) struct Frame {
    pub ground: Color,
    pub ink: Color,
    pub shape: Shape,
}

impl Frame {
    /// The photograph of a person, or their silhouette.
    pub(super) fn portrait(self, person: &Person, w: f32, h: f32) -> Node {
        match &person.photo {
            Some(p) => photo(p, w, h, self.shape),
            None => {
                let gender = person.gender;
                draw(w, h, move |w, h| {
                    let r = Rect::new(0.0, 0.0, w, h);
                    vec![silhouette(
                        r,
                        gender,
                        self.shape,
                        Ground::Filled(self.ground),
                        self.ink,
                    )]
                })
            }
        }
    }

    pub(super) fn shaped(mut self, shape: Shape) -> Frame {
        self.shape = shape;
        self
    }
}

/// What a chapter is about, for its drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Icon {
    #[default]
    Tree,
    Family,
    Person,
    Calendar,
    Page,
    Index,
    Place,
    Figures,
    Tag,
}

/// A drawing in lines, on a square of 48.
pub(super) fn icon(icon: Icon, size: f32, color: Color) -> Node {
    draw(size, size, move |w, _| {
        let k = w / 48.0;
        let stroke = Stroke::solid(color, 2.4 * k);
        let line = |points: &[(f32, f32)]| {
            let mut path = Path::new();
            for (i, (x, y)) in points.iter().enumerate() {
                let p = pt(x * k, y * k);
                if i == 0 {
                    path.move_to(p);
                } else {
                    path.line_to(p);
                }
            }
            Item::stroke(path, stroke.clone())
        };
        let circle = |x: f32, y: f32, r: f32| {
            let r = Rect::new((x - r) * k, (y - r) * k, 2.0 * r * k, 2.0 * r * k);
            Item::stroke(Path::ellipse(r), stroke.clone())
        };
        let shoulders = |x0: f32, x1: f32, top: f32, bottom: f32| {
            let mut path = Path::new();
            let middle = (x0 + x1) / 2.0;
            let c = (bottom - top) * 0.8;
            path.move_to(pt(x0 * k, bottom * k))
                .cubic_to(
                    pt(x0 * k, (bottom - c) * k),
                    pt((x0 + 4.0) * k, top * k),
                    pt(middle * k, top * k),
                )
                .cubic_to(
                    pt((x1 - 4.0) * k, top * k),
                    pt(x1 * k, (bottom - c) * k),
                    pt(x1 * k, bottom * k),
                );
            Item::stroke(path, stroke.clone())
        };
        match icon {
            Icon::Tree => vec![
                circle(24.0, 36.0, 5.0),
                circle(12.0, 12.0, 5.0),
                circle(36.0, 12.0, 5.0),
                line(&[(12.0, 17.0), (12.0, 23.0), (36.0, 23.0), (36.0, 17.0)]),
                line(&[(24.0, 23.0), (24.0, 31.0)]),
            ],
            Icon::Family => vec![
                circle(17.0, 16.0, 6.0),
                circle(32.0, 18.0, 5.0),
                shoulders(6.0, 28.0, 26.0, 38.0),
                shoulders(30.0, 42.0, 28.0, 38.0),
            ],
            Icon::Person => vec![circle(24.0, 16.0, 7.0), shoulders(10.0, 38.0, 27.0, 40.0)],
            Icon::Calendar => {
                let r = Rect::new(8.0 * k, 11.0 * k, 32.0 * k, 28.0 * k);
                vec![
                    Item::stroke(Path::rounded_rect(r, 4.0 * k), stroke.clone()),
                    line(&[(8.0, 20.0), (40.0, 20.0)]),
                    line(&[(16.0, 7.0), (16.0, 14.0)]),
                    line(&[(32.0, 7.0), (32.0, 14.0)]),
                ]
            }
            Icon::Page => vec![
                line(&[
                    (29.0, 7.0),
                    (12.0, 7.0),
                    (12.0, 41.0),
                    (37.0, 41.0),
                    (37.0, 15.0),
                    (29.0, 7.0),
                    (29.0, 15.0),
                    (37.0, 15.0),
                ]),
                line(&[(18.0, 24.0), (31.0, 24.0)]),
                line(&[(18.0, 31.0), (31.0, 31.0)]),
            ],
            Icon::Index => {
                let mut items = Vec::new();
                for y in [12.0, 24.0, 36.0] {
                    items.push(line(&[(8.0, y), (30.0, y)]));
                    items.push(line(&[(38.0, y), (40.0, y)]));
                }
                items
            }
            Icon::Place => vec![
                pin_path(24.0 * k, 44.0 * k, k * 0.95).1(stroke.clone()),
                circle(24.0, 18.0, 5.0),
            ],
            Icon::Figures => vec![
                line(&[(8.0, 41.0), (41.0, 41.0)]),
                line(&[(14.0, 34.0), (14.0, 24.0)]),
                line(&[(24.0, 34.0), (24.0, 10.0)]),
                line(&[(34.0, 34.0), (34.0, 17.0)]),
            ],
            Icon::Tag => vec![
                line(&[
                    (6.0, 7.0),
                    (6.0, 23.0),
                    (25.0, 42.0),
                    (42.0, 25.0),
                    (23.0, 7.0),
                    (6.0, 7.0),
                ]),
                circle(15.0, 16.0, 3.0),
            ],
        }
    })
}

type Stroked = Box<dyn Fn(Stroke) -> Item>;

/// A map pin whose point is at `(x, y)`, and what draws its outline.
fn pin_path(x: f32, y: f32, k: f32) -> (Path, Stroked) {
    let at = |dx: f32, dy: f32| pt(x + dx * k, y + dy * k);
    let mut path = Path::new();
    path.move_to(at(0.0, 0.0))
        .cubic_to(at(-10.0, -13.0), at(-14.0, -19.0), at(-14.0, -26.0))
        .cubic_to(at(-14.0, -34.0), at(-8.0, -40.0), at(0.0, -40.0))
        .cubic_to(at(8.0, -40.0), at(14.0, -34.0), at(14.0, -26.0))
        .cubic_to(at(14.0, -19.0), at(10.0, -13.0), at(0.0, 0.0))
        .close();
    let outline = path.clone();
    (
        path,
        Box::new(move |stroke| Item::stroke(outline.clone(), stroke)),
    )
}

/// A filled map pin with a light eye.
pub(super) fn pin(size: f32, color: Color, eye: Color) -> Node {
    draw(size, size, move |w, _| {
        let k = w / 48.0;
        let r = Rect::new(18.5 * k, 12.5 * k, 11.0 * k, 11.0 * k);
        vec![
            Item::fill(pin_path(24.0 * k, 44.0 * k, k).0, Fill::solid(color)),
            Item::fill(Path::ellipse(r), Fill::solid(eye)),
        ]
    })
}

/// How a theme draws its maps.
#[derive(Debug, Clone, Copy)]
pub(super) struct MapLook {
    /// Under the tiles, and alone without them.
    pub ground: Color,
    pub pins: [Color; 3],
    pub number: Color,
    pub label: Type,
    pub note: Type,
    pub radius: f32,
}

/// The map of the places of a life, each with its number. Several tiles go to an inch, so that the map prints finely.
pub(super) fn map(cx: &Cx, stops: &[Stop], w: f32, h: f32, look: MapLook) -> Node {
    const FINE: f64 = 1.5;
    let points: Vec<(f64, f64)> = stops.iter().map(|s| s.at).collect();
    let (wide, tall) = (f64::from(w) * FINE, f64::from(h) * FINE);
    let (zoom, x, y) = fit_within(&points, wide - 60.0, tall - 60.0, 12);
    // The pins stand above their place.
    let y = y - 16.0 * FINE;
    let unit = |v: f64| (v / FINE) as f32;
    let mut items = vec![Item::fill(
        Path::rect(Rect::new(0.0, 0.0, w, h)),
        Fill::solid(look.ground),
    )];
    let mut drawn = false;
    for placed in tiles_around(x, y, zoom, wide, tall) {
        let image = (cx.tile)(placed.id.z, placed.id.x, placed.id.y)
            .and_then(|path| std::fs::read(path).ok())
            .and_then(Image::new);
        if let Some(image) = image {
            drawn = true;
            // A hair more than its size, against white lines between two tiles.
            let side = unit(TILE) + 0.2;
            let rect = Rect::new(unit(placed.left), unit(placed.top), side, side);
            items.push(Item::Image { rect, image });
        }
    }
    let clip = Shape::Round(look.radius).path(Rect::new(0.0, 0.0, w, h));
    let mut front = Vec::new();
    for (i, stop) in stops.iter().enumerate().rev() {
        let (px, py) = saga_calc::tilemap::world(stop.at.0, stop.at.1, zoom);
        let px = unit(px * TILE - (x - wide / 2.0));
        let py = unit(py * TILE - (y - tall / 2.0));
        front.push((px, py, i, stop.name.clone()));
    }
    let ground = saga_chart::boxes::draw(w, h, move |_, _| {
        vec![Item::Clip {
            clip: clip.clone(),
            items: items.clone(),
        }]
    });
    let mut boxes = vec![(0.0, 0.0, ground)];
    for (px, py, i, name) in front {
        let color = look.pins[i % 3];
        let edge = draw(38.0, 50.0, move |_, _| {
            let path = pin_path(19.0, 49.0, 1.18).0;
            vec![Item::Path {
                path,
                fill: Some(Fill::solid(color)),
                stroke: Some(Stroke::solid(Color::WHITE, 1.5)),
            }]
        });
        boxes.push((px - 19.0, py - 49.0, edge));
        let number = Type::new(look.label.font, 15.0, look.number, 1.0);
        let text = (i + 1).to_string();
        let left = px - number.measure(&text) / 2.0;
        boxes.push((left, py - 38.0, number.t(&text).width(30.0)));
        let long = look.label.measure(&name) + 12.0;
        let label = saga_chart::boxes::row(vec![look.label.t(&name)])
            .pad(1.0, 6.0)
            .background(Color::WHITE)
            .radius(4.0)
            .width(long);
        // On the side where it holds.
        let left = if px + 22.0 + long < w {
            px + 22.0
        } else {
            px - 22.0 - long
        };
        boxes.push((left, py - 42.0, label));
    }
    if drawn {
        let note = "© OpenStreetMap contributors";
        let long = look.note.measure(note) + 12.0;
        let label = saga_chart::boxes::row(vec![look.note.t(note)])
            .pad(1.0, 6.0)
            .background(Color::WHITE)
            .width(long);
        boxes.push((
            w - long - 4.0,
            h - look.note.size * look.note.line - 6.0,
            label,
        ));
    }
    saga_chart::boxes::free(w, h, boxes)
}

/// Boxes that flow in columns over the pages, with whether each stays with the next one (a heading). The last page has its columns even. Each page is a list of columns.
pub(super) fn flow(
    nodes: Vec<(Node, bool)>,
    width: f32,
    columns: usize,
    first: f32,
    next: f32,
) -> Vec<Vec<Vec<Node>>> {
    let heights: Vec<f32> = nodes.iter().map(|(n, _)| n.height_in(width)).collect();
    // How many boxes the columns of this height take from `start`.
    let fill = |start: usize, height: f32| -> Vec<usize> {
        let mut ends = Vec::new();
        let mut i = start;
        for _ in 0..columns {
            let mut y = 0.0;
            let from = i;
            while i < nodes.len() {
                let mut need = heights[i];
                let mut j = i;
                while nodes[j].1 && j + 1 < nodes.len() {
                    j += 1;
                    need += heights[j];
                }
                if y + need > height && i > from {
                    break;
                }
                y += heights[i];
                i += 1;
            }
            ends.push(i);
        }
        ends
    };
    let mut pages = Vec::new();
    let mut start = 0;
    let mut room = first;
    while start < nodes.len() {
        let mut ends = fill(start, room);
        if ends.last() == Some(&nodes.len()) {
            let total: f32 = heights[start..].iter().sum();
            let mut height = total / columns as f32;
            while height < room {
                let even = fill(start, height);
                if even.last() == Some(&nodes.len()) {
                    ends = even;
                    break;
                }
                height += 8.0;
            }
        }
        let mut page = Vec::new();
        for end in ends {
            page.push(nodes[start..end].iter().map(|(n, _)| n.clone()).collect());
            start = end;
        }
        pages.push(page);
        room = next;
    }
    pages
}
