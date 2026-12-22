//! Saga's own bar and pie charts, for the statistics chart (gramps/plugins/drawreport/statisticschart.py chooses what is counted; Saga draws it, as `port/plans/etape-8.md` decides).

use crate::scene::{Align, Color, Fill, Item, Path, Point, Rect, Scene, Stroke, TextRun};
use crate::style::Theme;
use crate::text;

/// What a chart shows: a bar per item, or a slice per item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlotKind {
    Bar,
    Pie,
}

/// A bar or pie chart: its title lines, its items in drawing order (a label and a count) and, for bars, the text of each bar's value.
#[derive(Debug, Clone, PartialEq)]
pub struct Plot {
    pub kind: PlotKind,
    pub title: Vec<String>,
    pub items: Vec<PlotItem>,
    /// A line under the chart (Gramps' pie legend title, the bars' unit), if any.
    pub caption: Option<String>,
}

/// One item of a chart.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotItem {
    pub label: String,
    pub value: f64,
    /// The text written beside the bar or in the legend (the count, or the count and its percentage).
    pub value_text: String,
}

/// The width of a chart, in millimetres.
const WIDTH: f32 = 180.0;
/// The height of a bar row.
const ROW: f32 = 6.0;
/// The radius of a pie.
const RADIUS: f32 = 45.0;

/// The colours of a pie's slices: the theme's accent, then hues around it, alternating light and dark so neighbours differ; with more slices than colours, they repeat.
pub fn series_color(theme: &Theme, i: usize) -> Color {
    const HUES: [Color; 8] = [
        Color {
            r: 0x0f,
            g: 0x6a,
            b: 0x62,
        },
        Color {
            r: 0xd9,
            g: 0x8c,
            b: 0x3a,
        },
        Color {
            r: 0x3d,
            g: 0x5a,
            b: 0x98,
        },
        Color {
            r: 0xb8,
            g: 0x4a,
            b: 0x62,
        },
        Color {
            r: 0x7a,
            g: 0x9e,
            b: 0x4b,
        },
        Color {
            r: 0x8a,
            g: 0x6b,
            b: 0xb0,
        },
        Color {
            r: 0x2e,
            g: 0x9c,
            b: 0xb5,
        },
        Color {
            r: 0xa6,
            g: 0x7c,
            b: 0x52,
        },
    ];
    let base = if i == 0 {
        theme.palette.accent
    } else {
        HUES[i % HUES.len()]
    };
    let round = i / HUES.len();
    if round % 2 == 1 {
        base.tint(0.45)
    } else {
        base
    }
}

fn line(
    theme: &Theme,
    s: &str,
    role: crate::style::TextRole,
    at: Point,
    align: Align,
    color: Color,
) -> Item {
    let (font, size) = theme.typography.of(role);
    Item::Text(TextRun::at(at, text::shape(s, font, size), color, align))
}

/// The chart's title lines from `y`, centred on `cx`; returns the y under them.
fn title(scene: &mut Scene, theme: &Theme, lines: &[String], cx: f32, mut y: f32) -> f32 {
    for (i, l) in lines.iter().enumerate() {
        let role = if i == 0 {
            crate::style::TextRole::Title
        } else {
            crate::style::TextRole::Detail
        };
        let (font, size) = theme.typography.of(role);
        let m = text::metrics(font, size);
        y += m.ascent;
        let color = if i == 0 {
            theme.palette.text
        } else {
            theme.palette.muted
        };
        scene.push(line(
            theme,
            l,
            role,
            Point::new(cx, y),
            Align::Center,
            color,
        ));
        y += m.descent + theme.typography.line_gap + 1.0;
    }
    y + 4.0
}

/// The widths of the labels' and values' columns of a bar chart, and its largest value.
fn bar_measures(plot: &Plot, theme: &Theme) -> (f32, f32, f64) {
    let (dfont, dsize) = theme.typography.detail;
    let label_w = plot
        .items
        .iter()
        .map(|i| text::width(&i.label, dfont, dsize))
        .fold(0.0, f32::max)
        .min(WIDTH * 0.4);
    let value_w = plot
        .items
        .iter()
        .map(|i| text::width(&i.value_text, dfont, dsize))
        .fold(0.0, f32::max);
    let max = plot.items.iter().map(|i| i.value).fold(0.0, f64::max);
    (label_w, value_w, max)
}

/// A chart drawn from the top left, as wide as [`WIDTH`].
pub fn render(plot: &Plot, theme: &Theme) -> Scene {
    render_with(plot, theme, bar_measures(plot, theme))
}

/// The chart over pages `height` millimetres high, as Gramps breaks a long bar chart: each page holds as many bars as fit under the title, every page at the scale of the whole chart; the title is on the first page, the caption on the last. A pie is one page.
pub fn render_pages(plot: &Plot, theme: &Theme, height: f32) -> Vec<Scene> {
    if plot.kind == PlotKind::Pie {
        return vec![render(plot, theme)];
    }
    let measures = bar_measures(plot, theme);
    let mut pages = Vec::new();
    let mut rest: &[PlotItem] = &plot.items;
    loop {
        let mut page = Plot {
            kind: plot.kind,
            title: if pages.is_empty() {
                plot.title.clone()
            } else {
                Vec::new()
            },
            items: Vec::new(),
            caption: plot.caption.clone(),
        };
        // The page without bars: its title and caption.
        let frame = render_with(&page, theme, measures).height;
        let fit = (((height - frame - 2.0) / ROW).floor() as usize).max(1);
        let n = fit.min(rest.len());
        page.items = rest[..n].to_vec();
        rest = &rest[n..];
        if !rest.is_empty() {
            page.caption = None;
        }
        pages.push(render_with(&page, theme, measures));
        if rest.is_empty() {
            break;
        }
    }
    pages
}

fn render_with(plot: &Plot, theme: &Theme, (label_w, value_w, max): (f32, f32, f64)) -> Scene {
    let mut scene = Scene::new(WIDTH, 10.0);
    let p = &theme.palette;
    let y = title(&mut scene, theme, &plot.title, WIDTH / 2.0, 0.0);
    let titles = scene.items.len();
    let (dfont, dsize) = theme.typography.detail;
    let dm = text::metrics(dfont, dsize);
    let bottom = match plot.kind {
        PlotKind::Bar => {
            let x0 = label_w + 3.0;
            let span = (WIDTH - x0 - value_w - 3.0).max(10.0);
            let rows = plot.items.len() as f32 * ROW;
            // A light vertical grid at quarters of the largest value.
            for k in 0..=4 {
                let x = x0 + span * k as f32 / 4.0;
                let mut g = Path::new();
                g.move_to(Point::new(x, y)).line_to(Point::new(x, y + rows));
                scene.push(Item::stroke(g, Stroke::solid(p.box_stroke, 0.2)));
            }
            for (k, item) in plot.items.iter().enumerate() {
                let top = y + k as f32 * ROW;
                let mid = top + ROW / 2.0 + (dm.ascent - dm.descent) / 2.0;
                scene.push(line(
                    theme,
                    &item.label,
                    crate::style::TextRole::Detail,
                    Point::new(label_w, mid),
                    Align::End,
                    p.text,
                ));
                let w = if max > 0.0 {
                    (item.value / max) as f32 * span
                } else {
                    0.0
                };
                let bar = Rect::new(x0, top + 1.0, w.max(0.0), ROW - 2.0);
                if w > 0.0 {
                    let radius = theme.corner_radius.min(bar.height / 2.0).min(w / 2.0);
                    scene.push(Item::fill(
                        Path::rounded_rect(bar, radius),
                        Fill::solid(p.accent),
                    ));
                }
                scene.push(line(
                    theme,
                    &item.value_text,
                    crate::style::TextRole::Detail,
                    Point::new(x0 + w + 1.5, mid),
                    Align::Start,
                    p.muted,
                ));
            }
            y + rows
        }
        PlotKind::Pie => {
            let total: f64 = plot.items.iter().map(|i| i.value).sum();
            let centre = Point::new(RADIUS + 2.0, y + RADIUS);
            let mut angle = -std::f32::consts::FRAC_PI_2;
            for (k, item) in plot.items.iter().enumerate() {
                if total <= 0.0 || item.value <= 0.0 {
                    continue;
                }
                let sweep = (item.value / total) as f32 * std::f32::consts::TAU;
                let mut path = Path::new();
                if sweep < std::f32::consts::TAU - 1e-4 {
                    path.move_to(centre);
                }
                path.arc(centre, RADIUS, angle, angle + sweep).close();
                scene.push(Item::fill(
                    path.clone(),
                    Fill::solid(series_color(theme, k)),
                ));
                scene.push(Item::stroke(path, Stroke::solid(p.background, 0.4)));
                angle += sweep;
            }
            // The legend: a swatch, the label and the value of each slice.
            let lx = 2.0 * RADIUS + 12.0;
            let row = (dm.ascent + dm.descent + 2.0).max(5.0);
            let mut ly = y + (2.0 * RADIUS - row * plot.items.len() as f32).max(0.0) / 2.0;
            for (k, item) in plot.items.iter().enumerate() {
                scene.push(Item::fill(
                    Path::rounded_rect(Rect::new(lx, ly + 0.5, 4.0, row - 1.5), 0.8),
                    Fill::solid(series_color(theme, k)),
                ));
                let base = ly + row / 2.0 + (dm.ascent - dm.descent) / 2.0 - 0.25;
                let label = format!("{}  ", item.label);
                scene.push(line(
                    theme,
                    &label,
                    crate::style::TextRole::Detail,
                    Point::new(lx + 6.0, base),
                    Align::Start,
                    p.text,
                ));
                let w = text::width(&label, dfont, dsize);
                scene.push(line(
                    theme,
                    &item.value_text,
                    crate::style::TextRole::Detail,
                    Point::new(lx + 6.0 + w, base),
                    Align::Start,
                    p.muted,
                ));
                ly += row;
            }
            ly.max(y + 2.0 * RADIUS)
        }
    };
    // The title over the body, centred on it.
    let body = scene.items[titles..]
        .iter()
        .filter_map(Item::bounds)
        .reduce(|a, b| a.union(&b));
    if let Some(body) = body {
        let dx = body.center().x - WIDTH / 2.0;
        for item in &mut scene.items[..titles] {
            crate::scene::translate(item, dx, 0.0);
        }
    }
    let centre = body.map_or(WIDTH / 2.0, |b| b.center().x);
    if let Some(caption) = &plot.caption {
        scene.push(line(
            theme,
            caption,
            crate::style::TextRole::Detail,
            Point::new(centre, bottom + 4.0 + dm.ascent),
            Align::Center,
            p.muted,
        ));
    }
    scene.fit_to_content(2.0);
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(n: usize) -> Vec<PlotItem> {
        (0..n)
            .map(|i| PlotItem {
                label: format!("Item {i}"),
                value: (i + 1) as f64,
                value_text: format!("{}", i + 1),
            })
            .collect()
    }

    #[test]
    fn bars_grow_with_their_values() {
        let plot = Plot {
            kind: PlotKind::Bar,
            title: vec!["Births".into()],
            items: items(4),
            caption: None,
        };
        let scene = render(&plot, &Theme::classique_saga());
        let widths: Vec<f32> = scene
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Path {
                    fill: Some(_),
                    path,
                    ..
                } => path.bounds().map(|b| b.width),
                _ => None,
            })
            .collect();
        assert_eq!(widths.len(), 4);
        assert!(widths.windows(2).all(|w| w[0] < w[1]), "{widths:?}");
    }

    #[test]
    fn long_bar_charts_go_over_pages_at_one_scale() {
        let plot = Plot {
            kind: PlotKind::Bar,
            title: vec!["Birth year".into()],
            items: items(120),
            caption: Some("Persons".into()),
        };
        let theme = Theme::classique_saga();
        let pages = render_pages(&plot, &theme, 180.0);
        assert!(pages.len() > 1);
        let mut bars = Vec::new();
        for page in &pages {
            assert!(page.height <= 180.0, "{}", page.height);
            bars.extend(page.items.iter().filter_map(|i| match i {
                Item::Path {
                    fill: Some(_),
                    path,
                    ..
                } => path.bounds().map(|b| b.width),
                _ => None,
            }));
        }
        assert_eq!(bars.len(), 120);
        // Item k has the value k + 1: its bar is (k + 1) / 120 of the longest, on every page.
        let longest = bars[119];
        for (k, w) in bars.iter().enumerate() {
            assert!((w / longest - (k + 1) as f32 / 120.0).abs() < 1e-3, "{k}");
        }
    }

    #[test]
    fn a_pie_has_a_slice_and_a_legend_line_per_item() {
        let plot = Plot {
            kind: PlotKind::Pie,
            title: vec!["Gender".into()],
            items: items(3),
            caption: Some("Persons".into()),
        };
        let scene = render(&plot, &Theme::classique_saga());
        let fills = scene
            .items
            .iter()
            .filter(|i| matches!(i, Item::Path { fill: Some(_), .. }))
            .count();
        assert_eq!(fills, 6, "three slices, three swatches");
        let texts = scene
            .items
            .iter()
            .filter(|i| matches!(i, Item::Text(_)))
            .count();
        assert_eq!(texts, 1 + 6 + 1, "title, label and value per item, caption");
    }
}
