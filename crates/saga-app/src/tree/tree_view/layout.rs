//! Where the tree view puts its boxes, its lines and the person's family, at zoom 1: the ancestors on the right of the person, as in the D4 mockup, or above them.

/// A box's place on the surface, at zoom 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Slot {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Slot {
    pub fn mid_x(&self) -> f32 {
        self.x + self.w / 2.
    }

    pub fn mid_y(&self) -> f32 {
        self.y + self.h / 2.
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// The smallest place that holds both.
    pub fn union(&self, other: &Slot) -> Slot {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Slot {
            x,
            y,
            w: self.right().max(other.right()) - x,
            h: self.bottom().max(other.bottom()) - y,
        }
    }

    /// The place with `margin` more on every side.
    pub fn inflate(&self, margin: f32) -> Slot {
        Slot {
            x: self.x - margin,
            y: self.y - margin,
            w: self.w + 2. * margin,
            h: self.h + 2. * margin,
        }
    }
}

/// The width of the children's column, on the left of the person.
pub const CHILDREN_W: f32 = 190.;
/// The width of the children's rows, under the person of a vertical tree or of the wheel.
pub const CHILDREN_ROW_W: f32 = 500.;
pub const MARGIN: f32 = 24.;
pub const COLUMN_GAP: f32 = 30.;
/// The height of a brother, a sister, a spouse or a child, and of the title above them.
pub const KIN_ROW: f32 = 30.;
pub const KIN_TITLE: f32 = 22.;
/// The height a picture adds to the boxes of a vertical tree, where it is above the name.
pub const PHOTO: f32 = 40.;
/// The width of the columns beside the person of a vertical tree.
const KIN_W: f32 = 230.;

/// The size of a box in generation `g`: smaller as the tree goes back, as in the mockup.
fn box_size(generation: usize) -> (f32, f32) {
    match generation {
        0 => (220., 70.),
        1 => (222., 62.),
        2 => (196., 56.),
        3 => (170., 50.),
        _ => (154., 44.),
    }
}

/// [`box_size`] in a vertical tree: narrow, the given name above the surname.
fn tall_box_size(generation: usize) -> (f32, f32) {
    match generation {
        0 => (190., 76.),
        1 => (180., 72.),
        2 => (150., 70.),
        3 => (116., 68.),
        _ => (104., 66.),
    }
}

/// The place of every slot of a tree of `generations` generations: each generation is a column, and each box is centred on the span its ancestors take in the last column.
pub fn layout(generations: usize) -> Vec<Slot> {
    layout_spaced(generations, 10.)
}

/// [`layout`] with `gap` between two boxes of the last column: wider when the marriage dates are written between the parents.
pub fn layout_spaced(generations: usize, gap: f32) -> Vec<Slot> {
    let last = generations - 1;
    let row = box_size(last).1 + gap;
    let height = (1usize << last) as f32 * row;
    let mut slots = Vec::with_capacity((1 << generations) - 1);
    let mut x = MARGIN + CHILDREN_W + COLUMN_GAP;
    for generation in 0..generations {
        let (w, h) = box_size(generation);
        let count = 1usize << generation;
        let span = height / count as f32;
        for i in 0..count {
            let mid = MARGIN + span * (i as f32 + 0.5);
            slots.push(Slot {
                x,
                y: mid - h / 2.,
                w,
                h,
            });
        }
        x += w + COLUMN_GAP;
    }
    slots
}

/// The place of every slot of a vertical tree: the person at the bottom, a row for each generation above, `gap` between two rows. The generations of `photos` have the room of a picture.
pub fn layout_vertical(generations: usize, gap: f32, photos: &[bool]) -> Vec<Slot> {
    let last = generations - 1;
    let column = tall_box_size(last).0 + 8.;
    // The boxes of the first generations are wider than those above them.
    let width = (0..generations)
        .map(|g| (1usize << g) as f32 * (tall_box_size(g).0 + 8.))
        .fold((1usize << last) as f32 * column, f32::max);
    let mut slots = Vec::with_capacity((1 << generations) - 1);
    let mut y = 0.;
    for generation in 0..generations {
        let (w, mut h) = tall_box_size(generation);
        if photos.get(generation).copied().unwrap_or(false) {
            h += PHOTO;
        }
        y -= h;
        let count = 1usize << generation;
        let span = width / count as f32;
        for i in 0..count {
            slots.push(Slot {
                x: span * (i as f32 + 0.5) - w / 2.,
                y,
                w,
                h,
            });
        }
        y -= gap;
    }
    slots
}

/// The line from a person to a parent, in three strokes of width `stroke`: to the middle of the gap, along it, then to the parent.
pub fn elbow(child: Slot, parent: Slot, vertical: bool, stroke: f32) -> [Slot; 3] {
    let half = stroke / 2.;
    if vertical {
        let mid = (child.y + parent.bottom()) / 2.;
        let (from, to) = (child.mid_x(), parent.mid_x());
        [
            Slot {
                x: from - half,
                y: mid,
                w: stroke,
                h: child.y - mid,
            },
            Slot {
                x: from.min(to) - half,
                y: mid - half,
                w: (from - to).abs() + stroke,
                h: stroke,
            },
            Slot {
                x: to - half,
                y: parent.bottom(),
                w: stroke,
                h: mid - parent.bottom(),
            },
        ]
    } else {
        let mid = (child.right() + parent.x) / 2.;
        let (from, to) = (child.mid_y(), parent.mid_y());
        [
            Slot {
                x: child.right(),
                y: from - half,
                w: mid - child.right(),
                h: stroke,
            },
            Slot {
                x: mid - half,
                y: from.min(to) - half,
                w: stroke,
                h: (from - to).abs() + stroke,
            },
            Slot {
                x: mid,
                y: to - half,
                w: parent.x - mid,
                h: stroke,
            },
        ]
    }
}

/// Where the person's children, brothers and sisters, and spouses are listed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KinPlaces {
    pub children: Slot,
    pub siblings: Slot,
    pub spouses: Slot,
}

/// The height of a list of `count` people under its title.
fn list_height(count: usize) -> f32 {
    KIN_TITLE + KIN_ROW * count as f32
}

/// The children in centred rows of at most [`CHILDREN_ROW_W`], from `top`; three to a row at least, which bounds their height.
pub fn children_rows(mid_x: f32, top: f32, count: usize) -> Slot {
    Slot {
        x: mid_x - CHILDREN_ROW_W / 2.,
        y: top,
        w: CHILDREN_ROW_W,
        h: list_height(count.div_ceil(3)),
    }
}

/// The family around the person's box: on its left, above and under it, or beside and under it in a vertical tree.
pub fn kin_places(
    root: Slot,
    vertical: bool,
    children: usize,
    siblings: usize,
    spouses: usize,
) -> KinPlaces {
    if vertical {
        let beside = |x: f32, count: usize| Slot {
            x,
            y: root.y,
            w: KIN_W,
            h: list_height(count),
        };
        let siblings = beside(root.x - MARGIN - KIN_W, siblings);
        let spouses = beside(root.right() + MARGIN, spouses);
        let bottom = [
            root.bottom(),
            if siblings.h > KIN_TITLE {
                siblings.bottom()
            } else {
                root.y
            },
            if spouses.h > KIN_TITLE {
                spouses.bottom()
            } else {
                root.y
            },
        ]
        .into_iter()
        .fold(f32::MIN, f32::max);
        return KinPlaces {
            children: children_rows(root.mid_x(), bottom + 18., children),
            siblings,
            spouses,
        };
    }
    let height = list_height(children);
    KinPlaces {
        children: Slot {
            x: MARGIN,
            y: root.mid_y() - height / 2.,
            w: CHILDREN_W,
            h: height,
        },
        siblings: Slot {
            x: root.x,
            y: root.y - 12. - list_height(siblings),
            w: root.w,
            h: list_height(siblings),
        },
        spouses: Slot {
            x: root.x,
            y: root.bottom() + 12.,
            w: root.w,
            h: list_height(spouses),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::pedigree::MAX_GENERATIONS;

    #[test]
    fn layout_centres_each_person_on_their_ancestors() {
        let slots = layout(4);
        assert_eq!(slots.len(), 15);
        // The person between their parents, each parent between theirs.
        for index in 0..7 {
            let (father, mother) = (slots[2 * index + 1], slots[2 * index + 2]);
            let middle = (father.mid_y() + mother.mid_y()) / 2.;
            assert!((slots[index].mid_y() - middle).abs() < 0.01, "slot {index}");
            assert!(father.x > slots[index].x + slots[index].w);
        }
        // The last generation does not overlap.
        let last = &slots[7..];
        for pair in last.windows(2) {
            assert!(pair[0].y + pair[0].h <= pair[1].y);
        }
        assert_eq!(layout(MAX_GENERATIONS).len(), 255);
    }

    #[test]
    fn a_vertical_tree_has_the_ancestors_above() {
        for generations in 1..=MAX_GENERATIONS {
            let slots = layout_vertical(generations, 32., &[true, false]);
            assert_eq!(slots.len(), (1 << generations) - 1);
            for index in 0..slots.len() / 2 {
                let (father, mother) = (slots[2 * index + 1], slots[2 * index + 2]);
                let middle = (father.mid_x() + mother.mid_x()) / 2.;
                assert!((slots[index].mid_x() - middle).abs() < 0.1, "slot {index}");
                assert!(father.bottom() < slots[index].y);
            }
            // No generation overlaps, the first ones included.
            for generation in 0..generations {
                let row = &slots[(1 << generation) - 1..(1 << (generation + 1)) - 1];
                for pair in row.windows(2) {
                    assert!(pair[0].right() <= pair[1].x, "generation {generation}");
                }
            }
        }
    }

    #[test]
    fn a_line_joins_a_person_to_a_parent() {
        for vertical in [false, true] {
            let slots = if vertical {
                layout_vertical(3, 32., &[])
            } else {
                layout(3)
            };
            for (child, parent) in [(0, 1), (0, 2), (2, 5)] {
                let (child, parent) = (slots[child], slots[parent]);
                let strokes = elbow(child, parent, vertical, 2.);
                let whole = strokes[0].union(&strokes[1]).union(&strokes[2]);
                assert!(strokes.iter().all(|s| s.w > 0. && s.h > 0.));
                if vertical {
                    assert_eq!(whole.y, parent.bottom());
                    assert_eq!(whole.bottom(), child.y);
                } else {
                    assert_eq!(whole.x, child.right());
                    assert_eq!(whole.right(), parent.x);
                }
            }
        }
    }
}
