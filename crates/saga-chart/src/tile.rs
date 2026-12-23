//! Large prints: a chart tiled over sheets, with an overlap and assembly marks, to paste into one big chart (`port/plans/etape-8.md`, "Large prints: tiling and assembly marks").
//!
//! On each sheet the printable area is the paper minus the printer's margins. A band along its edges holds the marks (crop marks, the sheet's label, a thumbnail of the grid); the rest is the sheet's *content area*, which shows one window of the chart. Windows step by the content area minus the overlap, so two neighbours print the same strip of the chart: the strip on the right and bottom of a sheet is where glue goes, and the next sheet, cut along its content area, is laid on it. A box no larger than the overlap is whole on at least one sheet.
//!
//! An optional first page, the assembly plan, shows the whole chart reduced with the grid, the sheet labels and the order to glue.

use std::sync::Arc;

use crate::page::{Layer, Margins, Orientation, OrientationChoice, Page, Paper, Transform};
use crate::scene::{Align, Fill, Item, Path, Point, Rect, Scene, Stroke, TextRun};
use crate::style::Theme;
use crate::text::{self, FontId};

/// The width of the band of marks inside the printable area, in millimetres.
pub const MARK_BAND: f32 = 6.0;

/// How large the chart is printed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TileScale {
    /// The chart at this scale (1 is its natural size).
    Scale(f32),
    /// The scale at which the chart fills this grid of sheets, columns × rows (Gramps' `h_pages` and `v_pages`).
    Grid { columns: usize, rows: usize },
}

/// The texts printed on the sheets, translated by the caller.
#[derive(Debug, Clone, PartialEq)]
pub struct TileTexts {
    pub glue_here: String,
    pub plan_title: String,
    /// The order of assembly, under the plan.
    pub plan_order: String,
    /// The mark of a sheet left out because it is blank.
    pub blank: String,
}

impl Default for TileTexts {
    fn default() -> Self {
        TileTexts {
            glue_here: "glue here".to_owned(),
            plan_title: "Assembly plan".to_owned(),
            plan_order: "Glue the sheets left to right, then top to bottom.".to_owned(),
            blank: "blank".to_owned(),
        }
    }
}

/// The settings of a tiled print.
#[derive(Debug, Clone, PartialEq)]
pub struct TileSettings {
    pub paper: Paper,
    pub orientation: OrientationChoice,
    /// The printer's margins.
    pub margins: Margins,
    /// The strip printed on two neighbouring sheets, in millimetres.
    pub overlap: f32,
    pub scale: TileScale,
    /// Print the sheets that show nothing of the chart (Gramps' `inc_blank`).
    pub blank_pages: bool,
    /// Crop marks, glue strips, alignment crosses, label and thumbnail on each sheet.
    pub marks: bool,
    /// An assembly plan as the first page.
    pub plan: bool,
    pub texts: TileTexts,
}

impl TileSettings {
    /// The defaults of the plan: A4, automatic orientation, 10 mm margin, 15 mm overlap, the chart at its size, marks and plan.
    pub fn new(paper: Paper) -> TileSettings {
        TileSettings {
            paper,
            orientation: OrientationChoice::Auto,
            margins: Margins::uniform(10.0),
            overlap: 15.0,
            scale: TileScale::Scale(1.0),
            blank_pages: false,
            marks: true,
            plan: true,
            texts: TileTexts::default(),
        }
    }
}

/// One sheet of the grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub row: usize,
    pub column: usize,
    /// "B3": the row's letter, the column's number.
    pub label: String,
    /// The window of the chart it shows, in chart coordinates.
    pub window: Rect,
    /// It shows nothing of the chart.
    pub blank: bool,
}

/// The grid of a tiled print.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    pub columns: usize,
    pub rows: usize,
    pub scale: f32,
    pub orientation: Orientation,
    /// The paper, turned.
    pub paper: Paper,
    /// The content area of every sheet, in page coordinates.
    pub content: Rect,
    /// The shift of the chart in the grid, in chart units, to centre it.
    pub offset: Point,
    pub tiles: Vec<Tile>,
    /// The share of the grid's printable area (the sheets' content areas glued along their overlaps) that the chart covers, from 0 to 1.
    pub fill: f32,
}

/// A tiled print: its grid and its pages (the plan first, if asked).
#[derive(Debug, Clone, PartialEq)]
pub struct Tiling {
    pub grid: Grid,
    pub pages: Vec<Page>,
}

/// The label of a row: A, B… Z, AA, AB…
pub fn row_label(row: usize) -> String {
    let mut n = row + 1;
    let mut s = Vec::new();
    while n > 0 {
        n -= 1;
        s.push(b'A' + (n % 26) as u8);
        n /= 26;
    }
    s.reverse();
    String::from_utf8(s).expect("ASCII")
}

/// The content area of a sheet: the paper less the margins, and less the band of the marks, except on a single sheet without marks.
fn content_rect(paper: Paper, settings: &TileSettings) -> Rect {
    let margins = settings.margins;
    let single = matches!(
        settings.scale,
        TileScale::Grid {
            columns: 0..=1,
            rows: 0..=1
        }
    );
    let band = if single && !settings.marks {
        0.0
    } else {
        MARK_BAND
    };
    Rect::new(
        margins.left + band,
        margins.top + band,
        (paper.width - margins.left - margins.right - 2.0 * band).max(1.0),
        (paper.height - margins.top - margins.bottom - 2.0 * band).max(1.0),
    )
}

/// The number of windows of `size` stepping by `size - overlap` that cover `length`.
fn count(length: f32, size: f32, overlap: f32) -> usize {
    let step = (size - overlap).max(1.0);
    if length <= size {
        1
    } else {
        ((length - overlap) / step).ceil().max(1.0) as usize
    }
}

/// The grid for one orientation.
fn grid_for(scene: &Scene, settings: &TileSettings, orientation: Orientation) -> Grid {
    let paper = settings.paper.oriented(orientation);
    let content = content_rect(paper, settings);
    let overlap = settings
        .overlap
        .min(content.width.min(content.height) / 2.0);
    let (sx, sy) = (content.width - overlap, content.height - overlap);
    let (columns, rows, scale) = match settings.scale {
        TileScale::Scale(scale) => {
            let scale = if scale > 0.0 { scale } else { 1.0 };
            (
                count(scene.width * scale, content.width, overlap),
                count(scene.height * scale, content.height, overlap),
                scale,
            )
        }
        TileScale::Grid { columns, rows } => {
            let (columns, rows) = (columns.max(1), rows.max(1));
            let w = columns as f32 * sx + overlap;
            let h = rows as f32 * sy + overlap;
            let scale = if scene.width > 0.0 && scene.height > 0.0 {
                (w / scene.width).min(h / scene.height)
            } else {
                1.0
            };
            (columns, rows, scale)
        }
    };
    let grid_w = columns as f32 * sx + overlap;
    let grid_h = rows as f32 * sy + overlap;
    let offset = Point::new(
        (grid_w / scale - scene.width) / 2.0,
        (grid_h / scale - scene.height) / 2.0,
    );
    let mut tiles = Vec::new();
    let bounds = scene_bounds(&scene.items);
    for row in 0..rows {
        for column in 0..columns {
            let window = Rect::new(
                column as f32 * sx / scale - offset.x,
                row as f32 * sy / scale - offset.y,
                content.width / scale,
                content.height / scale,
            );
            let blank = !bounds.iter().any(|b| b.overlaps(&window));
            tiles.push(Tile {
                row,
                column,
                label: format!("{}{}", row_label(row), column + 1),
                window,
                blank,
            });
        }
    }
    let fill = if grid_w > 0.0 && grid_h > 0.0 {
        ((scene.width * scale) * (scene.height * scale) / (grid_w * grid_h)).min(1.0)
    } else {
        0.0
    };
    Grid {
        columns,
        rows,
        scale,
        orientation,
        paper,
        content,
        offset,
        tiles,
        fill,
    }
}

/// A mosaic of sheets for a chart: its grid, the orientation of its sheets, the scale the chart is printed at to fill it, and how much of it the chart fills.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mosaic {
    pub columns: usize,
    pub rows: usize,
    pub orientation: Orientation,
    pub scale: f32,
    pub fill: f32,
}

/// The mosaics Saga suggests for a chart, one for each number of sheets from 1 to `max_sheets`: of the grids of that many sheets (1×4, 2×2, 4×1), in either orientation, the one the chart, enlarged as much as it allows without distortion, fills best. The paper, margins and overlap are those of `settings`; its scale and orientation are not read.
pub fn suggestions(scene: &Scene, settings: &TileSettings, max_sheets: usize) -> Vec<Mosaic> {
    let mut best = Vec::new();
    for sheets in 1..=max_sheets.max(1) {
        let mut chosen: Option<Mosaic> = None;
        for columns in (1..=sheets).filter(|c| sheets % c == 0) {
            let rows = sheets / columns;
            for orientation in [Orientation::Portrait, Orientation::Landscape] {
                let mut s = settings.clone();
                s.scale = TileScale::Grid { columns, rows };
                let grid = grid_for(scene, &s, orientation);
                let mosaic = Mosaic {
                    columns,
                    rows,
                    orientation,
                    scale: grid.scale,
                    fill: grid.fill,
                };
                if chosen.is_none_or(|c| mosaic.fill > c.fill + 1e-4) {
                    chosen = Some(mosaic);
                }
            }
        }
        best.extend(chosen);
    }
    best
}

/// The mosaic seen whole: the sheets of a tiling laid side by side as they are glued, each with its edge, for a preview. The sheets left out because they are blank leave their place empty; the assembly plan is not shown.
pub fn assembled(tiling: &Tiling, settings: &TileSettings) -> Page {
    let grid = &tiling.grid;
    let (w, h) = (grid.paper.width, grid.paper.height);
    let gap = 4.0;
    let mut layers = Vec::new();
    let skip = usize::from(settings.plan && grid.tiles.len() > 1);
    let mut pages = tiling.pages.iter().skip(skip);
    for tile in &grid.tiles {
        if tile.blank && !settings.blank_pages {
            continue;
        }
        let Some(page) = pages.next() else { break };
        let (x, y) = (tile.column as f32 * (w + gap), tile.row as f32 * (h + gap));
        layers.push(Layer {
            transform: Transform::IDENTITY,
            clip: None,
            items: Arc::new(vec![Item::Path {
                path: Path::rect(Rect::new(x, y, w, h)),
                fill: Some(Fill::solid(crate::scene::Color::WHITE)),
                stroke: Some(Stroke::solid(crate::scene::Color::hex(0xc8c8c0), 0.8)),
            }]),
        });
        for layer in &page.layers {
            let t = layer.transform;
            layers.push(Layer {
                transform: Transform {
                    scale: t.scale,
                    tx: t.tx + x,
                    ty: t.ty + y,
                },
                clip: layer
                    .clip
                    .map(|c| Rect::new(c.x + x, c.y + y, c.width, c.height)),
                items: Arc::clone(&layer.items),
            });
        }
    }
    Page {
        width: grid.columns as f32 * (w + gap) - gap,
        height: grid.rows as f32 * (h + gap) - gap,
        layers,
    }
}

/// The bounds of the drawn items, one per item at the top level (a group counts as one).
fn scene_bounds(items: &[Item]) -> Vec<Rect> {
    items.iter().filter_map(item_bounds).collect()
}

fn item_bounds(item: &Item) -> Option<Rect> {
    match item {
        Item::Path { path, stroke, .. } => {
            let b = path.bounds()?;
            Some(match stroke {
                Some(s) => b.inflate(s.width / 2.0),
                None => b,
            })
        }
        Item::Text(run) => Some(run.bounds()),
        Item::Image { rect, .. } => Some(*rect),
        Item::Clip { clip, .. } => clip.bounds(),
        Item::Group { rotate, items, .. } => {
            let b = items
                .iter()
                .filter_map(item_bounds)
                .reduce(|a, b| a.union(&b))?;
            match rotate {
                None => Some(b),
                Some((angle, c)) => {
                    let (s, co) = angle.to_radians().sin_cos();
                    let corners = [
                        Point::new(b.x, b.y),
                        Point::new(b.right(), b.y),
                        Point::new(b.x, b.bottom()),
                        Point::new(b.right(), b.bottom()),
                    ]
                    .map(|p| {
                        let (dx, dy) = (p.x - c.x, p.y - c.y);
                        Point::new(c.x + dx * co - dy * s, c.y + dx * s + dy * co)
                    });
                    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                    for p in corners {
                        x0 = x0.min(p.x);
                        y0 = y0.min(p.y);
                        x1 = x1.max(p.x);
                        y1 = y1.max(p.y);
                    }
                    Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
                }
            }
        }
    }
}

/// The grid of a tiled print: with an automatic orientation, the one that needs fewer sheets with content (or, for a fixed grid, prints larger); portrait on a tie.
pub fn grid(scene: &Scene, settings: &TileSettings) -> Grid {
    match settings.orientation {
        OrientationChoice::Fixed(o) => grid_for(scene, settings, o),
        OrientationChoice::Auto => {
            let p = grid_for(scene, settings, Orientation::Portrait);
            let l = grid_for(scene, settings, Orientation::Landscape);
            let better = match settings.scale {
                TileScale::Scale(_) => {
                    let sheets = |g: &Grid| g.tiles.iter().filter(|t| !t.blank).count();
                    sheets(&l) < sheets(&p)
                }
                TileScale::Grid { .. } => l.scale > p.scale,
            };
            if better { l } else { p }
        }
    }
}

fn small_text(s: &str, size: f32, at: Point, color: crate::scene::Color, align: Align) -> Item {
    Item::Text(TextRun::at(
        at,
        text::shape(s, FontId::InterRegular, size),
        color,
        align,
    ))
}

fn line(a: Point, b: Point, stroke: &Stroke) -> Item {
    let mut p = Path::new();
    p.move_to(a).line_to(b);
    Item::stroke(p, stroke.clone())
}

/// A cross of arm `r` at `c`.
fn cross(c: Point, r: f32, stroke: &Stroke) -> Vec<Item> {
    vec![
        line(Point::new(c.x - r, c.y), Point::new(c.x + r, c.y), stroke),
        line(Point::new(c.x, c.y - r), Point::new(c.x, c.y + r), stroke),
    ]
}

/// The marks drawn under the chart: the glue strips.
fn under_marks(
    grid: &Grid,
    tile: &Tile,
    overlap: f32,
    theme: &Theme,
    texts: &TileTexts,
) -> Vec<Item> {
    let c = grid.content;
    let tint = Fill {
        color: theme.palette.accent,
        opacity: 0.07,
    };
    let label_color = theme.palette.accent.tint(0.4);
    let mut items = Vec::new();
    if tile.column + 1 < grid.columns {
        let strip = Rect::new(c.right() - overlap, c.y, overlap, c.height);
        items.push(Item::fill(Path::rect(strip), tint));
        let center = strip.center();
        items.push(Item::Group {
            id: None,
            rotate: Some((90.0, center)),
            items: vec![small_text(
                &format!("{} →", texts.glue_here),
                6.0,
                Point::new(center.x, center.y + 1.0),
                label_color,
                Align::Center,
            )],
        });
    }
    if tile.row + 1 < grid.rows {
        let strip = Rect::new(c.x, c.bottom() - overlap, c.width, overlap);
        items.push(Item::fill(Path::rect(strip), tint));
        let center = strip.center();
        items.push(small_text(
            &format!("{} ↓", texts.glue_here),
            6.0,
            Point::new(center.x, center.y + 1.0),
            label_color,
            Align::Center,
        ));
    }
    items
}

/// The marks drawn over the chart, in the band and on the joins.
fn over_marks(grid: &Grid, tile: &Tile, overlap: f32, theme: &Theme) -> Vec<Item> {
    let c = grid.content;
    let ink = theme.palette.text;
    let hair = Stroke::solid(ink, 0.15);
    let mut items = Vec::new();
    // Crop marks at the four corners of the content area, in the band.
    let m = MARK_BAND - 1.0;
    for (x, sx) in [(c.x, -1.0), (c.right(), 1.0)] {
        for (y, sy) in [(c.y, -1.0), (c.bottom(), 1.0)] {
            items.push(line(
                Point::new(x + sx, y),
                Point::new(x + sx * m, y),
                &hair,
            ));
            items.push(line(
                Point::new(x, y + sy),
                Point::new(x, y + sy * m),
                &hair,
            ));
        }
    }
    // Alignment crosses where the next sheet's cut edge lies (the inner edge of the glue strip), and on this sheet's own cut edges.
    let r = 2.0;
    if tile.column + 1 < grid.columns {
        items.extend(cross(
            Point::new(c.right() - overlap, c.y + c.height / 2.0),
            r,
            &hair,
        ));
    }
    if tile.row + 1 < grid.rows {
        items.extend(cross(
            Point::new(c.x + c.width / 2.0, c.bottom() - overlap),
            r,
            &hair,
        ));
    }
    if tile.column > 0 {
        items.extend(cross(Point::new(c.x, c.y + c.height / 2.0), r, &hair));
    }
    if tile.row > 0 {
        items.extend(cross(Point::new(c.x + c.width / 2.0, c.y), r, &hair));
    }
    // The label, in the band above the top left corner.
    items.push(Item::Text(TextRun::at(
        Point::new(c.x + MARK_BAND, c.y - 1.5),
        text::shape(&tile.label, FontId::PoppinsSemiBold, 9.0),
        theme.palette.accent,
        Align::Start,
    )));
    // A thumbnail of the grid, this sheet filled, in the band below the bottom right corner.
    let cell = ((MARK_BAND - 2.0) / grid.rows as f32)
        .min(12.0 / grid.columns as f32)
        .max(0.4);
    let origin = Point::new(c.right() - cell * grid.columns as f32, c.bottom() + 1.0);
    for t in &grid.tiles {
        let r = Rect::new(
            origin.x + t.column as f32 * cell,
            origin.y + t.row as f32 * cell,
            cell,
            cell,
        );
        if t.row == tile.row && t.column == tile.column {
            items.push(Item::fill(Path::rect(r), Fill::solid(theme.palette.accent)));
        }
        items.push(Item::stroke(
            Path::rect(r),
            Stroke::solid(theme.palette.muted, 0.1),
        ));
    }
    items
}

/// The assembly plan: the chart reduced into the content area, the grid over it, each sheet's label, blank sheets greyed, the order of assembly.
fn plan_page(
    scene: &Scene,
    grid: &Grid,
    settings: &TileSettings,
    theme: &Theme,
    items: &Arc<Vec<Item>>,
) -> Page {
    let paper = grid.paper;
    let c = content_rect(paper, settings);
    let title_h = 12.0;
    let area = Rect::new(c.x, c.y + title_h, c.width, c.height - title_h - 8.0);
    // The grid in chart units.
    let gw = grid.columns as f32
        * (grid.content.width - settings.overlap.min(grid.content.width / 2.0))
        / grid.scale
        + settings.overlap / grid.scale;
    let gh = grid.rows as f32
        * (grid.content.height - settings.overlap.min(grid.content.height / 2.0))
        / grid.scale
        + settings.overlap / grid.scale;
    let gw = gw.max(scene.width);
    let gh = gh.max(scene.height);
    let k = (area.width / gw).min(area.height / gh);
    let ox = area.x + (area.width - gw * k) / 2.0;
    let oy = area.y + (area.height - gh * k) / 2.0;
    // Chart point (x, y) → plan point: (x + offset) * k + origin.
    let transform = Transform {
        scale: k,
        tx: ox + grid.offset.x * k,
        ty: oy + grid.offset.y * k,
    };
    let mut marks = vec![Item::Text(TextRun::at(
        Point::new(c.x, c.y + 6.0),
        text::shape(&settings.texts.plan_title, FontId::PoppinsSemiBold, 14.0),
        theme.palette.text,
        Align::Start,
    ))];
    marks.push(small_text(
        &settings.texts.plan_order,
        8.0,
        Point::new(c.x, c.bottom() - 2.0),
        theme.palette.muted,
        Align::Start,
    ));
    let to_plan = |r: &Rect| {
        Rect::new(
            (r.x + grid.offset.x) * k + ox,
            (r.y + grid.offset.y) * k + oy,
            r.width * k,
            r.height * k,
        )
    };
    for t in &grid.tiles {
        let r = to_plan(&t.window);
        if t.blank {
            marks.push(Item::fill(
                Path::rect(r),
                Fill {
                    color: theme.palette.muted,
                    opacity: 0.15,
                },
            ));
        }
        marks.push(Item::stroke(
            Path::rect(r),
            Stroke::solid(theme.palette.accent, 0.3),
        ));
        let label = if t.blank {
            format!("{} ({})", t.label, settings.texts.blank)
        } else {
            t.label.clone()
        };
        marks.push(Item::Text(TextRun::at(
            Point::new(r.x + 1.5, r.y + 4.0),
            text::shape(&label, FontId::PoppinsSemiBold, 7.0),
            theme.palette.accent,
            Align::Start,
        )));
    }
    Page {
        width: paper.width,
        height: paper.height,
        layers: vec![
            Layer {
                transform,
                clip: Some(area),
                items: Arc::clone(items),
            },
            Layer {
                transform: Transform::IDENTITY,
                clip: None,
                items: Arc::new(marks),
            },
        ],
    }
}

/// Tile `scene` over sheets.
pub fn tile(scene: &Scene, settings: &TileSettings, theme: &Theme) -> Tiling {
    let grid = grid(scene, settings);
    let items = Arc::new(scene.items.clone());
    let overlap = settings
        .overlap
        .min(grid.content.width.min(grid.content.height) / 2.0);
    let mut pages = Vec::new();
    if settings.plan && grid.tiles.len() > 1 {
        pages.push(plan_page(scene, &grid, settings, theme, &items));
    }
    for tile in &grid.tiles {
        if tile.blank && !settings.blank_pages {
            continue;
        }
        let c = grid.content;
        let mut layers = Vec::new();
        if settings.marks {
            layers.push(Layer {
                transform: Transform::IDENTITY,
                clip: None,
                items: Arc::new(under_marks(&grid, tile, overlap, theme, &settings.texts)),
            });
        }
        layers.push(Layer {
            transform: Transform {
                scale: grid.scale,
                tx: c.x - tile.window.x * grid.scale,
                ty: c.y - tile.window.y * grid.scale,
            },
            clip: Some(c),
            items: Arc::clone(&items),
        });
        if settings.marks {
            layers.push(Layer {
                transform: Transform::IDENTITY,
                clip: None,
                items: Arc::new(over_marks(&grid, tile, overlap, theme)),
            });
        }
        pages.push(Page {
            width: grid.paper.width,
            height: grid.paper.height,
            layers,
        });
    }
    Tiling { grid, pages }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes(width: f32, height: f32, w: f32, h: f32) -> Scene {
        let mut scene = Scene::new(width, height);
        let mut y = 0.0;
        let mut i = 0;
        while y + h <= height {
            let mut x = (i % 7) as f32 * 3.1;
            while x + w <= width {
                scene.items.push(Item::fill(
                    Path::rect(Rect::new(x, y, w, h)),
                    Fill::solid(crate::scene::Color::BLACK),
                ));
                x += w * 1.37;
            }
            y += h * 1.21;
            i += 1;
        }
        scene
    }

    #[test]
    fn row_labels() {
        assert_eq!(row_label(0), "A");
        assert_eq!(row_label(25), "Z");
        assert_eq!(row_label(26), "AA");
        assert_eq!(row_label(27), "AB");
    }

    #[test]
    fn a_small_chart_is_one_sheet_without_plan() {
        let scene = boxes(100.0, 100.0, 20.0, 10.0);
        let t = tile(
            &scene,
            &TileSettings::new(Paper::A4),
            &Theme::classique_saga(),
        );
        assert_eq!((t.grid.columns, t.grid.rows), (1, 1));
        assert_eq!(t.pages.len(), 1);
    }

    #[test]
    fn auto_orientation_needs_fewer_sheets() {
        // Wider than tall: landscape sheets.
        let scene = boxes(800.0, 150.0, 20.0, 10.0);
        let t = tile(
            &scene,
            &TileSettings::new(Paper::A4),
            &Theme::classique_saga(),
        );
        assert_eq!(t.grid.orientation, Orientation::Landscape);
        let mut fixed = TileSettings::new(Paper::A4);
        fixed.orientation = OrientationChoice::Fixed(Orientation::Portrait);
        let p = grid(&scene, &fixed);
        assert!(t.grid.tiles.len() < p.tiles.len());
    }

    #[test]
    fn a_fixed_grid_scales_the_chart() {
        let scene = boxes(1000.0, 600.0, 20.0, 10.0);
        let mut settings = TileSettings::new(Paper::A4);
        settings.scale = TileScale::Grid {
            columns: 2,
            rows: 2,
        };
        settings.orientation = OrientationChoice::Fixed(Orientation::Landscape);
        let g = grid(&scene, &settings);
        assert_eq!((g.columns, g.rows), (2, 2));
        let sx = g.content.width - settings.overlap;
        assert!(scene.width * g.scale <= 2.0 * sx + settings.overlap + 1e-3);
        assert!(
            scene.height * g.scale
                <= 2.0 * (g.content.height - settings.overlap) + settings.overlap + 1e-3
        );
    }

    #[test]
    fn blank_sheets_are_left_out_and_marked() {
        // Content only in the top left and bottom right corners.
        let mut scene = Scene::new(800.0, 800.0);
        for r in [
            Rect::new(0.0, 0.0, 30.0, 10.0),
            Rect::new(770.0, 790.0, 30.0, 10.0),
        ] {
            scene.items.push(Item::fill(
                Path::rect(r),
                Fill::solid(crate::scene::Color::BLACK),
            ));
        }
        let mut settings = TileSettings::new(Paper::A4);
        settings.plan = false;
        let t = tile(&scene, &settings, &Theme::classique_saga());
        let full = t.grid.tiles.iter().filter(|t| !t.blank).count();
        assert_eq!(full, 2);
        assert_eq!(t.pages.len(), 2);
        settings.blank_pages = true;
        let t = tile(&scene, &settings, &Theme::classique_saga());
        assert_eq!(t.pages.len(), t.grid.tiles.len());
    }

    /// With an overlap larger than a box's height and width, every box is whole on at least one sheet: on every paper, both orientations, the box sizes of both themes.
    #[test]
    fn every_box_is_whole_on_one_sheet() {
        for paper in [Paper::A4, Paper::A3, Paper::LETTER] {
            for orientation in [Orientation::Portrait, Orientation::Landscape] {
                for theme in [Theme::classique_saga(), Theme::moderne()] {
                    let (w, h) = (theme.min_box_width.min(14.0), 12.0);
                    let scene = boxes(1300.0, 900.0, w, h);
                    let mut settings = TileSettings::new(paper);
                    settings.orientation = OrientationChoice::Fixed(orientation);
                    let g = grid(&scene, &settings);
                    for item in &scene.items {
                        let b = item_bounds(item).unwrap();
                        let whole = g.tiles.iter().any(|t| {
                            b.x >= t.window.x - 1e-3
                                && b.y >= t.window.y - 1e-3
                                && b.right() <= t.window.right() + 1e-3
                                && b.bottom() <= t.window.bottom() + 1e-3
                        });
                        assert!(whole, "{paper:?} {orientation:?} {}: {b:?}", theme.id);
                    }
                }
            }
        }
    }

    #[test]
    fn neighbours_share_the_overlap() {
        let scene = boxes(700.0, 700.0, 20.0, 10.0);
        let mut settings = TileSettings::new(Paper::A4);
        settings.orientation = OrientationChoice::Fixed(Orientation::Portrait);
        let g = grid(&scene, &settings);
        let a = &g.tiles[0];
        let b = &g.tiles[1];
        assert!((a.window.right() - b.window.x - settings.overlap).abs() < 1e-3);
        assert_eq!(b.label, "A2");
        assert_eq!(g.tiles[g.columns].label, "B1");
    }

    /// A wide chart (3:1) is best on two sheets side by side in landscape, filling most of them; each number of sheets has its mosaic, and more sheets print it larger.
    #[test]
    fn suggestions_fill_the_mosaic() {
        let scene = boxes(900.0, 300.0, 40.0, 20.0);
        let settings = TileSettings::new(Paper::A4);
        let mosaics = suggestions(&scene, &settings, 9);
        assert_eq!(mosaics.len(), 9);
        let two = mosaics[1];
        assert_eq!((two.columns, two.rows), (2, 1));
        assert_eq!(two.orientation, Orientation::Landscape);
        assert!(two.fill > 0.85, "{two:?}");
        assert!(mosaics.iter().all(|m| m.fill > 0.0 && m.fill <= 1.0));
        assert!(mosaics[3].scale > mosaics[0].scale);
        // A tall grid for a wide chart fills less.
        let mut tall = settings.clone();
        tall.scale = TileScale::Grid {
            columns: 1,
            rows: 2,
        };
        tall.orientation = OrientationChoice::Fixed(Orientation::Portrait);
        assert!(grid(&scene, &tall).fill < two.fill / 2.0);
    }

    /// The assembled mosaic lays the sheets side by side, each on a white sheet with its edge.
    #[test]
    fn the_assembled_mosaic_shows_every_sheet() {
        let scene = boxes(900.0, 300.0, 40.0, 20.0);
        let mut settings = TileSettings::new(Paper::A4);
        settings.scale = TileScale::Grid {
            columns: 2,
            rows: 1,
        };
        settings.orientation = OrientationChoice::Fixed(Orientation::Landscape);
        let tiling = tile(&scene, &settings, &Theme::classique_saga());
        let page = assembled(&tiling, &settings);
        let paper = Paper::A4.oriented(Orientation::Landscape);
        assert!((page.width - (2.0 * paper.width + 4.0)).abs() < 1e-3);
        assert!((page.height - paper.height).abs() < 1e-3);
        // Per sheet: its edge, then the layers of its page.
        let per_sheet = 1 + tiling.pages[1].layers.len();
        assert_eq!(page.layers.len(), 2 * per_sheet);
    }
}
