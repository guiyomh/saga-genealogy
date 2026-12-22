//! Tree charts: boxes in columns (generations), the links between two columns, laid out as a tidy tree or on fixed slots, and drawn with a theme.
//!
//! The tidy layout is Reingold and Tilford's: each subtree is laid out alone, then its siblings are pushed apart until their contours (the extent of each generation) clear each other, and a box is centred on its first and last child. Boxes attached to another box of their column ([`ChartBox::attach`], the spouses of a descendant chart) form a block with it, laid out as one box. Boxes keep their own size across the growth; along it, every box of a column takes the column's size. The slot layout puts each box at a given slot across the growth, as a pedigree whose grid of `2^n` places stays visible.

use crate::scene::{Align, Image, Item, Point, Rect, Scene, TextRun};
use crate::style::{Accent, Direction, LineKind, TextRole, Theme, to_local, to_world};
use crate::text;

/// What a box shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxKind {
    /// A person: the first line is the name.
    Person(Accent),
    /// A family (a marriage): every line is a detail.
    Family,
}

/// A box of a tree chart.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartBox {
    /// The group id in the drawing.
    pub id: String,
    /// The generation, from 0 at the root.
    pub column: usize,
    /// The box it hangs from in the previous column, for the tidy layout.
    pub parent: Option<usize>,
    /// The box of the same column it is stacked after, as one block (a person and their spouses): the tidy layout moves a block as one box, and the children of each of its boxes hang from the block.
    pub attach: Option<usize>,
    /// The box grows the other way from the box it hangs from: the ancestors' half of an hourglass, around a root shared with the descendants' half.
    pub mirrored: bool,
    pub kind: BoxKind,
    pub lines: Vec<String>,
    /// A small text above the box (an index number, a reference).
    pub label: Option<String>,
    /// The place across the growth, in slots, for the slot layout.
    pub slot: f32,
    /// The person's portrait.
    pub image: Option<Image>,
}

/// The lines from boxes of one column to boxes of the next.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub from: Vec<usize>,
    pub to: Vec<usize>,
    pub kind: LineKind,
}

/// How boxes are placed across the growth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Tidy,
    Slots,
}

/// A corner of the chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// A tree chart.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeChart {
    pub boxes: Vec<ChartBox>,
    pub links: Vec<Link>,
    pub title: Option<String>,
    pub note: Option<(Vec<String>, Corner)>,
    pub layout: Layout,
    pub direction: Direction,
}

/// The gaps of the layout, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    /// Between two columns.
    pub column: f32,
    /// Between two boxes side by side with the same parent.
    pub sibling: f32,
    /// Between two subtrees.
    pub subtree: f32,
}

impl Spacing {
    /// The spacing of a theme, scaled by `factor` across the growth (Gramps' `box_Yscale`).
    pub fn of(theme: &Theme, factor: f32) -> Spacing {
        let base = text::metrics(theme.typography.detail.0, theme.typography.detail.1).line_height;
        // Thick organic branches need more room between generations.
        let room = if theme.branch_shape == crate::style::BranchShape::Organic {
            1.5
        } else {
            1.0
        };
        Spacing {
            column: (theme.min_box_width * 0.3).max(8.0) * room,
            sibling: base * 1.2 * factor,
            subtree: base * 2.0 * factor,
        }
    }
}

/// The extent across the growth of each generation of a subtree, relative to its root's centre.
type Contour = Vec<(f32, f32)>;

struct Tidy<'a> {
    children: &'a [Vec<usize>],
    cross: &'a [f32],
    spacing: Spacing,
    /// The offset of each box from its parent's centre.
    offset: Vec<f32>,
}

impl Tidy<'_> {
    fn layout(&mut self, node: usize) -> Contour {
        let half = self.cross[node] / 2.0;
        let kids = self.children[node].clone();
        if kids.is_empty() {
            return vec![(-half, half)];
        }
        let mut merged: Contour = Vec::new();
        let mut positions = Vec::with_capacity(kids.len());
        for kid in &kids {
            let contour = self.layout(*kid);
            let shift = if merged.is_empty() {
                0.0
            } else {
                merged
                    .iter()
                    .zip(&contour)
                    .enumerate()
                    .map(|(depth, (m, c))| {
                        let gap = if depth == 0 {
                            self.spacing.sibling
                        } else {
                            self.spacing.subtree
                        };
                        m.1 - c.0 + gap
                    })
                    .fold(f32::NEG_INFINITY, f32::max)
            };
            for (depth, c) in contour.iter().enumerate() {
                let (lo, hi) = (c.0 + shift, c.1 + shift);
                match merged.get_mut(depth) {
                    Some(m) => *m = (m.0.min(lo), m.1.max(hi)),
                    None => merged.push((lo, hi)),
                }
            }
            positions.push(shift);
        }
        let centre = (positions[0] + positions[positions.len() - 1]) / 2.0;
        for (kid, pos) in kids.iter().zip(&positions) {
            self.offset[*kid] = pos - centre;
        }
        let mut contour = vec![(-half, half)];
        contour.extend(merged.iter().map(|(lo, hi)| (lo - centre, hi - centre)));
        contour
    }
}

/// The centre of each box across the growth.
fn cross_positions(chart: &TreeChart, cross: &[f32], spacing: Spacing) -> Vec<f32> {
    let n = chart.boxes.len();
    match chart.layout {
        Layout::Slots => {
            let unit = cross.iter().fold(0.0_f32, |a, b| a.max(*b)) + spacing.sibling;
            chart.boxes.iter().map(|b| b.slot * unit).collect()
        }
        Layout::Tidy => {
            // Blocks: a box and the boxes attached to it, in box order.
            let head = |mut i: usize| {
                let mut guard = 0;
                while let Some(a) = chart.boxes[i].attach.filter(|a| *a < n && *a != i) {
                    i = a;
                    guard += 1;
                    if guard > n {
                        break;
                    }
                }
                i
            };
            let heads: Vec<usize> = (0..n).map(head).collect();
            let mut members: Vec<Vec<usize>> = vec![Vec::new(); n];
            for (i, h) in heads.iter().enumerate() {
                members[*h].push(i);
            }
            let gap = spacing.sibling / 2.0;
            let block_cross: Vec<f32> = members
                .iter()
                .map(|m| {
                    m.iter().map(|i| cross[*i]).sum::<f32>()
                        + gap * m.len().saturating_sub(1) as f32
                })
                .collect();
            let mut children = vec![Vec::new(); n];
            let mut roots = Vec::new();
            for (i, b) in chart.boxes.iter().enumerate() {
                if heads[i] != i {
                    continue;
                }
                match b.parent {
                    Some(p) if p < n && heads[p] != i => children[heads[p]].push(i),
                    _ => roots.push(i),
                }
            }
            let box_cross: &[f32] = cross;
            let cross = &block_cross;
            let mut tidy = Tidy {
                children: &children,
                cross,
                spacing,
                offset: vec![0.0; n],
            };
            let mut pos = vec![0.0; n];
            // The roots with a subtree are laid side by side; the roots alone stack around the first of them (the siblings of a person, around them).
            let main = roots
                .iter()
                .copied()
                .find(|r| !children[*r].is_empty())
                .or(roots.first().copied());
            let mut forest: Contour = Vec::new();
            for root in roots.iter().copied().filter(|r| !children[*r].is_empty()) {
                let contour = tidy.layout(root);
                let shift = if forest.is_empty() {
                    0.0
                } else {
                    forest
                        .iter()
                        .zip(&contour)
                        .map(|(m, c)| m.1 - c.0 + spacing.subtree)
                        .fold(f32::NEG_INFINITY, f32::max)
                };
                for (depth, c) in contour.iter().enumerate() {
                    let (lo, hi) = (c.0 + shift, c.1 + shift);
                    match forest.get_mut(depth) {
                        Some(m) => *m = (m.0.min(lo), m.1.max(hi)),
                        None => forest.push((lo, hi)),
                    }
                }
                pos[root] = shift;
            }
            // Every block from its parent, in box order (a parent comes before its children in a walk from the roots).
            let mut stack: Vec<usize> = roots.clone();
            while let Some(node) = stack.pop() {
                for kid in &children[node] {
                    pos[*kid] = pos[node] + tidy.offset[*kid];
                    stack.push(*kid);
                }
            }
            let alone: Vec<usize> = roots
                .iter()
                .copied()
                .filter(|r| children[*r].is_empty() || Some(*r) == main)
                .collect();
            if alone.len() > 1 {
                let centre = main.map(|m| pos[m]).unwrap_or(0.0);
                let total: f32 = alone.iter().map(|r| cross[*r]).sum::<f32>()
                    + spacing.sibling * (alone.len() - 1) as f32;
                let mut v = centre - total / 2.0;
                for r in alone {
                    pos[r] = v + cross[r] / 2.0;
                    v += cross[r] + spacing.sibling;
                }
            }
            // The boxes of each block, stacked from the block's start.
            let own = box_cross;
            let mut out = vec![0.0; n];
            for (h, m) in members.iter().enumerate() {
                if m.is_empty() {
                    continue;
                }
                let mut v = pos[h] - block_cross[h] / 2.0;
                for i in m {
                    out[*i] = v + own[*i] / 2.0;
                    v += own[*i] + gap;
                }
            }
            out
        }
    }
}

fn lines_of(b: &ChartBox) -> Vec<(TextRole, &str)> {
    b.lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let role = match (b.kind, i) {
                (BoxKind::Person(_), 0) => TextRole::Name,
                _ => TextRole::Detail,
            };
            (role, l.as_str())
        })
        .collect()
}

fn reverse(d: Direction) -> Direction {
    match d {
        Direction::Down => Direction::Up,
        Direction::Up => Direction::Down,
        Direction::Right => Direction::Left,
        Direction::Left => Direction::Right,
    }
}

/// The rectangle of a box from its place along (`u`, from its column's start) and across (`v`, its centre) the growth.
fn rect_at(u: f32, along: f32, v: f32, cross: f32, d: Direction) -> Rect {
    match d {
        Direction::Right => Rect::new(u, v - cross / 2.0, along, cross),
        Direction::Left => Rect::new(-u - along, v - cross / 2.0, along, cross),
        Direction::Down => Rect::new(v - cross / 2.0, u, cross, along),
        Direction::Up => Rect::new(v - cross / 2.0, -u - along, cross, along),
    }
}

/// The boxes' rectangles, before the chart is moved to the origin. Mirrored boxes, with the boxes they hang from, are laid out as a second tree growing the other way, moved so that the boxes the two trees share coincide.
pub fn layout(chart: &TreeChart, theme: &Theme, spacing: Spacing) -> Vec<Rect> {
    if !chart.boxes.iter().any(|b| b.mirrored) {
        return layout_one(chart, theme, spacing);
    }
    let n = chart.boxes.len();
    let forward: Vec<usize> = (0..n).filter(|i| !chart.boxes[*i].mirrored).collect();
    let mut back: Vec<usize> = Vec::new();
    for (i, b) in chart.boxes.iter().enumerate() {
        if b.mirrored {
            if let Some(p) = b.parent.filter(|p| *p < n && !chart.boxes[*p].mirrored)
                && !back.contains(&p)
            {
                back.push(p);
            }
            back.push(i);
        }
    }
    let sub = |indices: &[usize], direction: Direction| {
        let position = |i: usize| indices.iter().position(|j| *j == i);
        TreeChart {
            boxes: indices
                .iter()
                .map(|i| {
                    let b = &chart.boxes[*i];
                    ChartBox {
                        parent: b.parent.and_then(position),
                        attach: b.attach.and_then(position),
                        mirrored: false,
                        ..b.clone()
                    }
                })
                .collect(),
            links: Vec::new(),
            title: None,
            note: None,
            layout: chart.layout,
            direction,
        }
    };
    let front = layout_one(&sub(&forward, chart.direction), theme, spacing);
    let behind = layout_one(&sub(&back, reverse(chart.direction)), theme, spacing);
    let mut rects = vec![Rect::new(0.0, 0.0, 0.0, 0.0); n];
    for (i, r) in forward.iter().zip(&front) {
        rects[*i] = *r;
    }
    // The first shared box (the root) is where the two trees meet.
    let shift = back
        .iter()
        .enumerate()
        .find(|(_, i)| !chart.boxes[**i].mirrored)
        .map(|(k, i)| {
            let at = rects[*i].center();
            let was = behind[k].center();
            (at.x - was.x, at.y - was.y)
        })
        .unwrap_or((0.0, 0.0));
    for (i, r) in back.iter().zip(&behind) {
        if chart.boxes[*i].mirrored {
            rects[*i] = Rect::new(r.x + shift.0, r.y + shift.1, r.width, r.height);
        }
    }
    rects
}

/// The rectangles of a tree that grows one way.
fn layout_one(chart: &TreeChart, theme: &Theme, spacing: Spacing) -> Vec<Rect> {
    let d = chart.direction;
    let horizontal = matches!(d, Direction::Right | Direction::Left);
    let min = theme.box_size(&[(TextRole::Name, "")]);
    let families = theme.plain();
    let sizes: Vec<(f32, f32)> = chart
        .boxes
        .iter()
        .map(|b| {
            let (w, h) = match b.kind {
                BoxKind::Person(_) => theme.box_size_with(&lines_of(b), b.image.is_some()),
                BoxKind::Family => families.box_size(&lines_of(b)),
            };
            (w.max(min.0), h.max(min.1))
        })
        .collect();
    let (along, cross): (Vec<f32>, Vec<f32>) = sizes
        .iter()
        .map(|(w, h)| if horizontal { (*w, *h) } else { (*h, *w) })
        .unzip();
    let columns = chart.boxes.iter().map(|b| b.column + 1).max().unwrap_or(0);
    let mut column_size = vec![0.0_f32; columns];
    for (b, a) in chart.boxes.iter().zip(&along) {
        column_size[b.column] = column_size[b.column].max(*a);
    }
    let mut column_start = vec![0.0_f32; columns];
    for c in 1..columns {
        column_start[c] = column_start[c - 1] + column_size[c - 1] + spacing.column;
    }
    let v = cross_positions(chart, &cross, spacing);
    chart
        .boxes
        .iter()
        .enumerate()
        .map(|(i, b)| {
            rect_at(
                column_start[b.column],
                column_size[b.column],
                v[i],
                cross[i],
                d,
            )
        })
        .collect()
}

/// The point of a box where a line toward the next column (`outward`) or from the previous one leaves it.
fn anchor(r: &Rect, d: Direction, outward: bool) -> Point {
    let c = r.center();
    match (d, outward) {
        (Direction::Right, true) | (Direction::Left, false) => Point::new(r.right(), c.y),
        (Direction::Right, false) | (Direction::Left, true) => Point::new(r.x, c.y),
        (Direction::Down, true) | (Direction::Up, false) => Point::new(c.x, r.bottom()),
        (Direction::Down, false) | (Direction::Up, true) => Point::new(c.x, r.y),
    }
}

/// Draw a tree chart: links under boxes, labels above them, then the title and the note around the tree.
pub fn render(chart: &TreeChart, theme: &Theme, spacing: Spacing) -> Scene {
    let rects = layout(chart, theme, spacing);
    let mut scene = Scene::new(0.0, 0.0);
    for (n, link) in chart.links.iter().enumerate() {
        let (Some(first), false) = (link.from.first(), link.to.is_empty()) else {
            continue;
        };
        let d = if link.to.iter().any(|i| chart.boxes[*i].mirrored) {
            reverse(chart.direction)
        } else {
            chart.direction
        };
        let from: Vec<Point> = link
            .from
            .iter()
            .map(|i| anchor(&rects[*i], d, true))
            .collect();
        let to: Vec<Point> = link
            .to
            .iter()
            .map(|i| anchor(&rects[*i], d, false))
            .collect();
        let (edge, _) = to_local(from[0], d);
        let edge = link
            .from
            .iter()
            .map(|i| to_local(anchor(&rects[*i], d, true), d).0)
            .fold(edge, f32::max);
        let mid_u = edge + spacing.column / 2.0;
        // `mid` as branch_at takes it: a world coordinate along the growth.
        let mid_point = to_world(mid_u, 0.0, d);
        let mid = if matches!(d, Direction::Right | Direction::Left) {
            mid_point.x
        } else {
            mid_point.y
        };
        let id = format!("L{n}");
        if from.len() == 1 {
            let depth = chart.boxes[*first].column;
            scene.push(theme.branch_at_depth(&id, from[0], &to, d, link.kind, Some(mid), depth));
        } else {
            let vs: Vec<f32> = from.iter().map(|p| to_local(*p, d).1).collect();
            let lo = vs.iter().copied().fold(f32::INFINITY, f32::min);
            let hi = vs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let join = to_world(mid_u, (lo + hi) / 2.0, d);
            scene.push(Item::group(
                &id,
                vec![
                    theme.branch_at("", join, &to, d, link.kind, Some(mid)),
                    theme.branch_at("", join, &from, reverse(d), link.kind, Some(mid)),
                ],
            ));
        }
    }
    // A trunk under the root, when the tree grows one way only (an hourglass has none).
    let root = (!chart.boxes.iter().any(|b| b.mirrored))
        .then(|| chart.boxes.iter().position(|b| b.column == 0))
        .flatten();
    if theme.trunk
        && let Some(root) = root
    {
        scene.push(theme.trunk(
            anchor(&rects[root], chart.direction, false),
            chart.direction,
            spacing.column * 1.6,
        ));
    }
    let (label_font, label_size) = theme.typography.detail;
    let plain = theme.plain();
    for (b, r) in chart.boxes.iter().zip(&rects) {
        scene.push(match b.kind {
            BoxKind::Person(accent) => {
                theme.portrait_box(&b.id, *r, accent, &lines_of(b), b.image.as_ref())
            }
            BoxKind::Family => plain.person_box(&b.id, *r, Accent::Neutral, &lines_of(b)),
        });
        if let Some(label) = &b.label {
            let m = text::metrics(label_font, label_size);
            scene.push(Item::Text(TextRun::at(
                Point::new(r.x, r.y - m.descent - 0.4),
                text::shape(label, label_font, label_size),
                theme.palette.muted,
                Align::Start,
            )));
        }
    }
    let tree = scene
        .content_bounds()
        .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
    let gap = spacing.subtree.max(4.0);
    let mut top = tree.y;
    let mut bottom = tree.bottom();
    if let Some((lines, corner)) = &chart.note {
        let roles: Vec<(TextRole, &str)> = lines
            .iter()
            .map(|l| (TextRole::Detail, l.as_str()))
            .collect();
        let (w, h) = plain.box_size(&roles);
        let x = match corner {
            Corner::TopLeft | Corner::BottomLeft => tree.x,
            Corner::TopRight | Corner::BottomRight => tree.right() - w,
        };
        let y = match corner {
            Corner::TopLeft | Corner::TopRight => {
                top -= h + gap;
                top
            }
            Corner::BottomLeft | Corner::BottomRight => {
                let y = bottom + gap;
                bottom = y + h;
                y
            }
        };
        scene.push(plain.person_box("note", Rect::new(x, y, w, h), Accent::Neutral, &roles));
    }
    if let Some(title) = &chart.title {
        let (font, size) = theme.typography.title;
        let m = text::metrics(font, size);
        scene.push(Item::Text(TextRun::at(
            Point::new(tree.x, top - gap - m.descent),
            text::shape(title, font, size),
            theme.palette.text,
            Align::Start,
        )));
    }
    let _ = bottom;
    scene.fit_to_content(2.0);
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pedigree of `generations`, with the ancestors whose Sosa number is in `missing` (and theirs) left out.
    fn pedigree(
        generations: u32,
        missing: &[usize],
        layout: Layout,
        direction: Direction,
    ) -> TreeChart {
        let mut boxes = Vec::new();
        let mut index_of = std::collections::HashMap::new();
        for g in 0..generations {
            for sosa in (1usize << g)..(1usize << (g + 1)) {
                if missing.iter().any(|m| {
                    let mut s = sosa;
                    while s > *m {
                        s /= 2;
                    }
                    s == *m
                }) {
                    continue;
                }
                let parent = if sosa == 1 {
                    None
                } else {
                    index_of.get(&(sosa / 2)).copied()
                };
                index_of.insert(sosa, boxes.len());
                let slot = ((sosa - (1 << g)) * 2 + 1) as f32
                    * (1u32 << (generations - 1 - g)) as f32
                    / 2.0;
                boxes.push(ChartBox {
                    attach: None,
                    mirrored: false,
                    id: format!("S{sosa}"),
                    column: g as usize,
                    parent,
                    kind: BoxKind::Person(if sosa % 2 == 0 {
                        Accent::Male
                    } else {
                        Accent::Female
                    }),
                    lines: vec![format!("Person {sosa}"), "1900 – 1980".to_owned()],
                    label: None,
                    slot,
                    image: None,
                });
            }
        }
        TreeChart {
            boxes,
            links: Vec::new(),
            title: None,
            note: None,
            layout,
            direction,
        }
    }

    #[test]
    fn tidy_boxes_do_not_overlap_and_parents_are_centred() {
        let theme = Theme::classique_saga();
        for d in [Direction::Right, Direction::Up] {
            let chart = pedigree(6, &[5, 13, 24], Layout::Tidy, d);
            let spacing = Spacing::of(&theme, 1.0);
            let rects = layout(&chart, &theme, spacing);
            for (i, a) in rects.iter().enumerate() {
                for b in &rects[i + 1..] {
                    assert!(!a.overlaps(b), "{d:?} {a:?} {b:?}");
                }
            }
            for (i, b) in chart.boxes.iter().enumerate() {
                let kids: Vec<usize> = (0..chart.boxes.len())
                    .filter(|k| chart.boxes[*k].parent == Some(i))
                    .collect();
                if kids.len() == 2 {
                    let c = |r: &Rect| {
                        if d == Direction::Right {
                            r.center().y
                        } else {
                            r.center().x
                        }
                    };
                    let mid = (c(&rects[kids[0]]) + c(&rects[kids[1]])) / 2.0;
                    assert!((c(&rects[i]) - mid).abs() < 1e-3, "{} not centred", b.id);
                }
            }
        }
    }

    #[test]
    fn tidy_is_more_compact_than_slots() {
        let theme = Theme::classique_saga();
        let spacing = Spacing::of(&theme, 1.0);
        let height = |layout| {
            let rects = layout_of(
                &pedigree(6, &[3, 5, 9], layout, Direction::Right),
                &theme,
                spacing,
            );
            let lo = rects.iter().map(|r| r.y).fold(f32::INFINITY, f32::min);
            let hi = rects
                .iter()
                .map(|r| r.bottom())
                .fold(f32::NEG_INFINITY, f32::max);
            hi - lo
        };
        assert!(height(Layout::Tidy) < height(Layout::Slots));
    }

    #[test]
    fn a_living_tree_stands_on_its_trunk() {
        let theme = Theme::arbre_vivant();
        let chart = pedigree(3, &[], Layout::Tidy, Direction::Up);
        let scene = render(&chart, &theme, Spacing::of(&theme, 1.0));
        let bounds = |id: &str| {
            scene
                .items
                .iter()
                .find(|i| matches!(i, Item::Group { id: Some(g), .. } if g == id))
                .and_then(Item::bounds)
                .unwrap()
        };
        let (root, trunk) = (bounds("S1"), bounds("trunk"));
        assert!(
            trunk.y >= root.y + root.height / 2.0,
            "{trunk:?} under {root:?}"
        );
        assert!(trunk.x < root.center().x && trunk.right() > root.center().x);
        // Other themes have no trunk.
        let plain = render(&chart, &Theme::classique_saga(), Spacing::of(&theme, 1.0));
        assert!(
            !plain
                .items
                .iter()
                .any(|i| matches!(i, Item::Group { id: Some(g), .. } if g == "trunk"))
        );
    }

    fn layout_of(chart: &TreeChart, theme: &Theme, spacing: Spacing) -> Vec<Rect> {
        layout(chart, theme, spacing)
    }

    #[test]
    fn mirrored_boxes_grow_the_other_way_from_the_root() {
        let theme = Theme::moderne();
        for direction in [Direction::Right, Direction::Down] {
            // A centre person, two children, and two parents mirrored to the other side.
            let mut chart = pedigree(1, &[], Layout::Tidy, direction);
            for (k, mirrored) in [(1, false), (2, false), (3, true), (4, true)] {
                chart.boxes.push(ChartBox {
                    id: format!("P{k}"),
                    column: 1,
                    parent: Some(0),
                    attach: None,
                    mirrored,
                    kind: BoxKind::Person(Accent::Unknown),
                    lines: vec![format!("Person {k}")],
                    label: None,
                    slot: 0.0,
                    image: None,
                });
            }
            let rects = layout(&chart, &theme, Spacing::of(&theme, 1.0));
            for (i, a) in rects.iter().enumerate() {
                for b in &rects[i + 1..] {
                    assert!(!a.overlaps(b), "{direction:?}: {a:?} overlaps {b:?}");
                }
            }
            let along = |r: &Rect| {
                if direction == Direction::Right {
                    r.center().x
                } else {
                    r.center().y
                }
            };
            let centre = along(&rects[0]);
            assert!(along(&rects[1]) > centre && along(&rects[2]) > centre);
            assert!(along(&rects[3]) < centre && along(&rects[4]) < centre);
            // Each half is centred on the root.
            let across = |r: &Rect| {
                if direction == Direction::Right {
                    r.center().y
                } else {
                    r.center().x
                }
            };
            let mid = |a: usize, b: usize| (across(&rects[a]) + across(&rects[b])) / 2.0;
            assert!((mid(1, 2) - across(&rects[0])).abs() < 1e-3);
            assert!((mid(3, 4) - across(&rects[0])).abs() < 1e-3);
        }
    }

    #[test]
    fn a_block_stacks_its_boxes_and_its_children_hang_from_it() {
        let theme = Theme::moderne();
        let person =
            |id: &str, column: usize, parent: Option<usize>, attach: Option<usize>| ChartBox {
                id: id.to_owned(),
                column,
                parent,
                attach,
                mirrored: false,
                kind: BoxKind::Person(Accent::Unknown),
                lines: vec![id.to_owned()],
                label: None,
                slot: 0.0,
                image: None,
            };
        // A person, their marriage and their spouse in column 0; two children hang from the marriage, one with a spouse of their own.
        let chart = TreeChart {
            boxes: vec![
                person("Father", 0, None, None),
                person("Marriage", 0, None, Some(0)),
                person("Mother", 0, None, Some(1)),
                person("Child 1", 1, Some(1), None),
                person("Spouse 1", 1, None, Some(3)),
                person("Child 2", 1, Some(2), None),
            ],
            links: Vec::new(),
            title: None,
            note: None,
            layout: Layout::Tidy,
            direction: Direction::Right,
        };
        let rects = layout(&chart, &theme, Spacing::of(&theme, 1.0));
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[i + 1..] {
                assert!(!a.overlaps(b), "{a:?} overlaps {b:?}");
            }
        }
        // The block's boxes follow each other, and the spouse comes right after their child.
        assert!(rects[0].y < rects[1].y && rects[1].y < rects[2].y);
        assert!(rects[3].y < rects[4].y && rects[4].y < rects[5].y);
        // The parents' block is centred on their first and last child's blocks.
        let block = |a: usize, b: usize| (rects[a].y + rects[b].bottom()) / 2.0;
        assert!((block(0, 2) - (block(3, 4) + block(5, 5)) / 2.0).abs() < 1e-3);
    }

    #[test]
    fn siblings_stack_around_the_root() {
        let theme = Theme::moderne();
        let mut chart = pedigree(3, &[], Layout::Tidy, Direction::Right);
        for k in 0..2 {
            chart.boxes.push(ChartBox {
                attach: None,
                mirrored: false,
                id: format!("sib{k}"),
                column: 0,
                parent: None,
                kind: BoxKind::Person(Accent::Unknown),
                lines: vec![format!("Sibling {k}")],
                label: None,
                slot: 0.0,
                image: None,
            });
        }
        let spacing = Spacing::of(&theme, 1.0);
        let rects = layout(&chart, &theme, spacing);
        let col0: Vec<&Rect> = chart
            .boxes
            .iter()
            .zip(&rects)
            .filter(|(b, _)| b.column == 0)
            .map(|(_, r)| r)
            .collect();
        assert_eq!(col0.len(), 3);
        for (i, a) in rects.iter().enumerate() {
            for b in &rects[i + 1..] {
                assert!(!a.overlaps(b));
            }
        }
        let parents_mid = (rects[1].center().y + rects[2].center().y) / 2.0;
        let lo = col0.iter().map(|r| r.y).fold(f32::INFINITY, f32::min);
        let hi = col0
            .iter()
            .map(|r| r.bottom())
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(((lo + hi) / 2.0 - parents_mid).abs() < 1e-3);
    }
}
