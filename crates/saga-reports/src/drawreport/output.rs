//! A drawn report on paper and in a file: the paper of the report's options, the options of the tree charts that place the chart on it (`scale_tree`, `resize_page`, `inc_border`), and the PDF and SVG files of `saga-chart`.
//!
//! Gramps' draw documents (`gramps/plugins/docgen/`: `svgdrawdoc.py`, the Cairo PDF and PostScript documents, `odfdoc.py`) are replaced by Saga's PDF and SVG writers (`port/plans/etape-8.md`, question 4). A chart Gramps spreads over several pages ("Do not scale tree" without "Resize Page") is tiled over sheets with an overlap and assembly marks (`saga_chart::tile`).

use std::sync::Arc;

use saga_chart::page::{self, Layer, Margins, Orientation, Page, Paper, Placement, Transform};
use saga_chart::scene::{Item, Path, Rect, Scene, Stroke};
use saga_chart::style::Theme;
use saga_chart::svg::{self, SvgOptions};
use saga_chart::tile::{self, TileSettings};

use crate::docgen::{DocFormat, PAPER_LANDSCAPE, PaperSize};
use crate::menu::Menu;
use crate::report::constants::{CATEGORY_DRAW, CATEGORY_GRAPHVIZ};

/// The file formats of the drawn reports, as gramps/plugins/docgen/docgen.gpr.py registers them: `(extension, description)`, untranslated; the first is the default.
pub const DRAW_FORMATS: [(DocFormat, &str); 2] = [
    (DocFormat::Pdf, "Generates documents in PDF format (.pdf)."),
    (
        DocFormat::Svg,
        "Generates documents in Scalable Vector Graphics format (.svg).",
    ),
];

/// The paper of a report: its size, orientation (`PAPER_PORTRAIT` or `PAPER_LANDSCAPE`) and margins, in centimetres as Gramps holds them.
#[derive(Debug, Clone, PartialEq)]
pub struct PaperChoice {
    pub size: PaperSize,
    pub orientation: i64,
    /// Left, right, top, bottom.
    pub margins: [f64; 4],
}

impl PaperChoice {
    fn paper(&self) -> Paper {
        Paper::from_cm(self.size.get_height() as f32, self.size.get_width() as f32)
    }

    /// The usable width and height of a page, in centimetres: the paper in its orientation, less the margins.
    pub fn usable_cm(&self) -> (f64, f64) {
        let (w, h) = (self.size.get_width(), self.size.get_height());
        let (w, h) = if self.orientation == PAPER_LANDSCAPE {
            (h, w)
        } else {
            (w, h)
        };
        let [left, right, top, bottom] = self.margins;
        (w - left - right, h - top - bottom)
    }

    /// Whether `title` is wider than the usable width of a page in the theme's title font (the fan chart's title then takes two lines).
    pub fn title_too_wide(&self, title: &str, theme: &Theme) -> bool {
        let (font, size) = theme.typography.title;
        f64::from(saga_chart::text::width(title, font, size)) > self.usable_cm().0 * 10.0
    }

    fn orientation(&self) -> Orientation {
        if self.orientation == PAPER_LANDSCAPE {
            Orientation::Landscape
        } else {
            Orientation::Portrait
        }
    }

    fn margins(&self) -> Margins {
        let [left, right, top, bottom] = self.margins.map(|m| (m * 10.0) as f32);
        Margins {
            left,
            right,
            top,
            bottom,
        }
    }
}

/// The margins of a drawn report or a graph, in centimetres, in place of Gramps' 2.54, so that the chart fills its sheet; printers print up to there.
pub const CHART_MARGIN: f64 = 1.0;

/// The margins of a report of `category` whose options hold `margins` (left, right, top, bottom): a chart with Gramps' default ones, which `report_options.xml` holds for every report saved, gets [`CHART_MARGIN`]; margins set otherwise, and a text report's, are kept.
pub fn report_margins(category: i64, margins: &[f64]) -> Vec<f64> {
    let chart = matches!(category, CATEGORY_DRAW | CATEGORY_GRAPHVIZ);
    if chart && margins.len() == 4 && margins.iter().all(|m| *m == 2.54) {
        return vec![CHART_MARGIN; 4];
    }
    margins.to_vec()
}

fn int(menu: &Menu, name: &str) -> i64 {
    menu.get_option_by_name(name)
        .and_then(|o| o.get_value().as_int())
        .unwrap_or(0)
}

fn truth(menu: &Menu, name: &str) -> bool {
    menu.get_option_by_name(name)
        .is_some_and(|o| o.get_value().truth())
}

/// How a tree chart goes on paper.
#[derive(Debug, Clone, PartialEq)]
pub enum Layout {
    /// On one page (`page::place`).
    Placed(Placement),
    /// Over several sheets (`tile::tile`).
    Tiled(TileSettings),
}

fn number(menu: &Menu, name: &str, default: f64) -> f64 {
    menu.get_option_by_name(name)
        .and_then(|o| o.get_value().as_float())
        .unwrap_or(default)
}

/// Where the tree chart goes: "Resize Page" gives a page of the tree's size (its width scaled to the paper with "fit page width"); "fit the size of the page" scales it into the paper; "fit page width only" scales it to the paper's width, on one page as tall as it needs; otherwise the tree keeps its size and is tiled over sheets of the paper, as Gramps prints it over several pages, with the overlap and assembly marks of the chart style options and Gramps' "Include Blank Pages".
pub fn layout(menu: &Menu, paper: &PaperChoice) -> Layout {
    let margins = paper.margins();
    let resize = truth(menu, "resize_page");
    match int(menu, "scale_tree") {
        2 if !resize => Layout::Placed(Placement::Fit {
            paper: paper.paper(),
            orientation: page::OrientationChoice::Fixed(paper.orientation()),
            margins,
        }),
        1 | 2 => Layout::Placed(Placement::FitWidth {
            paper: paper.paper(),
            orientation: paper.orientation(),
            margins,
        }),
        _ if resize => Layout::Placed(Placement::Poster { margins }),
        _ => {
            let assembly = menu
                .get_option_by_name("assembly")
                .is_none_or(|o| o.get_value().truth());
            let mut settings = TileSettings::new(paper.paper());
            settings.orientation = page::OrientationChoice::Fixed(paper.orientation());
            settings.margins = margins;
            settings.overlap = number(menu, "overlap", 15.0) as f32;
            settings.blank_pages = truth(menu, "inc_blank");
            settings.marks = assembly;
            settings.plan = assembly;
            Layout::Tiled(settings)
        }
    }
}

/// The pages of a chart. Gramps' border (`inc_border`) is drawn around the usable area of a page the chart is placed on; tiled sheets have their crop marks instead.
pub fn pages(scene: &Scene, menu: &Menu, paper: &PaperChoice, theme: &Theme) -> Vec<Page> {
    pages_in(scene, layout(menu, paper), menu, paper, theme)
}

/// The layout of a graph (`GVOptions`): over the grid of `h_pages` by `v_pages` sheets when there are several, else fit to the page, as Graphviz fits a graph to the paper.
pub fn graph_layout(menu: &Menu, paper: &PaperChoice) -> Layout {
    let columns = int(menu, "h_pages").max(1) as usize;
    let rows = int(menu, "v_pages").max(1) as usize;
    if columns * rows > 1 {
        let mut settings = TileSettings::new(paper.paper());
        settings.orientation = page::OrientationChoice::Fixed(paper.orientation());
        settings.margins = paper.margins();
        settings.scale = saga_chart::tile::TileScale::Grid { columns, rows };
        Layout::Tiled(settings)
    } else {
        Layout::Placed(Placement::Fit {
            paper: paper.paper(),
            orientation: page::OrientationChoice::Fixed(paper.orientation()),
            margins: paper.margins(),
        })
    }
}

fn pages_in(
    scene: &Scene,
    layout: Layout,
    menu: &Menu,
    paper: &PaperChoice,
    theme: &Theme,
) -> Vec<Page> {
    let settings = match layout {
        Layout::Tiled(settings) => return tile::tile(scene, &settings, theme).pages,
        Layout::Placed(placement) => placement,
    };
    let mut pages = page::place(scene, settings);
    if truth(menu, "inc_border") {
        let m = paper.margins();
        for page in &mut pages {
            let rect = Rect::new(
                m.left,
                m.top,
                page.width - m.left - m.right,
                page.height - m.top - m.bottom,
            );
            page.layers.push(Layer {
                transform: Transform::IDENTITY,
                clip: None,
                items: Arc::new(vec![Item::stroke(
                    Path::rect(rect),
                    Stroke::solid(theme.palette.line, theme.line_width),
                )]),
            });
        }
    }
    pages
}

/// The files `open(filename)` of Gramps' documents writes: a PDF goes to `filename`, with `.pdf` added when it has no extension (`CairoDoc.open`); SVG pages go to `root.svg`, `root-2.svg`… where `root` is `filename` without its `.svg` (`SvgDrawDoc.open` and `start_page`).
pub fn file_names(format: DocFormat, filename: &str, pages: usize) -> Vec<String> {
    match format {
        DocFormat::Svg => {
            let root = filename.strip_suffix(".svg").unwrap_or(filename);
            (1..=pages.max(1))
                .map(|page| {
                    if page == 1 {
                        format!("{root}.svg")
                    } else {
                        format!("{root}-{page}.svg")
                    }
                })
                .collect()
        }
        // A drawn report has neither plain text nor HTML: asked for one, it is written as PDF.
        DocFormat::Pdf | DocFormat::Txt | DocFormat::Html => {
            if filename.split('.').count() == 1 {
                vec![format!("{filename}.pdf")]
            } else {
                vec![filename.to_owned()]
            }
        }
    }
}

/// Write the pages as `format` (PDF, or SVG) to the files of [`file_names`]. The error is Gramps' "Could not create %s" with the system's message.
pub fn write(pages: &[Page], format: DocFormat, filename: &str) -> Result<(), (String, String)> {
    let names = file_names(format, filename, pages.len());
    let could_not = |name: &str| crate::tr("Could not create %s").replacen("%s", name, 1);
    match format {
        DocFormat::Svg => {
            for (page, name) in pages.iter().zip(&names) {
                std::fs::write(name, svg::write(page, SvgOptions::default()))
                    .map_err(|e| (could_not(name), e.to_string()))?;
            }
            Ok(())
        }
        // A drawn report has neither plain text nor HTML: asked for one, it is written as PDF.
        DocFormat::Pdf | DocFormat::Txt | DocFormat::Html => {
            let bytes =
                saga_chart::pdf::write(pages).map_err(|e| (could_not(&names[0]), e.to_string()))?;
            std::fs::write(&names[0], bytes).map_err(|e| (could_not(&names[0]), e.to_string()))
        }
    }
}

/// The scene of a tree chart: the theme and spacing of the chart style options (`box_Yscale` scales the space between boxes).
pub fn tree_scene(chart: &saga_chart::tree::TreeChart, menu: &Menu) -> (Scene, Theme) {
    let theme = crate::drawreport::chartstyle::theme_of(menu);
    let factor = menu
        .get_option_by_name("box_Yscale")
        .and_then(|o| o.get_value().as_float())
        .unwrap_or(1.0) as f32;
    let spacing = saga_chart::tree::Spacing::of(&theme, factor);
    let scene = saga_chart::tree::render(chart, &theme, spacing);
    (scene, theme)
}

/// The scene of a graph drawn as a tree chart (the hourglass graph).
pub fn graph_scene(chart: &saga_chart::tree::TreeChart, menu: &Menu) -> (Scene, Theme) {
    let theme = crate::drawreport::chartstyle::theme_of(menu);
    let spacing = saga_chart::tree::Spacing::of(&theme, 1.0);
    let scene = saga_chart::tree::render(chart, &theme, spacing);
    (scene, theme)
}

/// The scene of a layered graph (the relationship graph, family lines).
pub fn layered_scene(chart: &saga_chart::graph::GraphChart, menu: &Menu) -> (Scene, Theme) {
    let theme = crate::drawreport::chartstyle::theme_of(menu);
    let spacing = saga_chart::tree::Spacing::of(&theme, 1.0);
    let scene = saga_chart::graph::render(chart, &theme, spacing);
    (scene, theme)
}

/// The pages of a graph, laid out by [`graph_layout`].
pub fn graph_pages(scene: &Scene, menu: &Menu, paper: &PaperChoice, theme: &Theme) -> Vec<Page> {
    pages_in(scene, graph_layout(menu, paper), menu, paper, theme)
}

/// `scenes` one per page, each fitted to the report's paper (never enlarged) and centred: the pages of a statistics chart, a timeline or a calendar.
pub fn scene_pages(scenes: &[Scene], theme: &Theme, menu: &Menu, paper: &PaperChoice) -> Vec<Page> {
    let placement = Placement::Fit {
        paper: paper.paper(),
        orientation: page::OrientationChoice::Fixed(paper.orientation()),
        margins: paper.margins(),
    };
    scenes
        .iter()
        .flat_map(|scene| pages_in(scene, Layout::Placed(placement), menu, paper, theme))
        .collect()
}

/// A fan chart drawn at the size it is printed: `scale_of` gives the scale at which a drawing fills its sheets. The title and the smallest texts do not grow as the rings do, so the proportions change with the size: the fan is drawn again until its scale is one.
pub fn fan_scene(
    chart: &saga_chart::fan::FanChart,
    theme: &Theme,
    scale_of: &dyn Fn(&Scene) -> f32,
) -> Scene {
    let mut unit = saga_chart::fan::SHEET_UNIT;
    let mut scene = saga_chart::fan::render(chart, theme, unit);
    for _ in 0..6 {
        let scale = scale_of(&scene);
        if !scale.is_finite() || scale <= 0.0 || (scale - 1.0).abs() < 0.002 {
            break;
        }
        unit *= scale;
        scene = saga_chart::fan::render(chart, theme, unit);
    }
    scene
}

/// A fan chart at about the size of a sheet, for its proportions.
pub fn fan_probe(chart: &saga_chart::fan::FanChart, theme: &Theme) -> Scene {
    saga_chart::fan::render(chart, theme, saga_chart::fan::SHEET_UNIT)
}

/// The page of a fan chart: fitted to the page's usable area.
pub fn fan_pages(
    chart: &saga_chart::fan::FanChart,
    theme: &Theme,
    menu: &Menu,
    paper: &PaperChoice,
) -> Vec<Page> {
    let (w, h) = paper.usable_cm();
    let (w, h) = ((w * 10.0) as f32, (h * 10.0) as f32);
    let scene = fan_scene(chart, theme, &|scene| {
        (w / scene.width).min(h / scene.height)
    });
    let placement = Placement::Fit {
        paper: paper.paper(),
        orientation: page::OrientationChoice::Fixed(paper.orientation()),
        margins: paper.margins(),
    };
    pages_in(&scene, Layout::Placed(placement), menu, paper, theme)
}

/// A mosaic of sheets chosen for a chart (Saga's own, `port/plans/report-ui.md`, step 3): its grid, the orientation of its sheets, and the texts printed on them in the interface's language.
#[derive(Debug, Clone, PartialEq)]
pub struct MosaicChoice {
    pub columns: usize,
    pub rows: usize,
    pub orientation: Orientation,
    pub texts: tile::TileTexts,
}

/// The tiling of a mosaic on the report's paper: the chart enlarged to fill the grid, with the overlaps, marks and assembly plan of a poster when there are several sheets; on one sheet, the chart filling the page's usable area.
pub fn mosaic_settings(paper: &PaperChoice, mosaic: &MosaicChoice) -> TileSettings {
    let mut settings = TileSettings::new(paper.paper());
    settings.orientation = page::OrientationChoice::Fixed(mosaic.orientation);
    settings.margins = paper.margins();
    settings.scale = tile::TileScale::Grid {
        columns: mosaic.columns.max(1),
        rows: mosaic.rows.max(1),
    };
    settings.texts = mosaic.texts.clone();
    if mosaic.columns * mosaic.rows <= 1 {
        settings.overlap = 0.0;
        settings.marks = false;
        settings.plan = false;
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charts_have_thin_margins_unless_set() {
        use crate::report::constants::CATEGORY_TEXT;
        for chart in [CATEGORY_DRAW, CATEGORY_GRAPHVIZ] {
            assert_eq!(report_margins(chart, &[2.54; 4]), [1.0; 4]);
            assert_eq!(
                report_margins(chart, &[2.54, 2.54, 2.0, 2.54]),
                [2.54, 2.54, 2.0, 2.54]
            );
        }
        assert_eq!(report_margins(CATEGORY_TEXT, &[2.54; 4]), [2.54; 4]);
    }

    /// A chart as wide as the sheet's usable area reaches both margins: no band is kept for marks a single sheet does not have.
    #[test]
    fn a_single_sheet_is_filled_up_to_its_margins() {
        let paper = PaperChoice {
            size: crate::report::paper::paper_sizes()
                .iter()
                .find(|p| p.get_name() == "A4")
                .unwrap()
                .clone(),
            orientation: PAPER_LANDSCAPE,
            margins: [1.0; 4],
        };
        let mosaic = |columns| MosaicChoice {
            columns,
            rows: 1,
            orientation: Orientation::Landscape,
            texts: Default::default(),
        };
        let scene = Scene::new(277.0, 100.0);
        let one = tile::grid(&scene, &mosaic_settings(&paper, &mosaic(1)));
        assert!((one.scale - 1.0).abs() < 1e-3, "{}", one.scale);
        // Two sheets keep the band of their marks: each shows 265 mm, 15 of them twice.
        let two = tile::grid(&scene, &mosaic_settings(&paper, &mosaic(2)));
        assert!((two.content.width - 265.0).abs() < 0.1);
    }

    #[test]
    fn file_names_follow_gramps() {
        assert_eq!(file_names(DocFormat::Pdf, "tree", 1), ["tree.pdf"]);
        assert_eq!(file_names(DocFormat::Pdf, "tree.svg", 1), ["tree.svg"]);
        assert_eq!(
            file_names(DocFormat::Svg, "tree.svg", 3),
            ["tree.svg", "tree-2.svg", "tree-3.svg"]
        );
        assert_eq!(file_names(DocFormat::Svg, "tree", 1), ["tree.svg"]);
    }
}
