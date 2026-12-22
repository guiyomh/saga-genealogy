//! Pages: a scene placed on paper.
//!
//! The paper sizes themselves are Gramps' list (`papersize.xml`, read by `saga-reports`); here a paper is its width and height. A chart is placed on one page fitted to the paper (Gramps' `scale_tree`), or on one poster page of the chart's own size. Tiling over several sheets builds on the same pages (`port/plans/etape-8.md`, batch 4).

use std::sync::Arc;

use crate::scene::{Item, Rect, Scene};

/// A paper size, in millimetres, portrait.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paper {
    pub width: f32,
    pub height: f32,
}

impl Paper {
    pub const A4: Paper = Paper {
        width: 210.0,
        height: 297.0,
    };
    pub const A3: Paper = Paper {
        width: 297.0,
        height: 420.0,
    };
    pub const LETTER: Paper = Paper {
        width: 215.9,
        height: 279.4,
    };

    /// From centimetres, as Gramps' `PaperSize` holds them (height, width).
    pub fn from_cm(height: f32, width: f32) -> Paper {
        Paper {
            width: width * 10.0,
            height: height * 10.0,
        }
    }

    /// The paper turned for an orientation.
    pub fn oriented(self, orientation: Orientation) -> Paper {
        let (short, long) = (self.width.min(self.height), self.width.max(self.height));
        match orientation {
            Orientation::Portrait => Paper {
                width: short,
                height: long,
            },
            Orientation::Landscape => Paper {
                width: long,
                height: short,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    Portrait,
    Landscape,
}

/// The choice of orientation: fixed, or the one that suits the chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrientationChoice {
    Fixed(Orientation),
    /// The orientation that prints the chart larger.
    Auto,
}

/// An affine map `x' = scale * x + tx`, `y' = scale * y + ty`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub scale: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Transform {
    pub const IDENTITY: Transform = Transform {
        scale: 1.0,
        tx: 0.0,
        ty: 0.0,
    };
}

/// Items drawn on a page through a transform, clipped to a rectangle of the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub transform: Transform,
    pub clip: Option<Rect>,
    pub items: Arc<Vec<Item>>,
}

/// A page: its size in millimetres and its layers, drawn in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub width: f32,
    pub height: f32,
    pub layers: Vec<Layer>,
}

/// The margins of a page, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margins {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Margins {
    /// The same margin on every side.
    pub fn uniform(m: f32) -> Margins {
        Margins {
            left: m,
            right: m,
            top: m,
            bottom: m,
        }
    }

    fn width(&self) -> f32 {
        self.left + self.right
    }

    fn height(&self) -> f32 {
        self.top + self.bottom
    }
}

/// How a chart is placed on paper.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    /// One page of `paper`, the chart scaled to fit inside the margins (never enlarged) and centred.
    Fit {
        paper: Paper,
        orientation: OrientationChoice,
        margins: Margins,
    },
    /// The chart scaled to the paper's width (never enlarged), on one page as tall as it needs, at least the paper's height.
    FitWidth {
        paper: Paper,
        orientation: Orientation,
        margins: Margins,
    },
    /// One page of the chart's own size, plus the margins: a poster for a print shop.
    Poster { margins: Margins },
}

/// The scale at which `scene` fits in `paper` within `margins`, at most 1.
fn fit_scale(scene: &Scene, paper: Paper, margins: Margins) -> f32 {
    let (w, h) = (
        paper.width - margins.width(),
        paper.height - margins.height(),
    );
    if scene.width <= 0.0 || scene.height <= 0.0 {
        return 1.0;
    }
    (w / scene.width).min(h / scene.height).min(1.0)
}

fn one_page(width: f32, height: f32, transform: Transform, items: Arc<Vec<Item>>) -> Vec<Page> {
    vec![Page {
        width,
        height,
        layers: vec![Layer {
            transform,
            clip: None,
            items,
        }],
    }]
}

/// Place a scene on pages.
pub fn place(scene: &Scene, placement: Placement) -> Vec<Page> {
    let items = Arc::new(scene.items.clone());
    match placement {
        Placement::Poster { margins } => one_page(
            scene.width + margins.width(),
            scene.height + margins.height(),
            Transform {
                scale: 1.0,
                tx: margins.left,
                ty: margins.top,
            },
            items,
        ),
        Placement::FitWidth {
            paper,
            orientation,
            margins,
        } => {
            let paper = paper.oriented(orientation);
            let usable = paper.width - margins.width();
            let scale = if scene.width > 0.0 {
                (usable / scene.width).min(1.0)
            } else {
                1.0
            };
            let height = (scene.height * scale + margins.height()).max(paper.height);
            let tx = margins.left + (usable - scene.width * scale) / 2.0;
            one_page(
                paper.width,
                height,
                Transform {
                    scale,
                    tx,
                    ty: margins.top,
                },
                items,
            )
        }
        Placement::Fit {
            paper,
            orientation,
            margins,
        } => {
            let paper = match orientation {
                OrientationChoice::Fixed(o) => paper.oriented(o),
                OrientationChoice::Auto => {
                    let p = paper.oriented(Orientation::Portrait);
                    let l = paper.oriented(Orientation::Landscape);
                    if fit_scale(scene, l, margins) > fit_scale(scene, p, margins) {
                        l
                    } else {
                        p
                    }
                }
            };
            let scale = fit_scale(scene, paper, margins);
            let tx = margins.left + (paper.width - margins.width() - scene.width * scale) / 2.0;
            let ty = margins.top + (paper.height - margins.height() - scene.height * scale) / 2.0;
            one_page(
                paper.width,
                paper.height,
                Transform { scale, tx, ty },
                items,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_chart_turns_the_paper() {
        let scene = Scene::new(400.0, 100.0);
        let pages = place(
            &scene,
            Placement::Fit {
                paper: Paper::A4,
                orientation: OrientationChoice::Auto,
                margins: Margins::uniform(10.0),
            },
        );
        assert_eq!((pages[0].width, pages[0].height), (297.0, 210.0));
        let t = pages[0].layers[0].transform;
        assert!((t.scale - 277.0 / 400.0).abs() < 1e-6);
        assert!((t.tx - 10.0).abs() < 1e-4);
    }

    #[test]
    fn a_small_chart_is_not_enlarged() {
        let scene = Scene::new(50.0, 50.0);
        let pages = place(
            &scene,
            Placement::Fit {
                paper: Paper::A4,
                orientation: OrientationChoice::Fixed(Orientation::Portrait),
                margins: Margins::uniform(10.0),
            },
        );
        assert_eq!(pages[0].layers[0].transform.scale, 1.0);
    }

    #[test]
    fn poster_is_the_chart_size() {
        let pages = place(
            &Scene::new(1200.0, 800.0),
            Placement::Poster {
                margins: Margins::uniform(15.0),
            },
        );
        assert_eq!((pages[0].width, pages[0].height), (1230.0, 830.0));
    }
}
