//! The SVG writer, one document per page, written by hand.
//!
//! Output is deterministic: numbers have at most three decimals, and groups keep their ids (a person, a link). Text is written as `<text>` naming the fonts, or as glyph outlines so the file looks the same where Inter and Poppins are not installed.

use std::fmt::Write;

use crate::page::{Page, Transform};
use crate::scene::{Color, Fill, Item, Path, PathCmd, Stroke, TextRun};
use crate::text::{OutlineCmd, glyph_outline};

/// How the SVG writer draws text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SvgOptions {
    /// Glyph outlines instead of `<text>`.
    pub text_as_outlines: bool,
}

/// A number with at most three decimals, without trailing zeros.
pub fn num(x: f32) -> String {
    let mut s = format!("{x:.3}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" { "0".to_owned() } else { s }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// The `d` attribute of a path.
pub fn path_data(path: &Path) -> String {
    let mut d = String::new();
    for cmd in &path.cmds {
        if !d.is_empty() {
            d.push(' ');
        }
        match *cmd {
            PathCmd::MoveTo(p) => {
                let _ = write!(d, "M{} {}", num(p.x), num(p.y));
            }
            PathCmd::LineTo(p) => {
                let _ = write!(d, "L{} {}", num(p.x), num(p.y));
            }
            PathCmd::CubicTo(a, b, p) => {
                let _ = write!(
                    d,
                    "C{} {} {} {} {} {}",
                    num(a.x),
                    num(a.y),
                    num(b.x),
                    num(b.y),
                    num(p.x),
                    num(p.y)
                );
            }
            PathCmd::Close => d.push('Z'),
        }
    }
    d
}

fn paint_attrs(fill: Option<&Fill>, stroke: Option<&Stroke>) -> String {
    let mut a = String::new();
    match fill {
        Some(f) => {
            let _ = write!(a, " fill=\"{}\"", f.color.to_hex());
            if f.opacity < 1.0 {
                let _ = write!(a, " fill-opacity=\"{}\"", num(f.opacity));
            }
        }
        None => a.push_str(" fill=\"none\""),
    }
    if let Some(s) = stroke {
        let _ = write!(
            a,
            " stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"",
            s.color.to_hex(),
            num(s.width)
        );
        if !s.dash.is_empty() {
            let dash: Vec<String> = s.dash.iter().map(|d| num(*d)).collect();
            let _ = write!(a, " stroke-dasharray=\"{}\"", dash.join(" "));
        }
        if s.opacity < 1.0 {
            let _ = write!(a, " stroke-opacity=\"{}\"", num(s.opacity));
        }
    }
    a
}

fn color_attr(c: Color) -> String {
    c.to_hex()
}

fn write_text(out: &mut String, run: &TextRun, options: SvgOptions, indent: &str) {
    let s = &run.shaped;
    if options.text_as_outlines {
        let size = s.size_mm();
        let mut d = String::new();
        let mut pen = run.origin.x;
        for g in &s.glyphs {
            let gx = pen + g.x_offset * size;
            let gy = run.origin.y - g.y_offset * size;
            let at = |x: f32, y: f32| (num(gx + x * size), num(gy - y * size));
            for cmd in glyph_outline(g.font, g.id) {
                if !d.is_empty() {
                    d.push(' ');
                }
                match cmd {
                    OutlineCmd::MoveTo(x, y) => {
                        let (x, y) = at(x, y);
                        let _ = write!(d, "M{x} {y}");
                    }
                    OutlineCmd::LineTo(x, y) => {
                        let (x, y) = at(x, y);
                        let _ = write!(d, "L{x} {y}");
                    }
                    OutlineCmd::QuadTo(x1, y1, x, y) => {
                        let (x1, y1) = at(x1, y1);
                        let (x, y) = at(x, y);
                        let _ = write!(d, "Q{x1} {y1} {x} {y}");
                    }
                    OutlineCmd::CubicTo(x1, y1, x2, y2, x, y) => {
                        let (x1, y1) = at(x1, y1);
                        let (x2, y2) = at(x2, y2);
                        let (x, y) = at(x, y);
                        let _ = write!(d, "C{x1} {y1} {x2} {y2} {x} {y}");
                    }
                    OutlineCmd::Close => d.push('Z'),
                }
            }
            pen += g.x_advance * size;
        }
        let _ = writeln!(
            out,
            "{indent}<path d=\"{d}\" fill=\"{}\"><title>{}</title></path>",
            color_attr(run.color),
            escape(&s.text)
        );
    } else {
        // The line's family, then the fallbacks its glyphs use.
        let mut families = s.font.family().to_owned();
        for &f in s.font.fallbacks() {
            if f.family() != s.font.family() && s.glyphs.iter().any(|g| g.font == f) {
                families.push_str(", ");
                families.push_str(f.family());
            }
        }
        let italic = if s.font.italic() {
            " font-style=\"italic\""
        } else {
            ""
        };
        let (x, dir) = if s.rtl {
            (run.origin.x + s.width(), " direction=\"rtl\"")
        } else {
            (run.origin.x, "")
        };
        let _ = writeln!(
            out,
            "{indent}<text x=\"{}\" y=\"{}\" font-family=\"{}\" font-weight=\"{}\"{italic} font-size=\"{}\" fill=\"{}\"{dir}>{}</text>",
            num(x),
            num(run.origin.y),
            families,
            s.font.weight(),
            num(s.size_mm()),
            color_attr(run.color),
            escape(&s.text)
        );
    }
}

/// Standard base64, for images embedded in SVG.
fn base64(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> shift) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn write_item(out: &mut String, item: &Item, options: SvgOptions, depth: usize, clips: &mut usize) {
    let indent = "  ".repeat(depth);
    match item {
        Item::Path { path, fill, stroke } => {
            let _ = writeln!(
                out,
                "{indent}<path d=\"{}\"{}/>",
                path_data(path),
                paint_attrs(fill.as_ref(), stroke.as_ref())
            );
        }
        Item::Text(run) => write_text(out, run, options, &indent),
        Item::Image { rect, image } => {
            let _ = writeln!(
                out,
                "{indent}<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" preserveAspectRatio=\"none\" href=\"data:{};base64,{}\"/>",
                num(rect.x),
                num(rect.y),
                num(rect.width),
                num(rect.height),
                image.format.mime(),
                base64(&image.data)
            );
        }
        Item::Clip { clip, items } => {
            *clips += 1;
            let n = *clips;
            let _ = writeln!(
                out,
                "{indent}<clipPath id=\"item-clip{n}\"><path d=\"{}\"/></clipPath>",
                path_data(clip)
            );
            let _ = writeln!(out, "{indent}<g clip-path=\"url(#item-clip{n})\">");
            for i in items {
                write_item(out, i, options, depth + 1, clips);
            }
            let _ = writeln!(out, "{indent}</g>");
        }
        Item::Group { id, rotate, items } => {
            let mut attrs = String::new();
            if let Some(id) = id {
                let _ = write!(attrs, " id=\"{}\"", escape(id));
            }
            if let Some((angle, c)) = rotate {
                let _ = write!(
                    attrs,
                    " transform=\"rotate({} {} {})\"",
                    num(*angle),
                    num(c.x),
                    num(c.y)
                );
            }
            let _ = writeln!(out, "{indent}<g{attrs}>");
            for i in items {
                write_item(out, i, options, depth + 1, clips);
            }
            let _ = writeln!(out, "{indent}</g>");
        }
    }
}

fn transform_attr(t: &Transform) -> String {
    format!(
        "matrix({} 0 0 {} {} {})",
        num(t.scale),
        num(t.scale),
        num(t.tx),
        num(t.ty)
    )
}

/// One page as an SVG document, sized in millimetres.
pub fn write(page: &Page, options: SvgOptions) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">",
        w = num(page.width),
        h = num(page.height)
    );
    let clips: Vec<_> = page
        .layers
        .iter()
        .enumerate()
        .filter_map(|(i, l)| l.clip.map(|c| (i, c)))
        .collect();
    if !clips.is_empty() {
        out.push_str("  <defs>\n");
        for (i, c) in &clips {
            let _ = writeln!(
                out,
                "    <clipPath id=\"clip{i}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath>",
                num(c.x),
                num(c.y),
                num(c.width),
                num(c.height)
            );
        }
        out.push_str("  </defs>\n");
    }
    let mut item_clips = 0;
    for (i, layer) in page.layers.iter().enumerate() {
        let clip = if layer.clip.is_some() {
            format!(" clip-path=\"url(#clip{i})\"")
        } else {
            String::new()
        };
        let _ = writeln!(out, "  <g{clip}>");
        let _ = writeln!(
            out,
            "    <g transform=\"{}\">",
            transform_attr(&layer.transform)
        );
        for item in layer.items.iter() {
            write_item(&mut out, item, options, 3, &mut item_clips);
        }
        out.push_str("    </g>\n  </g>\n");
    }
    out.push_str("</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(num(1.0), "1");
        assert_eq!(num(1.25), "1.25");
        assert_eq!(num(1.23456), "1.235");
        assert_eq!(num(-0.0001), "0");
        assert_eq!(num(100.0), "100");
    }

    #[test]
    fn italic_text_says_so() {
        use crate::scene::{Color, Point, TextRun};
        use crate::text::{FontId, shape};
        let mut out = String::new();
        for font in [FontId::InterRegular, FontId::InterItalic] {
            let run = TextRun {
                origin: Point::new(0.0, 0.0),
                shaped: shape("Lewis", font, 10.0),
                color: Color::BLACK,
                link: None,
            };
            write_text(&mut out, &run, SvgOptions::default(), "");
        }
        let lines: Vec<&str> = out.lines().collect();
        assert!(!lines[0].contains("font-style"), "{}", lines[0]);
        assert!(
            lines[1].contains("font-weight=\"400\" font-style=\"italic\""),
            "{}",
            lines[1]
        );
    }

    #[test]
    fn clipped_items_get_their_own_clip_path() {
        use crate::scene::{Path, Rect, Scene};
        let mut scene = Scene::new(10.0, 10.0);
        for _ in 0..2 {
            scene.push(Item::Clip {
                clip: Path::ellipse(Rect::new(0.0, 0.0, 4.0, 4.0)),
                items: vec![Item::fill(
                    Path::rect(Rect::new(0.0, 0.0, 9.0, 9.0)),
                    crate::scene::Fill::solid(crate::scene::Color::BLACK),
                )],
            });
        }
        let pages = crate::page::place(
            &scene,
            crate::page::Placement::Poster {
                margins: crate::page::Margins::uniform(0.0),
            },
        );
        let svg = write(&pages[0], SvgOptions::default());
        for n in [1, 2] {
            assert!(
                svg.contains(&format!("<clipPath id=\"item-clip{n}\">")),
                "{svg}"
            );
            assert!(svg.contains(&format!("<g clip-path=\"url(#item-clip{n})\">")));
        }
    }
}
