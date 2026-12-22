//! A specimen of a theme: a few boxes and branches of a made-up family, for the snapshot tests and the chart gallery (`just chart-gallery`). The names are synthetic.

use crate::scene::{Align, Item, Point, Rect, Scene, TextRun};
use crate::style::{Accent, Direction, LineKind, TextRole, Theme};
use crate::text;

struct Person {
    id: &'static str,
    accent: Accent,
    lines: [&'static str; 3],
}

const ROOT: Person = Person {
    id: "P1",
    accent: Accent::Male,
    lines: ["Jean Martin", "1902 – 1978", "Nantes"],
};
const CHILDREN: [Person; 3] = [
    Person {
        id: "P2",
        accent: Accent::Female,
        lines: ["Marie Martin", "1931 – 2010", "Rennes"],
    },
    Person {
        id: "P3",
        accent: Accent::Male,
        lines: ["Louis Martin", "1934", "Saint-Nazaire"],
    },
    Person {
        id: "P4",
        accent: Accent::Unknown,
        lines: ["Camille Martin", "1938 – 1939", ""],
    },
];
const PARENTS: [Person; 2] = [
    Person {
        id: "P5",
        accent: Accent::Male,
        lines: ["Pierre Martin", "1870 – 1931", "Vannes"],
    },
    Person {
        id: "P6",
        accent: Accent::Female,
        lines: ["Anne Le Goff", "1875 – 1950", "Quimper"],
    },
];

fn lines(p: &Person) -> Vec<(TextRole, &'static str)> {
    let mut l = vec![(TextRole::Name, p.lines[0])];
    for d in &p.lines[1..] {
        if !d.is_empty() {
            l.push((TextRole::Detail, d));
        }
    }
    l
}

/// The specimen of `theme`: a title, a parent above three children (a branch growing down), and the parent's own parents to the right (a branch growing right), with one adoption link dashed.
pub fn specimen(theme: &Theme) -> Scene {
    let mut scene = Scene::new(0.0, 0.0);
    let gap = 8.0;
    let all: Vec<&Person> = std::iter::once(&ROOT)
        .chain(&CHILDREN)
        .chain(&PARENTS)
        .collect();
    let (w, h) = all
        .iter()
        .map(|p| theme.box_size(&lines(p)))
        .fold((0.0_f32, 0.0_f32), |(w, h), (bw, bh)| {
            (w.max(bw), h.max(bh))
        });

    let (title_font, title_size) = theme.typography.title;
    scene.push(Item::Text(TextRun::at(
        Point::new(0.0, 0.0),
        text::shape(&format!("Saga — {}", theme.id), title_font, title_size),
        theme.palette.text,
        Align::Start,
    )));

    let top = 12.0;
    let row_width = 3.0 * w + 2.0 * gap;
    let root = Rect::new((row_width - w) / 2.0, top, w, h);
    let children: Vec<Rect> = (0..3)
        .map(|i| Rect::new(i as f32 * (w + gap), top + h + 4.0 * gap, w, h))
        .collect();
    let anchors: Vec<Point> = children
        .iter()
        .map(|r| Point::new(r.center().x, r.y))
        .collect();
    scene.push(theme.branch(
        "B1",
        Point::new(root.center().x, root.bottom()),
        &anchors[..2],
        Direction::Down,
        LineKind::Birth,
    ));
    scene.push(theme.branch(
        "B2",
        Point::new(root.center().x, root.bottom()),
        &anchors[2..],
        Direction::Down,
        LineKind::Other,
    ));

    let px = root.right() + 4.0 * gap;
    let parents: Vec<Rect> = [-1.0, 1.0]
        .iter()
        .map(|s| {
            Rect::new(
                px,
                root.center().y + s * (h / 2.0 + gap / 2.0) - h / 2.0,
                w,
                h,
            )
        })
        .collect();
    let panchors: Vec<Point> = parents
        .iter()
        .map(|r| Point::new(r.x, r.center().y))
        .collect();
    scene.push(theme.branch(
        "B3",
        Point::new(root.right(), root.center().y),
        &panchors,
        Direction::Right,
        LineKind::Birth,
    ));

    scene.push(theme.person_box(ROOT.id, root, ROOT.accent, &lines(&ROOT)));
    for (p, r) in CHILDREN.iter().zip(&children) {
        scene.push(theme.person_box(p.id, *r, p.accent, &lines(p)));
    }
    for (p, r) in PARENTS.iter().zip(&parents) {
        scene.push(theme.person_box(p.id, *r, p.accent, &lines(p)));
    }
    scene.fit_to_content(8.0);
    scene
}
