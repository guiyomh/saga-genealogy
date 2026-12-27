//! The PDF writer, through `krilla`: vector throughout, the fonts embedded as subsets, one PDF page per page.
//!
//! A text with a link (`scene::Link`) gets a link annotation over its box: an address, opened by the reader, or a page of the document. The words of a link that follow each other on a line share one annotation.
//!
//! The glyphs drawn are the ones `text::shape` measured, so the PDF shows exactly the text the layout sized.

use std::ops::Range;

use krilla::Document;
use krilla::action::LinkAction;
use krilla::annotation::{LinkAnnotation, Target};
use krilla::color::rgb;
use krilla::destination::XyzDestination;
use krilla::geom::{
    PathBuilder, Point as KPoint, Rect as KRect, Size as KSize, Transform as KTransform,
};
use krilla::image::Image as KImage;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill as KFill, FillRule, LineCap, LineJoin, Stroke as KStroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, Tag};

use crate::page::{Page, Transform};
use crate::scene::{Color, Fill, ImageFormat, Item, Link, Path, PathCmd, Rect, Stroke, TextRun};
use crate::text::{FONTS, FontId, Glyph};

/// Points in a millimetre.
const PT_PER_MM: f32 = 72.0 / 25.4;

impl krilla::text::Glyph for Glyph {
    fn glyph_id(&self) -> GlyphId {
        GlyphId::new(u32::from(self.id))
    }
    fn text_range(&self) -> Range<usize> {
        self.range.clone()
    }
    fn x_advance(&self, size: f32) -> f32 {
        self.x_advance * size
    }
    fn x_offset(&self, size: f32) -> f32 {
        self.x_offset * size
    }
    fn y_offset(&self, size: f32) -> f32 {
        self.y_offset * size
    }
    fn y_advance(&self, _size: f32) -> f32 {
        0.0
    }
    fn location(&self) -> Option<krilla::surface::Location> {
        None
    }
}

fn krilla_font(font: FontId) -> Font {
    let coords: Vec<(Tag, f32)> = font
        .variations()
        .iter()
        .map(|(tag, value)| (Tag::new(tag), *value))
        .collect();
    Font::new_variable(font.data().into(), 0, &coords).expect("an embedded font loads")
}

fn color(c: Color) -> rgb::Color {
    rgb::Color::new(c.r, c.g, c.b)
}

fn opacity(x: f32) -> NormalizedF32 {
    NormalizedF32::new(x.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE)
}

fn kpath(path: &Path) -> Option<krilla::geom::Path> {
    let mut pb = PathBuilder::new();
    for cmd in &path.cmds {
        match *cmd {
            PathCmd::MoveTo(p) => pb.move_to(p.x, p.y),
            PathCmd::LineTo(p) => pb.line_to(p.x, p.y),
            PathCmd::CubicTo(a, b, p) => pb.cubic_to(a.x, a.y, b.x, b.y, p.x, p.y),
            PathCmd::Close => pb.close(),
        }
    }
    pb.finish()
}

fn kfill(f: &Fill) -> KFill {
    KFill {
        paint: color(f.color).into(),
        opacity: opacity(f.opacity),
        rule: FillRule::NonZero,
    }
}

fn kstroke(s: &Stroke) -> KStroke {
    KStroke {
        paint: color(s.color).into(),
        width: s.width,
        miter_limit: 10.0,
        line_cap: LineCap::Butt,
        line_join: LineJoin::Round,
        opacity: opacity(s.opacity),
        dash: (!s.dash.is_empty()).then(|| StrokeDash {
            array: s.dash.clone(),
            offset: 0.0,
        }),
    }
}

struct Fonts([Font; FONTS]);

impl Fonts {
    fn new() -> Self {
        Fonts(FontId::ALL.map(krilla_font))
    }
    fn get(&self, id: FontId) -> Font {
        self.0[FontId::ALL.iter().position(|f| *f == id).unwrap_or(0)].clone()
    }
}

fn draw_text(surface: &mut Surface, run: &TextRun, fonts: &Fonts) {
    let s = &run.shaped;
    surface.set_stroke(None);
    surface.set_fill(Some(KFill {
        paint: color(run.color).into(),
        opacity: NormalizedF32::ONE,
        rule: FillRule::NonZero,
    }));
    // One drawing per run of glyphs in one font (the line's, or a fallback).
    let size = s.size_mm();
    let mut x = run.origin.x;
    for piece in s.glyphs.chunk_by(|a, b| a.font == b.font) {
        surface.draw_glyphs(
            KPoint::from_xy(x, run.origin.y),
            piece,
            fonts.get(piece[0].font),
            &s.text,
            size,
            false,
        );
        x += piece.iter().map(|g| g.x_advance).sum::<f32>() * size;
    }
}

fn draw_item(surface: &mut Surface, item: &Item, fonts: &Fonts) {
    match item {
        Item::Path { path, fill, stroke } => {
            let Some(p) = kpath(path) else { return };
            surface.set_fill(fill.as_ref().map(kfill));
            surface.set_stroke(stroke.as_ref().map(kstroke));
            surface.draw_path(&p);
        }
        Item::Text(run) => draw_text(surface, run, fonts),
        Item::Image { rect, image } => {
            let data = krilla::Data::from(image.data.clone());
            let decoded = match image.format {
                ImageFormat::Png => KImage::from_png(data, true),
                ImageFormat::Jpeg => KImage::from_jpeg(data, true),
                ImageFormat::Gif => KImage::from_gif(data, true),
                ImageFormat::Webp => KImage::from_webp(data, true),
            };
            // An image that does not decode is left out.
            if let (Ok(decoded), Some(size)) = (decoded, KSize::from_wh(rect.width, rect.height)) {
                surface.push_transform(&KTransform::from_translate(rect.x, rect.y));
                surface.draw_image(decoded, size);
                surface.pop();
            }
        }
        Item::Clip { clip, items } => {
            let Some(p) = kpath(clip) else { return };
            surface.push_clip_path(&p, &FillRule::NonZero);
            for i in items {
                draw_item(surface, i, fonts);
            }
            surface.pop();
        }
        Item::Group { rotate, items, .. } => {
            if let Some((angle, c)) = rotate {
                surface.push_transform(&KTransform::from_rotate_at(*angle, c.x, c.y));
            }
            for i in items {
                draw_item(surface, i, fonts);
            }
            if rotate.is_some() {
                surface.pop();
            }
        }
    }
}

/// The boxes of the linked texts of `items`, on the page, the words of one link side by side in one box. The text of a rotated group has no box: only text documents have links.
fn linked(items: &[Item], t: &Transform, out: &mut Vec<(Rect, Link)>) {
    for item in items {
        match item {
            Item::Text(run) => {
                let Some(link) = run.link else { continue };
                let b = run.bounds();
                let rect = Rect::new(
                    b.x * t.scale + t.tx,
                    b.y * t.scale + t.ty,
                    b.width * t.scale,
                    b.height * t.scale,
                );
                match out.last_mut() {
                    Some((last, l))
                        if *l == link
                            && (last.y - rect.y).abs() < 0.01
                            && rect.x >= last.x
                            && rect.x - last.right() < rect.height * 2.0 =>
                    {
                        *last = last.union(&rect);
                    }
                    _ => out.push((rect, link)),
                }
            }
            Item::Clip { items, .. }
            | Item::Group {
                rotate: None,
                items,
                ..
            } => linked(items, t, out),
            _ => {}
        }
    }
}

/// An address as a PDF holds it, in ASCII: the other characters, and spaces, as `%` and their bytes.
fn ascii_uri(url: &str) -> String {
    url.bytes()
        .map(|b| {
            if b.is_ascii_graphic() {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Why the pages could not be written as a PDF document.
#[derive(Debug, Clone, PartialEq)]
pub enum PdfError {
    /// A page whose width or height, in millimetres, is not a size of paper (zero, negative, not a number).
    PageSize { width: f32, height: f32 },
    /// The PDF library refused the document; the field is what it says.
    Document(String),
}

impl std::fmt::Display for PdfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PageSize { width, height } => {
                write!(f, "invalid page size {width} × {height} mm")
            }
            Self::Document(error) => f.write_str(error),
        }
    }
}

impl std::error::Error for PdfError {}

/// The pages as one PDF document.
pub fn write(pages: &[Page]) -> Result<Vec<u8>, PdfError> {
    write_linked(pages, &[])
}

/// [`write`], with the addresses `urls` that the links of the texts name (`Link::Url`). A link to an address or a page that is not there is left out.
pub fn write_linked(pages: &[Page], urls: &[String]) -> Result<Vec<u8>, PdfError> {
    let fonts = Fonts::new();
    let mut document = Document::new();
    for page in pages {
        let settings = PageSettings::from_wh(page.width * PT_PER_MM, page.height * PT_PER_MM)
            .ok_or(PdfError::PageSize {
                width: page.width,
                height: page.height,
            })?;
        let mut kpage = document.start_page_with(settings);
        let mut surface = kpage.surface();
        surface.push_transform(&KTransform::from_scale(PT_PER_MM, PT_PER_MM));
        for layer in &page.layers {
            let clipped = match layer.clip.and_then(|c: Rect| kpath(&Path::rect(c))) {
                Some(clip) => {
                    surface.push_clip_path(&clip, &FillRule::NonZero);
                    true
                }
                None => false,
            };
            let t = layer.transform;
            surface.push_transform(&KTransform::from_row(
                t.scale, 0.0, 0.0, t.scale, t.tx, t.ty,
            ));
            for item in layer.items.iter() {
                draw_item(&mut surface, item, &fonts);
            }
            surface.pop();
            if clipped {
                surface.pop();
            }
        }
        surface.pop();
        surface.finish();
        let mut links = Vec::new();
        for layer in &page.layers {
            linked(&layer.items, &layer.transform, &mut links);
        }
        for (rect, link) in links {
            let target = match link {
                Link::Url(n) => urls
                    .get(n)
                    .map(|url| Target::Action(LinkAction::new(ascii_uri(url)).into())),
                Link::Page(n) => (n < pages.len()).then(|| {
                    Target::Destination(XyzDestination::new(n, KPoint::from_xy(0.0, 0.0)).into())
                }),
            };
            let rect = KRect::from_xywh(
                rect.x * PT_PER_MM,
                rect.y * PT_PER_MM,
                rect.width * PT_PER_MM,
                rect.height * PT_PER_MM,
            );
            if let (Some(target), Some(rect)) = (target, rect) {
                kpage.add_annotation(LinkAnnotation::new(rect, target).into());
            }
        }
        kpage.finish();
    }
    document
        .finish()
        .map_err(|e| PdfError::Document(format!("{e:?}")))
}
