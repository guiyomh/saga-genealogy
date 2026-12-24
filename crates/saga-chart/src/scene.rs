//! A page-independent vector scene, in millimetres, y down.
//!
//! A scene holds paths, text runs and groups. Groups carry a stable id (a person, a link), which the SVG keeps and the interface will use for hit testing.

use std::f32::consts::FRAC_PI_2;

use crate::text::ShapedText;

/// A point, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Point { x, y }
    }
}

/// An axis-aligned rectangle, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Rect {
            x,
            y,
            width,
            height,
        }
    }
    pub fn right(&self) -> f32 {
        self.x + self.width
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
    pub fn center(&self) -> Point {
        Point::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }
    /// Whether the two rectangles share interior points.
    pub fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
    /// The smallest rectangle holding both.
    pub fn union(&self, other: &Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Rect::new(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }
    /// The rectangle grown by `d` on every side.
    pub fn inflate(&self, d: f32) -> Rect {
        Rect::new(
            self.x - d,
            self.y - d,
            self.width + 2.0 * d,
            self.height + 2.0 * d,
        )
    }
}

/// An sRGB colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn hex(rgb: u32) -> Self {
        Color {
            r: (rgb >> 16) as u8,
            g: (rgb >> 8) as u8,
            b: rgb as u8,
        }
    }
    pub const BLACK: Color = Color::hex(0x000000);
    pub const WHITE: Color = Color::hex(0xffffff);

    /// `#rrggbb`.
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// The colour mixed with `other`: `amount` 0 keeps it, 1 gives `other`.
    pub fn mix(self, other: Color, amount: f32) -> Color {
        let t = amount.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        Color {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
        }
    }

    /// The colour mixed with white: `amount` 0 keeps it, 1 gives white.
    pub fn tint(self, amount: f32) -> Color {
        self.mix(Color::WHITE, amount)
    }

    /// The contrast ratio with `other`, from 1 to 21, as WCAG defines it.
    pub fn contrast(self, other: Color) -> f32 {
        let luminance = |c: Color| {
            let linear = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
        };
        let (a, b) = (luminance(self), luminance(other));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// The grey of the same luminance (for black and white prints).
    pub fn grey(self) -> Color {
        let l =
            (0.2126 * f32::from(self.r) + 0.7152 * f32::from(self.g) + 0.0722 * f32::from(self.b))
                .round() as u8;
        Color { r: l, g: l, b: l }
    }
}

/// A command of a path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCmd {
    MoveTo(Point),
    LineTo(Point),
    CubicTo(Point, Point, Point),
    Close,
}

/// A path: lines and cubic Bézier curves.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Path {
    pub cmds: Vec<PathCmd>,
}

/// The control distance of a cubic Bézier approximating a quarter circle of radius 1.
const KAPPA: f32 = 0.552_284_8;

impl Path {
    pub fn new() -> Self {
        Path::default()
    }
    pub fn move_to(&mut self, p: Point) -> &mut Self {
        self.cmds.push(PathCmd::MoveTo(p));
        self
    }
    pub fn line_to(&mut self, p: Point) -> &mut Self {
        self.cmds.push(PathCmd::LineTo(p));
        self
    }
    pub fn cubic_to(&mut self, c1: Point, c2: Point, p: Point) -> &mut Self {
        self.cmds.push(PathCmd::CubicTo(c1, c2, p));
        self
    }
    pub fn close(&mut self) -> &mut Self {
        self.cmds.push(PathCmd::Close);
        self
    }

    /// The last point of the path.
    pub fn current(&self) -> Option<Point> {
        self.cmds.iter().rev().find_map(|c| match *c {
            PathCmd::MoveTo(p) | PathCmd::LineTo(p) | PathCmd::CubicTo(_, _, p) => Some(p),
            PathCmd::Close => None,
        })
    }

    /// An arc of the circle of `center` and `radius` from angle `start` to `end` (radians, clockwise on the page as y points down), in cubic segments of at most a quarter turn. Starts with a line to the arc's start when the path has a current point, with a move otherwise.
    pub fn arc(&mut self, center: Point, radius: f32, start: f32, end: f32) -> &mut Self {
        let at = |a: f32| Point::new(center.x + radius * a.cos(), center.y + radius * a.sin());
        if self.current().is_some() {
            self.line_to(at(start));
        } else {
            self.move_to(at(start));
        }
        let sweep = end - start;
        let n = (sweep.abs() / FRAC_PI_2).ceil().max(1.0) as usize;
        let step = sweep / n as f32;
        let k = 4.0 / 3.0 * (step / 4.0).tan() * radius;
        for i in 0..n {
            let a0 = start + step * i as f32;
            let a1 = a0 + step;
            let (p0, p1) = (at(a0), at(a1));
            let c1 = Point::new(p0.x - k * a0.sin(), p0.y + k * a0.cos());
            let c2 = Point::new(p1.x + k * a1.sin(), p1.y - k * a1.cos());
            self.cubic_to(c1, c2, p1);
        }
        self
    }

    /// A rectangle.
    pub fn rect(r: Rect) -> Path {
        let mut p = Path::new();
        p.move_to(Point::new(r.x, r.y))
            .line_to(Point::new(r.right(), r.y))
            .line_to(Point::new(r.right(), r.bottom()))
            .line_to(Point::new(r.x, r.bottom()))
            .close();
        p
    }

    /// A rectangle with rounded corners, the radius limited to half the shorter side.
    pub fn rounded_rect(r: Rect, radius: f32) -> Path {
        let rad = radius.min(r.width / 2.0).min(r.height / 2.0).max(0.0);
        if rad <= 0.0 {
            return Path::rect(r);
        }
        let k = rad * KAPPA;
        let (l, t, ri, b) = (r.x, r.y, r.right(), r.bottom());
        let mut p = Path::new();
        p.move_to(Point::new(l + rad, t))
            .line_to(Point::new(ri - rad, t))
            .cubic_to(
                Point::new(ri - rad + k, t),
                Point::new(ri, t + rad - k),
                Point::new(ri, t + rad),
            )
            .line_to(Point::new(ri, b - rad))
            .cubic_to(
                Point::new(ri, b - rad + k),
                Point::new(ri - rad + k, b),
                Point::new(ri - rad, b),
            )
            .line_to(Point::new(l + rad, b))
            .cubic_to(
                Point::new(l + rad - k, b),
                Point::new(l, b - rad + k),
                Point::new(l, b - rad),
            )
            .line_to(Point::new(l, t + rad))
            .cubic_to(
                Point::new(l, t + rad - k),
                Point::new(l + rad - k, t),
                Point::new(l + rad, t),
            )
            .close();
        p
    }

    /// An ellipse inscribed in `r`.
    pub fn ellipse(r: Rect) -> Path {
        let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
        let (rx, ry) = (r.width / 2.0, r.height / 2.0);
        let (kx, ky) = (rx * KAPPA, ry * KAPPA);
        let mut p = Path::new();
        p.move_to(Point::new(cx + rx, cy))
            .cubic_to(
                Point::new(cx + rx, cy + ky),
                Point::new(cx + kx, cy + ry),
                Point::new(cx, cy + ry),
            )
            .cubic_to(
                Point::new(cx - kx, cy + ry),
                Point::new(cx - rx, cy + ky),
                Point::new(cx - rx, cy),
            )
            .cubic_to(
                Point::new(cx - rx, cy - ky),
                Point::new(cx - kx, cy - ry),
                Point::new(cx, cy - ry),
            )
            .cubic_to(
                Point::new(cx + kx, cy - ry),
                Point::new(cx + rx, cy - ky),
                Point::new(cx + rx, cy),
            )
            .close();
        p
    }

    /// The bounding box of the path's points (control points included).
    pub fn bounds(&self) -> Option<Rect> {
        let mut pts = self.cmds.iter().flat_map(|c| match *c {
            PathCmd::MoveTo(p) | PathCmd::LineTo(p) => vec![p],
            PathCmd::CubicTo(a, b, p) => vec![a, b, p],
            PathCmd::Close => vec![],
        });
        let first = pts.next()?;
        let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
        for p in pts {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
    }
}

/// How a path is filled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fill {
    pub color: Color,
    /// Between 0 and 1.
    pub opacity: f32,
}

impl Fill {
    pub const fn solid(color: Color) -> Self {
        Fill {
            color,
            opacity: 1.0,
        }
    }
}

/// How a path is stroked.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub color: Color,
    /// In millimetres.
    pub width: f32,
    /// Dash and gap lengths in millimetres; empty for a solid line.
    pub dash: Vec<f32>,
    pub opacity: f32,
}

impl Stroke {
    pub fn solid(color: Color, width: f32) -> Self {
        Stroke {
            color,
            width,
            dash: Vec::new(),
            opacity: 1.0,
        }
    }
    pub fn dashed(color: Color, width: f32, dash: &[f32]) -> Self {
        Stroke {
            dash: dash.to_vec(),
            ..Stroke::solid(color, width)
        }
    }
}

/// A line of shaped text, its baseline starting at `origin` (the left end, whatever the direction).
#[derive(Debug, Clone, PartialEq)]
pub struct TextRun {
    pub origin: Point,
    pub shaped: ShapedText,
    pub color: Color,
    /// Where a click on the text goes, in a PDF; the SVG ignores it.
    pub link: Option<Link>,
}

/// Where a click on a text goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// An address of the document's list of addresses, by its index (`pdf::write_linked`).
    Url(usize),
    /// A page of the document, by its index.
    Page(usize),
}

/// How a text line is placed on its anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}

impl TextRun {
    /// A run whose baseline passes through `anchor`, aligned on it.
    pub fn at(anchor: Point, shaped: ShapedText, color: Color, align: Align) -> Self {
        let w = shaped.width();
        let x = match align {
            Align::Start => anchor.x,
            Align::Center => anchor.x - w / 2.0,
            Align::End => anchor.x - w,
        };
        TextRun {
            origin: Point::new(x, anchor.y),
            shaped,
            color,
            link: None,
        }
    }

    /// The box from the ascent to the descent of the line.
    pub fn bounds(&self) -> Rect {
        let m = self.shaped.metrics();
        Rect::new(
            self.origin.x,
            self.origin.y - m.ascent,
            self.shaped.width(),
            m.ascent + m.descent,
        )
    }
}

/// The encoding of an image's bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Gif,
    Webp,
}

impl ImageFormat {
    /// The format of an image file, from its first bytes.
    pub fn sniff(data: &[u8]) -> Option<ImageFormat> {
        if data.starts_with(b"\x89PNG") {
            Some(ImageFormat::Png)
        } else if data.starts_with(&[0xff, 0xd8]) {
            Some(ImageFormat::Jpeg)
        } else if data.starts_with(b"GIF8") {
            Some(ImageFormat::Gif)
        } else if data.len() > 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
            Some(ImageFormat::Webp)
        } else {
            None
        }
    }

    /// The MIME type, for SVG.
    pub fn mime(self) -> &'static str {
        match self {
            ImageFormat::Png => "image/png",
            ImageFormat::Jpeg => "image/jpeg",
            ImageFormat::Gif => "image/gif",
            ImageFormat::Webp => "image/webp",
        }
    }
}

/// An image file's bytes, shared between the scenes and pages that draw it.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub data: std::sync::Arc<Vec<u8>>,
    pub format: ImageFormat,
    /// The part of the image to show, as Gramps keeps the region of a media reference: left, top, right and bottom, in percent of the width and height; the whole image when `None`.
    pub region: Option<[i32; 4]>,
}

impl Image {
    /// The width and height in pixels, `None` when the image does not decode.
    pub fn pixel_size(&self) -> Option<(u32, u32)> {
        let data = krilla::Data::from(self.data.clone());
        let image = match self.format {
            ImageFormat::Png => krilla::image::Image::from_png(data, false),
            ImageFormat::Jpeg => krilla::image::Image::from_jpeg(data, false),
            ImageFormat::Gif => krilla::image::Image::from_gif(data, false),
            ImageFormat::Webp => krilla::image::Image::from_webp(data, false),
        };
        image.ok().map(|i| i.size())
    }

    /// An image from a file's bytes; `None` when the format is not one Saga draws.
    pub fn new(data: Vec<u8>) -> Option<Image> {
        let format = ImageFormat::sniff(&data)?;
        Some(Image {
            data: std::sync::Arc::new(data),
            format,
            region: None,
        })
    }
}

/// An element of a scene.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Path {
        path: Path,
        fill: Option<Fill>,
        stroke: Option<Stroke>,
    },
    Text(TextRun),
    /// A raster image (a person's photograph) drawn into `rect`, stretched to it.
    Image {
        rect: Rect,
        image: Image,
    },
    /// Items kept together, with a stable id (a person, a link) and an optional rotation about a point (degrees, clockwise), for the fan chart's text.
    Group {
        id: Option<String>,
        rotate: Option<(f32, Point)>,
        items: Vec<Item>,
    },
    /// Items drawn only inside `clip` (a portrait in a medallion).
    Clip {
        clip: Path,
        items: Vec<Item>,
    },
}

impl Item {
    pub fn fill(path: Path, fill: Fill) -> Item {
        Item::Path {
            path,
            fill: Some(fill),
            stroke: None,
        }
    }
    pub fn stroke(path: Path, stroke: Stroke) -> Item {
        Item::Path {
            path,
            fill: None,
            stroke: Some(stroke),
        }
    }

    /// A group named `id`; an empty id names nothing.
    pub fn group(id: impl Into<String>, items: Vec<Item>) -> Item {
        let id = id.into();
        Item::Group {
            id: (!id.is_empty()).then_some(id),
            rotate: None,
            items,
        }
    }

    /// The bounding box of the item, strokes included; rotated groups are bounded by their unrotated content grown to cover any rotation.
    pub fn bounds(&self) -> Option<Rect> {
        match self {
            Item::Path { path, stroke, .. } => {
                let b = path.bounds()?;
                Some(stroke.as_ref().map_or(b, |s| b.inflate(s.width / 2.0)))
            }
            Item::Text(run) => Some(run.bounds()),
            Item::Image { rect, .. } => Some(*rect),
            Item::Clip { clip, .. } => clip.bounds(),
            Item::Group { rotate, items, .. } => {
                let b = items
                    .iter()
                    .filter_map(Item::bounds)
                    .reduce(|a, b| a.union(&b))?;
                match rotate {
                    None => Some(b),
                    Some((_, c)) => {
                        let corners = [
                            (b.x, b.y),
                            (b.right(), b.y),
                            (b.x, b.bottom()),
                            (b.right(), b.bottom()),
                        ];
                        let r = corners
                            .iter()
                            .map(|(x, y)| ((x - c.x).powi(2) + (y - c.y).powi(2)).sqrt())
                            .fold(0.0, f32::max);
                        Some(Rect::new(c.x - r, c.y - r, 2.0 * r, 2.0 * r))
                    }
                }
            }
        }
    }
}

/// A scene: its size and its items, drawn in order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    pub width: f32,
    pub height: f32,
    pub items: Vec<Item>,
}

impl Scene {
    pub fn new(width: f32, height: f32) -> Self {
        Scene {
            width,
            height,
            items: Vec::new(),
        }
    }

    pub fn push(&mut self, item: Item) {
        self.items.push(item);
    }

    /// The bounding box of every item.
    pub fn content_bounds(&self) -> Option<Rect> {
        self.items
            .iter()
            .filter_map(Item::bounds)
            .reduce(|a, b| a.union(&b))
    }

    /// Move every item so that the content starts at `margin` from the top left, and size the scene to the content plus `margin` on every side.
    pub fn fit_to_content(&mut self, margin: f32) {
        let Some(b) = self.content_bounds() else {
            return;
        };
        let (dx, dy) = (margin - b.x, margin - b.y);
        for item in &mut self.items {
            translate(item, dx, dy);
        }
        self.width = b.width + 2.0 * margin;
        self.height = b.height + 2.0 * margin;
    }
}

fn translate_point(p: &mut Point, dx: f32, dy: f32) {
    p.x += dx;
    p.y += dy;
}

/// Move an item by `(dx, dy)`.
pub fn translate(item: &mut Item, dx: f32, dy: f32) {
    match item {
        Item::Path { path, .. } => {
            for cmd in &mut path.cmds {
                match cmd {
                    PathCmd::MoveTo(p) | PathCmd::LineTo(p) => translate_point(p, dx, dy),
                    PathCmd::CubicTo(a, b, p) => {
                        translate_point(a, dx, dy);
                        translate_point(b, dx, dy);
                        translate_point(p, dx, dy);
                    }
                    PathCmd::Close => {}
                }
            }
        }
        Item::Text(run) => translate_point(&mut run.origin, dx, dy),
        Item::Image { rect, .. } => {
            rect.x += dx;
            rect.y += dy;
        }
        Item::Group { rotate, items, .. } => {
            if let Some((_, c)) = rotate {
                translate_point(c, dx, dy);
            }
            for i in items {
                translate(i, dx, dy);
            }
        }
        Item::Clip { clip, items } => {
            let mut path = Item::stroke(std::mem::take(clip), Stroke::solid(Color::BLACK, 0.0));
            translate(&mut path, dx, dy);
            if let Item::Path { path, .. } = path {
                *clip = path;
            }
            for i in items {
                translate(i, dx, dy);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_ends_on_the_circle() {
        let mut p = Path::new();
        p.arc(Point::new(10.0, 10.0), 5.0, 0.0, std::f32::consts::PI);
        let end = p.current().unwrap();
        assert!(
            (end.x - 5.0).abs() < 1e-4 && (end.y - 10.0).abs() < 1e-4,
            "{end:?}"
        );
        assert_eq!(p.cmds.len(), 3);
    }

    #[test]
    fn fit_to_content_moves_items() {
        let mut s = Scene::new(0.0, 0.0);
        s.push(Item::fill(
            Path::rect(Rect::new(30.0, 40.0, 10.0, 5.0)),
            Fill::solid(Color::BLACK),
        ));
        s.fit_to_content(2.0);
        assert_eq!((s.width, s.height), (14.0, 9.0));
        assert_eq!(s.content_bounds(), Some(Rect::new(2.0, 2.0, 10.0, 5.0)));
    }

    #[test]
    fn colours() {
        assert_eq!(Color::hex(0x0f6a62).to_hex(), "#0f6a62");
        assert_eq!(Color::hex(0x000000).tint(1.0), Color::WHITE);
    }
}
