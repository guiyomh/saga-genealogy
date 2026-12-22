//! Snapshot tests: the SVG of each theme's specimen against `tests/snapshots/`, and the structure of its PDF. Regenerate the snapshots with `SAGA_UPDATE_SNAPSHOTS=1 cargo test -p saga-chart`, then review the difference.

use std::path::PathBuf;

use saga_chart::page::{self, Margins, Orientation, OrientationChoice, Paper, Placement};
use saga_chart::specimen::specimen;
use saga_chart::style::Theme;
use saga_chart::svg::{self, SvgOptions};

fn snapshot(name: &str, actual: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(name);
    if std::env::var_os("SAGA_UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}; run with SAGA_UPDATE_SNAPSHOTS=1", path.display()));
    if expected != actual {
        let line = expected
            .lines()
            .zip(actual.lines())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| expected.lines().count().min(actual.lines().count()));
        panic!(
            "{name} differs from its snapshot at line {}:\n  snapshot: {}\n  actual:   {}",
            line + 1,
            expected.lines().nth(line).unwrap_or(""),
            actual.lines().nth(line).unwrap_or("")
        );
    }
}

#[test]
fn specimens_match_their_snapshots() {
    for theme in Theme::all() {
        let scene = specimen(&theme);
        let pages = page::place(
            &scene,
            Placement::Poster {
                margins: Margins::uniform(0.0),
            },
        );
        snapshot(
            &format!("specimen-{}.svg", theme.id),
            &svg::write(&pages[0], SvgOptions::default()),
        );
        let bw = specimen(&theme.monochrome());
        let pages = page::place(
            &bw,
            Placement::Poster {
                margins: Margins::uniform(0.0),
            },
        );
        snapshot(
            &format!("specimen-{}-bw-outlines.svg", theme.id),
            &svg::write(
                &pages[0],
                SvgOptions {
                    text_as_outlines: true,
                },
            ),
        );
    }
}

#[test]
fn specimen_boxes_do_not_overlap() {
    for theme in Theme::all() {
        let scene = specimen(&theme);
        let boxes: Vec<_> = scene
            .items
            .iter()
            .filter_map(|i| match i {
                saga_chart::scene::Item::Group { id: Some(id), .. } if id.starts_with('P') => {
                    i.bounds()
                }
                _ => None,
            })
            .collect();
        assert_eq!(boxes.len(), 6);
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[i + 1..] {
                assert!(!a.overlaps(b), "{}: {a:?} {b:?}", theme.id);
            }
        }
    }
}

fn count(haystack: &[u8], needle: &[u8]) -> usize {
    haystack
        .windows(needle.len())
        .filter(|w| *w == needle)
        .count()
}

/// The PDF has one page of A4 landscape, and embeds the fonts it uses as subsets.
#[test]
fn specimen_pdf_structure() {
    let scene = specimen(&Theme::classique_saga());
    let pages = page::place(
        &scene,
        Placement::Fit {
            paper: Paper::A4,
            orientation: OrientationChoice::Fixed(Orientation::Landscape),
            margins: Margins::uniform(10.0),
        },
    );
    let pdf = saga_chart::pdf::write(&pages).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert_eq!(count(&pdf, b"/Type/Page") - count(&pdf, b"/Type/Pages"), 1);
    assert_eq!(
        count(&pdf, b"/MediaBox[0 0 841.8898 595.27563]"),
        1,
        "A4 landscape media box"
    );
    for font in [
        &b"+Poppins-Medium"[..],
        b"+Poppins-SemiBold",
        b"+InterVariable",
    ] {
        assert!(
            count(&pdf, font) >= 1,
            "{} embedded as a subset",
            String::from_utf8_lossy(font)
        );
    }
    assert!(count(&pdf, b"/FontFile2") >= 3, "fonts embedded");
}

/// Hebrew and Arabic, which Inter and Poppins lack, come from the embedded Noto fonts, beside the Latin text of the same line.
#[test]
fn hebrew_and_arabic_embed_their_fallback_fonts() {
    use saga_chart::scene::{Align, Item, Point, Scene, TextRun};
    use saga_chart::text::{FontId, shape};
    let mut scene = Scene::new(100.0, 40.0);
    for (k, line) in ["Cohen, שרה (Sarah)", "Haddad, محمد"]
        .into_iter()
        .enumerate()
    {
        let shaped = shape(line, FontId::PoppinsMedium, 10.0);
        assert!(
            shaped.glyphs.iter().all(|g| g.id != 0),
            "{line}: no missing glyph"
        );
        scene.push(Item::Text(TextRun::at(
            Point::new(10.0, 10.0 + 10.0 * k as f32),
            shaped,
            saga_chart::scene::Color { r: 0, g: 0, b: 0 },
            Align::Start,
        )));
    }
    let pages = page::place(
        &scene,
        Placement::Fit {
            paper: Paper::A4,
            orientation: OrientationChoice::Fixed(Orientation::Landscape),
            margins: Margins::uniform(10.0),
        },
    );
    let pdf = saga_chart::pdf::write(&pages).unwrap();
    for font in [
        &b"+NotoSansHebrew"[..],
        b"+NotoSansArabic",
        b"+Poppins-Medium",
    ] {
        assert!(
            count(&pdf, font) >= 1,
            "{} embedded as a subset",
            String::from_utf8_lossy(font)
        );
    }
}

/// A photograph: embedded in SVG as a data URI, drawn in the PDF as an image.
#[test]
fn images_are_embedded() {
    use saga_chart::scene::{Image, Item, Rect, Scene};
    // A PNG of one fir green pixel.
    let png: Vec<u8> = vec![
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2,
        0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 224, 207, 74, 2, 0,
        1, 103, 0, 220, 207, 101, 182, 150, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];
    let image = Image::new(png).expect("a PNG");
    let mut scene = Scene::new(40.0, 40.0);
    scene.push(Item::Image {
        rect: Rect::new(5.0, 5.0, 20.0, 30.0),
        image,
    });
    let pages = page::place(
        &scene,
        Placement::Poster {
            margins: Margins::uniform(0.0),
        },
    );
    let svg = svg::write(&pages[0], SvgOptions::default());
    assert!(
        svg.contains("width=\"20\" height=\"30\" preserveAspectRatio=\"none\" href=\"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGPgz0oCAAFnANzPZbaWAAAAAElFTkSuQmCC\""),
        "{svg}"
    );
    let pdf = saga_chart::pdf::write(&pages).unwrap();
    assert!(
        pdf.windows(14).any(|w| w == b"/Subtype/Image"),
        "an image XObject"
    );
}
