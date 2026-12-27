//! Lignées: the family as a diagram, in flat blocks, with a colour for each generation and lines between the relatives.

use super::model::Branch;
use std::rc::Rc;

use saga_chart::boxes::{Node, Place, Sheet, Sides, TextAlign, column, draw, free, row, space};
use saga_chart::scene::{Color, Fill, Item, Link, Path, Point, Rect, Stroke};
use saga_chart::text::FontId;

use saga_model::eventtype::EventType;

use super::kit::{
    Cx, Frame, Icon, MapLook, Mention, Prose, Shape, Type, cover as covering, flow, indexed, map,
    photo, rows, whole,
};
use super::layout::{End, Layout, Numbered, Rank, Relative};
use super::model::{
    Anniversary, Child, Entry, Family, Grid, Groups, Kind, Life, Moment, Page, Partner, PlaceCard,
    Row, Sources, beside, dates, wedding,
};
use super::people::{Fact, Person, Photo, joined};
use super::record::Para;
use super::{Chapter, Records, heading};

const N: Color = Color::hex(0x1d3354);
const TEAL: Color = Color::hex(0x1f7a80);
const ORANGE: Color = Color::hex(0xe39a2d);
const NAVY_TINT: Color = Color::hex(0xdfe6f0);
const TEAL_TINT: Color = Color::hex(0xd9ecec);
const ORANGE_TINT: Color = Color::hex(0xfbecd2);
const GREY: Color = Color::hex(0xeef0f2);
const MUTED: Color = Color::hex(0x55606e);
const DARK_TEAL: Color = Color::hex(0x17626a);
const DARK_ORANGE: Color = Color::hex(0x96590a);
const PALE: Color = Color::hex(0xc3d0e3);
const SUN: Color = Color::hex(0xf0b75c);
const WHITE: Color = Color::WHITE;

const TITLE: Type = Type::new(FontId::ArchivoTitle, 62.0, N, 1.0);
const H2: Type = Type::new(FontId::ArchivoTitle, 21.0, N, 1.2);
const BODY: Type = Type::new(FontId::ArchivoRegular, 15.0, N, 1.5);
const BOLD: Type = Type::new(FontId::ArchivoBold, 15.0, N, 1.2);
const SMALL: Type = Type::new(FontId::ArchivoRegular, 13.0, N, 1.3);
const LABEL: Type = Type::new(FontId::ArchivoBold, 14.0, MUTED, 1.4);

const SIDE: f32 = 64.0;
/// The thickness of the lines between the relatives.
const WIRE: f32 = 2.0;

/// The colours of a block: its ground, its text, and its strong text and silhouettes.
#[derive(Clone, Copy)]
struct Hue {
    ground: Color,
    ink: Color,
    strong: Color,
}

const NAVY: Hue = hue(N, WHITE, PALE);
const FULL: Hue = hue(TEAL, WHITE, WHITE);
const BLUE: Hue = hue(NAVY_TINT, N, N);
const GREEN: Hue = hue(TEAL_TINT, N, DARK_TEAL);
const SAND: Hue = hue(ORANGE_TINT, N, DARK_ORANGE);
const ASH: Hue = hue(GREY, N, MUTED);

const fn hue(ground: Color, ink: Color, strong: Color) -> Hue {
    Hue {
        ground,
        ink,
        strong,
    }
}

/// The colour of a generation, from the first one.
fn of_level(level: usize) -> Hue {
    match level {
        0 => FULL,
        l => [BLUE, GREEN, SAND][(l - 1) % 3],
    }
}

impl Hue {
    fn face(self, person: &Person, w: f32, h: f32) -> Node {
        Frame {
            ground: self.ground,
            ink: self.strong,
            shape: Shape::Round(0.0),
        }
        .portrait(person, w, h)
    }
}

fn prose(plain: Type) -> Prose {
    Prose {
        plain,
        bold: FontId::ArchivoBold,
        italic: FontId::InterItalic,
        note: DARK_TEAL,
    }
}

fn inner(cx: &Cx) -> f32 {
    cx.width - 2.0 * SIDE
}

fn wire() -> Stroke {
    Stroke::solid(N, WIRE)
}

/// Lines between the boxes: each a rectangle, in a room `w` by `h`.
fn wires(w: f32, h: f32, lines: Vec<(f32, f32, f32, f32)>) -> Node {
    draw(w, h, move |_, _| {
        lines
            .iter()
            .map(|(x, y, w, h)| Item::fill(Path::rect(Rect::new(*x, *y, *w, *h)), Fill::solid(N)))
            .collect()
    })
}

fn foot(cx: &Cx, left: f32) -> Rc<dyn Fn(usize) -> Node> {
    let book = cx.book.to_owned();
    let made = cx.words.t("Made with Saga");
    let small = SMALL.size(12.0).color(MUTED);
    Rc::new(move |page| {
        row(vec![
            small.t(&book).flex(1.0),
            small.t(&made),
            H2.size(22.0)
                .t(&(page + 1).to_string())
                .align(TextAlign::Right)
                .flex(1.0),
        ])
        .gap(12.0)
        .place(Place::End)
        .left(left)
    })
}

/// A sheet without a band.
fn plain(cx: &Cx, body: Vec<Node>) -> Sheet {
    Sheet {
        margins: [60.0, SIDE, 40.0, SIDE],
        background: None,
        body,
        head: None,
        foot: Some(foot(cx, 0.0)),
    }
}

/// A sheet that starts with a band of colour as wide as the page.
fn banded(cx: &Cx, band: Node, body: Vec<Node>) -> Sheet {
    let mut all = vec![column(vec![band]).page_wide().bottom(36.0)];
    all.extend(body);
    Sheet {
        margins: [0.0, SIDE, 40.0, SIDE],
        background: None,
        body: all,
        head: Some(Rc::new(|_| space(1.0, 56.0))),
        foot: Some(foot(cx, 0.0)),
    }
}

/// The band of a list: its title and what it tells.
fn band(cx: &Cx, title: &str, detail: &str, ground: Color) -> Node {
    let ink = if ground == ORANGE { N } else { WHITE };
    let mut lines = vec![TITLE.color(ink).fitted(title, inner(cx), 1).t(title)];
    if !detail.is_empty() {
        lines.push(BODY.size(18.0).color(ink).t(detail).top(8.0));
    }
    column(lines)
        .pads(48.0, SIDE, 30.0, SIDE)
        .background(ground)
}

fn listed(cx: &Cx, page: &Page, ground: Color, body: Vec<Node>) -> Sheet {
    let (title, detail, ..) = heading(page, &cx.words, cx.look.theme);
    banded(cx, band(cx, &title, &detail, ground), body)
}

fn h2(text: &str, top: f32) -> Node {
    H2.t(text).top(top).bottom(10.0).whole().with_next()
}

/// "1926 – 1998, p. 23".
fn known(cx: &Cx, person: &Person) -> String {
    joined(&[&dates(&cx.words, person), &cx.page_text(person)])
}

fn mark(node: Node, person: Option<&Rc<Person>>) -> Node {
    match person {
        Some(p) => indexed(node, p),
        None => node,
    }
}

/// The dashed frame of someone not found yet, with a question mark.
fn missing(w: f32, h: f32, number: &str) -> Node {
    let frame = draw(w, h, |w, h| {
        let r = Rect::new(1.0, 1.0, w - 2.0, h - 2.0);
        let line = Stroke::dashed(DARK_ORANGE, 2.0, &[5.0, 4.0]);
        vec![Item::stroke(Path::rect(r), line)]
    });
    let big = TITLE
        .size((h * 0.5).min(40.0))
        .color(DARK_ORANGE)
        .t("?")
        .align(TextAlign::Center);
    let mut lines = vec![big];
    if !number.is_empty() {
        lines.push(LABEL.color(DARK_ORANGE).t(number).align(TextAlign::Center));
    }
    let words = column(lines).width(w);
    let top = (h - words.height_in(w)) / 2.0;
    free(w, h, vec![(0.0, 0.0, frame), (0.0, top, words)])
}

/// Someone in a block: the portrait at the bottom left, the name and a detail.
fn block(
    cx: &Cx,
    person: Option<&Rc<Person>>,
    name: &str,
    detail: Option<&str>,
    hue: Hue,
    (w, h): (f32, f32),
) -> Node {
    let mut cells = Vec::new();
    let face = (h * 0.8).min(58.0);
    let mut room = w - 24.0;
    if let Some(p) = person {
        cells.push(hue.face(p, face, h * 0.96).itself(Place::End));
        room -= face;
    }
    let name = person.map_or(name, |p| p.name.as_str());
    let style = BOLD.color(hue.ink).fitted(name, room, 2);
    let link = person.and_then(|p| cx.link_to(p));
    let mut lines = vec![style.linked(name, link)];
    let detail = detail.map_or_else(
        || person.map(|p| known(cx, p)).unwrap_or_default(),
        str::to_owned,
    );
    if !detail.is_empty() {
        lines.push(SMALL.color(hue.ink).t(&detail).top(2.0));
    }
    let left = if person.is_some() { 0.0 } else { 14.0 };
    cells.push(column(lines).left(left).flex(1.0));
    let node = row(cells)
        .gap(12.0)
        .place(Place::Center)
        .pads(0.0, 6.0, 0.0, 0.0)
        .background(hue.ground)
        .min_height(h)
        .whole();
    mark(node, person)
}

/// A relative of the diagram, or the frame of one not found.
fn relative(cx: &Cx, person: Option<&Rc<Person>>, hue: Hue, size: (f32, f32)) -> Node {
    match person {
        Some(_) => block(cx, person, "", None, hue, size)
            .width(size.0)
            .height(size.1),
        None => missing(size.0, size.1, ""),
    }
}

/// Lignées, as a layout.
pub(super) struct Lignees;

impl Layout for Lignees {
    fn cover(
        &self,
        cx: &Cx,
        _: &Page,
        title: &str,
        subtitle: &str,
        footer: &str,
        photo: Option<&Photo>,
    ) -> Vec<Sheet> {
        vec![cover(cx, title, subtitle, footer, photo)]
    }

    fn contents(&self, cx: &Cx, page: &Page) -> Vec<Sheet> {
        vec![contents(cx, page)]
    }

    fn index(&self, cx: &Cx, page: &Page) -> Vec<Sheet> {
        index(cx, page)
    }

    fn text(
        &self,
        cx: &Cx,
        _: &Page,
        title: &str,
        top: &[Para],
        middle: &[Para],
        bottom: &[Para],
    ) -> Vec<Sheet> {
        vec![text(cx, title, top, middle, bottom)]
    }

    fn life(&self, cx: &Cx, _: &Page, life: &Life) -> Vec<Sheet> {
        sheet_of(cx, life)
    }

    fn family(&self, cx: &Cx, _: &Page, f: &Family) -> Vec<Sheet> {
        vec![family(cx, f)]
    }

    fn numbered(&self, cx: &Cx, page: &Page, groups: &Groups<Numbered>) -> Vec<Sheet> {
        vec![listed(cx, page, TEAL, pyramid(cx, groups))]
    }

    fn detailed(
        &self,
        cx: &Cx,
        page: &Page,
        up: bool,
        groups: &Groups<Entry>,
        sources: &Sources,
    ) -> Vec<Sheet> {
        vec![listed(cx, page, TEAL, detailed(cx, up, groups, sources))]
    }

    fn tree(&self, cx: &Cx, page: &Page, rows: &[Branch]) -> Vec<Sheet> {
        let deepest = rows.iter().map(|r| r.level).max().unwrap_or(0).max(1);
        let step = (300.0 / deepest as f32).min(72.0);
        let body = rows.iter().map(|branch| {
            let hue = if branch.level == 0 {
                NAVY
            } else {
                of_level(branch.level)
            };
            let person = branch.person.as_ref();
            let name = person.map_or(branch.name.as_str(), |p| p.name.as_str());
            let mut first = BOLD.size(16.0).color(hue.ink).span(name);
            first.link = person.and_then(|p| cx.link_to(p));
            let mut spans = vec![first];
            if !branch.partners.is_empty() {
                let with = branch.partners.join(", ");
                let text = format!(" {} {with}", cx.words.t("and"));
                spans.push(BODY.size(16.0).color(hue.ink).span(&text));
            }
            let mut cells = Vec::new();
            if let Some(p) = person {
                cells.push(hue.face(p, 56.0, 58.0).itself(Place::End));
            }
            cells.push(BOLD.size(16.0).spans(spans).flex(1.0));
            let detail = person.map(|p| known(cx, p)).unwrap_or_default();
            cells.push(SMALL.size(14.0).color(hue.ink).t(&detail));
            let node = row(cells)
                .gap(12.0)
                .place(Place::Center)
                .pads(0.0, 16.0, 0.0, if person.is_some() { 0.0 } else { 16.0 })
                .background(hue.ground)
                .min_height(62.0)
                .left(step * branch.level as f32)
                .bottom(8.0)
                .whole();
            mark(node, person)
        });
        vec![listed(cx, page, TEAL, body.collect())]
    }

    fn kinship(&self, cx: &Cx, page: &Page, groups: &Groups<Relative>) -> Vec<Sheet> {
        let mut body = Vec::new();
        for (i, (title, people)) in groups.iter().enumerate() {
            body.push(h2(title, if i == 0 { 0.0 } else { 26.0 }));
            let hue = [BLUE, GREEN, SAND][i % 3];
            let count = if people.len() <= 4 { 4 } else { 5 };
            let wide = (inner(cx) - 8.0 * (count - 1) as f32) / count as f32;
            let cells = people.iter().map(|(person, name)| {
                let name = person.as_ref().map_or(name.as_str(), |p| p.name.as_str());
                let style = BOLD.size(16.0).fitted(name, wide - 24.0, 3);
                let link = person.as_ref().and_then(|p| cx.link_to(p));
                let mut lines = vec![style.linked(name, link)];
                if let Some(p) = person {
                    lines.push(SMALL.size(12.0).t(&known(cx, p)).top(3.0));
                    lines.push(space(1.0, 6.0).flex(1.0));
                    lines.push(hue.face(p, 80.0, 82.0).itself(Place::End));
                }
                let node = column(lines)
                    .pads(10.0, 12.0, 0.0, 12.0)
                    .background(hue.ground)
                    .min_height(156.0);
                mark(node, person.as_ref())
            });
            body.extend(rows(count, 8.0, 8.0, cells.collect()));
        }
        vec![listed(cx, page, TEAL, body)]
    }

    fn calendar(
        &self,
        cx: &Cx,
        page: &Page,
        months: &Groups<Anniversary>,
        lines: &[String],
    ) -> Vec<Sheet> {
        calendar(cx, page, months, lines)
    }

    fn counts(
        &self,
        cx: &Cx,
        page: &Page,
        of: &Rc<Person>,
        rows: &[(String, usize, usize)],
        tree: &[Vec<bool>],
    ) -> Vec<Sheet> {
        vec![counts(cx, page, of, rows, tree)]
    }

    fn ends(&self, cx: &Cx, page: &Page, groups: &Groups<End>) -> Vec<Sheet> {
        let paths = groups.iter().flat_map(|g| &g.1);
        let body = paths.map(|(person, name, path)| trail(cx, person.as_ref(), name, path));
        vec![listed(cx, page, ORANGE, body.collect())]
    }

    fn places(&self, cx: &Cx, _: &Page, places: &[PlaceCard]) -> Vec<Sheet> {
        places.iter().map(|p| place(cx, p)).collect()
    }

    fn records(&self, cx: &Cx, page: &Page, groups: &Groups<Rank>, footer: &str) -> Vec<Sheet> {
        vec![listed(cx, page, ORANGE, records(cx, groups, footer))]
    }

    fn notes(&self, cx: &Cx, page: &Page, grid: &Grid) -> Vec<Sheet> {
        vec![listed(cx, page, ORANGE, notes(grid))]
    }

    fn tag(&self, cx: &Cx, page: &Page, _: &str, grids: &[Grid]) -> Vec<Sheet> {
        vec![listed(cx, page, ORANGE, tag(cx, grids))]
    }

    fn summary(&self, cx: &Cx, page: &Page, groups: &Groups<(String, String)>) -> Vec<Sheet> {
        vec![listed(cx, page, ORANGE, summary(cx, groups))]
    }

    fn plain(&self, cx: &Cx, _: &Page, title: &str, paras: &[Para]) -> Vec<Sheet> {
        let body = paras.iter().map(|p| prose(BODY).p(p).bottom(8.0));
        vec![banded(cx, band(cx, title, "", N), body.collect())]
    }
}

/// A part of a ring around `c`, between two radii and two angles in degrees, from the right.
fn arc(c: Point, r0: f32, r1: f32, a0: f32, a1: f32) -> Path {
    let at = |r: f32, a: f32| {
        let a = a.to_radians();
        Point::new(c.x + r * a.cos(), c.y - r * a.sin())
    };
    let steps = ((a1 - a0) / 2.0).ceil().max(1.0) as usize;
    let angle = |i: usize| a0 + (a1 - a0) * i as f32 / steps as f32;
    let mut path = Path::new();
    path.move_to(at(r1, a0));
    for i in 1..=steps {
        path.line_to(at(r1, angle(i)));
    }
    for i in (0..=steps).rev() {
        path.line_to(at(r0, angle(i)));
    }
    path.close();
    path
}

fn cover(cx: &Cx, title: &str, subtitle: &str, footer: &str, image: Option<&Photo>) -> Sheet {
    let image = image.cloned();
    let fan = draw(cx.width, 720.0, move |w, _| {
        let c = Point::new(w / 2.0, 700.0);
        let mut items = Vec::new();
        let light = Color::hex(0x2f949a);
        let (blue, sky) = (Color::hex(0x5f7ba6), Color::hex(0x86a0c6));
        let rings: [(f32, f32, Vec<Color>); 3] = [
            (96.0, 178.0, vec![ORANGE, SUN]),
            (186.0, 262.0, vec![light, TEAL, light, TEAL]),
            (
                270.0,
                336.0,
                vec![blue, sky, blue, sky, blue, Color::hex(0x33496c), blue, sky],
            ),
        ];
        // The photograph takes the middle, up to the second ring.
        let from = usize::from(image.is_some());
        for (r0, r1, colors) in &rings[from..] {
            let step = 180.0 / colors.len() as f32;
            for (i, color) in colors.iter().enumerate() {
                let a = i as f32 * step;
                let part = arc(c, *r0, *r1, a + 0.7, a + step - 0.7);
                items.push(Item::fill(part, Fill::solid(*color)));
            }
        }
        match &image {
            Some(p) => {
                let r = Rect::new(c.x - 178.0, c.y - 178.0, 356.0, 178.0);
                items.push(Item::Clip {
                    clip: arc(c, 0.0, 178.0, 0.0, 180.0),
                    items: vec![covering(p, r)],
                });
            }
            None => items.push(Item::fill(
                arc(c, 0.0, 88.0, 0.0, 180.0),
                Fill::solid(WHITE),
            )),
        }
        items
    });
    let room = inner(cx);
    let words = column(vec![
        TITLE
            .size(100.0)
            .color(WHITE)
            .fitted(title, room, 2)
            .t(title),
        BODY.size(24.0).color(WHITE).t(subtitle).top(16.0),
    ])
    .width(room);
    let bottom = column(vec![
        BODY.size(17.0).color(SUN).t(footer),
        SMALL
            .size(12.0)
            .color(PALE)
            .t(&cx.words.t("Made with Saga"))
            .align(TextAlign::Center)
            .top(16.0),
    ])
    .width(room);
    let k = cx.height / 1123.0;
    let under = cx.height - 56.0 - bottom.height_in(room);
    // A long title goes up, over the empty part under the fan.
    let above = (766.0 * k).min(under - 24.0 - words.height_in(room));
    let boxes = vec![
        (0.0, above.min(766.0) - 766.0, fan),
        (SIDE, above, words),
        (SIDE, under, bottom),
    ];
    Sheet {
        margins: [0.0; 4],
        background: Some(N),
        body: vec![column(vec![free(cx.width, cx.height, boxes)]).page_wide()],
        head: None,
        foot: None,
    }
}

fn contents(cx: &Cx, page: &Page) -> Sheet {
    let (title, ..) = heading(page, &cx.words, cx.look.theme);
    let mut body = vec![TITLE.size(64.0).t(&title).bottom(30.0)];
    let parts: usize = cx.chapters.iter().map(|c| c.parts.len()).sum();
    let large = cx.chapters.len() + parts <= 9;
    let mut pair: Vec<Node> = Vec::new();
    let flush = |pair: &mut Vec<Node>, body: &mut Vec<Node>| {
        if !pair.is_empty() {
            let cells = std::mem::take(pair);
            let count = cells.len();
            body.extend(
                rows(count, 10.0, 0.0, cells)
                    .into_iter()
                    .map(|r| r.bottom(10.0)),
            );
        }
    };
    let hues = [GREEN, SAND, BLUE, BLUE, SAND, GREEN];
    let mut shown = 0;
    for (i, chapter) in cx.chapters.iter().enumerate() {
        if i == 0 || (large && chapter.icon == Icon::Index) || !chapter.parts.is_empty() {
            flush(&mut pair, &mut body);
            let hue = match (i, chapter.icon) {
                (_, Icon::Index) => ASH,
                (0, _) => hue(N, WHITE, SUN),
                _ => BLUE,
            };
            let node = tile(cx, chapter, hue, large);
            if chapter.parts.is_empty() {
                body.push(node.whole().bottom(10.0));
                continue;
            }
            body.push(node.whole().with_next());
            let cells = chapter.parts.iter().map(|(name, _, mark)| {
                let page = cx.marks.get(mark).copied();
                let link = page.map(Link::Page);
                let number = page.map_or(String::new(), |p| (p + 1).to_string());
                row(vec![
                    BODY.size(14.5).color(hue.ink).linked(name, link).flex(1.0),
                    BOLD.color(hue.strong).linked(&number, link),
                ])
                .gap(10.0)
            });
            for line in rows(2, 32.0, 0.0, cells.collect()) {
                body.push(line.pad(4.0, 20.0).background(hue.ground));
            }
            body.push(space(1.0, 10.0).background(hue.ground).width(inner(cx)));
            body.push(space(1.0, 10.0));
        } else {
            let hue = if chapter.icon == Icon::Index {
                ASH
            } else {
                hues[shown % hues.len()]
            };
            pair.push(tile(cx, chapter, hue, large));
            shown += 1;
            if pair.len() == 2 {
                flush(&mut pair, &mut body);
            }
        }
    }
    flush(&mut pair, &mut body);
    plain(cx, body)
}

fn tile(cx: &Cx, chapter: &Chapter, hue: Hue, large: bool) -> Node {
    let page = cx.marks.get(&chapter.mark).copied();
    let link = page.map(Link::Page);
    let shown = page.map_or(String::new(), |p| (p + 1).to_string());
    let small = SMALL.size(if large { 14.0 } else { 13.0 }).color(hue.ink);
    let title = BOLD
        .size(if large { 21.0 } else { 16.0 })
        .color(hue.ink)
        .linked(&chapter.title, link);
    let mut title = vec![title];
    if !chapter.detail.is_empty() {
        title.push(small.t(&chapter.detail));
    }
    let number = TITLE
        .size(if large { 72.0 } else { 42.0 })
        .color(hue.strong);
    let number = Type {
        line: 0.95,
        ..number
    }
    .linked(&shown, link);
    if large {
        column(vec![number, space(1.0, 14.0).flex(1.0), column(title)])
            .pad(22.0, 24.0)
            .background(hue.ground)
            .min_height(168.0)
    } else {
        row(vec![number.width(70.0), column(title).gap(2.0).flex(1.0)])
            .gap(8.0)
            .place(Place::Center)
            .pad(12.0, 18.0)
            .background(hue.ground)
            .min_height(82.0)
    }
}

fn index(cx: &Cx, page: &Page) -> Vec<Sheet> {
    let mut nodes = Vec::new();
    let mut letter = String::new();
    let mut shown = 0;
    let style = Type::new(FontId::ArchivoSemiBold, 15.0, N, 1.4);
    for Mention { name, years, pages } in cx.index {
        let first: String = name
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_default();
        let new = first != letter;
        let number = BODY.color(MUTED);
        let mut numbers = Vec::new();
        for (i, page) in pages.iter().enumerate() {
            if i > 0 {
                numbers.push(number.span(", "));
            }
            let mut span = number.span(&(page + 1).to_string());
            span.link = Some(Link::Page(*page));
            numbers.push(span);
        }
        let mut spans = vec![style.span(name)];
        if let Some(years) = years {
            spans.push(SMALL.color(MUTED).span(&format!(" {years}")));
        }
        let badge = if new {
            letter = first;
            let color = [TEAL, DARK_ORANGE, N][shown % 3];
            shown += 1;
            // The letter hangs beside the names that follow.
            free(
                46.0,
                21.0,
                vec![(0.0, -4.0, TITLE.size(50.0).color(color).t(&letter))],
            )
        } else {
            space(46.0, 0.0)
        };
        let line = row(vec![
            badge,
            style.spans(spans).flex(1.0),
            style.spans(numbers).align(TextAlign::Right).width(76.0),
        ])
        .gap(12.0);
        let node = if new {
            let line = line.pads(12.0, 0.0, 0.0, 0.0);
            column(vec![line.border(Sides::Top, wire())]).pads(18.0, 0.0, 4.0, 0.0)
        } else {
            column(vec![line]).pads(0.0, 0.0, 4.0, 0.0)
        };
        nodes.push((node, new));
    }
    columns(cx, page, N, Vec::new(), nodes, 2, 40.0)
}

/// The boxes in columns under the band, a sheet for each page.
fn columns(
    cx: &Cx,
    page: &Page,
    ground: Color,
    above: Vec<Node>,
    nodes: Vec<(Node, bool)>,
    count: usize,
    gap: f32,
) -> Vec<Sheet> {
    let (title, detail, ..) = heading(page, &cx.words, cx.look.theme);
    let band = band(cx, &title, &detail, ground);
    let wide = (inner(cx) - gap * (count - 1) as f32) / count as f32;
    let room = cx.height - 40.0 - 28.0 - 14.0;
    let used: f32 = above.iter().map(|n| n.height_in(inner(cx))).sum();
    let first = room - band.height_in(cx.width) - 36.0 - used;
    let pages = flow(nodes, wide, count, first, room - 56.0);
    let mut start = Some((band, above));
    let mut made = Vec::new();
    for page in pages {
        let mut cells: Vec<Node> = page.into_iter().map(|c| column(c).width(wide)).collect();
        cells.resize_with(count, || space(wide, 0.0));
        let node = row(cells).gap(gap).whole();
        made.push(match start.take() {
            Some((band, mut body)) => {
                body.push(node);
                banded(cx, band, body)
            }
            None => Sheet {
                margins: [56.0, SIDE, 40.0, SIDE],
                ..plain(cx, vec![node])
            },
        });
    }
    if let Some((band, body)) = start {
        made.push(banded(cx, band, body));
    }
    made
}

fn text(cx: &Cx, title: &str, top: &[Para], middle: &[Para], bottom: &[Para]) -> Sheet {
    let mut body = Vec::new();
    let lead = prose(BOLD.size(25.0));
    let lead = Prose {
        plain: Type {
            line: 1.35,
            ..lead.plain
        },
        ..lead
    };
    let mut middle = middle.iter();
    let leads: Vec<&Para> = if top.is_empty() {
        middle.next().into_iter().collect()
    } else {
        top.iter().collect()
    };
    body.extend(leads.into_iter().map(|p| lead.p(p).bottom(22.0)));
    let large = prose(Type::new(FontId::ArchivoRegular, 17.0, N, 1.65));
    body.extend(middle.map(|p| large.p(p).bottom(20.0)));
    for (i, p) in bottom.iter().enumerate() {
        let style = if i == 0 { BOLD } else { SMALL.color(MUTED) };
        body.push(style.t(&p.text()).top(if i == 0 { 14.0 } else { 3.0 }));
    }
    let title = title.to_owned();
    let side = 300.0;
    let high = cx.height - 97.0;
    Sheet {
        margins: [68.0, 56.0, 40.0, side + 48.0],
        background: None,
        body,
        // The column of colour, beside every page of the text.
        head: Some(Rc::new(move |_| {
            let ground = draw(side, high, |w, h| {
                let mut items = vec![Item::fill(
                    Path::rect(Rect::new(0.0, 0.0, w, h)),
                    Fill::solid(N),
                )];
                let c = Point::new(0.0, h);
                for (r0, r1, colors) in [
                    (50.0, 110.0, &[ORANGE][..]),
                    (118.0, 178.0, &[TEAL, Color::hex(0x2f949a)]),
                    (
                        186.0,
                        240.0,
                        &[Color::hex(0x5f7ba6), Color::hex(0x86a0c6), PALE],
                    ),
                ] {
                    let step = 90.0 / colors.len() as f32;
                    for (i, color) in colors.iter().enumerate() {
                        let a = i as f32 * step;
                        let part = arc(c, r0, r1, a + 0.8, a + step - 0.8);
                        items.push(Item::fill(part, Fill::solid(*color)));
                    }
                }
                items
            });
            let room = side - 100.0;
            let style = TITLE.size(58.0).color(WHITE).fitted(&title, room, 4);
            free(
                1.0,
                0.0,
                vec![
                    (-side - 48.0, -68.0, ground),
                    (-side - 48.0 + SIDE, -4.0, style.t(&title).width(room)),
                ],
            )
        })),
        foot: Some(foot(cx, SIDE - side - 48.0)),
    }
}

/// A label and what it says, side by side.
fn line_of(r: &Row) -> Node {
    let lines: Vec<Node> = r
        .lines
        .iter()
        .enumerate()
        .map(|(i, p)| prose(if i == 0 { BODY } else { SMALL.color(MUTED) }).p(p))
        .collect();
    if r.label.is_empty() {
        return column(lines).bottom(6.0);
    }
    row(vec![
        LABEL.t(&r.label).width(150.0),
        column(lines).gap(1.0).flex(1.0),
    ])
    .gap(12.0)
    .bottom(6.0)
}

/// An event told in full.
fn moment(m: &Moment) -> Node {
    let line = m.line();
    let (first, second) = if line.is_empty() {
        (m.description.as_str(), "")
    } else {
        (line.as_str(), m.description.as_str())
    };
    let mut lines = vec![BODY.spans(prose(BODY).cited(first, &m.sources))];
    if !second.is_empty() {
        lines.push(SMALL.color(MUTED).t(second));
    }
    lines.extend(m.more.iter().map(|p| prose(SMALL.color(MUTED)).p(p)));
    row(vec![
        LABEL.t(&m.label).width(150.0),
        column(lines).gap(1.0).flex(1.0),
    ])
    .gap(12.0)
    .bottom(8.0)
}

fn sourced(sources: &Sources) -> Vec<Node> {
    if sources.lines.is_empty() {
        return Vec::new();
    }
    let small = SMALL.size(12.0).color(MUTED);
    let mut body = vec![h2(&sources.title, 30.0)];
    for (number, text, page) in &sources.lines {
        body.push(
            row(vec![
                small
                    .color(DARK_TEAL)
                    .t(number)
                    .align(TextAlign::Right)
                    .width(if *page { 44.0 } else { 20.0 }),
                small.t(text).flex(1.0),
            ])
            .gap(8.0)
            .bottom(3.0),
        );
    }
    body
}

fn noted(notes: &[&Vec<Para>]) -> Vec<Node> {
    let mut body = Vec::new();
    for (i, note) in notes.iter().enumerate() {
        if i > 0 {
            body.push(space(1.0, 10.0));
        }
        body.extend(note.iter().map(|p| prose(BODY).p(p).bottom(8.0)));
    }
    body
}

/// The band of a person: the portrait standing on it, and the name.
fn person_band(
    person: &Person,
    face: f32,
    size: f32,
    title: Node,
    above: &str,
    under: &str,
) -> Node {
    let mut lines = Vec::new();
    if !above.is_empty() {
        lines.push(BODY.color(WHITE).t(above));
    }
    lines.push(title);
    if !under.is_empty() {
        lines.push(BODY.size(18.0).color(WHITE).t(under));
    }
    row(vec![
        FULL.face(person, face, face * 1.2),
        column(lines).gap(8.0).pads(24.0, 0.0, 28.0, 0.0).flex(1.0),
    ])
    .gap(32.0)
    .place(Place::End)
    .pad(0.0, SIDE)
    .background(TEAL)
    .min_height(size)
}

fn sheet_of(cx: &Cx, life: &Life) -> Vec<Sheet> {
    let w = &cx.words;
    let person = &life.person;
    let room = inner(cx) - 196.0 - 32.0;
    let title = TITLE.color(WHITE).fitted(&person.name, room, 3);
    let spans = Prose {
        note: WHITE,
        ..prose(title)
    }
    .cited(&person.name, &life.name_sources);
    let top = person_band(
        person,
        196.0,
        270.0,
        title.spans(spans),
        &life.relation,
        &dates(w, person),
    )
    .mark(format!("s:{}", person.handle));
    let mut body = Vec::new();
    // The dates are in the band and beside the diagram; the tiles say the rest.
    let hues = [BLUE, GREEN, SAND, BLUE];
    let count = life.facts.len().clamp(1, 4);
    let facts = life.facts.iter().enumerate().map(|(i, (label, value))| {
        column(vec![
            LABEL.size(13.0).t(label),
            BOLD.size(14.5).t(value).top(1.0),
        ])
        .pad(12.0, 14.0)
        .background(hues[i % 4].ground)
    });
    body.extend(rows(count, 8.0, 8.0, facts.collect()));

    let moments = life.timeline(w, 7);
    let shown = life
        .moments
        .iter()
        .filter(|m| moments.iter().any(|(_, l, _)| *l == m.label))
        .count();
    let years = moments.iter().map(|(year, label, detail)| {
        let big = TITLE.size(34.0).color(TEAL).fitted(year, 140.0, 1);
        let mut lines = vec![big.t(year), BOLD.t(label).top(4.0)];
        if !detail.is_empty() {
            lines.push(SMALL.color(MUTED).t(detail));
        }
        column(lines).whole()
    });
    let related = diagram(cx, life);
    let years: Vec<Node> = years.collect();
    if !years.is_empty() || !related.is_empty() {
        let side = column(years)
            .gap(20.0)
            .width(150.0)
            .border(Sides::Right, Stroke::solid(TEAL_TINT, WIRE));
        body.push(
            row(vec![side, column(related).flex(1.0)])
                .gap(40.0)
                .top(28.0)
                .apart(),
        );
    }
    let mut lines = Vec::new();
    for union in &life.unions {
        for m in &union.moments {
            let more = !m.sources.is_empty() || !m.more.is_empty() || !m.fact.place.is_empty();
            if more || !m.is(EventType::MARRIAGE) {
                lines.push(moment(m));
            }
        }
        lines.extend(union.rows.iter().map(line_of));
    }
    if !lines.is_empty() {
        body.push(h2(&w.t("Family"), 24.0));
        body.extend(lines);
    }
    let (quote, notes) = life.quote();
    if let Some(quote) = quote {
        let node = column(vec![prose(BODY.size(17.0).color(WHITE)).p(quote)]);
        body.push(node.pad(20.0, 24.0).background(N).whole().top(24.0));
    }
    let told = life.told(shown);
    if !told.is_empty() {
        body.push(h2(&w.t("Events"), 28.0));
        body.extend(told.into_iter().map(moment));
    }
    for section in &life.sections {
        body.push(h2(&section.title, 26.0));
        body.extend(section.rows.iter().map(line_of));
    }
    if !notes.is_empty() {
        body.push(h2(&life.notes_title, 26.0));
        body.extend(noted(&notes));
    }
    if !life.pictures.is_empty() {
        body.push(h2(&w.t("Pictures"), 26.0));
        let wide = (inner(cx) - 16.0) / 3.0;
        let cells = life.pictures.iter().map(|(p, caption)| {
            column(vec![
                photo(p, wide, 180.0, Shape::Round(0.0)),
                SMALL.t(caption).pad(8.0, 12.0),
            ])
            .background(GREY)
        });
        body.extend(rows(3, 8.0, 8.0, cells.collect()));
    }
    body.extend(sourced(&life.sources));
    let mut made = vec![banded(cx, indexed(top, person), body)];
    if !life.stops.is_empty() {
        made.push(places_of(cx, life));
    }
    made.extend(acts(cx, life));
    made
}

/// The parents, the person with their partner, and the children, with lines between them.
fn diagram(cx: &Cx, life: &Life) -> Vec<Node> {
    const WIDE: f32 = 476.0;
    const TALL: f32 = 76.0;
    let w = &cx.words;
    let person = &life.person;
    let mut body = Vec::new();
    if life.parents.iter().any(Option::is_some) {
        body.push(LABEL.t(&w.t("Parents")).bottom(8.0));
        let boxes = life.parents.iter();
        let boxes = boxes.map(|p| relative(cx, p.as_ref(), ASH, (229.0, TALL)));
        body.push(row(boxes.collect()).gap(18.0).whole());
        body.push(wires(
            WIDE,
            44.0,
            vec![
                (113.0, 0.0, WIRE, 22.0),
                (360.0, 0.0, WIRE, 22.0),
                (113.0, 20.0, 249.0, WIRE),
                (128.0, 20.0, WIRE, 24.0),
            ],
        ));
    }
    let (first, others) = match life.unions.split_first() {
        Some((first, others)) => (Some(first), others),
        None => (None, &[][..]),
    };
    let wed = |union: &super::model::Union, p: &Rc<Person>| {
        let date = union.wedding().map(|m| wedding(w, &m.fact));
        let date = date.filter(|d| !d.is_empty());
        joined(&[&date.unwrap_or_else(|| dates(w, p)), &cx.page_text(p)])
    };
    let own = |wide: f32| {
        block(
            cx,
            None,
            &person.name,
            Some(&dates(w, person)),
            FULL,
            (wide, TALL),
        )
        .width(wide)
        .height(TALL)
    };
    match first.and_then(|u| Some((u, u.partner.as_ref()?))) {
        Some((union, partner)) => {
            let beside = block(
                cx,
                Some(partner),
                "",
                Some(&wed(union, partner)),
                BLUE,
                (206.0, TALL),
            );
            body.push(
                row(vec![
                    own(256.0),
                    wires(14.0, WIRE, vec![(0.0, 0.0, 14.0, WIRE)]).itself(Place::Center),
                    beside.width(206.0).height(TALL),
                ])
                .whole(),
            );
        }
        None if body.is_empty() && first.is_none() => return body,
        None => body.push(own(256.0)),
    }
    // What hangs from the line on the left: the children, then the other partners with theirs.
    let mut hung: Vec<(f32, &Rc<Person>, String, Hue)> = Vec::new();
    if let Some(union) = first {
        hung.extend(union.children.iter().map(|c| (0.0, c, known(cx, c), GREEN)));
    }
    for union in others {
        if let Some(p) = &union.partner {
            hung.push((0.0, p, wed(union, p), BLUE));
        }
        hung.extend(
            union
                .children
                .iter()
                .map(|c| (28.0, c, known(cx, c), GREEN)),
        );
    }
    if hung.is_empty() {
        return body;
    }
    let tall = if hung.len() > 5 { 58.0 } else { TALL };
    body.push(wires(WIDE, 16.0, vec![(40.0, 0.0, WIRE, 16.0)]));
    let last = hung.len() - 1;
    for (i, (left, p, detail, hue)) in hung.into_iter().enumerate() {
        let middle = tall / 2.0 - 1.0;
        let down = if i == last { middle + WIRE } else { tall + 8.0 };
        let line = wires(
            64.0 + left,
            tall + 8.0,
            vec![(40.0, 0.0, WIRE, down), (40.0, middle, 24.0 + left, WIRE)],
        );
        let wide = WIDE - 64.0 - left;
        let node = block(cx, Some(p), "", Some(&detail), hue, (wide, tall));
        body.push(row(vec![line, node.width(wide).height(tall)]).whole());
    }
    body
}

fn small_band(cx: &Cx, person: &Person, title: &str) -> Node {
    let room = inner(cx) - 132.0;
    let title = TITLE
        .size(50.0)
        .color(WHITE)
        .fitted(title, room, 1)
        .t(title);
    person_band(person, 100.0, 150.0, title, &person.name, "")
}

fn places_of(cx: &Cx, life: &Life) -> Sheet {
    let look = MapLook {
        ground: Color::hex(0xe9edf3),
        pins: [ORANGE; 3],
        number: N,
        label: Type::new(FontId::ArchivoBold, 14.0, N, 1.4),
        note: Type::new(FontId::ArchivoRegular, 10.0, MUTED, 1.4),
        radius: 0.0,
    };
    let top = small_band(cx, &life.person, &cx.words.t("The places of a life"));
    // The map touches the band and both edges.
    let map = map(cx, &life.stops, cx.width, 480.0, look);
    let top = column(vec![top, map]);
    let hues = [GREEN, SAND, BLUE];
    let count = life.stops.len().clamp(2, 3);
    let cells = life.stops.iter().enumerate().map(|(i, stop)| {
        let hue = hues[i % 3];
        let mut lines = vec![
            row(vec![
                TITLE.size(44.0).color(hue.strong).t(&(i + 1).to_string()),
                H2.t(&stop.name).flex(1.0),
            ])
            .gap(10.0)
            .place(Place::Center)
            .bottom(6.0),
        ];
        for (label, date) in &stop.moments {
            lines.push(BOLD.size(14.0).t(label).top(8.0));
            if !date.is_empty() {
                lines.push(SMALL.color(hue.strong).t(date));
            }
        }
        column(lines).pad(16.0, 16.0).background(hue.ground)
    });
    let body = rows(count, 8.0, 8.0, cells.collect());
    let mut sheet = banded(cx, top, body);
    if let Some(first) = sheet.body.first_mut() {
        *first = first.clone().bottom(24.0);
    }
    sheet
}

fn acts(cx: &Cx, life: &Life) -> Vec<Sheet> {
    if life.acts.is_empty() {
        return Vec::new();
    }
    let hues = [GREEN, SAND, BLUE];
    let top = || small_band(cx, &life.person, &cx.words.t("Records|of a person"));
    let words = |act: &super::model::Act, hue: Hue| {
        let mut lines = Vec::new();
        if !act.when.is_empty() {
            let style = TITLE.size(30.0).color(hue.strong);
            lines.push(style.fitted(&act.when, 270.0, 2).t(&act.when));
        }
        lines.push(H2.size(19.0).t(&act.title));
        if !act.text.is_empty() {
            lines.push(BODY.size(14.0).t(&act.text));
        }
        if !act.source.is_empty() {
            let style = Type::new(FontId::ArchivoSemiBold, 12.5, N, 1.35);
            lines.push(style.t(&act.source));
        }
        column(lines).gap(7.0)
    };
    if cx.look.records == Records::PagePerRecord {
        let sheets = life.acts.iter().enumerate().map(|(i, act)| {
            let hue = hues[i % 3];
            let wide = inner(cx) - 32.0;
            let words = words(act, hue).top(16.0);
            let used = 150.0 + 36.0 + 32.0 + words.height_in(wide);
            let room = (cx.height - 40.0 - 28.0 - 14.0 - used).max(cx.height * 0.4);
            let image = whole(&act.photo, wide, room, 0.0, None).itself(Place::Center);
            let node = column(vec![image, words]).pad(16.0, 16.0);
            banded(cx, top(), vec![node.background(hue.ground)])
        });
        return sheets.collect();
    }
    let body = life.acts.iter().enumerate().map(|(i, act)| {
        let hue = hues[i % 3];
        row(vec![
            row(vec![whole(&act.photo, 330.0, 250.0, 0.0, None)])
                .width(330.0)
                .justify(Place::Center),
            words(act, hue).flex(1.0),
        ])
        .gap(22.0)
        .place(Place::Center)
        .pads(16.0, 20.0, 16.0, 16.0)
        .background(hue.ground)
        .whole()
        .bottom(12.0)
    });
    vec![banded(cx, top(), body.collect())]
}

fn family(cx: &Cx, family: &Family) -> Sheet {
    let w = &cx.words;
    let surname = |p: &Partner| {
        let name = p.person.key.split(", ").next().unwrap_or_default();
        if name.is_empty() {
            p.person.name.clone()
        } else {
            name.to_owned()
        }
    };
    let names: Vec<String> = family.partners.iter().map(surname).collect();
    let title = names.join(" – ");
    let all = inner(cx);
    let mut top = TITLE.size(60.0).fitted(&title, all, 1).t(&title);
    top = top.bottom(28.0).whole().with_next();
    for partner in &family.partners {
        top = top.mark(format!("f:{}", partner.person.handle));
    }
    let mut body = vec![top];
    let half = (all - 42.0) / 2.0;
    let at = |i: usize| i as f32 * (half + 42.0);
    let couple: Vec<&Partner> = family.partners.iter().take(2).collect();
    // The parents of each, in small blocks above.
    if couple.iter().any(|p| p.parents.iter().any(Option::is_some)) {
        body.push(LABEL.t(&w.t("Their parents")).bottom(8.0).with_next());
        let small = (half - 12.0) / 2.0;
        let mut boxes = Vec::new();
        let mut lines = Vec::new();
        for (i, partner) in couple.iter().enumerate() {
            if partner.parents.iter().all(Option::is_none) {
                continue;
            }
            for (j, parent) in partner.parents.iter().enumerate() {
                let x = at(i) + j as f32 * (small + 12.0);
                let node = match parent {
                    Some(p) => {
                        let name = BOLD.size(14.0).fitted(&p.name, small - 24.0, 2);
                        let node = column(vec![
                            name.linked(&p.name, cx.link_to(p)),
                            SMALL.color(MUTED).t(&dates(w, p)),
                        ])
                        .pad(9.0, 12.0)
                        .background(GREY)
                        .justify(Place::Center)
                        .height(62.0);
                        indexed(node, p)
                    }
                    None => missing(small, 62.0, ""),
                };
                boxes.push((x, 0.0, node.width(small)));
            }
            lines.push((at(i) + small, 30.0, 12.0, WIRE));
            lines.push((at(i) + half / 2.0 - 1.0, 30.0, WIRE, 66.0));
        }
        boxes.push((0.0, 0.0, wires(all, 96.0, lines)));
        body.push(free(all, 96.0, boxes).with_next());
    }
    let tall = 250.0;
    let mut boxes: Vec<(f32, f32, Node)> = couple
        .iter()
        .enumerate()
        .map(|(i, p)| (at(i), 0.0, spouse(cx, p, half, tall)))
        .collect();
    if couple.len() == 2 {
        let line = (half, tall / 2.0, 42.0, WIRE);
        let down = (all / 2.0 - 1.0, tall / 2.0, WIRE, tall / 2.0);
        boxes.push((0.0, 0.0, wires(all, tall, vec![line, down])));
    }
    let tied = family.wedding.is_some() || !family.children.is_empty();
    let couple_box = free(all, tall, boxes);
    body.push(if tied {
        couple_box.with_next()
    } else {
        couple_box
    });
    let middle = if couple.len() == 2 {
        all / 2.0
    } else {
        half / 2.0
    };
    let down = |h: f32| wires(all, h, vec![(middle - 1.0, 0.0, WIRE, h)]).with_next();
    if let Some(fact) = &family.wedding {
        body.push(down(26.0));
        let place = joined(&[&fact.day, &fact.place]);
        let mut cells = Vec::new();
        if !fact.year.is_empty() {
            cells.push(TITLE.size(44.0).t(&fact.year));
        }
        let small = Type::new(FontId::ArchivoSemiBold, 14.0, N, 1.3);
        let room = if cells.is_empty() { 250.0 } else { 150.0 };
        let mut lines = vec![small.t(&w.t("Marriage"))];
        if !place.is_empty() {
            lines.push(small.fitted(&place, room, 2).t(&place));
        }
        let lines = column(lines);
        let long = small.measure(&place).max(small.measure(&w.t("Marriage"))) + 1.0;
        cells.push(lines.width(long.min(room)));
        let node = row(cells)
            .gap(14.0)
            .place(Place::Center)
            .justify(Place::Center)
            .background(ORANGE)
            .width(290.0)
            .height(72.0)
            .left(middle - 145.0);
        body.push(if family.children.is_empty() {
            node
        } else {
            node.with_next()
        });
    }
    if !family.children.is_empty() {
        let count = family.children.len();
        let columns = if count <= 3 { 3 } else { 4 };
        let gap = 14.0;
        let wide = (all - gap * (columns - 1) as f32) / columns as f32;
        let first = count.min(columns);
        let long = first as f32 * wide + (first - 1) as f32 * gap;
        let left = (middle - long / 2.0).clamp(0.0, all - long);
        let center = |i: usize| left + wide / 2.0 + i as f32 * (wide + gap);
        body.push(down(26.0));
        let (from, to) = (center(0).min(middle), center(first - 1).max(middle));
        let mut lines = vec![(from - 1.0, 0.0, to - from + WIRE, WIRE)];
        lines.extend((0..first).map(|i| (center(i) - 1.0, 0.0, WIRE, 26.0)));
        body.push(wires(all, 26.0, lines).with_next());
        let cells = family.children.iter().map(|c| kid(cx, c, wide));
        let mut cells = cells.map(|c| c.width(wide)).peekable();
        while cells.peek().is_some() {
            let line: Vec<Node> = cells.by_ref().take(columns).collect();
            body.push(row(line).gap(gap).whole().left(left).bottom(gap));
        }
    }
    let (birth, death, parents) = (w.t("Birth"), w.t("Death"), w.t("Parents"));
    for partner in &family.partners {
        let skip = |r: &&Row| {
            let told = [&birth, &death].contains(&&r.label) && r.lines.len() < 2;
            !told && r.label != parents
        };
        let rows: Vec<&Row> = partner.rows.iter().filter(skip).collect();
        if !rows.is_empty() {
            body.push(h2(&partner.person.name, 20.0));
            body.extend(rows.into_iter().map(line_of));
        }
    }
    for section in &family.sections {
        body.push(h2(&section.title, 24.0));
        body.extend(section.rows.iter().map(line_of));
    }
    if !family.notes.is_empty() {
        body.push(h2(&w.t("Notes"), 24.0));
        let notes: Vec<&Vec<Para>> = family.notes.iter().collect();
        body.extend(noted(&notes));
    }
    body.extend(sourced(&family.sources));
    plain(cx, body)
}

fn spouse(cx: &Cx, partner: &Partner, wide: f32, tall: f32) -> Node {
    let w = &cx.words;
    let person = &partner.person;
    let room = wide - 128.0 - 20.0;
    let name = TITLE.size(32.0).color(WHITE).fitted(&person.name, room, 4);
    let white = |plain: Type| Prose {
        note: SUN,
        ..prose(plain)
    };
    let mut spans = white(name).cited(&person.name, &partner.sources);
    spans[0].link = cx.link_to(person);
    let mut lines = vec![name.spans(spans).bottom(4.0)];
    let small = SMALL.color(WHITE);
    let facts = [
        (&person.birth, w.born(person.gender), w.t("Birth")),
        (&person.death, w.died(person.gender), w.t("Death")),
    ];
    for (fact, verb, label) in facts {
        let line = fact.as_ref().map(Fact::line).unwrap_or_default();
        if !line.is_empty() {
            let (sources, _) = beside(&partner.rows, &label);
            let text = format!("{verb} {line}");
            lines.push(small.spans(white(small).cited(&text, &sources)));
        }
    }
    let node = row(vec![
        NAVY.face(person, 128.0, 220.0),
        column(lines).gap(5.0).pads(12.0, 12.0, 20.0, 8.0).flex(1.0),
    ])
    .place(Place::End)
    .background(N)
    .width(wide)
    .height(tall);
    indexed(node, person)
}

fn kid(cx: &Cx, child: &Child, wide: f32) -> Node {
    let person = &child.person;
    let face = (wide - 32.0).min(140.0);
    let mut lines = vec![
        GREEN
            .face(person, face, face * 1.1)
            .itself(Place::Center)
            .bottom(12.0),
        BOLD.size(16.0).linked(&person.name, cx.link_to(person)),
    ];
    if child.rows.is_empty() {
        lines.push(SMALL.t(&dates(&cx.words, person)));
    }
    for r in &child.rows {
        let texts: Vec<String> = r.lines.iter().map(Para::text).collect();
        let text = format!("{} : {}", r.label, texts.join(", "));
        lines.push(SMALL.size(12.0).t(&text).top(2.0));
    }
    let page = cx.page_text(person);
    if !page.is_empty() {
        lines.push(BOLD.size(13.0).color(DARK_TEAL).t(&page).top(3.0));
    }
    let node = column(lines)
        .pads(6.0, 14.0, 14.0, 14.0)
        .background(TEAL_TINT);
    indexed(node, person)
}

/// The first generations stand on each other, the person at the base; the older ones follow in lists.
fn pyramid(cx: &Cx, groups: &Groups<Numbered>) -> Vec<Node> {
    let all = inner(cx);
    let gap = 6.0;
    let steps = groups.len().min(4);
    let mut body = Vec::new();
    for level in (0..steps).rev() {
        let hue = of_level(level);
        let count = 1usize << level;
        let wide = (all - gap * (count - 1) as f32) / count as f32;
        let tall = [130.0, 130.0, 210.0, 250.0][level];
        let cells = (count..2 * count).map(|n| {
            let number = n.to_string();
            let found = groups[level].1.iter().find(|p| p.0 == number);
            let Some((_, person, name)) = found else {
                return missing(wide, tall, &number);
            };
            let name = person.as_ref().map_or(name.as_str(), |p| p.name.as_str());
            let link = person.as_ref().and_then(|p| cx.link_to(p));
            let detail = person.as_ref().map(|p| known(cx, p)).unwrap_or_default();
            let (size, words) = [(36.0, 20.0), (32.0, 16.0), (28.0, 14.0), (28.0, 14.0)][level];
            let face = [(104.0, 116.0), (92.0, 110.0), (92.0, 92.0), (72.0, 80.0)][level];
            let face = person.as_ref().map(|p| hue.face(p, face.0, face.1));
            let number = TITLE.size(size).color(hue.ink).t(&number);
            let bold = BOLD.size(words).color(hue.ink);
            let small = SMALL.color(hue.ink);
            let node = if level < 2 {
                let bold = bold.fitted(name, wide - 150.0, 2);
                let words = column(vec![number, bold.linked(name, link), small.t(&detail)]);
                let mut cells: Vec<Node> = face.into_iter().collect();
                cells.push(words.gap(1.0).pads(0.0, 0.0, 18.0, 0.0));
                row(cells)
                    .gap(14.0)
                    .place(Place::End)
                    .justify(Place::Center)
            } else {
                let middle = |n: Node| n.align(TextAlign::Center);
                let bold = bold.fitted(name, wide - 12.0, 4);
                let mut lines = vec![
                    middle(number),
                    middle(bold.linked(name, link)).top(6.0),
                    middle(small.t(&detail)).top(3.0),
                    space(1.0, 2.0).flex(1.0),
                ];
                lines.extend(face.map(|f| f.itself(Place::Center)));
                column(lines).pads(12.0, 6.0, 0.0, 6.0)
            };
            let node = node.background(hue.ground).width(wide).height(tall);
            mark(node, person.as_ref())
        });
        let cells: Vec<Node> = cells.collect();
        body.push(row(cells).gap(gap).whole().bottom(gap));
    }
    for (level, (title, people)) in groups.iter().enumerate().skip(steps) {
        body.push(h2(title, 28.0));
        let hue = of_level(level);
        let cells = people.iter().map(|(number, person, name)| {
            let badge = TITLE.size(22.0).color(hue.strong).fitted(number, 40.0, 1);
            let wide = (all - gap) / 2.0;
            row(vec![
                badge
                    .t(number)
                    .align(TextAlign::Right)
                    .itself(Place::Center)
                    .width(48.0),
                block(cx, person.as_ref(), name, None, hue, (wide - 58.0, 58.0)).flex(1.0),
            ])
            .gap(10.0)
            .background(hue.ground)
        });
        body.extend(rows(2, gap, gap, cells.collect()));
    }
    body
}

fn detailed(cx: &Cx, up: bool, groups: &Groups<Entry>, sources: &Sources) -> Vec<Node> {
    let w = &cx.words;
    let mut body = Vec::new();
    for (level, (title, entries)) in groups.iter().enumerate() {
        body.push(h2(title, if level == 0 { 0.0 } else { 14.0 }));
        let hue = [BLUE, GREEN, SAND][level % 3];
        let below = [GREEN, SAND, BLUE][level % 3];
        for entry in entries {
            let person = entry.person.as_ref();
            let mut text = entry.text.iter().peekable();
            let left;
            let hang = !up && !entry.children.is_empty() && entry.children.len() <= 6;
            let name = H2.size(if up { 25.0 } else { 23.0 });
            let name = name.spans(prose(name).cited(&entry.name, &entry.sources));
            let top = if hang {
                left = 0.0;
                let mut lines = vec![LABEL.color(hue.strong).t(&entry.number), name.bottom(6.0)];
                if let Some(p) = text.next_if(|p| p.text().chars().count() < 420) {
                    lines.push(prose(BODY.size(14.0)).p(p));
                }
                lines.push(space(1.0, 6.0).flex(1.0));
                if let Some(p) = person {
                    lines.push(hue.face(p, 96.0, 92.0));
                }
                let kids = entry.children.iter().map(|(p, name)| {
                    row(vec![
                        wires(16.0, WIRE, vec![(0.0, 0.0, 16.0, WIRE)]).itself(Place::Center),
                        block(cx, p.as_ref(), name, None, below, (345.0, 62.0)).flex(1.0),
                    ])
                });
                row(vec![
                    column(lines)
                        .pads(16.0, 20.0, 0.0, 20.0)
                        .background(hue.ground)
                        .min_height(220.0)
                        .width(270.0),
                    wires(34.0, WIRE, vec![(0.0, 0.0, 34.0, WIRE)]).itself(Place::Center),
                    column(kids.collect())
                        .gap(8.0)
                        .justify(Place::Center)
                        .border(Sides::Left, wire())
                        .flex(1.0),
                ])
            } else {
                left = 236.0;
                let number = TITLE.size(if up { 84.0 } else { 34.0 }).color(hue.strong);
                let number = number.fitted(&entry.number, 80.0, 1).t(&entry.number);
                let mut cells = vec![number.top(12.0).width(80.0).itself(Place::Start)];
                if let Some(p) = person {
                    cells.push(hue.face(p, 114.0, 152.0).itself(Place::End));
                }
                let side = row(cells)
                    .between()
                    .pads(0.0, 0.0, 0.0, 14.0)
                    .background(hue.ground)
                    .width(210.0)
                    .height(172.0);
                let mut lines = vec![name];
                if let Some(p) = text.next() {
                    lines.push(prose(BODY).p(p).top(6.0));
                }
                row(vec![side, column(lines).flex(1.0)])
                    .gap(26.0)
                    .place(Place::Center)
            };
            let mut top = top.whole();
            if let Some(p) = person {
                top = indexed(top.mark(format!("d:{}", p.handle)), p);
            }
            body.push(top);
            for p in text {
                let style = if p.style.ends_with("Header") {
                    BOLD
                } else {
                    BODY.size(14.5)
                };
                body.push(prose(style).p(p).top(5.0).left(left));
            }
            if !entry.children.is_empty() && !hang {
                let title = w.count("One child", "%s children", entry.children.len());
                body.push(LABEL.t(&title).top(10.0).bottom(6.0).with_next());
                let wide = (inner(cx) - 16.0) / 3.0;
                let cells = entry
                    .children
                    .iter()
                    .map(|(p, name)| block(cx, p.as_ref(), name, None, below, (wide, 62.0)));
                body.extend(rows(3, 8.0, 8.0, cells.collect()));
            }
            body.push(space(1.0, 24.0));
        }
    }
    body.extend(sourced(sources));
    body
}

fn calendar(cx: &Cx, page: &Page, months: &Groups<Anniversary>, lines: &[String]) -> Vec<Sheet> {
    let hues = [BLUE, GREEN, SAND, ASH];
    let of = |i: usize| hues[(i * 4 / months.len().max(1)).min(3)];
    let above: Vec<Node> = lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            BODY.t(l)
                .bottom(if i + 1 == lines.len() { 20.0 } else { 2.0 })
        })
        .collect();
    let days = |events: &[Anniversary], hue: Hue| -> Vec<Node> {
        let mut before = "";
        let mut out = Vec::new();
        for event in events {
            let day = if event.day == before { "" } else { &event.day };
            before = &event.day;
            out.push(anniversary(cx, event, day, hue));
        }
        out
    };
    // A family of a few holds on one page, a square for each month.
    if months.iter().all(|m| m.1.len() <= 5) {
        let cells = months.iter().enumerate().map(|(i, (month, events))| {
            let mut all = vec![H2.t(month)];
            all.extend(days(events, of(i)));
            column(all)
                .gap(10.0)
                .pad(16.0, 16.0)
                .background(of(i).ground)
                .min_height(186.0)
        });
        let mut body = above;
        body.extend(rows(3, 8.0, 8.0, cells.collect()));
        return vec![listed(cx, page, ORANGE, body)];
    }
    let mut nodes = Vec::new();
    for (i, (month, events)) in months.iter().enumerate() {
        if events.is_empty() {
            continue;
        }
        let hue = of(i);
        let title = column(vec![H2.t(month)]).pads(16.0, 16.0, 4.0, 16.0);
        nodes.push((title.background(hue.ground), true));
        let last = events.len() - 1;
        for (j, day) in days(events, hue).into_iter().enumerate() {
            let end = j == last;
            let node = column(vec![day])
                .pads(7.0, 16.0, if end { 14.0 } else { 3.0 }, 16.0)
                .background(hue.ground);
            nodes.push((node.bottom(if end { 8.0 } else { 0.0 }), false));
        }
    }
    columns(cx, page, ORANGE, above, nodes, 3, 8.0)
}

fn anniversary(cx: &Cx, event: &Anniversary, day: &str, hue: Hue) -> Node {
    let w = &cx.words;
    let what = match event.kind {
        Kind::Birth | Kind::Holiday => String::new(),
        Kind::Wedding => w.t("wedding|in the almanac"),
        Kind::Death => w.t("death|in the almanac"),
    };
    let detail = joined(&[&what, &event.year, &event.years]);
    let mut lines = vec![BOLD.size(14.0).t(&event.who)];
    if !detail.is_empty() {
        let style = if event.round {
            LABEL.size(13.0).color(hue.strong)
        } else {
            SMALL
        };
        lines.push(style.t(&detail));
    }
    if !event.relation.is_empty() {
        lines.push(SMALL.size(12.0).color(MUTED).t(&event.relation));
    }
    let node = row(vec![
        TITLE.size(30.0).color(hue.strong).t(day).width(38.0),
        column(lines).gap(1.0).flex(1.0),
    ])
    .gap(10.0);
    mark(node, event.person.as_ref())
}

fn counts(
    cx: &Cx,
    page: &Page,
    of: &Person,
    counted: &[(String, usize, usize)],
    tree: &[Vec<bool>],
) -> Sheet {
    let w = &cx.words;
    let colors = [N, TEAL, ORANGE];
    let mut body = Vec::new();
    let above = counted.get(1..).unwrap_or_default();
    let all = inner(cx);
    if !tree.is_empty() {
        let tree = tree.to_vec();
        let fan = draw(all, 336.0, move |w, _| {
            let c = Point::new(w / 2.0, 334.0);
            let thick = (330.0 - 94.0) / tree.len() as f32;
            let space = if tree.len() > 4 { 4.0 } else { 8.0 };
            let mut items = Vec::new();
            for (ring, people) in tree.iter().enumerate() {
                let r0 = 94.0 + ring as f32 * thick;
                let r1 = r0 + thick - space;
                let step = 180.0 / people.len() as f32;
                let gap = (step * 0.12).min(0.8);
                for (i, there) in people.iter().enumerate() {
                    // The father's side at the left.
                    let a = 180.0 - (i + 1) as f32 * step;
                    let part = arc(c, r0, r1, a + gap, a + step - gap);
                    items.push(if *there {
                        Item::fill(part, Fill::solid(colors[ring % 3]))
                    } else {
                        let width = if people.len() > 16 { 0.7 } else { 1.6 };
                        Item::stroke(part, Stroke::dashed(DARK_ORANGE, width, &[4.0, 3.5]))
                    });
                }
            }
            items
        });
        let name = TITLE.size(38.0).fitted(&of.first, 150.0, 1);
        let name = name.t(&of.first).align(TextAlign::Center).width(170.0);
        body.push(
            free(
                all,
                336.0,
                vec![(0.0, 0.0, fan), (all / 2.0 - 85.0, 290.0, name)],
            )
            .bottom(44.0),
        );
    }
    let count = if above.len() <= 3 { 3 } else { 4 };
    let cells = above
        .iter()
        .enumerate()
        .map(|(i, (label, found, possible))| {
            let missing = possible - found;
            let detail = if missing == 0 {
                w.t("All known")
            } else {
                w.count("One still to find", "%s still to find", missing)
            };
            let of = w.fill("%s of %s|count", &["", &possible.to_string()]);
            let big = TITLE.size(if count == 3 { 60.0 } else { 44.0 });
            let line = big.spans(vec![
                big.span(&found.to_string()),
                big.size(big.size * 0.48).span(&of),
            ]);
            column(vec![
                line,
                BOLD.size(16.0).t(label).top(6.0),
                SMALL.color(MUTED).t(&detail),
            ])
            .pads(20.0, 0.0, 0.0, 0.0)
            .border(Sides::Top, Stroke::solid(colors[i % 3], 8.0))
        });
    body.extend(rows(count, 16.0, 26.0, cells.collect()));
    listed(cx, page, ORANGE, body)
}

/// The way from the person of the report to an ancestor without parents.
fn trail(cx: &Cx, person: Option<&Rc<Person>>, name: &str, path: &[String]) -> Node {
    let tall = 62.0;
    let name = person.map_or(name, |p| p.name.as_str());
    let before: Vec<&str> = path.split_last().map_or(Vec::new(), |(_, before)| {
        before.iter().map(String::as_str).collect()
    });
    let wide = inner(cx) - 14.0 - tall;
    // Each of the way has the room of a first name; the last one what is left.
    let each = ((wide - 220.0) / before.len().max(1) as f32 - 14.0).clamp(24.0, 92.0);
    let link = || wires(14.0, WIRE, vec![(0.0, 0.0, 14.0, WIRE)]);
    let mut cells = Vec::new();
    for (i, who) in before.iter().enumerate() {
        let hue = of_level(i);
        let first = who.split_whitespace().next().unwrap_or_default();
        let style = BOLD.color(hue.ink).fitted(first, each - 12.0, 1);
        cells.push(
            row(vec![style.t(first)])
                .place(Place::Center)
                .justify(Place::Center)
                .background(hue.ground)
                .width(each)
                .height(tall),
        );
        cells.push(link());
    }
    let hue = of_level(before.len());
    let detail = person.map(|p| known(cx, p)).unwrap_or_default();
    let to = person.and_then(|p| cx.link_to(p));
    let mut lines = vec![BOLD.color(hue.ink).fitted(name, 190.0, 2).linked(name, to)];
    if !detail.is_empty() {
        lines.push(SMALL.color(hue.ink).t(&detail));
    }
    cells.push(
        column(lines)
            .justify(Place::Center)
            .pad(0.0, 14.0)
            .background(hue.ground)
            .height(tall)
            .flex(1.0),
    );
    cells.push(link());
    cells.push(missing(tall, tall, ""));
    let node = row(cells).place(Place::Center).whole().bottom(18.0);
    mark(node, person)
}

fn place(cx: &Cx, place: &PlaceCard) -> Sheet {
    let at = place.coordinates.map(|at| cx.coordinates(at));
    let detail = [place.region.clone(), at.unwrap_or_default()];
    let detail: Vec<String> = detail.into_iter().filter(|t| !t.is_empty()).collect();
    let mut body = Vec::new();
    if !place.details.is_empty() {
        let text = place.details.join("  ·  ");
        body.push(SMALL.color(MUTED).t(&text).bottom(18.0));
    }
    for event in &place.events {
        let hue = match event.code {
            EventType::BIRTH | EventType::BAPTISM | EventType::CHRISTEN => GREEN,
            EventType::MARRIAGE => SAND,
            EventType::DEATH | EventType::BURIAL => BLUE,
            _ => ASH,
        };
        let when = if event.day.is_empty() && event.date != event.year {
            &event.date
        } else {
            &event.day
        };
        let mut lines = vec![
            BOLD.size(18.0).t(&event.kind),
            BODY.size(14.5).t(&event.who),
        ];
        if !when.is_empty() {
            lines.push(SMALL.t(when));
        }
        let mut cells = vec![column(lines).gap(1.0).pad(12.0, 0.0).flex(1.0)];
        for p in event.people.iter().take(2) {
            cells.push(hue.face(p, 88.0, 96.0).itself(Place::End));
        }
        let card = row(cells)
            .gap(8.0)
            .place(Place::Center)
            .pads(0.0, 14.0, 0.0, 20.0)
            .background(hue.ground)
            .min_height(100.0)
            .flex(1.0);
        let year = TITLE
            .size(50.0)
            .color(hue.strong)
            .fitted(&event.year, 120.0, 1);
        let mut node = row(vec![
            year.t(&event.year).width(132.0).itself(Place::Center),
            card,
        ])
        .bottom(12.0)
        .whole();
        for p in &event.people {
            node = indexed(node, p);
        }
        body.push(node);
    }
    let band = band(cx, &place.name, &detail.join(" · "), ORANGE);
    banded(cx, band, body)
}

/// Each record as a podium, the first in the middle.
fn records(cx: &Cx, groups: &Groups<Rank>, footer: &str) -> Vec<Node> {
    let w = &cx.words;
    let wide = (inner(cx) - 16.0) / 3.0;
    let name = |(name, _, people): &Rank| {
        let names: Vec<&str> = people.iter().map(|p| p.name.as_str()).collect();
        if names.is_empty() {
            name.clone()
        } else {
            names.join(&format!(" {} ", w.t("and")))
        }
    };
    let mut body = Vec::new();
    let looks = [(N, WHITE, BLUE), (TEAL, WHITE, GREEN), (ORANGE, N, SAND)];
    for (i, (title, ranks)) in groups.iter().filter(|g| !g.1.is_empty()).enumerate() {
        let (strong, ink, soft) = looks[i % 3];
        let step = |rank: Option<&Rank>, tall: f32, first: bool| {
            let Some(rank) = rank else {
                return space(wide, 0.0);
            };
            let (ground, ink) = if first {
                (strong, ink)
            } else {
                (soft.ground, N)
            };
            let size = if first { 36.0 } else { 26.0 };
            let value = TITLE.size(size).color(ink).fitted(&rank.1, wide - 20.0, 2);
            let block = column(vec![value.t(&rank.1).align(TextAlign::Center)])
                .justify(Place::Center)
                .pad(0.0, 8.0)
                .background(ground)
                .height(tall);
            let who = BOLD.t(&name(rank)).align(TextAlign::Center);
            let node = column(vec![who.bottom(8.0), block]).width(wide);
            rank.2.iter().fold(node, |n, p| indexed(n, p))
        };
        let podium = row(vec![
            step(ranks.get(1), 78.0, false),
            step(ranks.first(), 128.0, true),
            step(ranks.get(2), 60.0, false),
        ])
        .gap(8.0)
        .place(Place::End)
        .border(Sides::Bottom, Stroke::solid(N, 3.0))
        .whole();
        body.push(h2(title, if i == 0 { 0.0 } else { 34.0 }));
        body.push(podium);
        let others: Vec<String> = ranks
            .iter()
            .skip(3)
            .map(|r| format!("{} ({})", name(r), r.1))
            .collect();
        if !others.is_empty() {
            let text = w.with("then %s", &others.join(", "));
            let mut node = SMALL.size(14.0).t(&text).top(8.0);
            for p in ranks.iter().skip(3).flat_map(|r| &r.2) {
                node = indexed(node, p);
            }
            body.push(node);
        }
    }
    if !footer.is_empty() {
        body.push(SMALL.size(12.0).color(MUTED).t(footer).top(26.0));
    }
    body
}

/// Each note, with lines to what it speaks of.
fn notes(grid: &Grid) -> Vec<Node> {
    let mut groups: Groups<[String; 3]> = Vec::new();
    for r in &grid.rows {
        let text = |i: usize| r.get(i).map(|v| v.0.clone()).unwrap_or_default();
        if groups.last().is_none_or(|g| g.0 != text(0)) {
            groups.push((text(0), Vec::new()));
        }
        if let Some(group) = groups.last_mut() {
            group.1.push([text(1), text(2), text(3)]);
        }
    }
    let mut kinds: Vec<&String> = Vec::new();
    let mut body = Vec::new();
    for (note, links) in &groups {
        // A note with many links goes on under itself.
        for links in links.chunks(10) {
            let cells = links.iter().map(|[kind, what, state]| {
                let at = kinds.iter().position(|k| *k == kind).unwrap_or_else(|| {
                    kinds.push(kind);
                    kinds.len() - 1
                });
                let hue = [GREEN, SAND, BLUE, ASH][at % 4];
                let label = LABEL.size(13.0).color(hue.strong);
                let card = column(vec![
                    row(vec![
                        label.t(kind).flex(1.0),
                        SMALL.size(12.0).color(MUTED).t(state),
                    ]),
                    BOLD.t(what),
                ])
                .pad(8.0, 14.0)
                .background(hue.ground)
                .flex(1.0);
                let line = wires(16.0, WIRE, vec![(0.0, 0.0, 16.0, WIRE)]);
                row(vec![line.itself(Place::Center), card])
            });
            let cells: Vec<Node> = cells.collect();
            let name = H2.size(23.0).color(WHITE).fitted(note, 210.0, 4).t(note);
            body.push(
                row(vec![
                    column(vec![name])
                        .justify(Place::Center)
                        .pad(18.0, 24.0)
                        .background(N)
                        .width(260.0),
                    wires(30.0, WIRE, vec![(0.0, 0.0, 30.0, WIRE)]).itself(Place::Center),
                    column(cells)
                        .gap(8.0)
                        .justify(Place::Center)
                        .border(Sides::Left, wire())
                        .flex(1.0),
                ])
                .whole()
                .bottom(28.0),
            );
        }
    }
    body
}

fn tag(cx: &Cx, grids: &[Grid]) -> Vec<Node> {
    let hues = [GREEN, BLUE, SAND, ASH];
    let mut body = Vec::new();
    for (i, grid) in grids.iter().enumerate() {
        let hue = hues[i % 4];
        let count = grid.rows.len().to_string();
        let side = column(vec![
            TITLE.size(56.0).color(hue.strong).t(&count),
            BOLD.t(&grid.title),
        ])
        .pad(14.0, 16.0)
        .background(hue.ground)
        .width(150.0)
        .itself(Place::Start);
        let lines = grid.rows.iter().map(|r| {
            let people: Vec<&Rc<Person>> = r.iter().filter_map(|v| v.1.as_ref()).collect();
            let values: Vec<&str> = r.iter().skip(1).map(|v| v.0.trim()).collect();
            let (name, rest) = values.split_first().unwrap_or((&"", &[]));
            let rest = joined(rest);
            let small = SMALL.size(14.0).color(MUTED);
            let node = if BOLD.measure(name) + small.measure(&rest) > inner(cx) - 200.0 {
                column(vec![BOLD.t(name), small.t(&rest)]).gap(2.0)
            } else {
                row(vec![BOLD.t(name).flex(1.0), small.t(&rest)])
                    .gap(12.0)
                    .place(Place::Center)
            };
            let node = node
                .pad(8.0, 0.0)
                .min_height(46.0)
                .border(Sides::Bottom, Stroke::solid(hue.ground, WIRE))
                .whole();
            people.into_iter().fold(node, |n, p| indexed(n, p))
        });
        body.push(
            row(vec![side, column(lines.collect()).flex(1.0)])
                .gap(20.0)
                .bottom(28.0)
                .apart(),
        );
    }
    body
}

/// A row of figures: its height, the share and the colours of each block, the size of the figures.
type Blocks<'a> = (f32, &'a [(f32, Hue)], f32);

fn summary(cx: &Cx, groups: &Groups<(String, String)>) -> Vec<Node> {
    let mut body = Vec::new();
    // The first figure of each group in blocks of several sizes; the others in lists.
    let mut figures = groups
        .iter()
        .filter_map(|(_, lines)| lines.first().filter(|l| !l.1.is_empty()));
    let all = inner(cx);
    let plan: [Blocks; 5] = [
        (190.0, &[(4.0, FULL), (2.0, GREEN)], 130.0),
        (150.0, &[(2.0, SAND), (4.0, hue(N, WHITE, WHITE))], 78.0),
        (124.0, &[(3.0, BLUE), (3.0, ASH)], 62.0),
        (110.0, &[(2.0, GREEN), (2.0, SAND), (2.0, BLUE)], 50.0),
        (110.0, &[(2.0, ASH), (2.0, BLUE), (2.0, GREEN)], 50.0),
    ];
    for (tall, cells, size) in plan {
        let mut line = Vec::new();
        for (span, hue) in cells {
            let Some((label, value)) = figures.next() else {
                break;
            };
            let wide = (all - 8.0 * 5.0) / 6.0 * span + 8.0 * (span - 1.0);
            let big = TITLE
                .size(size)
                .color(hue.ink)
                .fitted(value, wide - 40.0, 1);
            line.push(
                column(vec![
                    Type { line: 0.95, ..big }.t(value),
                    space(1.0, 4.0).flex(1.0),
                    BOLD.size(17.0).color(hue.ink).t(label),
                ])
                .pad(16.0, 20.0)
                .background(hue.ground)
                .min_height(tall)
                .flex(*span),
            );
        }
        if !line.is_empty() {
            body.push(row(line).gap(8.0).whole().bottom(8.0));
        }
    }
    let figure = |i: usize| -> Option<(&str, usize)> {
        let (label, value) = groups.first()?.1.get(i)?;
        Some((label, value.parse().ok()?))
    };
    if let (Some((men, m)), Some((women, f))) = (figure(1), figure(2)) {
        let part = |label: &str, n: usize, ground: Color, ink: Color| {
            let share = n as f32 / (m + f).max(1) as f32;
            let style = BOLD.size(17.0).color(ink);
            row(vec![style.t(&format!("{label} : {n}")).flex(1.0)])
                .pad(14.0, 20.0)
                .background(ground)
                .flex(share.clamp(0.25, 0.75))
        };
        let line = vec![part(men, m, N, WHITE), part(women, f, ORANGE, N)];
        body.push(row(line).gap(8.0).whole());
    }
    for (title, lines) in groups {
        if lines.len() < 2 && lines.iter().all(|l| !l.1.is_empty()) {
            continue;
        }
        body.push(h2(title, 28.0));
        for (label, value) in lines {
            body.push(
                row(vec![BODY.t(label).flex(1.0), BOLD.color(TEAL).t(value)])
                    .gap(12.0)
                    .pad(6.0, 0.0)
                    .border(Sides::Bottom, Stroke::solid(NAVY_TINT, WIRE)),
            );
        }
    }
    body
}
