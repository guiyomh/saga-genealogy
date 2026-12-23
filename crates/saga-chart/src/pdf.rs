//! The PDF writer, through `krilla`: vector throughout, the fonts embedded as subsets, one PDF page per page.
//!
//! The glyphs drawn are the ones `text::shape` measured, so the PDF shows exactly the text the layout sized.

use std::ops::Range;

use krilla::Document;
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point as KPoint, Size as KSize, Transform as KTransform};
use krilla::image::Image as KImage;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill as KFill, FillRule, LineCap, LineJoin, Stroke as KStroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, Tag};

use crate::page::Page;
use crate::scene::{Color, Fill, ImageFormat, Item, Path, PathCmd, Rect, Stroke, TextRun};
use crate::text::{FontId, Glyph};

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

struct Fonts([Font; 10]);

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

/// The pages as one PDF document.
pub fn write(pages: &[Page]) -> Result<Vec<u8>, String> {
    let fonts = Fonts::new();
    let mut document = Document::new();
    for page in pages {
        let settings = PageSettings::from_wh(page.width * PT_PER_MM, page.height * PT_PER_MM)
            .ok_or_else(|| format!("invalid page size {} × {} mm", page.width, page.height))?;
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
        kpage.finish();
    }
    document.finish().map_err(|e| format!("{e:?}"))
}
