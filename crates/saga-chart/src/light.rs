//! The lights of a chart: a green, yellow or red dot on a person, and the legend that says what they mean. What they tell is the caller's.

use std::collections::HashMap;
use std::f32::consts::PI;

use crate::scene::{Align, Color, Fill, Item, Path, Point, Rect, Scene, Stroke, TextRun};
use crate::style::{BoxShape, Theme};
use crate::text::{self, FontId};

/// The light of a person: whether what the tree knows of them is complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Green,
    Yellow,
    Red,
}

impl Light {
    pub fn color(self) -> Color {
        match self {
            Light::Green => Color::hex(0x2e9e5b),
            Light::Yellow => Color::hex(0xf2b90f),
            Light::Red => Color::hex(0xd23b2e),
        }
    }
}

/// The words of the legend of the lights, translated by the caller.
#[derive(Debug, Clone, PartialEq)]
pub struct Legend {
    pub title: String,
    pub green: String,
    pub yellow: String,
    pub red: String,
}

/// The radius of the light of a box, in millimetres.
const BOX_LIGHT: f32 = 1.3;

/// The size of the legend, in points, on a chart no larger than an A4 sheet; it grows with a larger chart, which is shrunk to be printed or read from farther.
const LEGEND_PT: f32 = 9.0;

/// Add to a chart of boxes (a tree, a graph) the light of each box, named by its id in `lights`, and the legend under the chart.
pub fn add_to_boxes(
    scene: &mut Scene,
    theme: &Theme,
    lights: &HashMap<String, Light>,
    words: &Legend,
) {
    let mut dots = Vec::new();
    for item in &scene.items {
        let Item::Group {
            id: Some(id),
            items,
            ..
        } = item
        else {
            continue;
        };
        if let Some(which) = lights.get(id)
            && let Some(at) = on_box(theme, item, items)
        {
            light(&mut dots, *which, at, BOX_LIGHT, theme.mono);
        }
    }
    if dots.is_empty() {
        return;
    }
    scene.items.extend(dots);
    if let Some(b) = scene.content_bounds() {
        let size = LEGEND_PT * (b.width / 297.0).max(b.height / 210.0).max(1.0);
        let gap = size * text::MM_PER_PT * 1.5;
        let items = legend(words, theme, b.center().x, b.bottom() + gap, b.width, size);
        scene.items.extend(items);
    }
    scene.fit_to_content(2.0);
}

/// Where the light of a box is: on its top right corner, or on the outline of a medallion or a leaf, which have none.
fn on_box(theme: &Theme, group: &Item, items: &[Item]) -> Option<Point> {
    let outline = match items.first() {
        Some(first @ Item::Path { .. }) => first.bounds()?,
        _ => group.bounds()?,
    };
    let c = outline.center();
    let (w, h) = (outline.width / 2.0, outline.height / 2.0);
    let (x, y) = match theme.box_shape {
        BoxShape::Medallion if (w - h).abs() < 0.1 => (0.71, 0.71),
        BoxShape::Leaf => (0.5, 0.62),
        BoxShape::Pill => (1.0 - 0.29 * h / w, 0.71),
        _ => (1.0, 1.0),
    };
    Some(Point::new(c.x + w * x, c.y - h * y))
}

/// A light: a coloured disc in a white ring, so that it shows on any wedge; in black and white, a full disc for green, a half one for yellow and an empty one for red.
pub(crate) fn light(items: &mut Vec<Item>, light: Light, at: Point, radius: f32, mono: bool) {
    let disc = |r: f32| Path::ellipse(Rect::new(at.x - r, at.y - r, 2.0 * r, 2.0 * r));
    items.push(Item::fill(disc(radius * 1.3), Fill::solid(Color::WHITE)));
    if !mono {
        items.push(Item::fill(disc(radius), Fill::solid(light.color())));
        return;
    }
    match light {
        Light::Green => items.push(Item::fill(disc(radius), Fill::solid(Color::BLACK))),
        Light::Yellow => {
            let mut half = Path::new();
            half.arc(at, radius, PI / 2.0, 1.5 * PI);
            half.close();
            items.push(Item::fill(half, Fill::solid(Color::BLACK)));
        }
        Light::Red => {}
    }
    items.push(Item::stroke(
        disc(radius),
        Stroke::solid(Color::BLACK, radius * 0.25),
    ));
}

/// The legend of the lights on one line, centred on `x`, its top at `top`, at most `max_width` wide.
pub(crate) fn legend(
    words: &Legend,
    theme: &Theme,
    x: f32,
    top: f32,
    max_width: f32,
    size: f32,
) -> Vec<Item> {
    let font = FontId::InterRegular;
    let lights = [
        (Light::Green, &words.green),
        (Light::Yellow, &words.yellow),
        (Light::Red, &words.red),
    ];
    // Everything scales with the size: the width at one point gives the size that fits.
    let width_at = |size: f32| {
        let em = size * text::MM_PER_PT;
        text::width(&words.title, font, size)
            + lights
                .iter()
                .map(|(_, word)| 2.4 * em + text::width(word, font, size))
                .sum::<f32>()
    };
    let size = size.min(size * max_width / width_at(size));
    let em = size * text::MM_PER_PT;
    let m = text::metrics(font, size);
    let baseline = top + m.ascent;
    let mut left = x - width_at(size) / 2.0;
    let mut items = Vec::new();
    let write = |items: &mut Vec<Item>, word: &str, left: f32| {
        items.push(Item::Text(TextRun::at(
            Point::new(left, baseline),
            text::shape(word, font, size),
            theme.palette.text,
            Align::Start,
        )));
        text::width(word, font, size)
    };
    left += write(&mut items, &words.title, left);
    for (which, word) in lights {
        light(
            &mut items,
            which,
            Point::new(left + 1.5 * em, baseline - 0.36 * em),
            0.36 * em,
            theme.mono,
        );
        left += 2.4 * em;
        left += write(&mut items, word, left);
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Accent, TextRole};

    #[test]
    fn each_box_has_its_light_and_the_chart_its_legend() {
        let words = Legend {
            title: "Civil status".into(),
            green: "Complete".into(),
            yellow: "Partial".into(),
            red: "Without source".into(),
        };
        let lights = HashMap::from([
            ("A".to_owned(), Light::Green),
            ("B".to_owned(), Light::Red),
            ("absent".to_owned(), Light::Yellow),
        ]);
        for theme in [
            Theme::classique_saga(),
            Theme::moderne(),
            Theme::medaillons(),
            Theme::arbre_vivant(),
            Theme::registre(),
        ] {
            let mut scene = Scene::new(0.0, 0.0);
            let lines = [
                (TextRole::Name, "Lewis Garner"),
                (TextRole::Detail, "1855 - 1911"),
            ];
            for (i, id) in ["A", "B", "family"].into_iter().enumerate() {
                let rect = Rect::new(60.0 * i as f32, 0.0, 45.0, 30.0);
                scene.push(theme.person_box(id, rect, Accent::Male, &lines));
            }
            scene.fit_to_content(2.0);
            let boxes: Vec<Rect> = scene.items.iter().filter_map(Item::bounds).collect();
            let before = scene.clone();
            add_to_boxes(&mut scene, &theme, &lights, &words);
            let dots: Vec<(Color, Point)> = scene.items[3..]
                .iter()
                .filter_map(|item| match item {
                    Item::Path {
                        path,
                        fill: Some(fill),
                        ..
                    } if fill.color != Color::WHITE => Some((fill.color, path.bounds()?.center())),
                    _ => None,
                })
                .collect();
            // Two people, then the three lights of the legend.
            assert_eq!(dots.len(), 5, "{}", theme.id);
            assert_eq!(dots[0].0, Light::Green.color());
            assert_eq!(dots[1].0, Light::Red.color());
            // On their own box, whose place only moved by the margins.
            for (dot, b) in dots[..2].iter().zip(&boxes) {
                let near = b.inflate(3.0);
                assert!(dot.1.x > near.x && dot.1.x < near.right(), "{}", theme.id);
            }
            assert!(scene.height > before.height);

            // No one with a light: the chart is unchanged.
            let mut same = before.clone();
            add_to_boxes(&mut same, &theme, &HashMap::new(), &words);
            assert_eq!(same, before);
        }
    }
}
