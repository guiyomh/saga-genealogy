//! The embedded fonts, shaping and measurement.
//!
//! Charts use two families, both under the SIL Open Font License 1.1 (`fonts/*-OFL.txt`): Poppins for names and titles, Inter for dates, places and other details. Inter Italic gives the italic of text documents. The themes of the books (`saga_reports::themed`) add Source Serif 4 and Archivo, under the same licence. Inter draws the characters Poppins lacks (Cyrillic, Greek), Noto Sans Hebrew and Noto Sans Arabic, under the same licence, the characters both lack, and Noto Sans Symbols and Symbols 2 the genealogical symbols Gramps writes (all but `⊛`); Chinese, Japanese and Korean have no fallback yet (`port/notes.md`, M8). Text is shaped once with `rustybuzz`; the same glyphs and advances serve the layout (what is measured) and the writers (what is printed), so a box is never too narrow for its text.
//!
//! Lengths are in millimetres, font sizes in points.

use std::ops::Range;
use std::sync::OnceLock;

use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder, Tag};
use rustybuzz::{Face, UnicodeBuffer, Variation};

/// Millimetres in a point.
pub const MM_PER_PT: f32 = 25.4 / 72.0;

pub(crate) static INTER: &[u8] = include_bytes!("../fonts/InterVariable.ttf");
pub(crate) static INTER_ITALIC: &[u8] = include_bytes!("../fonts/InterVariable-Italic.ttf");
pub(crate) static POPPINS_MEDIUM: &[u8] = include_bytes!("../fonts/Poppins-Medium.ttf");
pub(crate) static POPPINS_SEMIBOLD: &[u8] = include_bytes!("../fonts/Poppins-SemiBold.ttf");
pub(crate) static SOURCE_SERIF: &[u8] = include_bytes!("../fonts/SourceSerif4.ttf");
pub(crate) static SOURCE_SERIF_ITALIC: &[u8] = include_bytes!("../fonts/SourceSerif4-Italic.ttf");
pub(crate) static ARCHIVO: &[u8] = include_bytes!("../fonts/Archivo.ttf");
pub(crate) static NOTO_HEBREW: &[u8] = include_bytes!("../fonts/NotoSansHebrew.ttf");
pub(crate) static NOTO_ARABIC: &[u8] = include_bytes!("../fonts/NotoSansArabic.ttf");
pub(crate) static NOTO_SYMBOLS: &[u8] = include_bytes!("../fonts/NotoSansSymbols.ttf");
pub(crate) static NOTO_SYMBOLS_2: &[u8] = include_bytes!("../fonts/NotoSansSymbols2.ttf");

/// The font files the interface embeds, so that they exist once: Inter, Inter Italic, Poppins Medium and Poppins SemiBold.
pub fn interface_font_files() -> [&'static [u8]; 4] {
    [INTER, INTER_ITALIC, POPPINS_MEDIUM, POPPINS_SEMIBOLD]
}

/// A font of the charts: a family at one weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FontId {
    /// Inter at weight 400: dates, places, details.
    InterRegular,
    /// Inter at weight 600: emphasised details.
    InterSemiBold,
    /// Inter Italic at weight 400: the italic of text documents.
    InterItalic,
    /// Inter Italic at weight 600: the bold italic of text documents.
    InterSemiBoldItalic,
    /// Poppins Medium (500): names.
    PoppinsMedium,
    /// Poppins SemiBold (600): titles and emphasised names.
    PoppinsSemiBold,
    /// Noto Sans Hebrew: the fallback for Hebrew.
    NotoSansHebrew,
    /// Noto Sans Arabic: the fallback for Arabic.
    NotoSansArabic,
    /// Noto Sans Symbols: the genealogical symbols Gramps writes (`⚭`, `✝`, `♂`…).
    NotoSansSymbols,
    /// Noto Sans Symbols 2: the symbols Noto Sans Symbols lacks (`☠`, `⚬`…).
    NotoSansSymbols2,
    /// Inter at weight 500: the values of the Album theme.
    InterMedium,
    /// Source Serif 4, cut for text: the Récit theme.
    SerifText,
    /// Source Serif 4 at weight 600, cut for text: names, and what a note has in bold.
    SerifSemiBold,
    /// Source Serif 4 Italic, cut for text.
    SerifItalic,
    /// Source Serif 4, cut for large titles.
    SerifDisplay,
    /// Source Serif 4 Italic, cut for large text.
    SerifDisplayItalic,
    /// Archivo at weight 400: the Lignées theme.
    ArchivoRegular,
    /// Archivo at weight 600.
    ArchivoSemiBold,
    /// Archivo at weight 700: names.
    ArchivoBold,
    /// Archivo ExtraBold (800), narrowed to 78 %: titles and numbers.
    ArchivoTitle,
}

/// The number of fonts.
pub(crate) const FONTS: usize = 20;

impl FontId {
    pub const ALL: [FontId; FONTS] = [
        FontId::InterRegular,
        FontId::InterSemiBold,
        FontId::InterItalic,
        FontId::InterSemiBoldItalic,
        FontId::PoppinsMedium,
        FontId::PoppinsSemiBold,
        FontId::NotoSansHebrew,
        FontId::NotoSansArabic,
        FontId::NotoSansSymbols,
        FontId::NotoSansSymbols2,
        FontId::InterMedium,
        FontId::SerifText,
        FontId::SerifSemiBold,
        FontId::SerifItalic,
        FontId::SerifDisplay,
        FontId::SerifDisplayItalic,
        FontId::ArchivoRegular,
        FontId::ArchivoSemiBold,
        FontId::ArchivoBold,
        FontId::ArchivoTitle,
    ];

    /// The fonts tried, in order, for a character this font lacks: Inter for the others (Poppins has no Cyrillic or Greek), at the nearest weight, then Noto Sans Hebrew and Arabic, then Noto Sans Symbols and Symbols 2.
    pub fn fallbacks(self) -> &'static [FontId] {
        match self {
            FontId::PoppinsMedium
            | FontId::PoppinsSemiBold
            | FontId::ArchivoSemiBold
            | FontId::ArchivoBold
            | FontId::ArchivoTitle
            | FontId::SerifSemiBold => &[
                FontId::InterSemiBold,
                FontId::NotoSansHebrew,
                FontId::NotoSansArabic,
                FontId::NotoSansSymbols,
                FontId::NotoSansSymbols2,
            ],
            FontId::SerifText | FontId::SerifDisplay | FontId::ArchivoRegular => &[
                FontId::InterRegular,
                FontId::NotoSansHebrew,
                FontId::NotoSansArabic,
                FontId::NotoSansSymbols,
                FontId::NotoSansSymbols2,
            ],
            FontId::SerifItalic | FontId::SerifDisplayItalic => &[
                FontId::InterItalic,
                FontId::NotoSansHebrew,
                FontId::NotoSansArabic,
                FontId::NotoSansSymbols,
                FontId::NotoSansSymbols2,
            ],
            _ => &[
                FontId::NotoSansHebrew,
                FontId::NotoSansArabic,
                FontId::NotoSansSymbols,
                FontId::NotoSansSymbols2,
            ],
        }
    }

    /// The CSS family name, for SVG text.
    pub fn family(self) -> &'static str {
        match self {
            FontId::InterRegular
            | FontId::InterMedium
            | FontId::InterSemiBold
            | FontId::InterItalic
            | FontId::InterSemiBoldItalic => "Inter",
            FontId::SerifText
            | FontId::SerifSemiBold
            | FontId::SerifItalic
            | FontId::SerifDisplay
            | FontId::SerifDisplayItalic => "Source Serif 4",
            FontId::ArchivoRegular
            | FontId::ArchivoSemiBold
            | FontId::ArchivoBold
            | FontId::ArchivoTitle => "Archivo",
            FontId::PoppinsMedium | FontId::PoppinsSemiBold => "Poppins",
            FontId::NotoSansHebrew => "Noto Sans Hebrew",
            FontId::NotoSansArabic => "Noto Sans Arabic",
            FontId::NotoSansSymbols => "Noto Sans Symbols",
            FontId::NotoSansSymbols2 => "Noto Sans Symbols 2",
        }
    }

    /// The CSS weight, for SVG text.
    pub fn weight(self) -> u16 {
        match self {
            FontId::InterRegular
            | FontId::InterItalic
            | FontId::NotoSansHebrew
            | FontId::NotoSansArabic
            | FontId::NotoSansSymbols
            | FontId::NotoSansSymbols2
            | FontId::SerifText
            | FontId::SerifItalic
            | FontId::SerifDisplay
            | FontId::SerifDisplayItalic
            | FontId::ArchivoRegular => 400,
            FontId::PoppinsMedium | FontId::InterMedium => 500,
            FontId::InterSemiBold
            | FontId::InterSemiBoldItalic
            | FontId::PoppinsSemiBold
            | FontId::SerifSemiBold
            | FontId::ArchivoSemiBold => 600,
            FontId::ArchivoBold => 700,
            FontId::ArchivoTitle => 800,
        }
    }

    /// Whether the font is italic, for SVG text.
    pub fn italic(self) -> bool {
        matches!(
            self,
            FontId::InterItalic
                | FontId::InterSemiBoldItalic
                | FontId::SerifItalic
                | FontId::SerifDisplayItalic
        )
    }

    /// The font file.
    pub(crate) fn data(self) -> &'static [u8] {
        match self {
            FontId::InterRegular | FontId::InterMedium | FontId::InterSemiBold => INTER,
            FontId::SerifText | FontId::SerifSemiBold | FontId::SerifDisplay => SOURCE_SERIF,
            FontId::SerifItalic | FontId::SerifDisplayItalic => SOURCE_SERIF_ITALIC,
            FontId::ArchivoRegular
            | FontId::ArchivoSemiBold
            | FontId::ArchivoBold
            | FontId::ArchivoTitle => ARCHIVO,
            FontId::InterItalic | FontId::InterSemiBoldItalic => INTER_ITALIC,
            FontId::PoppinsMedium => POPPINS_MEDIUM,
            FontId::PoppinsSemiBold => POPPINS_SEMIBOLD,
            FontId::NotoSansHebrew => NOTO_HEBREW,
            FontId::NotoSansArabic => NOTO_ARABIC,
            FontId::NotoSansSymbols => NOTO_SYMBOLS,
            FontId::NotoSansSymbols2 => NOTO_SYMBOLS_2,
        }
    }

    /// The variation coordinates of a variable font (weight, width and optical size).
    pub(crate) fn variations(self) -> &'static [(&'static [u8; 4], f32)] {
        match self {
            FontId::InterRegular | FontId::InterItalic => &[(b"wght", 400.0)],
            FontId::InterSemiBold | FontId::InterSemiBoldItalic => &[(b"wght", 600.0)],
            FontId::InterMedium => &[(b"wght", 500.0)],
            FontId::SerifText | FontId::SerifItalic => &[(b"wght", 400.0), (b"opsz", 13.0)],
            FontId::SerifSemiBold => &[(b"wght", 600.0), (b"opsz", 13.0)],
            FontId::SerifDisplay | FontId::SerifDisplayItalic => {
                &[(b"wght", 400.0), (b"opsz", 40.0)]
            }
            FontId::ArchivoRegular => &[(b"wght", 400.0), (b"wdth", 100.0)],
            FontId::ArchivoSemiBold => &[(b"wght", 600.0), (b"wdth", 100.0)],
            FontId::ArchivoBold => &[(b"wght", 700.0), (b"wdth", 100.0)],
            FontId::ArchivoTitle => &[(b"wght", 800.0), (b"wdth", 78.0)],
            FontId::NotoSansSymbols => &[(b"wght", 400.0)],
            FontId::PoppinsMedium
            | FontId::PoppinsSemiBold
            | FontId::NotoSansHebrew
            | FontId::NotoSansArabic
            | FontId::NotoSansSymbols2 => &[],
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

fn faces() -> &'static [Face<'static>; FONTS] {
    static FACES: OnceLock<[Face<'static>; FONTS]> = OnceLock::new();
    FACES.get_or_init(|| {
        FontId::ALL.map(|id| {
            let mut face = Face::from_slice(id.data(), 0).expect("an embedded font parses");
            let variations: Vec<Variation> = id
                .variations()
                .iter()
                .map(|(tag, value)| Variation {
                    tag: Tag::from_bytes(tag),
                    value: *value,
                })
                .collect();
            if !variations.is_empty() {
                face.set_variations(&variations);
            }
            face
        })
    })
}

fn face(font: FontId) -> &'static Face<'static> {
    &faces()[font.index()]
}

/// The vertical metrics of a font at a size, in millimetres: `ascent` above the baseline, `descent` below it (positive), `line_height` from one baseline to the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub ascent: f32,
    pub descent: f32,
    pub line_height: f32,
}

/// The vertical metrics of `font` at `size_pt`.
pub fn metrics(font: FontId, size_pt: f32) -> Metrics {
    let face = face(font);
    let scale = size_pt * MM_PER_PT / face.units_per_em() as f32;
    let ascent = f32::from(face.ascender()) * scale;
    let descent = -f32::from(face.descender()) * scale;
    let gap = f32::from(face.line_gap()) * scale;
    Metrics {
        ascent,
        descent,
        line_height: ascent + descent + gap,
    }
}

/// A shaped glyph. Advances and offsets are in ems (font units divided by units per em).
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    /// The font of the glyph: the line's, or a fallback.
    pub font: FontId,
    pub id: u16,
    /// The bytes of the text the glyph's cluster covers.
    pub range: Range<usize>,
    pub x_advance: f32,
    pub x_offset: f32,
    pub y_offset: f32,
}

/// A line of text shaped at one size, in its font and the fallbacks the characters need.
#[derive(Debug, Clone, PartialEq)]
pub struct ShapedText {
    pub text: String,
    /// The font asked for, which gives the line's metrics.
    pub font: FontId,
    pub size_pt: f32,
    /// In visual order, left to right.
    pub glyphs: Vec<Glyph>,
    /// Whether the text runs right to left (Hebrew, Arabic).
    pub rtl: bool,
}

impl ShapedText {
    /// The font size in millimetres.
    pub fn size_mm(&self) -> f32 {
        self.size_pt * MM_PER_PT
    }

    /// The advance width of the line, in millimetres.
    pub fn width(&self) -> f32 {
        self.glyphs.iter().map(|g| g.x_advance).sum::<f32>() * self.size_mm()
    }

    /// The vertical metrics of the line's font and size.
    pub fn metrics(&self) -> Metrics {
        metrics(self.font, self.size_pt)
    }

    /// The same glyphs at another size.
    pub fn resized(&self, size_pt: f32) -> ShapedText {
        ShapedText {
            size_pt,
            ..self.clone()
        }
    }
}

/// Whether `font` has a glyph for `c`.
pub fn covers(font: FontId, c: char) -> bool {
    face(font).glyph_index(c).is_some()
}

/// The font for a character: `font` if it has it (or if no fallback has it), else the first fallback that has it. Spaces, marks and other characters every font may lack stay with the run they are in (`None`).
fn font_of(font: FontId, c: char) -> Option<FontId> {
    if c.is_whitespace() || c.is_control() || covers(font, c) {
        return if c.is_alphanumeric() {
            Some(font)
        } else {
            None
        };
    }
    Some(
        font.fallbacks()
            .iter()
            .copied()
            .find(|f| covers(*f, c))
            .unwrap_or(font),
    )
}

/// Shape `text[range]` in one font; glyph ranges are bytes of `text`.
fn shape_run(text: &str, range: Range<usize>, font: FontId) -> (Vec<Glyph>, bool) {
    let face = face(font);
    let piece = &text[range.clone()];
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(piece);
    buffer.guess_segment_properties();
    let rtl = buffer.direction() == rustybuzz::Direction::RightToLeft;
    let output = rustybuzz::shape(face, &[], buffer);
    let upem = face.units_per_em() as f32;
    let infos = output.glyph_infos();
    let positions = output.glyph_positions();
    // The end of each cluster: the next cluster start in text order.
    let mut starts: Vec<usize> = infos.iter().map(|i| i.cluster as usize).collect();
    starts.sort_unstable();
    starts.dedup();
    let end_of = |start: usize| {
        let i = starts.partition_point(|&s| s <= start);
        starts.get(i).copied().unwrap_or(piece.len())
    };
    let glyphs = infos
        .iter()
        .zip(positions)
        .map(|(info, pos)| {
            let start = info.cluster as usize;
            Glyph {
                font,
                id: u16::try_from(info.glyph_id).unwrap_or(0),
                range: range.start + start..range.start + end_of(start),
                x_advance: pos.x_advance as f32 / upem,
                x_offset: pos.x_offset as f32 / upem,
                y_offset: pos.y_offset as f32 / upem,
            }
        })
        .collect();
    (glyphs, rtl)
}

/// Shape a line of text. The direction and script are guessed from the text, so a Hebrew or Arabic name runs right to left. Characters `font` lacks are shaped in a fallback font: the line is cut into runs of one font, each shaped alone, and the runs are laid right to left when the line's first strong character is. Full bidirectional layout is not done.
pub fn shape(text: &str, font: FontId, size_pt: f32) -> ShapedText {
    // Runs of one font, in text order; characters with no font of their own join the run they are in.
    let mut runs: Vec<(Range<usize>, FontId)> = Vec::new();
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        let f = font_of(font, c);
        // A neutral character stays in the current run if its font has it.
        let f = match (runs.last(), f) {
            (Some(last), None) if c.is_whitespace() || covers(last.1, c) => last.1,
            (_, None) => font
                .fallbacks()
                .iter()
                .copied()
                .find(|f| !covers(font, c) && covers(*f, c))
                .unwrap_or(font),
            (_, Some(f)) => f,
        };
        match runs.last_mut() {
            Some(last) if last.1 == f => last.0.end = end,
            _ => runs.push((i..end, f)),
        }
    }
    let mut shaped: Vec<(Vec<Glyph>, bool)> = runs
        .iter()
        .map(|(range, f)| shape_run(text, range.clone(), *f))
        .collect();
    let rtl = shaped.first().is_some_and(|(_, rtl)| *rtl);
    if rtl {
        shaped.reverse();
    }
    let glyphs = shaped.into_iter().flat_map(|(g, _)| g).collect();
    ShapedText {
        text: text.to_owned(),
        font,
        size_pt,
        glyphs,
        rtl,
    }
}

/// The advance width of `text` in `font` at `size_pt`, in millimetres.
pub fn width(text: &str, font: FontId, size_pt: f32) -> f32 {
    shape(text, font, size_pt).width()
}

/// Break `text` into lines no wider than `max_width` (millimetres), at spaces, greedily. A word wider than the box stays whole on its own line. Explicit line breaks are kept.
pub fn wrap(text: &str, font: FontId, size_pt: f32, max_width: f32) -> Vec<String> {
    let space = width(" ", font, size_pt);
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        let mut line_width = 0.0;
        for word in paragraph.split(' ').filter(|w| !w.is_empty()) {
            let w = width(word, font, size_pt);
            if line.is_empty() {
                line = word.to_owned();
                line_width = w;
            } else if line_width + space + w <= max_width + 1e-4 {
                line.push(' ');
                line.push_str(word);
                line_width += space + w;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_owned();
                line_width = w;
            }
        }
        lines.push(line);
    }
    lines
}

/// The largest size, at most `max_pt` and at least `min_pt`, at which `text` fits in `max_width` millimetres: shaping scales linearly with the size, so it is computed, not searched (the fan chart's shrinking text, Gramps' `get_optimized_font_size`).
pub fn fit_size(text: &str, font: FontId, max_pt: f32, min_pt: f32, max_width: f32) -> f32 {
    let at_one = width(text, font, 1.0);
    if at_one <= 0.0 {
        return max_pt;
    }
    (max_width / at_one).clamp(min_pt, max_pt)
}

/// A glyph outline as path commands, for text drawn as outlines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutlineCmd {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

struct Collect(Vec<OutlineCmd>);

impl OutlineBuilder for Collect {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(OutlineCmd::MoveTo(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(OutlineCmd::LineTo(x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.push(OutlineCmd::QuadTo(x1, y1, x, y));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.push(OutlineCmd::CubicTo(x1, y1, x2, y2, x, y));
    }
    fn close(&mut self) {
        self.0.push(OutlineCmd::Close);
    }
}

/// The outline of a glyph in ems, y up as in the font.
pub fn glyph_outline(font: FontId, glyph: u16) -> Vec<OutlineCmd> {
    let face = face(font);
    let upem = face.units_per_em() as f32;
    let mut collect = Collect(Vec::new());
    face.outline_glyph(GlyphId(glyph), &mut collect);
    collect
        .0
        .into_iter()
        .map(|c| match c {
            OutlineCmd::MoveTo(x, y) => OutlineCmd::MoveTo(x / upem, y / upem),
            OutlineCmd::LineTo(x, y) => OutlineCmd::LineTo(x / upem, y / upem),
            OutlineCmd::QuadTo(a, b, x, y) => {
                OutlineCmd::QuadTo(a / upem, b / upem, x / upem, y / upem)
            }
            OutlineCmd::CubicTo(a, b, c, d, x, y) => {
                OutlineCmd::CubicTo(a / upem, b / upem, c / upem, d / upem, x / upem, y / upem)
            }
            OutlineCmd::Close => OutlineCmd::Close,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn width_scales_with_size() {
        let a = width("Lewis Anderson", FontId::PoppinsMedium, 10.0);
        let b = width("Lewis Anderson", FontId::PoppinsMedium, 20.0);
        assert!(a > 10.0 && a < 40.0, "{a}");
        assert!((b - 2.0 * a).abs() < 1e-3);
    }

    #[test]
    fn inter_weights_differ() {
        let regular = width("Washington", FontId::InterRegular, 10.0);
        let semibold = width("Washington", FontId::InterSemiBold, 10.0);
        assert!(semibold > regular, "{regular} {semibold}");
    }

    #[test]
    fn inter_italic_slants_at_both_weights() {
        for (font, weight) in [
            (FontId::InterItalic, 400),
            (FontId::InterSemiBoldItalic, 600),
        ] {
            assert!(face(font).is_italic(), "{font:?}");
            assert!(face(font).italic_angle() < 0.0, "{font:?}");
            assert_eq!(font.weight(), weight);
            assert!(font.italic());
            assert_eq!(font.family(), "Inter");
        }
        assert!(!face(FontId::InterRegular).is_italic());
        let regular = width("Washington", FontId::InterItalic, 10.0);
        let semibold = width("Washington", FontId::InterSemiBoldItalic, 10.0);
        assert!(semibold > regular, "{regular} {semibold}");
    }

    #[test]
    fn hebrew_runs_right_to_left() {
        let shaped = shape("שלום", FontId::InterRegular, 10.0);
        // Inter has no Hebrew: Noto Sans Hebrew draws it, right to left, and every byte is covered.
        assert!(shaped.rtl);
        let covered: usize = shaped.glyphs.iter().map(|g| g.range.len()).sum();
        assert_eq!(covered, "שלום".len());
        assert!(
            shaped
                .glyphs
                .iter()
                .all(|g| g.font == FontId::NotoSansHebrew && g.id != 0)
        );
    }

    #[test]
    fn arabic_and_latin_mix_fonts() {
        let shaped = shape("محمد (Mohammed)", FontId::PoppinsMedium, 10.0);
        assert!(shaped.rtl);
        assert!(
            shaped.glyphs.iter().all(|g| g.id != 0),
            "no missing glyph: {:?}",
            shaped
                .glyphs
                .iter()
                .map(|g| (g.font, g.id, &shaped.text[g.range.clone()]))
                .collect::<Vec<_>>()
        );
        assert!(
            shaped
                .glyphs
                .iter()
                .any(|g| g.font == FontId::NotoSansArabic)
        );
        assert!(
            shaped
                .glyphs
                .iter()
                .any(|g| g.font == FontId::PoppinsMedium)
        );
        // Right to left: the Arabic run comes last, on the right.
        assert_eq!(
            shaped.glyphs.last().map(|g| g.font),
            Some(FontId::NotoSansArabic)
        );
    }

    #[test]
    fn latin_text_stays_in_its_font() {
        let shaped = shape("Garner, Lewis Anderson", FontId::PoppinsMedium, 10.0);
        assert!(!shaped.rtl);
        assert!(
            shaped
                .glyphs
                .iter()
                .all(|g| g.font == FontId::PoppinsMedium)
        );
    }

    /// Every symbol of gramps/gen/utils/symbols.py but `⊛` (U+229B), which no embedded font has.
    #[test]
    fn genealogical_symbols_have_glyphs() {
        let symbols = "‡☠☥☦☧☨☩☪♀♂♰♱⚔⚢⚣⚤⚥⚦⚪⚬⚭⚮⚯⚰⚱⚲✚✝✞✠✡";
        for font in [FontId::PoppinsMedium, FontId::InterRegular] {
            for c in symbols.chars() {
                let shaped = shape(&c.to_string(), font, 10.0);
                assert!(shaped.glyphs.iter().all(|g| g.id != 0), "{c} in {font:?}");
            }
        }
        let anniversary = shape(
            "Welch, Annabelle ⚭ Brock, Stephen (☠)",
            FontId::InterRegular,
            7.0,
        );
        assert!(
            anniversary
                .glyphs
                .iter()
                .any(|g| g.font == FontId::NotoSansSymbols)
        );
        assert!(
            anniversary
                .glyphs
                .iter()
                .any(|g| g.font == FontId::NotoSansSymbols2)
        );
        assert!(anniversary.glyphs.iter().all(|g| g.id != 0));
    }

    #[test]
    fn cyrillic_names_fall_back_to_inter() {
        let shaped = shape("Николай Петров", FontId::PoppinsMedium, 10.0);
        assert!(
            shaped
                .glyphs
                .iter()
                .all(|g| g.font == FontId::InterSemiBold)
        );
        assert!(shaped.glyphs.iter().all(|g| g.id != 0), "no missing glyph");
        let mixed = shape("Ivan Иванов", FontId::PoppinsMedium, 10.0);
        assert_eq!(mixed.glyphs[0].font, FontId::PoppinsMedium);
        assert_eq!(mixed.glyphs.last().unwrap().font, FontId::InterSemiBold);
    }

    #[test]
    fn wrap_breaks_at_spaces() {
        let text = "1600 Pennsylvania Ave., Washington DC, District of Columbia, USA";
        let lines = wrap(text, FontId::InterRegular, 8.0, 40.0);
        assert!(lines.len() > 1);
        assert_eq!(lines.join(" "), text);
        for line in &lines {
            assert!(
                line.split(' ').count() == 1
                    || width(line, FontId::InterRegular, 8.0) <= 40.0 + 1e-3
            );
        }
    }

    #[test]
    fn fit_size_fits() {
        let size = fit_size(
            "Garner von Zieliński",
            FontId::PoppinsMedium,
            14.0,
            4.0,
            30.0,
        );
        assert!(width("Garner von Zieliński", FontId::PoppinsMedium, size) <= 30.0 + 1e-3);
        assert!(size < 14.0);
        assert_eq!(fit_size("A", FontId::PoppinsMedium, 14.0, 4.0, 300.0), 14.0);
    }

    #[test]
    fn outlines_exist() {
        let shaped = shape("A", FontId::PoppinsSemiBold, 10.0);
        assert!(!glyph_outline(FontId::PoppinsSemiBold, shaped.glyphs[0].id).is_empty());
    }
}
