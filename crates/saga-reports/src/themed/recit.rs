//! Récit: a book to read, in a serif, with sentences, oval portraits and years in the margin.

use super::model::Branch;
use std::rc::Rc;

use saga_chart::boxes::{Node, Place, Sheet, Sides, TextAlign, column, draw, free, row, space};
use saga_chart::scene::{Color, Fill, Item, Link, Path, Rect, Stroke};
use saga_chart::text::{FontId, MM_PER_PT, wrap};

use saga_model::eventtype::EventType;

use super::kit::{
    Cx, Frame, MapLook, Mention, Prose, Shape, Type, flow, indexed, map, photo, rows, whole,
};
use super::layout::{End, Layout, Numbered, Rank, Relative};
use super::model::{
    Anniversary, Child, Entry, Family, Grid, Groups, Kind, Life, Page, Partner, PlaceCard, Row,
    Sources, beside, dates,
};
use super::people::{Fact, Gender, Person, Photo, joined};
use super::record::Para;
use super::told;
use super::words::{Words, capital};
use super::{Chapter, Records, heading};

const R: Color = Color::hex(0x7a1f2b);
const K: Color = Color::hex(0x1b1b1b);
const MUTED: Color = Color::hex(0x5c5856);
const HAIR: Color = Color::hex(0xd8d4d1);
const DOTS: Color = Color::hex(0x8a8582);

const BODY: Type = Type::new(FontId::SerifText, 18.0, K, 1.6);
const TITLE: Type = Type::new(FontId::SerifDisplay, 44.0, K, 1.15);
const H2: Type = Type::new(FontId::SerifDisplay, 24.0, R, 1.3);
const NAME: Type = Type::new(FontId::SerifSemiBold, 23.0, K, 1.25);
const NOTE: Type = Type::new(FontId::SerifItalic, 16.0, MUTED, 1.4);
const FINE: Type = Type::new(FontId::SerifText, 13.0, MUTED, 1.45);

const FACE: Frame = Frame {
    ground: Color::hex(0xebe9e7),
    ink: Color::hex(0x4a4644),
    shape: Shape::Oval,
};

const SIDE: f32 = 88.0;
/// The margin of the years, and what separates it from the text.
const YEARS: f32 = 92.0;
const GAP: f32 = 24.0;

fn prose(plain: Type) -> Prose {
    Prose {
        plain,
        bold: FontId::SerifSemiBold,
        italic: FontId::SerifItalic,
        note: R,
    }
}

fn line(color: Color) -> Stroke {
    Stroke::solid(color, 1.0)
}

fn inner(cx: &Cx) -> f32 {
    cx.width - 2.0 * SIDE
}

fn foot(cx: &Cx) -> Rc<dyn Fn(usize) -> Node> {
    let made = cx.words.t("Made with Saga");
    Rc::new(move |page| {
        column(vec![
            BODY.size(14.0)
                .t(&(page + 1).to_string())
                .align(TextAlign::Center),
            NOTE.size(12.0).t(&made).align(TextAlign::Center),
        ])
    })
}

/// The part of the book a page belongs to, for its head.
fn part_of(page: &Page, w: &Words) -> String {
    match page {
        Page::Life(_) => w.t("The people"),
        Page::Family(_) => w.t("The families"),
        Page::Numbered { .. }
        | Page::Detailed { up: true, .. }
        | Page::Counts { .. }
        | Page::Ends { .. } => w.t("The ancestors"),
        Page::Detailed { .. } | Page::Tree { .. } => w.t("The descendants"),
        Page::Kinship { .. } => w.t("Kinship"),
        Page::Index => w.t("Index"),
        Page::Calendar { .. } => w.t("Anniversaries"),
        Page::Places(_) => w.t("The places"),
        Page::Records { .. } => w.t("The records"),
        Page::Notes(_) => w.t("The notes"),
        Page::Summary { .. } => w.t("Summary|of the tree"),
        Page::Tag { name: title, .. } | Page::Text { title, .. } | Page::Plain { title, .. } => {
            title.clone()
        }
        Page::Cover { .. } | Page::Contents => String::new(),
    }
}

fn sheet(cx: &Cx, part: &str, below: f32, body: Vec<Node>) -> Sheet {
    let book = cx.book.to_owned();
    let part = part.to_owned();
    let small = NOTE.size(13.0);
    Sheet {
        margins: [56.0, SIDE, 40.0, SIDE],
        background: None,
        body,
        head: Some(Rc::new(move |_| {
            row(vec![
                small.t(&book).flex(1.0),
                small.t(&part).align(TextAlign::Right).flex(1.0),
            ])
            .gap(16.0)
            .pads(0.0, 0.0, 8.0, 0.0)
            .border(Sides::Bottom, line(K))
            .bottom(below)
        })),
        foot: Some(foot(cx)),
    }
}

/// The short red line under a title.
fn bar() -> Node {
    draw(60.0, 2.0, |w, h| {
        vec![Item::fill(
            Path::rect(Rect::new(0.0, 0.0, w, h)),
            Fill::solid(R),
        )]
    })
    .itself(Place::Center)
}

fn head(cx: &Cx, title: &str, detail: &str) -> Node {
    let title = TITLE.fitted(title, inner(cx), 2).t(title);
    let mut lines = vec![title.align(TextAlign::Center)];
    if !detail.is_empty() {
        lines.push(NOTE.size(19.0).t(detail).align(TextAlign::Center).top(6.0));
    }
    lines.push(bar().top(20.0));
    column(lines).bottom(40.0).whole().with_next()
}

fn headed(cx: &Cx, page: &Page) -> Node {
    let (title, detail, ..) = heading(page, &cx.words, cx.look.theme);
    head(cx, &title, &detail)
}

fn h2(text: &str, top: f32) -> Node {
    H2.t(text).top(top).bottom(10.0).whole().with_next()
}

/// The dots that lead from a name to what is at the end of its line, `tall` as the line.
fn dots(tall: f32) -> Node {
    draw(10.0, tall, |w, h| {
        let y = h * 0.74;
        let mut path = Path::new();
        path.move_to(saga_chart::scene::Point::new(6.0, y))
            .line_to(saga_chart::scene::Point::new((w - 6.0).max(6.0), y));
        vec![Item::stroke(path, Stroke::dashed(DOTS, 1.4, &[1.4, 2.6]))]
    })
    .flex(1.0)
}

/// The type with lines of a given height, so that texts of several sizes stand on one line.
fn tall(style: Type, height: f32) -> Type {
    Type {
        line: height / style.size,
        ..style
    }
}

/// A name, dots, and what is at the end.
fn led(name: Vec<Node>, end: Node, height: f32) -> Node {
    let mut cells = name;
    cells.push(dots(height));
    cells.push(end);
    row(cells).whole()
}

/// A number of the pages of the book: "i", "iv", "xii".
fn roman(n: usize) -> String {
    const PARTS: [(usize, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut left = n;
    let mut out = String::new();
    for (value, text) in PARTS {
        while left >= value {
            out.push_str(text);
            left -= value;
        }
    }
    out
}

/// "p. 22"; empty for someone without a page.
fn page_text(cx: &Cx, person: &Person) -> String {
    cx.page_of(&person.handle).map_or(String::new(), |page| {
        cx.words.with("p. %s", &(page + 1).to_string())
    })
}

/// "née en 1954, p. 30".
fn known(cx: &Cx, person: &Person) -> String {
    joined(&[&dates(&cx.words, person), &page_text(cx, person)])
}

fn name_link(cx: &Cx, style: Type, person: Option<&Rc<Person>>, name: &str) -> Node {
    match person {
        Some(p) => style.linked(&p.name, cx.link_to(p)),
        None => style.t(name),
    }
}

fn mark(node: Node, person: Option<&Rc<Person>>) -> Node {
    match person {
        Some(p) => indexed(node, p),
        None => node,
    }
}

/// Récit, as a layout.
pub(super) struct Recit;

impl Layout for Recit {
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
        let part = part_of(page, &cx.words);
        index(cx, page, &part)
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

    fn life(&self, cx: &Cx, page: &Page, life: &Life) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        sheet_of(cx, life, &part)
    }

    fn family(&self, cx: &Cx, page: &Page, f: &Family) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        vec![family(cx, f, &part)]
    }

    fn numbered(&self, cx: &Cx, page: &Page, groups: &Groups<Numbered>) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        let mut body = vec![headed(cx, page)];
        for (i, (title, people)) in groups.iter().enumerate() {
            body.push(
                column(vec![
                    NAME.size(20.0).color(R).t(title).align(TextAlign::Center),
                ])
                .pads(0.0, 0.0, 6.0, 0.0)
                .border(Sides::Bottom, line(HAIR))
                .top(if i == 0 { 0.0 } else { 20.0 })
                .bottom(6.0)
                .with_next(),
            );
            for (number, person, name) in people {
                let detail = person.as_ref().map(|p| known(cx, p)).unwrap_or_default();
                let node = row(vec![
                    tall(BODY.color(R), 25.0)
                        .t(number)
                        .align(TextAlign::Right)
                        .width(44.0),
                    name_link(cx, tall(BODY, 25.0), person.as_ref(), name).flex(1.0),
                    tall(NOTE, 25.0).t(&detail),
                ])
                .gap(18.0)
                .pad(4.0, 0.0)
                .whole();
                body.push(mark(node, person.as_ref()));
            }
        }
        vec![sheet(cx, &part, 48.0, body)]
    }

    fn detailed(
        &self,
        cx: &Cx,
        page: &Page,
        up: bool,
        groups: &Groups<Entry>,
        sources: &Sources,
    ) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        vec![detailed(cx, page, up, groups, sources, &part)]
    }

    fn tree(&self, cx: &Cx, page: &Page, rows: &[Branch]) -> Vec<Sheet> {
        let w = &cx.words;
        let part = part_of(page, &cx.words);
        let mut body = vec![headed(cx, page)];
        for branch in rows {
            let size = [24.0, 21.0, 19.0, 17.0][branch.level.min(3)];
            let step = if branch.level > 7 { 24.0 } else { 40.0 };
            let style = tall(BODY.size(size), 30.0);
            let name = branch
                .person
                .as_ref()
                .map_or(branch.name.as_str(), |p| p.name.as_str());
            let mut first = style.span(name);
            first.link = branch.person.as_ref().and_then(|p| cx.link_to(p));
            let mut spans = vec![first];
            if !branch.partners.is_empty() {
                let with = branch.partners.join(", ");
                let mut also = style.color(MUTED).span(&format!(" {} {with}", w.t("and")));
                also.font = FontId::SerifItalic;
                spans.push(also);
            }
            let end = branch.person.as_ref().map(|p| known(cx, p));
            let node = led(
                vec![
                    tall(BODY.size(15.0).color(R), 30.0)
                        .t(&roman(branch.level + 1).to_uppercase())
                        .align(TextAlign::Right)
                        .width(40.0),
                    style.spans(spans).left(14.0 + step * branch.level as f32),
                ],
                tall(BODY.size(16.0).color(MUTED), 30.0).t(&end.unwrap_or_default()),
                30.0,
            );
            body.push(mark(node.bottom(10.0), branch.person.as_ref()));
        }
        vec![sheet(cx, &part, 48.0, body)]
    }

    fn kinship(&self, cx: &Cx, page: &Page, groups: &Groups<Relative>) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        let mut body = vec![headed(cx, page)];
        let height = 30.0;
        for (title, people) in groups {
            let label = NOTE.size(20.0).color(R);
            // A label on two lines stands beside two people, so that the rows stay even.
            let lines = (label.t(title).height_in(190.0) / height).ceil() as usize;
            let first = lines.clamp(1, people.len().max(1));
            let line_of = |(person, name): &(Option<Rc<Person>>, String)| {
                let detail = person.as_ref().map(|p| known(cx, p)).unwrap_or_default();
                let node = row(vec![
                    name_link(cx, tall(BODY.size(19.0), height), person.as_ref(), name).flex(1.0),
                    tall(BODY.size(16.0).color(MUTED), height).t(&detail),
                ])
                .gap(12.0);
                mark(node, person.as_ref())
            };
            let side = |nodes: Vec<Node>| {
                column(nodes)
                    .pads(0.0, 0.0, 0.0, 24.0)
                    .border(Sides::Left, line(R))
                    .flex(1.0)
            };
            let (top, rest) = people.split_at(first.min(people.len()));
            body.push(
                row(vec![
                    label.t(title).align(TextAlign::Right).width(190.0),
                    side(top.iter().map(line_of).collect()),
                ])
                .gap(24.0)
                .whole(),
            );
            for person in rest {
                let cells = vec![space(190.0, 0.0), side(vec![line_of(person)])];
                body.push(row(cells).gap(24.0).whole());
            }
            body.push(space(1.0, 30.0));
        }
        vec![sheet(cx, &part, 48.0, body)]
    }

    fn calendar(
        &self,
        cx: &Cx,
        page: &Page,
        months: &Groups<Anniversary>,
        lines: &[String],
    ) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        calendar(cx, page, months, lines, &part)
    }

    fn counts(
        &self,
        cx: &Cx,
        page: &Page,
        of: &Rc<Person>,
        rows: &[(String, usize, usize)],
        _: &[Vec<bool>],
    ) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        vec![counts(cx, page, of, rows, &part)]
    }

    fn ends(&self, cx: &Cx, page: &Page, groups: &Groups<End>) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        let mut body = vec![headed(cx, page)];
        for (person, name, path) in groups.iter().flat_map(|g| &g.1) {
            let mut lines = vec![name_link(cx, NAME, person.as_ref(), name)];
            if let Some(p) = person {
                let detail = known(cx, p);
                if !detail.is_empty() {
                    lines.push(NOTE.size(17.0).t(&detail));
                }
            }
            lines.push(NOTE.size(15.0).t(&path.join(" › ")));
            let mut cells = Vec::new();
            if let Some(p) = person {
                cells.push(FACE.portrait(p, 56.0, 70.0));
            }
            cells.push(column(lines).flex(1.0));
            let node = row(cells)
                .gap(20.0)
                .place(Place::Center)
                .pad(11.0, 0.0)
                .border(Sides::Top, line(HAIR))
                .whole();
            body.push(mark(node, person.as_ref()));
        }
        vec![sheet(cx, &part, 48.0, body)]
    }

    fn places(&self, cx: &Cx, page: &Page, places: &[PlaceCard]) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        places.iter().map(|p| place(cx, p, &part)).collect()
    }

    fn records(&self, cx: &Cx, page: &Page, groups: &Groups<Rank>, footer: &str) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        vec![records(cx, page, groups, footer, &part)]
    }

    fn notes(&self, cx: &Cx, page: &Page, grid: &Grid) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        vec![notes(cx, page, grid, &part)]
    }

    fn tag(&self, cx: &Cx, page: &Page, _: &str, grids: &[Grid]) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        vec![tag(cx, page, grids, &part)]
    }

    fn summary(&self, cx: &Cx, page: &Page, groups: &Groups<(String, String)>) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        vec![summary(cx, page, groups, &part)]
    }

    fn plain(&self, cx: &Cx, page: &Page, title: &str, paras: &[Para]) -> Vec<Sheet> {
        let part = part_of(page, &cx.words);
        let mut body = vec![head(cx, title, "")];
        body.extend(paras.iter().map(|p| prose(BODY).p(p).bottom(8.0)));
        vec![sheet(cx, &part, 48.0, body)]
    }
}

fn cover(cx: &Cx, title: &str, subtitle: &str, footer: &str, image: Option<&Photo>) -> Sheet {
    let (wide, high) = (cx.width, cx.height);
    let frame = draw(wide, high, |w, h| {
        let rect = |d: f32| Path::rect(Rect::new(d, d, w - 2.0 * d, h - 2.0 * d));
        vec![
            Item::stroke(rect(41.5), Stroke::solid(R, 3.0)),
            Item::stroke(rect(48.5), line(R)),
        ]
    });
    let room = wide - 2.0 * 96.0;
    let (pw, ph) = (290.0, 370.0);
    let portrait = match image {
        Some(p) => photo(p, pw, ph, Shape::Oval),
        None => FACE.portrait(
            &Person {
                gender: Gender::Female,
                ..Person::default()
            },
            pw,
            ph,
        ),
    };
    let ring = free(
        pw + 18.0,
        ph + 18.0,
        vec![
            (
                0.0,
                0.0,
                draw(pw + 18.0, ph + 18.0, |w, h| {
                    let r = Rect::new(0.5, 0.5, w - 1.0, h - 1.0);
                    vec![Item::stroke(Path::ellipse(r), line(K))]
                }),
            ),
            (9.0, 9.0, portrait),
        ],
    );
    let top = column(vec![
        TITLE
            .size(100.0)
            .color(R)
            .fitted(title, room, 2)
            .t(title)
            .align(TextAlign::Center),
        BODY.size(22.0)
            .t(subtitle)
            .align(TextAlign::Center)
            .top(14.0),
        ring.itself(Place::Center).top(60.0),
    ])
    .width(room);
    let bottom = column(vec![
        BODY.size(19.0).t(footer).align(TextAlign::Center),
        NOTE.size(12.0)
            .t(&cx.words.t("Made with Saga"))
            .align(TextAlign::Center)
            .top(20.0),
    ])
    .width(room);
    let under = high - 48.0 - 40.0 - bottom.height_in(room);
    // The title and the portrait at the middle of what is above the last lines.
    let above = ((under - 48.0 - top.height_in(room)) * 0.45).clamp(20.0, 140.0) + 48.0;
    Sheet {
        margins: [0.0; 4],
        background: None,
        body: vec![
            column(vec![free(
                wide,
                high,
                vec![(0.0, 0.0, frame), (96.0, above, top), (96.0, under, bottom)],
            )])
            .page_wide(),
        ],
        head: None,
        foot: None,
    }
}

fn contents(cx: &Cx, page: &Page) -> Sheet {
    let (title, ..) = heading(page, &cx.words, cx.look.theme);
    let mut body = vec![
        TITLE.size(40.0).t(&title).align(TextAlign::Center),
        bar().top(24.0).bottom(48.0),
    ];
    let lines: usize = cx.chapters.iter().map(|c| 1 + c.parts.len()).sum();
    let below = if lines > 16 { 10.0 } else { 22.0 };
    let numbered = cx.chapters.len().saturating_sub(1);
    for (i, chapter) in cx.chapters.iter().enumerate() {
        // The index closes the book, without a number.
        let last = i == numbered && chapter.icon == super::Icon::Index;
        let number = if last {
            String::new()
        } else {
            roman(i + 1).to_uppercase()
        };
        body.extend(chapter_lines(cx, chapter, &number, below));
    }
    Sheet {
        margins: [96.0, 96.0, 40.0, 96.0],
        background: None,
        body,
        head: None,
        foot: Some(foot(cx)),
    }
}

fn chapter_lines(cx: &Cx, chapter: &Chapter, number: &str, below: f32) -> Vec<Node> {
    let page = |mark: &str| cx.marks.get(mark).copied();
    let number_of = |page: Option<usize>| page.map_or(String::new(), |p| (p + 1).to_string());
    let at = page(&chapter.mark);
    let link = at.map(Link::Page);
    let big = tall(BODY.size(21.0), 29.0);
    // A long title goes to the next line rather than over the dots.
    let room = (cx.width - 192.0 - 64.0 - 60.0).max(100.0);
    let long = big.measure(&chapter.title) > room;
    let title = big.linked(&chapter.title, link);
    let mut out = vec![
        led(
            vec![
                tall(BODY.size(19.0).color(R), 29.0).t(number).width(58.0),
                if long { title.width(room) } else { title },
            ],
            big.linked(&number_of(at), link),
            29.0,
        )
        .with_next(),
    ];
    if chapter.parts.is_empty() && !chapter.detail.is_empty() {
        out.push(NOTE.t(&chapter.detail).left(58.0));
    }
    for (name, _, mark) in &chapter.parts {
        let at = page(mark);
        let link = at.map(Link::Page);
        out.push(
            row(vec![
                NOTE.linked(name, link).flex(1.0),
                BODY.size(16.0).color(MUTED).linked(&number_of(at), link),
            ])
            .left(58.0),
        );
    }
    out.push(space(1.0, below));
    out
}

/// The boxes in columns with a line between them, a sheet for each page.
fn columns(
    cx: &Cx,
    part: &str,
    title: Node,
    nodes: Vec<(Node, bool)>,
    count: usize,
    gap: f32,
) -> Vec<Sheet> {
    let wide = (inner(cx) - gap * (count - 1) as f32) / count as f32;
    // What the margins, the head and the foot leave.
    let room = cx.height - 56.0 - 40.0 - 75.0 - 37.0 - 14.0;
    let first = room - title.height_in(inner(cx));
    let mut title = Some(title);
    let pages = flow(nodes, wide, count, first, room);
    let mut made: Vec<Sheet> = pages
        .into_iter()
        .map(|page| {
            let mut body: Vec<Node> = title.take().into_iter().collect();
            let mut cells: Vec<Node> = page.into_iter().map(|c| column(c).width(wide)).collect();
            cells.resize_with(count, || space(wide, 0.0));
            let tallest = cells.iter().map(|c| c.height_in(wide)).fold(0.0, f32::max);
            let mut all = Vec::new();
            for (i, cell) in cells.into_iter().enumerate() {
                if i > 0 {
                    all.push(
                        space(gap, tallest)
                            .width(gap / 2.0)
                            .left(gap / 2.0)
                            .border(Sides::Left, line(HAIR)),
                    );
                }
                all.push(cell);
            }
            body.push(row(all).whole());
            sheet(cx, part, 48.0, body)
        })
        .collect();
    if let Some(title) = title {
        made.push(sheet(cx, part, 48.0, vec![title]));
    }
    made
}

fn index(cx: &Cx, page: &Page, part: &str) -> Vec<Sheet> {
    let mut nodes = Vec::new();
    let mut letter = String::new();
    let style = tall(BODY.size(16.0), 24.0);
    let wide = (inner(cx) - 36.0) / 2.0;
    for Mention { name, years, pages } in cx.index {
        let first: String = name
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_default();
        if first != letter {
            let top = if letter.is_empty() { 0.0 } else { 16.0 };
            nodes.push((
                column(vec![H2.size(26.0).t(&first)]).pads(top, 0.0, 4.0, 0.0),
                true,
            ));
            letter = first;
        }
        let mut numbers = Vec::new();
        for (i, page) in pages.iter().enumerate() {
            if i > 0 {
                numbers.push(style.span(", "));
            }
            let mut span = style.span(&(page + 1).to_string());
            span.link = Some(Link::Page(*page));
            numbers.push(span);
        }
        let shown: String = numbers.iter().map(|s| s.text.as_str()).collect();
        let mut spans = vec![style.span(name)];
        let mut long = style.measure(name) + style.measure(&shown);
        if let Some(years) = years {
            let mut span = tall(NOTE.size(14.0), 24.0).span(&format!(" {years}"));
            long += style.measure(&span.text);
            span.size = 14.0;
            spans.push(span);
        }
        let node = if long + 24.0 < wide {
            led(vec![style.spans(spans)], style.spans(numbers), 24.0)
        } else {
            row(vec![
                style.spans(spans).flex(1.0),
                style.spans(numbers).align(TextAlign::Right).width(96.0),
            ])
            .gap(10.0)
        };
        nodes.push((node, false));
    }
    columns(cx, part, headed(cx, page), nodes, 2, 36.0)
}

/// A paragraph that starts with a large letter, three lines tall.
fn initial(cx: &Cx, content: &str) -> Vec<Node> {
    let style = Type { line: 1.7, ..BODY };
    let mut chars = content.chars();
    let Some(first) = chars.next().filter(|c| c.is_alphabetic()) else {
        return vec![style.t(content)];
    };
    let first: String = first.to_uppercase().collect();
    let rest = chars.as_str();
    let big = Type::new(FontId::SerifDisplay, 98.0, R, 0.9);
    let wide = big.measure(&first) + 12.0;
    let beside = inner(cx) - wide;
    let lines = wrap(rest, style.font, style.size / MM_PER_PT, beside);
    if lines.len() < 4 {
        // Not enough text to go around the letter.
        return vec![style.t(content)];
    }
    let high = 3.0 * style.size * style.line;
    let near = lines[..3].iter().map(|l| style.t(l)).collect();
    vec![
        row(vec![
            free(wide, high, vec![(0.0, -6.0, big.t(&first).width(wide))]),
            column(near).flex(1.0),
        ])
        .whole()
        .with_next(),
        style.t(&lines[3..].join(" ")),
    ]
}

fn text(cx: &Cx, title: &str, top: &[Para], middle: &[Para], bottom: &[Para]) -> Sheet {
    let mut body = Vec::new();
    if !title.is_empty() {
        body.push(head(cx, title, ""));
    }
    let style = Type { line: 1.7, ..BODY };
    for (i, p) in top.iter().chain(middle).enumerate() {
        let plain = p.pieces.iter().all(|p| !p.bold && !p.italic && !p.raised);
        if i == 0 && plain {
            body.extend(initial(cx, &p.text()));
        } else {
            let indent = if i == 0 { 0.0 } else { 28.0 };
            body.push(prose(style).p(p).indent(indent));
        }
    }
    for (i, p) in bottom.iter().enumerate() {
        let style = if i == 0 {
            NOTE.size(20.0).color(K)
        } else {
            BODY.size(16.0).color(MUTED)
        };
        body.push(
            style
                .t(&p.text())
                .align(TextAlign::Right)
                .top(if i == 0 { 40.0 } else { 2.0 }),
        );
    }
    sheet(cx, title, 48.0, body)
}

/// A year in the margin, and what happened then.
fn margin(year: &str, cells: Vec<Node>) -> Node {
    let style = Type::new(FontId::SerifText, 18.0, R, 1.5);
    row(vec![
        style
            .fitted(year, YEARS, 1)
            .t(year)
            .align(TextAlign::Right)
            .width(YEARS),
        column(cells).flex(1.0),
    ])
    .gap(GAP)
    .bottom(12.0)
}

/// The children, numbered.
fn numbered(cx: &Cx, children: &[(Option<Rc<Person>>, String)], left: f32) -> Vec<Node> {
    children
        .iter()
        .enumerate()
        .map(|(i, (person, name))| {
            let detail = person.as_ref().map(|p| known(cx, p)).unwrap_or_default();
            let node = row(vec![
                tall(NOTE.size(17.0).color(R), 24.0)
                    .t(&roman(i + 1))
                    .width(30.0),
                name_link(cx, tall(BODY.size(17.0), 24.0), person.as_ref(), name).flex(1.0),
                tall(BODY.size(16.0).color(MUTED), 24.0).t(&detail),
            ])
            .gap(8.0)
            .pad(5.0, 0.0)
            .border(Sides::Bottom, line(HAIR))
            .left(left)
            .whole();
            mark(node, person.as_ref())
        })
        .collect()
}

/// A label and what it says.
fn line_of(r: &Row) -> Node {
    let mut lines = r.lines.iter().enumerate().map(|(i, p)| {
        prose(if i == 0 {
            BODY.size(17.0)
        } else {
            NOTE.size(15.0)
        })
        .p(p)
    });
    if r.label.is_empty() {
        return column(lines.collect()).bottom(6.0);
    }
    row(vec![
        NOTE.size(17.0).t(&r.label).width(150.0),
        column(lines.by_ref().collect()).flex(1.0),
    ])
    .gap(16.0)
    .bottom(6.0)
}

fn sourced(sources: &Sources) -> Vec<Node> {
    if sources.lines.is_empty() {
        return Vec::new();
    }
    let rule = draw(120.0, 1.0, |w, h| {
        vec![Item::fill(
            Path::rect(Rect::new(0.0, 0.0, w, h)),
            Fill::solid(K),
        )]
    });
    let mut body = vec![rule.top(20.0).bottom(8.0).with_next()];
    for (number, text, page) in &sources.lines {
        body.push(
            row(vec![
                FINE.color(R)
                    .t(number)
                    .align(TextAlign::Right)
                    .width(if *page { 40.0 } else { 18.0 }),
                FINE.t(text).flex(1.0),
            ])
            .gap(7.0),
        );
    }
    body
}

fn noted(notes: &[&Vec<Para>]) -> Vec<Node> {
    let mut body = Vec::new();
    for (i, note) in notes.iter().enumerate() {
        if i > 0 {
            body.push(space(1.0, 12.0));
        }
        body.extend(note.iter().map(|p| prose(BODY.size(16.5)).p(p).bottom(6.0)));
    }
    body
}

fn sheet_of(cx: &Cx, life: &Life, part: &str) -> Vec<Sheet> {
    let w = &cx.words;
    let person = &life.person;
    let room = inner(cx) - 182.0;
    let trade = w.t("Occupation");
    let trade = life.facts.iter().find(|f| f.0 == trade);
    let trade = trade.map_or("", |f| f.1.as_str());
    let title = TITLE.size(48.0).fitted(&person.name, room, 3);
    let mut lines = vec![title.spans(prose(title).cited(&person.name, &life.name_sources))];
    let under = joined(&[trade, &life.relation]);
    if !under.is_empty() {
        lines.push(NOTE.size(20.0).t(&under));
    }
    let years = dates(w, person);
    if !years.is_empty() {
        lines.push(BODY.size(20.0).t(&years));
    }
    let top = row(vec![
        column(lines).gap(6.0).flex(1.0),
        FACE.portrait(person, 150.0, 190.0),
    ])
    .gap(32.0)
    .place(Place::Center)
    .whole()
    .bottom(30.0)
    .mark(format!("s:{}", person.handle));
    let mut body = vec![indexed(top, person)];
    let style = Type::new(FontId::SerifText, 17.0, K, 1.5);
    let mut before = String::new();
    for told in told::life(cx, life) {
        let year = if told.year == before { "" } else { &told.year };
        before.clone_from(&told.year);
        let mut cells = vec![style.spans(prose(style).cited(&told.text, &told.sources))];
        cells.extend(told.more.iter().map(|p| prose(NOTE.size(15.0)).p(p)));
        let node = margin(year, cells);
        if told.children.is_empty() {
            body.push(node);
        } else {
            body.push(node.bottom(4.0).with_next());
            let children: Vec<_> = told
                .children
                .iter()
                .map(|c| (Some(c.clone()), String::new()))
                .collect();
            body.extend(numbered(cx, &children, YEARS + GAP));
            body.push(space(1.0, 16.0));
        }
    }
    for union in life.unions.iter().filter(|u| !u.rows.is_empty()) {
        let name = union.partner.as_ref().map(|p| p.name.clone());
        if let Some(name) = name {
            body.push(h2(&w.with("With %s", &name), 20.0));
        }
        body.extend(union.rows.iter().map(line_of));
    }
    let (quote, notes) = life.quote();
    if let Some(quote) = quote {
        let style = Prose {
            plain: Type::new(FontId::SerifItalic, 19.0, K, 1.5),
            ..prose(BODY)
        };
        body.push(
            column(vec![style.p(quote).align(TextAlign::Center)])
                .pad(18.0, 40.0)
                .whole(),
        );
    }
    for section in &life.sections {
        body.push(h2(&section.title, 24.0));
        body.extend(section.rows.iter().map(line_of));
    }
    if !notes.is_empty() {
        body.push(h2(&life.notes_title, 24.0));
        body.extend(noted(&notes));
    }
    if !life.pictures.is_empty() {
        body.push(h2(&w.t("Pictures"), 24.0));
        let wide = (inner(cx) - 26.0) / 2.0;
        let cells = life.pictures.iter().map(|(p, caption)| {
            column(vec![
                photo(p, wide, 210.0, Shape::Round(0.0)),
                NOTE.size(15.0).t(caption).align(TextAlign::Center).top(8.0),
            ])
        });
        body.extend(rows(2, 26.0, 18.0, cells.collect()));
    }
    body.extend(sourced(&life.sources));
    let mut made = vec![sheet(cx, part, 32.0, body)];
    if !life.stops.is_empty() {
        made.push(places_of(cx, life));
    }
    made.extend(acts(cx, life));
    made
}

/// The title of the map and of the records.
fn small_head(title: &str) -> Node {
    column(vec![
        TITLE.size(36.0).t(title).align(TextAlign::Center),
        bar().top(12.0),
    ])
    .bottom(32.0)
    .with_next()
}

fn places_of(cx: &Cx, life: &Life) -> Sheet {
    let w = &cx.words;
    let person = &life.person;
    let look = MapLook {
        ground: Color::hex(0xf6f3ee),
        pins: [R; 3],
        number: Color::WHITE,
        label: Type::new(FontId::SerifSemiBold, 14.0, K, 1.4),
        note: Type::new(FontId::SerifText, 10.0, MUTED, 1.4),
        radius: 0.0,
    };
    let mut body = vec![
        small_head(&w.t("The places of a life")),
        column(vec![map(cx, &life.stops, inner(cx) - 16.0, 400.0, look)])
            .pad(8.0, 8.0)
            .border(Sides::All, line(K)),
        NOTE.size(15.0)
            .t(&w.with("Where %s lived", &person.name))
            .align(TextAlign::Center)
            .top(10.0)
            .bottom(26.0),
    ];
    for (i, stop) in life.stops.iter().enumerate() {
        let what: Vec<String> = stop
            .moments
            .iter()
            .map(|(label, date)| joined(&[label, date]))
            .collect();
        let style = tall(BODY.size(17.0), 27.0);
        body.push(
            row(vec![
                tall(BODY.size(22.0).color(R), 27.0)
                    .t(&(i + 1).to_string())
                    .width(24.0),
                style
                    .spans(vec![
                        BODY.size(22.0).span(&format!("{}. ", stop.name)),
                        style.span(&(what.join(" ; ") + ".")),
                    ])
                    .flex(1.0),
            ])
            .gap(14.0)
            .bottom(12.0),
        );
    }
    sheet(cx, &person.name, 36.0, body)
}

fn acts(cx: &Cx, life: &Life) -> Vec<Sheet> {
    let Some((first, others)) = life.acts.split_first() else {
        return Vec::new();
    };
    let paper = Some(Color::hex(0xb9b3ab));
    let title = cx.words.t("Papers and documents");
    // What is written under an image: the event in red, its date, what the record says, then where it is kept.
    let caption = |act: &super::model::Act, size: f32| {
        let style = Type::new(FontId::SerifText, size, K, 1.45);
        let mut text = String::new();
        for part in [&act.when, &act.text] {
            if !part.is_empty() {
                text.push_str(&format!(" {}.", part.trim_end_matches('.')));
            }
        }
        let mut lines = vec![style.spans(vec![
            style.color(R).span(&format!("{}.", act.title)),
            style.span(&text),
        ])];
        if !act.source.is_empty() {
            lines.push(NOTE.size(14.0).t(&act.source));
        }
        column(lines).gap(2.0).top(12.0)
    };
    if cx.look.records == Records::PagePerRecord {
        return life
            .acts
            .iter()
            .map(|act| {
                let words = caption(act, 16.5);
                let head = small_head(&title);
                let used = head.height_in(inner(cx)) + words.height_in(inner(cx));
                let room = cx.height - 56.0 - 40.0 - 62.0 - 37.0 - 14.0 - used;
                let room = room.max(cx.height * 0.4);
                let image = whole(&act.photo, inner(cx), room, 0.0, paper).itself(Place::Center);
                sheet(cx, &life.person.name, 36.0, vec![head, image, words])
            })
            .collect();
    }
    let mut body = vec![
        small_head(&title),
        column(vec![
            whole(&first.photo, inner(cx), 400.0, 0.0, paper).itself(Place::Center),
            caption(first, 16.5),
        ])
        .whole()
        .bottom(26.0),
    ];
    let wide = (inner(cx) - 26.0) / 2.0;
    let cells = others.iter().map(|act| {
        column(vec![
            whole(&act.photo, wide, 240.0, 0.0, paper).itself(Place::Center),
            caption(act, 16.0),
        ])
    });
    body.extend(rows(2, 26.0, 24.0, cells.collect()));
    vec![sheet(cx, &life.person.name, 36.0, body)]
}

fn family(cx: &Cx, family: &Family, part: &str) -> Sheet {
    let w = &cx.words;
    let oval = |p: &Partner| {
        let person = &p.person;
        let name = Type::new(FontId::SerifDisplay, 26.0, K, 1.2);
        let mut spans = prose(name).cited(&person.name, &p.sources);
        spans[0].link = cx.link_to(person);
        let node = column(vec![
            FACE.portrait(person, 170.0, 214.0).itself(Place::Center),
            name.spans(spans).align(TextAlign::Center).top(16.0),
            NOTE.size(17.0)
                .t(&dates(w, person))
                .align(TextAlign::Center)
                .top(2.0),
        ])
        .flex(1.0);
        indexed(node, person)
    };
    let mut cells = Vec::new();
    for (i, partner) in family.partners.iter().enumerate() {
        if i > 0 {
            let style = Type::new(FontId::SerifDisplayItalic, 72.0, R, 1.0);
            cells.push(style.t("&").width(70.0).align(TextAlign::Center).top(70.0));
        }
        cells.push(oval(partner));
    }
    let mut top = row(cells).gap(8.0).bottom(36.0).whole();
    for partner in &family.partners {
        top = top.mark(format!("f:{}", partner.person.handle));
    }
    let mut body = vec![top];
    body.extend(couple(cx, family));
    if !family.children.is_empty() {
        let title = w.count("One child", "%s children", family.children.len());
        body.push(h2(&capital(&title), 28.0));
        for (i, child) in family.children.iter().enumerate() {
            body.push(kid(cx, child, i));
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
    sheet(cx, part, 44.0, body)
}

/// The two lives in sentences, their wedding between them, then what the report adds.
fn couple(cx: &Cx, family: &Family) -> Vec<Node> {
    let w = &cx.words;
    let style = prose(BODY);
    let (birth, death, parents) = (w.t("Birth"), w.t("Death"), w.t("Parents"));
    let mut spans = Vec::new();
    let mut more: Vec<Para> = Vec::new();
    let mut say = |text: String, sources: &str| {
        if !text.is_empty() {
            let text = format!("{}{text}.", if spans.is_empty() { "" } else { " " });
            spans.extend(style.cited(&text, sources));
        }
    };
    for partner in &family.partners {
        let p = &partner.person;
        let (sources, details) = beside(&partner.rows, &birth);
        more.extend(details);
        if let Some(fact) = &p.birth
            && let Some(what) = told::verb(w, EventType::BIRTH, &p.first, p.gender)
        {
            say(told::event(w, &what, fact, true), &sources);
        }
        if let Some(row) = partner.rows.iter().find(|r| r.label == parents) {
            let names = row.lines.first().map(Para::text).unwrap_or_default();
            let names: Vec<String> = names.split(", ").map(str::to_owned).collect();
            say(told::parents(w, p.gender, &names), "");
        }
    }
    if let Some(fact) = &family.wedding {
        let what = w.t("They marry");
        say(told::event(w, &what, fact, true), "");
    }
    for partner in &family.partners {
        let p = &partner.person;
        let (sources, details) = beside(&partner.rows, &death);
        more.extend(details);
        if let Some(fact) = &p.death
            && let Some(what) = told::verb(w, EventType::DEATH, &p.first, p.gender)
        {
            say(told::event(w, &what, fact, true), &sources);
        }
    }
    let mut out = Vec::new();
    if !spans.is_empty() {
        out.push(BODY.spans(spans));
    }
    if !more.is_empty() {
        out.push(space(1.0, 8.0));
        out.extend(more.iter().map(|p| prose(NOTE.size(15.0)).p(p)));
    }
    // The other events the report was asked for.
    for partner in &family.partners {
        let rows: Vec<&Row> = partner
            .rows
            .iter()
            .filter(|r| ![&birth, &death, &parents].contains(&&r.label))
            .collect();
        if !rows.is_empty() {
            out.push(h2(&partner.person.name, 20.0));
            out.extend(rows.into_iter().map(line_of));
        }
    }
    out
}

fn kid(cx: &Cx, child: &Child, i: usize) -> Node {
    let w = &cx.words;
    let person = &child.person;
    let mut texts = Vec::new();
    let said = |ids: [&str; 3], fact: &Option<Fact>| {
        fact.as_ref()
            .filter(|f| !f.date.is_empty() || !f.place.is_empty())
            .map(|f| told::event(w, &w.of(person.gender, ids), f, true))
    };
    texts.extend(said(["born|male", "born|female", "born"], &person.birth));
    texts.extend(said(["dead|male", "dead|female", "dead"], &person.death));
    let skip = [w.t("Birth"), w.t("Death")];
    for r in child.rows.iter().filter(|r| !skip.contains(&r.label)) {
        let lines: Vec<String> = r.lines.iter().map(Para::text).collect();
        let text = joined(&lines.iter().map(String::as_str).collect::<Vec<_>>());
        texts.push(w.fill("%s: %s|label", &[&r.label.to_lowercase(), &text]));
    }
    let mut lines = vec![BODY.size(20.0).linked(&person.name, cx.link_to(person))];
    if !texts.is_empty() {
        lines.push(BODY.size(16.0).color(MUTED).t(&texts.join(" ; ")));
    }
    let node = row(vec![
        NOTE.size(18.0).color(R).t(&roman(i + 1)).width(30.0),
        FACE.portrait(person, 56.0, 70.0),
        column(lines).flex(1.0),
        BODY.size(16.0).t(&page_text(cx, person)),
    ])
    .gap(16.0)
    .place(Place::Center)
    .pad(11.0, 0.0)
    .border(Sides::Top, line(HAIR))
    .whole();
    indexed(node, person)
}

fn detailed(
    cx: &Cx,
    page: &Page,
    up: bool,
    groups: &Groups<Entry>,
    sources: &Sources,
    part: &str,
) -> Sheet {
    let w = &cx.words;
    let mut body = vec![headed(cx, page)];
    for (i, (title, entries)) in groups.iter().enumerate() {
        body.push(
            column(vec![
                NAME.size(20.0).color(R).t(title).align(TextAlign::Center),
            ])
            .pads(0.0, 0.0, 6.0, 0.0)
            .border(Sides::Bottom, line(HAIR))
            .top(if i == 0 { 0.0 } else { 14.0 })
            .bottom(22.0)
            .with_next(),
        );
        for entry in entries {
            let name = NAME.size(25.0);
            let name = name.spans(prose(name).cited(&entry.name, &entry.sources));
            let mut text = entry.text.iter();
            let mut lines = Vec::new();
            let left;
            if up {
                left = 68.0;
                lines.push(name);
                if let Some(p) = text.next() {
                    lines.push(prose(BODY).p(p).top(6.0));
                }
            } else {
                left = 0.0;
                lines.push(
                    row(vec![
                        tall(BODY.color(R), 31.0).t(&entry.number),
                        name.flex(1.0),
                    ])
                    .gap(14.0),
                );
                if let Some(p) = text.next() {
                    lines.push(prose(BODY).p(p).top(8.0));
                }
            }
            let mut cells = Vec::new();
            if up {
                let number = Type::new(FontId::SerifDisplay, 34.0, R, 0.95);
                cells.push(
                    number
                        .fitted(&entry.number, 44.0, 1)
                        .t(&entry.number)
                        .align(TextAlign::Right)
                        .width(44.0),
                );
            }
            cells.push(column(lines).flex(1.0));
            if let Some(p) = &entry.person
                && (up || p.photo.is_some())
            {
                cells.push(FACE.portrait(p, 84.0, 106.0));
            }
            let mut top = row(cells).gap(24.0).whole();
            if let Some(p) = &entry.person {
                top = indexed(top.mark(format!("d:{}", p.handle)), p);
            }
            body.push(top);
            for p in text {
                let style = if p.style.ends_with("Header") {
                    NAME.size(17.0)
                } else {
                    BODY.size(17.0)
                };
                body.push(prose(style).p(p).top(5.0).left(left));
            }
            if !entry.children.is_empty() {
                let title = w.count("One child", "%s children", entry.children.len());
                body.push(
                    NOTE.size(17.0)
                        .t(&title)
                        .left(left)
                        .top(10.0)
                        .bottom(2.0)
                        .with_next(),
                );
                body.extend(numbered(cx, &entry.children, left));
            }
            body.push(space(1.0, 30.0));
        }
    }
    body.extend(sourced(sources));
    sheet(cx, part, 48.0, body)
}

fn calendar(
    cx: &Cx,
    page: &Page,
    months: &Groups<Anniversary>,
    lines: &[String],
    part: &str,
) -> Vec<Sheet> {
    let w = &cx.words;
    let mut nodes = Vec::new();
    for (month, days) in months {
        if days.is_empty() {
            continue;
        }
        nodes.push((column(vec![H2.t(month)]).pads(0.0, 0.0, 6.0, 0.0), true));
        let mut before = "";
        let last = days.len() - 1;
        for (i, event) in days.iter().enumerate() {
            let day = if event.day == before { "" } else { &event.day };
            before = &event.day;
            let what = match event.kind {
                Kind::Birth | Kind::Holiday => String::new(),
                Kind::Wedding => w.t("wedding|in the almanac"),
                Kind::Death => w.t("death|in the almanac"),
            };
            let detail = joined(&[&what, &event.year, &event.years]);
            let mut texts = vec![Type::new(FontId::SerifText, 16.5, K, 1.3).t(&event.who)];
            if !detail.is_empty() {
                let color = if event.round { R } else { MUTED };
                texts.push(Type::new(FontId::SerifItalic, 15.0, color, 1.3).t(&detail));
            }
            if !event.relation.is_empty() {
                texts.push(FINE.t(&event.relation));
            }
            let node = row(vec![
                Type::new(FontId::SerifText, 16.5, K, 1.3)
                    .t(day)
                    .align(TextAlign::Right)
                    .width(24.0),
                column(texts).flex(1.0),
            ])
            .gap(11.0);
            let node = mark(node, event.person.as_ref());
            let below = if i == last { 28.0 } else { 7.0 };
            nodes.push((column(vec![node]).pads(0.0, 0.0, below, 0.0), false));
        }
    }
    let mut title = headed(cx, page);
    if !lines.is_empty() {
        let mut all = vec![title];
        all.extend(lines.iter().map(|l| NOTE.t(l).align(TextAlign::Center)));
        title = column(all).bottom(20.0);
    }
    columns(cx, part, title, nodes, 3, 28.0)
}

fn counts(cx: &Cx, page: &Page, of: &Person, rows: &[(String, usize, usize)], part: &str) -> Sheet {
    let w = &cx.words;
    let above = rows.get(1..).unwrap_or_default();
    let known: usize = above.iter().map(|r| r.1).sum();
    let possible = above.iter().fold(0usize, |n, r| n.saturating_add(r.2));
    let text = w.fill(
        "Of the %s ancestors %s can have in these generations, %s have been found.",
        &[&w.number(possible), &of.first, &w.number(known)],
    );
    let mut body = vec![headed(cx, page), BODY.size(21.0).t(&text).bottom(40.0)];
    let cells = |texts: [&str; 3], style: Type, pad: f32, color: Color| {
        row(vec![
            style.t(texts[0]).flex(1.0),
            style.t(texts[1]).align(TextAlign::Right).width(150.0),
            style.t(texts[2]).align(TextAlign::Right).width(150.0),
        ])
        .pad(pad, 0.0)
        .border(Sides::Bottom, line(color))
        .whole()
    };
    let pad = if above.len() > 10 { 7.0 } else { 13.0 };
    let titles = [
        w.t("Generation|a column"),
        w.t("Known|ancestors"),
        w.t("Possible|ancestors"),
    ];
    body.push(
        cells(
            [&titles[0], &titles[1], &titles[2]],
            NOTE.size(19.0),
            8.0,
            K,
        )
        .with_next(),
    );
    for (label, found, possible) in above {
        let texts = [label, &found.to_string(), &possible.to_string()];
        let texts = texts.map(String::as_str);
        body.push(cells(texts, BODY.size(19.0), pad, HAIR));
    }
    let totals = [w.t("Together"), known.to_string(), possible.to_string()];
    let texts = [&*totals[0], &*totals[1], &*totals[2]];
    body.push(cells(texts, H2, 13.0, Color::WHITE));
    sheet(cx, part, 48.0, body)
}

fn place(cx: &Cx, place: &PlaceCard, part: &str) -> Sheet {
    let w = &cx.words;
    let mut body = vec![head(cx, &place.name, &place.region)];
    if !place.details.is_empty() {
        body.push(
            NOTE.t(&place.details.join("  ·  "))
                .align(TextAlign::Center)
                .bottom(26.0),
        );
    }
    let mut before = "";
    for event in &place.events {
        let year = if event.year == before {
            ""
        } else {
            &event.year
        };
        before = &event.year;
        let gender = event.people.first().map_or(Gender::Other, |p| p.gender);
        let what = match (event.code, &event.people[..]) {
            (EventType::BIRTH, _) => w.with("%s is born here", &event.who),
            (EventType::DEATH, _) => w.with("%s dies here", &event.who),
            (EventType::MARRIAGE, [_, _, ..]) => w.with("%s marry here", &event.who),
            (EventType::BURIAL, _) => w.fill(
                match gender {
                    Gender::Male => "%s is buried here|male",
                    Gender::Female => "%s is buried here|female",
                    Gender::Other => "%s is buried here",
                },
                &[&event.who],
            ),
            _ => w.fill("%s: %s|label", &[&event.kind, &event.who]),
        };
        let fact = Fact {
            year: event.year.clone(),
            date: event.date.clone(),
            day: event.day.clone(),
            ..Fact::default()
        };
        let text = told::event(w, &what, &fact, false) + ".";
        let mut node = margin(year, vec![BODY.t(&text)]).bottom(18.0).whole();
        for p in &event.people {
            node = indexed(node, p);
        }
        body.push(node);
    }
    if let Some(at) = place.coordinates {
        body.push(
            NOTE.t(&cx.coordinates(at))
                .align(TextAlign::Center)
                .top(20.0),
        );
    }
    sheet(cx, part, 48.0, body)
}

fn records(cx: &Cx, page: &Page, groups: &Groups<Rank>, footer: &str, part: &str) -> Sheet {
    let w = &cx.words;
    let and = format!(" {} ", w.t("and"));
    let name = |(name, _, people): &Rank| {
        let names: Vec<&str> = people.iter().map(|p| p.name.as_str()).collect();
        if names.is_empty() {
            name.clone()
        } else {
            names.join(&and)
        }
    };
    let mut body = vec![headed(cx, page)];
    let middle = |node: Node| node.align(TextAlign::Center);
    for (i, (title, ranks)) in groups.iter().filter(|g| !g.1.is_empty()).enumerate() {
        let first = &ranks[0];
        let big = TITLE.size(34.0).fitted(&name(first), inner(cx), 2);
        let mut lines = vec![
            middle(NOTE.size(20.0).t(title)),
            middle(big.t(&name(first))),
            middle(H2.size(22.0).t(&first.1)),
        ];
        let others: Vec<String> = ranks[1..]
            .iter()
            .map(|r| format!("{} ({})", name(r), r.1))
            .collect();
        if let Some((last, before)) = others.split_last() {
            let text = if before.is_empty() {
                last.clone()
            } else {
                format!("{}{and}{last}", before.join(", "))
            };
            lines.push(middle(
                BODY.size(17.0).t(&w.with("then %s", &text)).top(8.0),
            ));
        }
        let mut node = column(lines).gap(2.0).pad(26.0, 0.0).whole();
        if i > 0 {
            node = node.border(Sides::Top, line(HAIR));
        }
        for p in ranks.iter().flat_map(|r| &r.2) {
            node = indexed(node, p);
        }
        body.push(node);
    }
    if !footer.is_empty() {
        body.push(middle(FINE.t(footer)).top(20.0));
    }
    sheet(cx, part, 48.0, body)
}

fn notes(cx: &Cx, page: &Page, grid: &Grid, part: &str) -> Sheet {
    let mut body = vec![headed(cx, page)];
    let mut current = None;
    for r in &grid.rows {
        let text = |i: usize| r.get(i).map(|v| v.0.clone()).unwrap_or_default();
        let note = text(0);
        if current.as_ref() != Some(&note) {
            let top = if current.is_none() { 0.0 } else { 26.0 };
            body.push(h2(&note, top));
            current = Some(note);
        }
        body.push(led(
            vec![
                tall(NOTE, 27.0).t(&text(1)).width(100.0),
                tall(BODY.size(17.0), 27.0).t(&text(2)),
            ],
            tall(NOTE, 27.0).t(&text(3)),
            27.0,
        ));
    }
    sheet(cx, part, 48.0, body)
}

fn tag(cx: &Cx, page: &Page, grids: &[Grid], part: &str) -> Sheet {
    let mut body = vec![headed(cx, page)];
    let square = || {
        draw(15.0, 26.0, |w, h| {
            let r = Rect::new(0.75, (h - w) / 2.0 + 1.5, w - 1.5, w - 1.5);
            vec![Item::stroke(Path::rect(r), Stroke::solid(K, 1.5))]
        })
    };
    for (i, grid) in grids.iter().enumerate() {
        body.push(h2(&grid.title, if i == 0 { 0.0 } else { 30.0 }));
        for r in &grid.rows {
            let people: Vec<&Rc<Person>> = r.iter().filter_map(|v| v.1.as_ref()).collect();
            let values: Vec<&str> = r.iter().skip(1).map(|v| v.0.trim()).collect();
            let (name, rest) = values.split_first().unwrap_or((&"", &[]));
            let rest = joined(rest);
            let style = tall(BODY, 26.0);
            let long = style.measure(name) + style.measure(&rest) > inner(cx) - 60.0;
            let mut node = if long {
                row(vec![
                    square(),
                    column(vec![style.t(name), NOTE.t(&rest)]).flex(1.0),
                ])
                .gap(12.0)
            } else {
                led(
                    vec![square(), style.t(name).left(12.0)],
                    tall(NOTE, 26.0).t(&rest),
                    26.0,
                )
            }
            .bottom(8.0);
            for p in people {
                node = indexed(node, p);
            }
            body.push(node);
        }
    }
    sheet(cx, part, 48.0, body)
}

fn summary(cx: &Cx, page: &Page, groups: &Groups<(String, String)>, part: &str) -> Sheet {
    let mut body = vec![headed(cx, page)];
    let mut i = 0;
    for (_, lines) in groups {
        let Some((label, value)) = lines.first().filter(|l| !l.1.is_empty()) else {
            continue;
        };
        let node = row(vec![
            Type::new(FontId::SerifDisplay, 48.0, R, 1.1)
                .fitted(value, 200.0, 1)
                .t(value)
                .align(TextAlign::Right)
                .width(200.0),
            NOTE.size(22.0).color(K).t(label).flex(1.0),
        ])
        .gap(28.0)
        .place(Place::Center)
        .pad(8.0, 0.0)
        .whole();
        body.push(if i == 0 {
            node
        } else {
            node.border(Sides::Top, line(HAIR))
        });
        i += 1;
    }
    for (title, lines) in groups {
        if lines.len() < 2 && lines.iter().all(|l| !l.1.is_empty()) {
            continue;
        }
        body.push(h2(title, 28.0));
        for (label, value) in lines {
            let style = tall(BODY.size(17.0), 26.0);
            body.push(led(vec![style.t(label)], style.color(R).t(value), 26.0));
        }
    }
    sheet(cx, part, 48.0, body)
}
