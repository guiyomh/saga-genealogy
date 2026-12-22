//! The style model: themes, box shapes, branch shapes, colours and typography.
//!
//! A theme says how a box and a branch are drawn; the layouts say where. Every theme also works in black and white ([`Theme::monochrome`]), which drops fills and colours and keeps line styles. A box may show the person's portrait: in its circle for a medallion, at its left for the other shapes.

use crate::scene::{Align, Color, Fill, Image, Item, Path, PathCmd, Point, Rect, Stroke, TextRun};
use crate::text::{self, FontId};

/// The outline of a person box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxShape {
    Rectangle,
    RoundedRectangle,
    /// A rectangle with fully round ends.
    Pill,
    /// No frame: the text alone.
    TextOnly,
    /// A circle with the portrait, or the initials, above the text.
    Medallion,
    /// A leaf outline around the text.
    Leaf,
    /// A rectangle with a second, thinner rule inside it.
    DoubleRule,
}

/// The lines from a parent to its children.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchShape {
    /// A direct line from parent to child.
    Straight,
    /// Right angles, through a bar shared by the siblings.
    Elbow,
    /// An elbow with rounded corners.
    RoundedElbow,
    /// An S-shaped cubic curve.
    Curved,
    /// A curve that tapers from parent to child and thins with each generation, as the branches of a tree.
    Organic,
}

/// The diameter of a medallion, in millimetres.
pub const MEDALLION: f32 = 14.0;
/// The size of a portrait beside the text (width, height), in millimetres.
pub const PORTRAIT: (f32, f32) = (11.0, 14.0);
/// The space between a portrait or a medallion and the text.
const PORTRAIT_GAP: f32 = 1.5;

/// The direction in which a tree grows, from parent to child (or from a person to their ancestors).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Down,
    Up,
    Right,
    Left,
}

/// The colour role of a box, from the person it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accent {
    Male,
    Female,
    Unknown,
    /// A box that is not a person (a family, a note).
    Neutral,
}

/// The role of a line of text in a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextRole {
    /// A person's name.
    Name,
    /// Dates, places and other details.
    Detail,
    /// A chart title.
    Title,
}

/// The kind of a link, which chooses its line style (Gramps draws a birth link solid and others dashed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Birth,
    Other,
}

/// The colours of a theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub background: Color,
    pub box_fill: Color,
    pub box_stroke: Color,
    pub line: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub male: Color,
    pub female: Color,
    pub unknown: Color,
}

impl Palette {
    /// The colour of an accent role.
    pub fn accent_color(&self, accent: Accent) -> Color {
        match accent {
            Accent::Male => self.male,
            Accent::Female => self.female,
            Accent::Unknown => self.unknown,
            Accent::Neutral => self.accent,
        }
    }
}

/// The fonts and sizes of a theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typography {
    pub name: (FontId, f32),
    pub detail: (FontId, f32),
    pub title: (FontId, f32),
    /// Space added between two lines of a box, in millimetres.
    pub line_gap: f32,
}

impl Typography {
    /// The font and size of a role.
    pub fn of(&self, role: TextRole) -> (FontId, f32) {
        match role {
            TextRole::Name => self.name,
            TextRole::Detail => self.detail,
            TextRole::Title => self.title,
        }
    }
}

/// A theme.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// A stable identifier, for options and file names.
    pub id: &'static str,
    pub box_shape: BoxShape,
    pub branch_shape: BranchShape,
    /// The width of the coloured left edge of a box, in millimetres; 0 for none.
    pub accent_edge: f32,
    /// The radius of rounded boxes and elbows, in millimetres.
    pub corner_radius: f32,
    pub box_stroke_width: f32,
    pub line_width: f32,
    /// The space between a box's edge and its text: horizontal, vertical.
    pub padding: (f32, f32),
    pub min_box_width: f32,
    /// The direction the theme grows a tree in, when it has one (a tree on its trunk grows up); otherwise the report's.
    pub growth: Option<Direction>,
    /// Leaves along the branches.
    pub leaves: bool,
    /// A trunk under the root of a tree.
    pub trunk: bool,
    /// Black and white: shapes that a colour theme tints (a leaf, a medallion) are left white.
    pub mono: bool,
    pub palette: Palette,
    pub typography: Typography,
}

/// Saga's colours, as the interface uses them (`crates/saga-app/src/theme.rs`).
mod colors {
    use crate::scene::Color;
    pub const ACCENT: Color = Color::hex(0x0f6a62);
    pub const INK: Color = Color::hex(0x1d2521);
    pub const MUTED: Color = Color::hex(0x6b7570);
    pub const LINE: Color = Color::hex(0xdfe3de);
    pub const MALE: Color = Color::hex(0x3b6ea8);
    pub const FEMALE: Color = Color::hex(0xa8456b);
    pub const UNKNOWN: Color = Color::hex(0x8a918d);
    pub const SEPIA: Color = Color::hex(0x8a6d4b);
    pub const BARK: Color = Color::hex(0x6b4f36);
    pub const LEAF: Color = Color::hex(0x4f7f3a);
    pub const LEAF_DEEP: Color = Color::hex(0x2f6b45);
    pub const LEAF_OLIVE: Color = Color::hex(0x8a8f2e);
    pub const LEAF_GREY: Color = Color::hex(0x7d8f78);
}

impl Theme {
    /// Classique Saga, the default: white rounded boxes with a coloured left edge by gender, fir green rounded elbows, Poppins names.
    pub fn classique_saga() -> Theme {
        Theme {
            id: "classique",
            box_shape: BoxShape::RoundedRectangle,
            branch_shape: BranchShape::RoundedElbow,
            accent_edge: 1.4,
            corner_radius: 2.0,
            box_stroke_width: 0.25,
            line_width: 0.4,
            padding: (3.0, 2.2),
            min_box_width: 30.0,
            growth: None,
            leaves: false,
            trunk: false,
            mono: false,
            palette: Palette {
                background: Color::WHITE,
                box_fill: Color::WHITE,
                box_stroke: colors::LINE,
                line: colors::ACCENT,
                text: colors::INK,
                muted: colors::MUTED,
                accent: colors::ACCENT,
                male: colors::MALE,
                female: colors::FEMALE,
                unknown: colors::UNKNOWN,
            },
            typography: Typography {
                name: (FontId::PoppinsMedium, 9.0),
                detail: (FontId::InterRegular, 7.0),
                title: (FontId::PoppinsSemiBold, 18.0),
                line_gap: 0.6,
            },
        }
    }

    /// Moderne: text without frames, thin straight lines, much white space, for very large trees.
    pub fn moderne() -> Theme {
        Theme {
            id: "moderne",
            box_shape: BoxShape::TextOnly,
            branch_shape: BranchShape::Straight,
            accent_edge: 0.0,
            corner_radius: 0.0,
            box_stroke_width: 0.0,
            line_width: 0.2,
            padding: (2.0, 1.5),
            min_box_width: 24.0,
            growth: None,
            leaves: false,
            trunk: false,
            mono: false,
            palette: Palette {
                background: Color::WHITE,
                box_fill: Color::WHITE,
                box_stroke: colors::LINE,
                line: colors::MUTED,
                text: colors::INK,
                muted: colors::MUTED,
                accent: colors::ACCENT,
                male: colors::MALE,
                female: colors::FEMALE,
                unknown: colors::UNKNOWN,
            },
            typography: Typography {
                name: (FontId::PoppinsMedium, 8.0),
                detail: (FontId::InterRegular, 6.5),
                title: (FontId::PoppinsSemiBold, 16.0),
                line_gap: 0.4,
            },
        }
    }

    /// Éventail, for the fan chart: wedges in tints of fir green, lighter outwards, parted by white lines, Poppins names.
    pub fn eventail() -> Theme {
        let mut theme = Theme::classique_saga();
        theme.id = "eventail";
        theme.box_shape = BoxShape::Rectangle;
        theme.accent_edge = 0.0;
        theme.line_width = 0.5;
        theme.typography.name = (FontId::PoppinsMedium, 10.0);
        theme
    }

    /// Médaillons: a circle with the portrait, or the initials, over each name, curved branches in a warm brown, for family photos.
    pub fn medaillons() -> Theme {
        let mut theme = Theme::classique_saga();
        theme.id = "medaillons";
        theme.box_shape = BoxShape::Medallion;
        theme.branch_shape = BranchShape::Curved;
        theme.accent_edge = 0.0;
        theme.line_width = 0.45;
        theme.padding = (2.0, 1.5);
        theme.min_box_width = 26.0;
        theme.palette.line = colors::SEPIA;
        theme.typography.name = (FontId::PoppinsMedium, 8.5);
        theme.typography.detail = (FontId::InterRegular, 6.5);
        theme
    }

    /// Arbre vivant: names in leaves, on branches that taper from a trunk, with leaves along them; the decorative tree to frame.
    pub fn arbre_vivant() -> Theme {
        let mut theme = Theme::classique_saga();
        theme.id = "arbre-vivant";
        theme.box_shape = BoxShape::Leaf;
        theme.branch_shape = BranchShape::Organic;
        theme.accent_edge = 0.0;
        theme.box_stroke_width = 0.35;
        theme.line_width = 0.5;
        theme.padding = (1.0, 0.8);
        theme.min_box_width = 20.0;
        theme.growth = Some(Direction::Up);
        theme.leaves = true;
        theme.trunk = true;
        theme.palette.line = colors::BARK;
        theme.palette.accent = colors::LEAF;
        theme.palette.male = colors::LEAF_DEEP;
        theme.palette.female = colors::LEAF_OLIVE;
        theme.palette.unknown = colors::LEAF_GREY;
        theme.typography.name = (FontId::PoppinsMedium, 8.0);
        theme.typography.detail = (FontId::InterRegular, 6.3);
        theme.typography.line_gap = 0.4;
        theme
    }

    /// Registre: square boxes with a double rule, elbows, black ink and no colour; sober, close to a notary's chart, and good in black and white.
    pub fn registre() -> Theme {
        let mut theme = Theme::classique_saga();
        theme.id = "registre";
        theme.box_shape = BoxShape::DoubleRule;
        theme.branch_shape = BranchShape::Elbow;
        theme.accent_edge = 0.0;
        theme.corner_radius = 0.0;
        theme.box_stroke_width = 0.35;
        theme.line_width = 0.3;
        theme.padding = (3.0, 2.4);
        theme.palette.box_stroke = colors::INK;
        theme.palette.line = colors::INK;
        theme.palette.accent = colors::INK;
        theme.palette.male = colors::INK;
        theme.palette.female = colors::INK;
        theme.palette.unknown = colors::INK;
        theme.typography.name = (FontId::InterSemiBold, 8.5);
        theme.typography.detail = (FontId::InterRegular, 6.8);
        theme.typography.title = (FontId::InterSemiBold, 16.0);
        theme
    }

    /// Every theme of the tree charts, the default first.
    pub fn all() -> Vec<Theme> {
        vec![
            Theme::classique_saga(),
            Theme::moderne(),
            Theme::medaillons(),
            Theme::arbre_vivant(),
            Theme::registre(),
        ]
    }

    /// The theme for a black and white print: no fills but white, colours as greys of the same luminance, text in black.
    pub fn monochrome(&self) -> Theme {
        let p = self.palette;
        let mut theme = self.clone();
        theme.mono = true;
        theme.palette = Palette {
            background: Color::WHITE,
            box_fill: Color::WHITE,
            box_stroke: p.box_stroke.grey(),
            line: Color::BLACK,
            text: Color::BLACK,
            muted: p.muted.grey(),
            accent: Color::BLACK,
            male: p.male.grey(),
            female: p.female.grey(),
            unknown: p.unknown.grey(),
        };
        theme
    }

    /// The theme for boxes that are not people (a family, a note): the same, with a rounded rectangle for a medallion or a leaf, which only people get.
    pub fn plain(&self) -> Theme {
        let mut theme = self.clone();
        if matches!(theme.box_shape, BoxShape::Medallion | BoxShape::Leaf) {
            theme.box_shape = BoxShape::RoundedRectangle;
            theme.corner_radius = 2.0;
        }
        theme
    }

    /// The stroke of a link.
    pub fn line_stroke(&self, kind: LineKind) -> Stroke {
        match kind {
            LineKind::Birth => Stroke::solid(self.palette.line, self.line_width),
            LineKind::Other => Stroke::dashed(self.palette.line, self.line_width, &[1.5, 1.0]),
        }
    }

    fn line_height(&self, role: TextRole) -> f32 {
        let (font, size) = self.typography.of(role);
        let m = text::metrics(font, size);
        m.ascent + m.descent + self.typography.line_gap
    }

    /// The width and height of a box's lines.
    fn text_size(&self, lines: &[(TextRole, &str)]) -> (f32, f32) {
        let text_width = lines
            .iter()
            .map(|(role, t)| {
                let (font, size) = self.typography.of(*role);
                text::width(t, font, size)
            })
            .fold(0.0, f32::max);
        let text_height: f32 = lines
            .iter()
            .map(|(role, _)| self.line_height(*role))
            .sum::<f32>()
            - if lines.is_empty() {
                0.0
            } else {
                self.typography.line_gap
            };
        (text_width, text_height)
    }

    /// The size a box needs for its lines.
    pub fn box_size(&self, lines: &[(TextRole, &str)]) -> (f32, f32) {
        self.box_size_with(lines, false)
    }

    /// The size a box needs for its lines, and for a portrait when `portrait` is set (a medallion always has room for one).
    pub fn box_size_with(&self, lines: &[(TextRole, &str)], portrait: bool) -> (f32, f32) {
        let (tw, th) = self.text_size(lines);
        let pad = self.padding;
        if self.box_shape == BoxShape::Medallion {
            let width = (tw.max(MEDALLION) + 2.0 * pad.0).max(self.min_box_width);
            return (width, MEDALLION + PORTRAIT_GAP + th + 2.0 * pad.1);
        }
        let (cw, ch) = if portrait {
            (PORTRAIT.0 + PORTRAIT_GAP + tw, th.max(PORTRAIT.1))
        } else {
            (tw, th)
        };
        if self.box_shape == BoxShape::Leaf {
            // The leaf narrows toward its ends: it is wider and taller than its text, so that the corners of the text stay inside it (the factors are the smallest leaf of `leaf_path`'s shape that holds a centred rectangle).
            return (
                (cw * 1.45 + 2.0 * pad.0).max(self.min_box_width),
                ch * 1.35 + 2.0 * pad.1,
            );
        }
        let width = (cw + 2.0 * pad.0 + self.accent_edge).max(self.min_box_width);
        (width, ch + 2.0 * pad.1)
    }

    /// The fill of a shape the theme tints by the person (a leaf, a medallion): a light tint of the accent, or white in black and white.
    fn soft_fill(&self, accent: Accent) -> Color {
        if self.mono {
            Color::WHITE
        } else {
            self.palette.accent_color(accent).tint(0.82)
        }
    }

    /// A person box at `rect`: its frame, its accent and its lines, centred, as a group named `id`.
    pub fn person_box(
        &self,
        id: &str,
        rect: Rect,
        accent: Accent,
        lines: &[(TextRole, &str)],
    ) -> Item {
        self.framed_box(id, rect, rect, accent, lines, Vec::new())
    }

    /// A person box at `rect` with the person's portrait, when there is one: in the circle of a medallion, at the left of the text for the other shapes. A box without a portrait is [`Theme::person_box`].
    pub fn portrait_box(
        &self,
        id: &str,
        rect: Rect,
        accent: Accent,
        lines: &[(TextRole, &str)],
        portrait: Option<&Image>,
    ) -> Item {
        if self.box_shape == BoxShape::Medallion {
            return self.medallion_box(id, rect, accent, lines, portrait);
        }
        let Some(image) = portrait else {
            return self.person_box(id, rect, accent, lines);
        };
        let (tw, _) = self.text_size(lines);
        let left_edge = rect.x + self.accent_edge;
        let content = PORTRAIT.0 + PORTRAIT_GAP + tw;
        let left = left_edge + ((rect.right() - left_edge) - content).max(0.0) / 2.0;
        let photo = Rect::new(
            left,
            rect.center().y - PORTRAIT.1 / 2.0,
            PORTRAIT.0,
            PORTRAIT.1,
        );
        let text_rect = Rect::new(photo.right() + PORTRAIT_GAP, rect.y, tw, rect.height);
        let clip = Path::rounded_rect(photo, 1.0);
        let extra = vec![
            Item::Clip {
                clip: clip.clone(),
                items: vec![cover(image, photo)],
            },
            Item::stroke(clip, Stroke::solid(self.palette.box_stroke, 0.2)),
        ];
        self.framed_box(id, rect, text_rect, accent, lines, extra)
    }

    /// A medallion: a circle at the top of `rect`, holding the portrait or the initials of the name, and the lines centred under it.
    fn medallion_box(
        &self,
        id: &str,
        rect: Rect,
        accent: Accent,
        lines: &[(TextRole, &str)],
        portrait: Option<&Image>,
    ) -> Item {
        let (_, th) = self.text_size(lines);
        let content = MEDALLION + PORTRAIT_GAP + th;
        let top = rect.y + (rect.height - content) / 2.0;
        let disc = Rect::new(rect.center().x - MEDALLION / 2.0, top, MEDALLION, MEDALLION);
        let circle = Path::ellipse(disc);
        let ring = self.palette.accent_color(accent);
        let mut items = vec![Item::fill(
            circle.clone(),
            Fill::solid(self.soft_fill(accent)),
        )];
        match portrait {
            Some(image) => items.push(Item::Clip {
                clip: circle.clone(),
                items: vec![cover(image, disc)],
            }),
            None => {
                let name = lines
                    .iter()
                    .find(|(role, _)| *role == TextRole::Name)
                    .map(|(_, l)| initials(l))
                    .unwrap_or_default();
                if !name.is_empty() {
                    let (font, _) = self.typography.title;
                    let size = MEDALLION * 0.34 / text::MM_PER_PT;
                    let c = disc.center();
                    items.push(Item::Text(TextRun::at(
                        Point::new(c.x, c.y + MEDALLION * 0.34 * 0.36),
                        text::shape(&name, font, size),
                        ring,
                        Align::Center,
                    )));
                }
            }
        }
        items.push(Item::stroke(circle, Stroke::solid(ring, 0.6)));
        let text_rect = Rect::new(rect.x, disc.bottom() + PORTRAIT_GAP, rect.width, th);
        self.push_lines(&mut items, text_rect, rect.x, accent, lines);
        Item::group(id, items)
    }

    /// A person box at `rect` whose lines are centred in `text_rect`, with `extra` items (a photograph) drawn over the frame.
    pub fn framed_box(
        &self,
        id: &str,
        rect: Rect,
        text_rect: Rect,
        accent: Accent,
        lines: &[(TextRole, &str)],
        extra: Vec<Item>,
    ) -> Item {
        let p = &self.palette;
        if self.box_shape == BoxShape::Medallion && extra.is_empty() {
            return self.medallion_box(id, rect, accent, lines, None);
        }
        let mut items = Vec::new();
        let outline = match self.box_shape {
            BoxShape::Rectangle | BoxShape::DoubleRule => Some(Path::rect(rect)),
            // A medallion with a photograph placed by its caller (a graph): a rounded box around both.
            BoxShape::RoundedRectangle | BoxShape::Medallion => {
                Some(Path::rounded_rect(rect, self.corner_radius))
            }
            BoxShape::Pill => Some(Path::rounded_rect(rect, rect.height / 2.0)),
            BoxShape::Leaf => Some(leaf_path(rect)),
            BoxShape::TextOnly => None,
        };
        if let Some(outline) = &outline {
            if self.accent_edge > 0.0 {
                // The accent colour under the whole box, then the box's fill over all but the left edge.
                items.push(Item::fill(
                    outline.clone(),
                    Fill::solid(p.accent_color(accent)),
                ));
                let inner = Rect::new(
                    rect.x + self.accent_edge,
                    rect.y,
                    rect.width - self.accent_edge,
                    rect.height,
                );
                let radius = match self.box_shape {
                    BoxShape::Pill => rect.height / 2.0,
                    BoxShape::RoundedRectangle => self.corner_radius,
                    _ => 0.0,
                };
                items.push(Item::fill(
                    right_rounded_rect(inner, radius),
                    Fill::solid(p.box_fill),
                ));
            } else if self.box_shape == BoxShape::Leaf {
                items.push(Item::fill(
                    outline.clone(),
                    Fill::solid(self.soft_fill(accent)),
                ));
            } else {
                items.push(Item::fill(outline.clone(), Fill::solid(p.box_fill)));
            }
            if self.box_stroke_width > 0.0 {
                let color = if self.box_shape == BoxShape::Leaf {
                    p.accent_color(accent)
                } else {
                    p.box_stroke
                };
                items.push(Item::stroke(
                    outline.clone(),
                    Stroke::solid(color, self.box_stroke_width),
                ));
            }
            if self.box_shape == BoxShape::DoubleRule {
                items.push(Item::stroke(
                    Path::rect(rect.inflate(-0.7)),
                    Stroke::solid(p.box_stroke, self.box_stroke_width * 0.5),
                ));
            }
        }
        items.extend(extra);
        self.push_lines(
            &mut items,
            text_rect,
            rect.x + self.accent_edge,
            accent,
            lines,
        );
        Item::group(id, items)
    }

    /// The lines of a box, centred in `text_rect` (whose left edge is kept right of `min_left`).
    fn push_lines(
        &self,
        items: &mut Vec<Item>,
        text_rect: Rect,
        min_left: f32,
        accent: Accent,
        lines: &[(TextRole, &str)],
    ) {
        let p = &self.palette;
        let (_, text_height) = self.text_size(lines);
        let left = text_rect.x.max(min_left);
        let cx = left + (text_rect.right() - left) / 2.0;
        let mut y = text_rect.y + (text_rect.height - text_height) / 2.0;
        for (role, line) in lines {
            let (font, size) = self.typography.of(*role);
            let m = text::metrics(font, size);
            let color = match role {
                TextRole::Name | TextRole::Title => p.text,
                TextRole::Detail => p.muted,
            };
            let name_color = if self.box_shape == BoxShape::TextOnly && *role == TextRole::Name {
                p.accent_color(accent)
            } else {
                color
            };
            items.push(Item::Text(TextRun::at(
                Point::new(cx, y + m.ascent),
                text::shape(line, font, size),
                name_color,
                Align::Center,
            )));
            y += self.line_height(*role);
        }
    }

    /// The branch from a parent's anchor to its children's anchors, growing in `direction`, as a group named `id`.
    pub fn branch(
        &self,
        id: &str,
        from: Point,
        to: &[Point],
        direction: Direction,
        kind: LineKind,
    ) -> Item {
        self.branch_at(id, from, to, direction, kind, None)
    }

    /// [`Theme::branch`], with the bar that joins the children at `mid`, a coordinate along the growth (x when growing right or left, y when up or down), instead of halfway to the nearest child.
    pub fn branch_at(
        &self,
        id: &str,
        from: Point,
        to: &[Point],
        direction: Direction,
        kind: LineKind,
        mid: Option<f32>,
    ) -> Item {
        self.branch_at_depth(id, from, to, direction, kind, mid, 0)
    }

    /// [`Theme::branch_at`] for a branch from a parent `depth` generations from the root: organic branches thin with each generation.
    #[allow(clippy::too_many_arguments)]
    pub fn branch_at_depth(
        &self,
        id: &str,
        from: Point,
        to: &[Point],
        direction: Direction,
        kind: LineKind,
        mid: Option<f32>,
        depth: usize,
    ) -> Item {
        let path = branch_path_at(
            self.branch_shape,
            from,
            to,
            direction,
            self.corner_radius.max(1.5),
            mid,
        );
        if self.branch_shape != BranchShape::Organic || kind != LineKind::Birth {
            return Item::group(id, vec![Item::stroke(path, self.line_stroke(kind))]);
        }
        // An organic branch follows a rounded elbow with the widest corners the gaps allow, so that siblings share their limb, and tapers along it.
        let limbs = branch_path_at(BranchShape::RoundedElbow, from, to, direction, 1000.0, mid);
        let (w0, w1) = (self.organic_width(depth), self.organic_width(depth + 1));
        let mut items = Vec::new();
        let mut leaves = Vec::new();
        for (n, line) in flatten(&limbs).iter().enumerate() {
            items.push(Item::fill(
                tapered(line, w0, w1),
                Fill::solid(self.palette.line),
            ));
            if self.leaves {
                for (k, f) in [0.55_f32, 0.8].into_iter().enumerate() {
                    let side = if (n + k) % 2 == 0 { 1.0 } else { -1.0 };
                    let (at, tangent) = along(line, f);
                    leaves.push(self.leaf_ornament(at, tangent, side, w0 + (w1 - w0) * f));
                }
            }
        }
        items.extend(leaves);
        Item::group(id, items)
    }

    /// The width of an organic branch leaving a parent `depth` generations from the root.
    pub fn organic_width(&self, depth: usize) -> f32 {
        (self.line_width * 4.0 * 0.75_f32.powi(depth as i32)).max(self.line_width)
    }

    /// A small leaf on a branch, at `at` where it runs along `tangent`, on the side `side` (1 or -1), where the branch is `width` wide.
    fn leaf_ornament(&self, at: Point, tangent: Point, side: f32, width: f32) -> Item {
        let normal = Point::new(-tangent.y * side, tangent.x * side);
        let base = Point::new(at.x + normal.x * width / 2.0, at.y + normal.y * width / 2.0);
        // Pointing 50 degrees away from the branch, toward the children.
        let (s, c) = 50_f32.to_radians().sin_cos();
        let dir = Point::new(tangent.x * c + normal.x * s, tangent.y * c + normal.y * s);
        let (len, half) = (4.2, 1.0);
        let tip = Point::new(base.x + dir.x * len, base.y + dir.y * len);
        let across = Point::new(-dir.y * half * 1.33, dir.x * half * 1.33);
        let along = |f: f32, k: f32| {
            Point::new(
                base.x + dir.x * len * f + across.x * k,
                base.y + dir.y * len * f + across.y * k,
            )
        };
        let mut leaf = Path::new();
        leaf.move_to(base)
            .cubic_to(along(0.25, 1.0), along(0.7, 1.0), tip)
            .cubic_to(along(0.7, -1.0), along(0.25, -1.0), base)
            .close();
        if self.mono {
            Item::Path {
                path: leaf,
                fill: Some(Fill::solid(Color::WHITE)),
                stroke: Some(Stroke::solid(Color::BLACK, 0.15)),
            }
        } else {
            Item::fill(leaf, Fill::solid(self.palette.accent))
        }
    }

    /// The trunk under the root of a tree, from `root` (the point where the root's box meets it) back against `direction`: a flared column `length` long, with two roots at its foot.
    pub fn trunk(&self, root: Point, direction: Direction, length: f32) -> Item {
        let (u, v) = to_local(root, direction);
        let top = self.organic_width(0) * 1.2;
        let foot = top * 2.0;
        let w = |du: f32, dv: f32| to_world(u + du, v + dv, direction);
        let mut path = Path::new();
        path.move_to(w(0.0, -top / 2.0))
            .cubic_to(
                w(-length * 0.5, -top / 2.0),
                w(-length * 0.8, -foot / 2.0),
                w(-length, -foot * 1.2),
            )
            .line_to(w(-length, foot * 1.2))
            .cubic_to(
                w(-length * 0.8, foot / 2.0),
                w(-length * 0.5, top / 2.0),
                w(0.0, top / 2.0),
            )
            .close();
        let mut items = vec![Item::fill(path, Fill::solid(self.palette.line))];
        for side in [-1.0_f32, 1.0] {
            let mut root_path = Path::new();
            root_path
                .move_to(w(-length * 0.92, side * foot * 0.6))
                .cubic_to(
                    w(-length * 1.02, side * foot * 1.4),
                    w(-length * 1.05, side * foot * 2.0),
                    w(-length * 1.12, side * foot * 2.6),
                );
            items.push(Item::stroke(
                root_path,
                Stroke::solid(self.palette.line, self.line_width * 1.6),
            ));
        }
        Item::group("trunk", items)
    }
}

/// An image drawn to cover `target` with its region (all of it, when it has none), keeping its proportions, the overflow cut by the caller's clip, the top of the region kept in view, where faces are.
pub(crate) fn cover(image: &Image, target: Rect) -> Item {
    let (iw, ih) = image.pixel_size().unwrap_or((1, 1));
    let (iw, ih) = (iw.max(1) as f32, ih.max(1) as f32);
    let [x1, y1, x2, y2] = image
        .region
        .filter(|r| r[2] > r[0] && r[3] > r[1])
        .map_or([0.0, 0.0, 1.0, 1.0], |r| {
            r.map(|v| v.clamp(0, 100) as f32 / 100.0)
        });
    // The region in pixels, and the scale that makes it cover the target.
    let (rw, rh) = ((x2 - x1) * iw, (y2 - y1) * ih);
    let s = (target.width / rw).max(target.height / rh);
    let (w, h) = (iw * s, ih * s);
    let x = target.center().x - (x1 * iw + rw / 2.0) * s;
    let y = target.y - (rh * s - target.height) * 0.3 - y1 * ih * s;
    Item::Image {
        rect: Rect::new(x, y, w, h),
        image: image.clone(),
    }
}

/// The initials of a name, given name first: "Garner, Lewis Anderson" gives "LG", "Marie Martin" gives "MM".
pub fn initials(name: &str) -> String {
    let first = |s: &str| {
        s.split_whitespace()
            .find_map(|w| w.chars().find(|c| c.is_alphabetic()))
            .map(|c| c.to_uppercase().collect::<String>())
            .unwrap_or_default()
    };
    match name.split_once(',') {
        Some((surname, given)) => format!("{}{}", first(given), first(surname)),
        None => {
            let words: Vec<&str> = name.split_whitespace().collect();
            match words.as_slice() {
                [] => String::new(),
                [one] => first(one),
                [given, .., surname] => format!("{}{}", first(given), first(surname)),
            }
        }
    }
}

/// A leaf in `r`: two curves from its stem, at the left, to its tip, at the right.
fn leaf_path(r: Rect) -> Path {
    let cy = r.center().y;
    // A cubic whose control points stand 2/3 of the height from the axis reaches half the height at its middle.
    let k = r.height * 2.0 / 3.0;
    let mut p = Path::new();
    p.move_to(Point::new(r.x, cy))
        .cubic_to(
            Point::new(r.x + r.width * 0.15, cy - k),
            Point::new(r.x + r.width * 0.82, cy - k),
            Point::new(r.right(), cy),
        )
        .cubic_to(
            Point::new(r.x + r.width * 0.82, cy + k),
            Point::new(r.x + r.width * 0.15, cy + k),
            Point::new(r.x, cy),
        )
        .close();
    p
}

/// The point and unit tangent of a cubic at `t`.
fn cubic_at(c: [Point; 4], t: f32) -> (Point, Point) {
    let mt = 1.0 - t;
    let p = Point::new(
        mt * mt * mt * c[0].x
            + 3.0 * mt * mt * t * c[1].x
            + 3.0 * mt * t * t * c[2].x
            + t * t * t * c[3].x,
        mt * mt * mt * c[0].y
            + 3.0 * mt * mt * t * c[1].y
            + 3.0 * mt * t * t * c[2].y
            + t * t * t * c[3].y,
    );
    let d = Point::new(
        3.0 * mt * mt * (c[1].x - c[0].x)
            + 6.0 * mt * t * (c[2].x - c[1].x)
            + 3.0 * t * t * (c[3].x - c[2].x),
        3.0 * mt * mt * (c[1].y - c[0].y)
            + 6.0 * mt * t * (c[2].y - c[1].y)
            + 3.0 * t * t * (c[3].y - c[2].y),
    );
    let len = (d.x * d.x + d.y * d.y).sqrt();
    let tangent = if len > 1e-6 {
        Point::new(d.x / len, d.y / len)
    } else {
        Point::new(1.0, 0.0)
    };
    (p, tangent)
}

/// The subpaths of a path as polylines, its curves cut into short lines.
fn flatten(path: &Path) -> Vec<Vec<Point>> {
    const STEPS: usize = 10;
    let mut lines: Vec<Vec<Point>> = Vec::new();
    for cmd in &path.cmds {
        match *cmd {
            PathCmd::MoveTo(p) => lines.push(vec![p]),
            PathCmd::LineTo(p) => {
                if let Some(line) = lines.last_mut() {
                    line.push(p);
                }
            }
            PathCmd::CubicTo(b, c, d) => {
                if let Some(line) = lines.last_mut() {
                    let a = *line.last().expect("a subpath starts with a point");
                    for i in 1..=STEPS {
                        line.push(cubic_at([a, b, c, d], i as f32 / STEPS as f32).0);
                    }
                }
            }
            PathCmd::Close => {}
        }
    }
    for line in &mut lines {
        line.dedup_by(|a, b| (a.x - b.x).abs() < 1e-4 && (a.y - b.y).abs() < 1e-4);
    }
    lines.retain(|l| l.len() > 1);
    lines
}

/// The length along a polyline at each of its points.
fn lengths(line: &[Point]) -> Vec<f32> {
    let mut acc = vec![0.0];
    for w in line.windows(2) {
        let d = ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt();
        acc.push(acc.last().copied().unwrap_or(0.0) + d);
    }
    acc
}

/// The unit direction from `a` to `b`.
fn unit(a: Point, b: Point) -> Point {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = (dx * dx + dy * dy).sqrt();
    if len > 1e-6 {
        Point::new(dx / len, dy / len)
    } else {
        Point::new(1.0, 0.0)
    }
}

/// The point at fraction `f` of a polyline's length, and the direction there.
fn along(line: &[Point], f: f32) -> (Point, Point) {
    let acc = lengths(line);
    let target = acc.last().copied().unwrap_or(0.0) * f.clamp(0.0, 1.0);
    for (i, w) in line.windows(2).enumerate() {
        if acc[i + 1] >= target {
            let span = (acc[i + 1] - acc[i]).max(1e-6);
            let k = (target - acc[i]) / span;
            let p = Point::new(
                w[0].x + (w[1].x - w[0].x) * k,
                w[0].y + (w[1].y - w[0].y) * k,
            );
            return (p, unit(w[0], w[1]));
        }
    }
    let n = line.len();
    (line[n - 1], unit(line[n - 2], line[n - 1]))
}

/// The outline of a band along a polyline, `w0` wide at its start and `w1` at its end.
fn tapered(line: &[Point], w0: f32, w1: f32) -> Path {
    let acc = lengths(line);
    let total = acc.last().copied().unwrap_or(0.0).max(1e-6);
    let n = line.len();
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        // The direction at a point: the mean of the segments on either side.
        let before = unit(line[i.saturating_sub(1)], line[i.max(1).min(n - 1)]);
        let after = unit(line[i.min(n - 2)], line[(i + 1).min(n - 1)]);
        let tan = unit(
            Point::new(0.0, 0.0),
            Point::new(before.x + after.x, before.y + after.y),
        );
        let half = (w0 + (w1 - w0) * acc[i] / total) / 2.0;
        let p = line[i];
        left.push(Point::new(p.x - tan.y * half, p.y + tan.x * half));
        right.push(Point::new(p.x + tan.y * half, p.y - tan.x * half));
    }
    let mut path = Path::new();
    path.move_to(left[0]);
    for p in &left[1..] {
        path.line_to(*p);
    }
    for p in right.iter().rev() {
        path.line_to(*p);
    }
    path.close();
    path
}

/// A rectangle with square left corners and rounded right ones.
fn right_rounded_rect(r: Rect, radius: f32) -> Path {
    let rad = radius.min(r.width / 2.0).min(r.height / 2.0).max(0.0);
    let mut p = Path::new();
    p.move_to(Point::new(r.x, r.y))
        .line_to(Point::new(r.right() - rad, r.y));
    if rad > 0.0 {
        p.arc(
            Point::new(r.right() - rad, r.y + rad),
            rad,
            -std::f32::consts::FRAC_PI_2,
            0.0,
        );
    }
    p.line_to(Point::new(r.right(), r.bottom() - rad));
    if rad > 0.0 {
        p.arc(
            Point::new(r.right() - rad, r.bottom() - rad),
            rad,
            0.0,
            std::f32::consts::FRAC_PI_2,
        );
    }
    p.line_to(Point::new(r.x, r.bottom())).close();
    p
}

/// Coordinates along the growth (`u`) and across it (`v`).
pub(crate) fn to_local(p: Point, d: Direction) -> (f32, f32) {
    match d {
        Direction::Down => (p.y, p.x),
        Direction::Up => (-p.y, p.x),
        Direction::Right => (p.x, p.y),
        Direction::Left => (-p.x, p.y),
    }
}

pub(crate) fn to_world(u: f32, v: f32, d: Direction) -> Point {
    match d {
        Direction::Down => Point::new(v, u),
        Direction::Up => Point::new(v, -u),
        Direction::Right => Point::new(u, v),
        Direction::Left => Point::new(-u, v),
    }
}

/// The path of a branch: one subpath per child.
pub fn branch_path(
    shape: BranchShape,
    from: Point,
    to: &[Point],
    d: Direction,
    radius: f32,
) -> Path {
    branch_path_at(shape, from, to, d, radius, None)
}

/// [`branch_path`] with the joining bar at `mid` along the growth, when given.
pub fn branch_path_at(
    shape: BranchShape,
    from: Point,
    to: &[Point],
    d: Direction,
    radius: f32,
    mid: Option<f32>,
) -> Path {
    let mut path = Path::new();
    if to.is_empty() {
        return path;
    }
    let (fu, fv) = to_local(from, d);
    let nearest = to
        .iter()
        .map(|p| to_local(*p, d).0)
        .fold(f32::INFINITY, f32::min);
    let mid = match mid {
        Some(m) => to_local(Point::new(m, m), d).0,
        None => (fu + nearest) / 2.0,
    };
    let w = |u: f32, v: f32| to_world(u, v, d);
    for child in to {
        let (cu, cv) = to_local(*child, d);
        match shape {
            BranchShape::Straight => {
                path.move_to(from).line_to(*child);
            }
            BranchShape::Elbow => {
                path.move_to(from)
                    .line_to(w(mid, fv))
                    .line_to(w(mid, cv))
                    .line_to(*child);
            }
            BranchShape::RoundedElbow => {
                let dv = cv - fv;
                let r = radius
                    .min(dv.abs() / 2.0)
                    .min((mid - fu).abs())
                    .min((cu - mid).abs());
                path.move_to(from);
                if r <= 0.01 {
                    path.line_to(w(mid, fv)).line_to(w(mid, cv)).line_to(*child);
                } else {
                    let s = dv.signum();
                    let k = r * 0.552_284_8;
                    path.line_to(w(mid - r, fv))
                        .cubic_to(
                            w(mid - r + k, fv),
                            w(mid, fv + s * (r - k)),
                            w(mid, fv + s * r),
                        )
                        .line_to(w(mid, cv - s * r))
                        .cubic_to(w(mid, cv - s * (r - k)), w(mid + r - k, cv), w(mid + r, cv))
                        .line_to(*child);
                }
            }
            BranchShape::Curved | BranchShape::Organic => {
                path.move_to(from).cubic_to(w(mid, fv), w(mid, cv), *child);
            }
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_holds_its_text() {
        for theme in Theme::all() {
            let lines = [
                (TextRole::Name, "Garner von Zieliński, Lewis Anderson"),
                (TextRole::Detail, "b. 1855-06-21"),
            ];
            let (w, h) = theme.box_size(&lines);
            let item = theme.person_box("I0044", Rect::new(0.0, 0.0, w, h), Accent::Male, &lines);
            let Item::Group { items, .. } = &item else {
                panic!()
            };
            for i in items {
                if let Item::Text(run) = i {
                    let b = run.bounds();
                    assert!(
                        b.x >= theme.accent_edge - 1e-3 && b.right() <= w + 1e-3,
                        "{} {b:?} {w}",
                        theme.id
                    );
                    assert!(
                        b.y >= -1e-3 && b.bottom() <= h + 1e-3,
                        "{} {b:?} {h}",
                        theme.id
                    );
                }
            }
        }
    }

    #[test]
    fn elbows_meet_their_children() {
        for shape in [
            BranchShape::Straight,
            BranchShape::Elbow,
            BranchShape::RoundedElbow,
            BranchShape::Curved,
        ] {
            for d in [
                Direction::Down,
                Direction::Up,
                Direction::Right,
                Direction::Left,
            ] {
                let from = Point::new(50.0, 50.0);
                let to = [
                    Point::new(20.0, 80.0),
                    Point::new(50.0, 80.0),
                    Point::new(90.0, 85.0),
                ];
                let to: Vec<Point> = to
                    .iter()
                    .map(|p| match d {
                        Direction::Down => *p,
                        Direction::Up => Point::new(p.x, 100.0 - p.y),
                        Direction::Right => Point::new(p.y, p.x),
                        Direction::Left => Point::new(100.0 - p.y, p.x),
                    })
                    .collect();
                let path = branch_path(shape, from, &to, d, 2.0);
                let ends: Vec<Point> = path
                    .cmds
                    .windows(2)
                    .filter_map(|w| match (w[0], w[1]) {
                        (PathCmd::LineTo(p) | PathCmd::CubicTo(_, _, p), PathCmd::MoveTo(_)) => {
                            Some(p)
                        }
                        _ => None,
                    })
                    .chain(path.current())
                    .collect();
                assert_eq!(ends, to, "{shape:?} {d:?}");
            }
        }
    }

    #[test]
    fn monochrome_has_no_colour() {
        let p = Theme::classique_saga().monochrome().palette;
        for c in [p.line, p.male, p.female, p.box_stroke] {
            assert!(c.r == c.g && c.g == c.b, "{c:?}");
        }
    }

    /// An image Saga recognises as a PNG; it does not decode, so it counts as one pixel.
    fn fake_png() -> Image {
        Image::new(b"\x89PNG not really".to_vec()).unwrap()
    }

    #[test]
    fn initials_take_the_given_name_first() {
        assert_eq!(initials("Garner, Lewis Anderson"), "LG");
        assert_eq!(initials("Marie Martin"), "MM");
        assert_eq!(initials("Zieliński, émile"), "ÉZ");
        assert_eq!(initials("Martin"), "M");
        assert_eq!(initials(""), "");
    }

    #[test]
    fn organic_branches_taper_and_thin_with_each_generation() {
        let theme = Theme::arbre_vivant();
        assert!(theme.organic_width(0) > theme.organic_width(1));
        assert!(theme.organic_width(1) > theme.organic_width(2));
        let to = [Point::new(30.0, -10.0), Point::new(30.0, 10.0)];
        let item = theme.branch_at_depth(
            "L",
            Point::new(0.0, 0.0),
            &to,
            Direction::Right,
            LineKind::Birth,
            None,
            1,
        );
        let Item::Group { items, .. } = &item else {
            panic!()
        };
        let bands: Vec<&Path> = items
            .iter()
            .filter_map(|i| match i {
                Item::Path {
                    path,
                    fill: Some(f),
                    ..
                } if f.color == theme.palette.line => Some(path),
                _ => None,
            })
            .collect();
        assert_eq!(bands.len(), 2, "a band per child");
        let leaves = items.len() - bands.len();
        assert_eq!(leaves, 4, "two leaves per child");
        for band in bands {
            // The band's outline goes out along one side and back along the other: its first and last points are the two sides at the parent, the middle two at the child.
            let points: Vec<Point> = band
                .cmds
                .iter()
                .filter_map(|c| match c {
                    PathCmd::MoveTo(p) | PathCmd::LineTo(p) => Some(*p),
                    _ => None,
                })
                .collect();
            let gap = |a: Point, b: Point| ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
            let n = points.len();
            assert!((gap(points[0], points[n - 1]) - theme.organic_width(1)).abs() < 1e-3);
            assert!((gap(points[n / 2 - 1], points[n / 2]) - theme.organic_width(2)).abs() < 1e-3);
        }
        // An adoption stays a dashed line.
        let other = theme.branch_at_depth(
            "L",
            Point::new(0.0, 0.0),
            &to,
            Direction::Right,
            LineKind::Other,
            None,
            0,
        );
        let Item::Group { items, .. } = &other else {
            panic!()
        };
        assert!(
            matches!(&items[0], Item::Path { stroke: Some(s), fill: None, .. } if !s.dash.is_empty())
        );
    }

    #[test]
    fn a_medallion_holds_the_portrait_or_the_initials() {
        let theme = Theme::medaillons();
        let lines = [
            (TextRole::Name, "Garner, Lewis"),
            (TextRole::Detail, "1855 – 1911"),
        ];
        let (w, h) = theme.box_size(&lines);
        assert!(h > MEDALLION, "room for the circle above the text");
        let rect = Rect::new(0.0, 0.0, w, h);
        let children = |item: Item| match item {
            Item::Group { items, .. } => items,
            _ => panic!(),
        };
        let with = children(theme.portrait_box("P", rect, Accent::Male, &lines, Some(&fake_png())));
        let clip = with
            .iter()
            .find_map(|i| match i {
                Item::Clip { clip, items } => Some((clip.bounds().unwrap(), items.len())),
                _ => None,
            })
            .expect("the portrait is clipped");
        assert!(
            (clip.0.width - MEDALLION).abs() < 1e-3 && (clip.0.height - MEDALLION).abs() < 1e-3
        );
        assert_eq!(clip.1, 1);
        let without = children(theme.portrait_box("P", rect, Accent::Male, &lines, None));
        assert!(!without.iter().any(|i| matches!(i, Item::Clip { .. })));
        let texts: Vec<String> = without
            .iter()
            .filter_map(|i| match i {
                Item::Text(run) => Some(run.shaped.text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(texts[0], "LG");
        // A family or a note is not a medallion.
        assert_eq!(theme.plain().box_shape, BoxShape::RoundedRectangle);
    }

    #[test]
    fn a_portrait_sits_beside_the_text_of_other_boxes() {
        let theme = Theme::classique_saga();
        let lines = [(TextRole::Name, "Garner, Lewis")];
        let (w0, h0) = theme.box_size(&lines);
        let (w, h) = theme.box_size_with(&lines, true);
        assert!(w > w0 + PORTRAIT.0 && h >= PORTRAIT.1 && h > h0);
        let item = theme.portrait_box(
            "P",
            Rect::new(0.0, 0.0, w, h),
            Accent::Male,
            &lines,
            Some(&fake_png()),
        );
        let Item::Group { items, .. } = &item else {
            panic!()
        };
        let photo = items
            .iter()
            .find_map(|i| match i {
                Item::Clip { clip, .. } => clip.bounds(),
                _ => None,
            })
            .unwrap();
        let text = items
            .iter()
            .find_map(|i| match i {
                Item::Text(run) => Some(run.bounds()),
                _ => None,
            })
            .unwrap();
        assert!(photo.right() < text.x, "{photo:?} {text:?}");
        assert!(photo.x >= theme.accent_edge && text.right() <= w + 1e-3);
    }

    #[test]
    fn a_portrait_covers_the_region_of_its_reference() {
        let mut image = fake_png();
        image.region = Some([25, 0, 75, 50]);
        let Item::Image { rect, .. } = cover(&image, Rect::new(0.0, 0.0, 10.0, 10.0)) else {
            panic!()
        };
        // Half the width and half the height of the image fill the 10 mm square: the image is 20 mm wide, shifted so that its quarter mark is at the square's left edge.
        assert_eq!(rect, Rect::new(-5.0, 0.0, 20.0, 20.0));
    }
}
