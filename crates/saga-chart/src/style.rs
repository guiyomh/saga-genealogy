//! The style model: themes, box shapes, branch shapes, colours and typography.
//!
//! A theme says how a box and a branch are drawn; the layouts say where. Every theme also works in black and white ([`Theme::monochrome`]), which drops fills and colours and keeps line styles.

use crate::scene::{Align, Color, Fill, Item, Path, Point, Rect, Stroke, TextRun};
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
}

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

    /// Every theme, the default first.
    pub fn all() -> Vec<Theme> {
        vec![Theme::classique_saga(), Theme::moderne()]
    }

    /// The theme for a black and white print: no fills but white, colours as greys of the same luminance, text in black.
    pub fn monochrome(&self) -> Theme {
        let p = self.palette;
        let mut theme = self.clone();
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

    /// The size a box needs for its lines.
    pub fn box_size(&self, lines: &[(TextRole, &str)]) -> (f32, f32) {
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
        let width = (text_width + 2.0 * self.padding.0 + self.accent_edge).max(self.min_box_width);
        (width, text_height + 2.0 * self.padding.1)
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
        let mut items = Vec::new();
        let outline = match self.box_shape {
            BoxShape::Rectangle => Some(Path::rect(rect)),
            BoxShape::RoundedRectangle => Some(Path::rounded_rect(rect, self.corner_radius)),
            BoxShape::Pill => Some(Path::rounded_rect(rect, rect.height / 2.0)),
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
            } else {
                items.push(Item::fill(outline.clone(), Fill::solid(p.box_fill)));
            }
            if self.box_stroke_width > 0.0 {
                items.push(Item::stroke(
                    outline.clone(),
                    Stroke::solid(p.box_stroke, self.box_stroke_width),
                ));
            }
        }
        let text_height: f32 = lines
            .iter()
            .map(|(role, _)| self.line_height(*role))
            .sum::<f32>()
            - if lines.is_empty() {
                0.0
            } else {
                self.typography.line_gap
            };
        items.extend(extra);
        let left = text_rect.x.max(rect.x + self.accent_edge);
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
        Item::group(id, items)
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
        let path = branch_path_at(
            self.branch_shape,
            from,
            to,
            direction,
            self.corner_radius.max(1.5),
            mid,
        );
        Item::group(id, vec![Item::stroke(path, self.line_stroke(kind))])
    }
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
            BranchShape::Curved => {
                path.move_to(from).cubic_to(w(mid, fv), w(mid, cv), *child);
            }
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::PathCmd;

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
}
