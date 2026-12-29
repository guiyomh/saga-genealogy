//! Album: photographs first, on white pages with green titles.

use super::model::Branch;
use super::people::Photo;
use std::rc::Rc;

use saga_chart::boxes::{Node, Place, Sheet, Sides, TextAlign, column, draw, row, space};
use saga_chart::scene::{Color, Fill, Item, Path, Rect, Stroke};
use saga_chart::text::FontId;

use super::kit::{
    Cx, Frame, Ground, Icon, MapLook, Mention, Prose, Shape, Type, flow, icon, indexed, map, photo,
    pin, rows, silhouette, whole,
};
use super::layout::{End, Layout, Numbered, Rank, Relative};
use super::model::{
    Anniversary, Child, Entry, Family, Grid, Groups, Kin, Kind, Life, Page, Partner, PlaceCard,
    Row, Sources, dates, kin, wedding,
};
use super::people::{Gender, Person, joined};
use super::record::Para;
use super::words::capital;
use super::{Chapter, Records, heading};

const G: Color = Color::hex(0x0f6a62);
const TINT: Color = Color::hex(0xdcebe8);
const SOFT: Color = Color::hex(0x8fc0b8);
const MUTED: Color = Color::hex(0x5f6964);
const LINE: Color = Color::hex(0xdfe3de);
const INK: Color = Color::hex(0x1d2521);

const TITLE: Type = Type::new(FontId::PoppinsSemiBold, 44.0, INK, 1.1);
const H2: Type = Type::new(FontId::PoppinsSemiBold, 19.0, G, 1.3);
const BODY: Type = Type::new(FontId::InterRegular, 15.0, INK, 1.5);
const STRONG: Type = Type::new(FontId::InterSemiBold, 14.5, INK, 1.3);
const VALUE: Type = Type::new(FontId::InterMedium, 14.5, INK, 1.4);
const SMALL: Type = Type::new(FontId::InterRegular, 13.0, MUTED, 1.35);
const TINY: Type = Type::new(FontId::InterRegular, 12.0, MUTED, 1.35);

const FACE: Frame = Frame {
    ground: TINT,
    ink: G,
    shape: Shape::Round(8.0),
};

const SIDE: f32 = 64.0;

fn prose(plain: Type) -> Prose {
    Prose {
        plain,
        bold: FontId::InterSemiBold,
        italic: FontId::InterItalic,
        note: G,
    }
}

fn hair(sides: Sides, node: Node) -> Node {
    node.border(sides, Stroke::solid(LINE, 1.0))
}

fn sheet(cx: &Cx, top: f32, body: Vec<Node>) -> Sheet {
    let book = cx.book.to_owned();
    let made = cx.words.t("Made with Saga");
    Sheet {
        margins: [top, SIDE, 46.0, SIDE],
        background: None,
        body,
        head: None,
        foot: Some(Rc::new(move |page| {
            row(vec![
                TINY.t(&book).flex(1.0),
                TINY.t(&made),
                Type::new(FontId::InterSemiBold, 12.0, G, 1.35)
                    .t(&(page + 1).to_string())
                    .align(TextAlign::Right)
                    .flex(1.0),
            ])
            .gap(12.0)
        })),
    }
}

/// The width between the margins.
fn inner(cx: &Cx) -> f32 {
    cx.width - 2.0 * SIDE
}

/// The title of a page and the line under it.
fn head(cx: &Cx, title: &str, detail: &str) -> Node {
    let mut lines = vec![TITLE.fitted(title, inner(cx), 2).t(title)];
    if !detail.is_empty() {
        lines.push(BODY.size(17.0).color(MUTED).t(detail));
    }
    column(lines).gap(10.0).bottom(34.0).whole().with_next()
}

fn headed(cx: &Cx, page: &Page) -> Node {
    let (title, detail, ..) = heading(page, &cx.words, cx.look.theme);
    head(cx, &title, &detail)
}

fn h2(text: &str, top: f32) -> Node {
    H2.t(text).top(top).bottom(12.0).whole().with_next()
}

fn pill(text: &str) -> Node {
    row(vec![Type::new(FontId::InterSemiBold, 13.0, G, 1.3).t(text)])
        .pad(4.0, 11.0)
        .background(TINT)
        .radius(13.0)
        .height(25.0)
        .itself(Place::Start)
}

/// The dates of a person, then their page.
fn known(cx: &Cx, person: &Person) -> String {
    let texts = [dates(&cx.words, person), cx.page_text(person)];
    let texts: Vec<String> = texts.into_iter().filter(|t| !t.is_empty()).collect();
    texts.join(" · ")
}

/// The empty frame of someone not found yet.
fn missing(w: f32, h: f32) -> Node {
    draw(w, h, |w, h| {
        let r = Rect::new(1.0, 1.0, w - 2.0, h - 2.0);
        let line = Stroke::dashed(Color::hex(0x8fb5af), 2.0, &[5.0, 4.0]);
        vec![Item::stroke(Path::rounded_rect(r, 8.0), line)]
    })
}

/// A person on a line: a small portrait, the name, and a detail.
fn mini(cx: &Cx, person: Option<&Rc<Person>>, name: &str, detail: Option<&str>) -> Node {
    let (w, h) = (44.0, 52.0);
    let (face, name, detail) = match person {
        Some(p) => (
            FACE.portrait(p, w, h),
            p.name.clone(),
            detail.map_or_else(|| known(cx, p), str::to_owned),
        ),
        None => (
            missing(w, h),
            name.to_owned(),
            detail.unwrap_or_default().to_owned(),
        ),
    };
    let link = person.and_then(|p| cx.link_to(p));
    let mut lines = vec![STRONG.size(14.0).linked(&name, link)];
    if !detail.is_empty() {
        lines.push(SMALL.t(&detail));
    }
    let node = row(vec![face, column(lines).gap(1.0).flex(1.0)])
        .gap(12.0)
        .place(Place::Center);
    match person {
        Some(p) => indexed(node, p),
        None => node,
    }
}

/// A person in a bordered card: who they are to the one of the page, the name, and a detail.
fn card(cx: &Cx, person: Option<&Rc<Person>>, role: &str, detail: &str) -> Node {
    let (w, h) = (64.0, 76.0);
    let name = person.map_or_else(|| cx.words.t("Unknown"), |p| p.name.clone());
    let mut lines = Vec::new();
    if !role.is_empty() {
        lines.push(TINY.t(role));
    }
    let link = person.and_then(|p| cx.link_to(p));
    lines.push(STRONG.size(15.0).linked(&name, link));
    if !detail.is_empty() {
        lines.push(SMALL.t(detail));
    }
    let face = person.map_or_else(|| missing(w, h), |p| FACE.portrait(p, w, h));
    let node = row(vec![face, column(lines).gap(2.0).flex(1.0)])
        .gap(14.0)
        .place(Place::Center)
        .pad(10.0, 10.0)
        .radius(12.0);
    let node = hair(Sides::All, node);
    match person {
        Some(p) => indexed(node, p),
        None => node,
    }
}

/// Album, as a layout.
pub(super) struct Album;

impl Layout for Album {
    fn cover(
        &self,
        cx: &Cx,
        _: &Page,
        title: &str,
        subtitle: &str,
        footer: &str,
        image: Option<&Photo>,
    ) -> Vec<Sheet> {
        vec![cover(cx, title, subtitle, footer, image)]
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
        let mut body = vec![headed(cx, page)];
        for (i, (title, people)) in groups.iter().enumerate() {
            body.push(h2(title, if i == 0 { 0.0 } else { 28.0 }));
            let cells = people.iter().map(|(number, person, name)| {
                let place = person.as_ref().and_then(|p| p.birth.as_ref());
                let detail = person.as_ref().map(|p| {
                    let place = place.map_or("", |b| b.place.as_str());
                    joined(&[&known(cx, p), place])
                });
                row(vec![
                    H2.size(17.0).t(number).width(34.0),
                    mini(cx, person.as_ref(), name, detail.as_deref()).flex(1.0),
                ])
                .gap(4.0)
                .place(Place::Center)
            });
            body.extend(rows(2, 24.0, 14.0, cells.collect()));
        }
        vec![sheet(cx, 64.0, body)]
    }

    fn detailed(
        &self,
        cx: &Cx,
        page: &Page,
        _: bool,
        groups: &Groups<Entry>,
        sources: &Sources,
    ) -> Vec<Sheet> {
        vec![detailed(cx, page, groups, sources)]
    }

    fn tree(&self, cx: &Cx, page: &Page, branches: &[Branch]) -> Vec<Sheet> {
        let w = &cx.words;
        let mut body = vec![headed(cx, page)];
        for branch in branches {
            let partners = branch.partners.join(", ");
            let mut detail = branch
                .person
                .as_ref()
                .map(|p| known(cx, p))
                .unwrap_or_default();
            if !partners.is_empty() {
                let with = w.with("with %s", &partners);
                detail = [detail, with]
                    .into_iter()
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ");
            }
            let level = branch.level;
            let step = if level > 8 { 20.0 } else { 38.0 };
            let mut cells = Vec::new();
            if level > 0 {
                cells.push(draw(step * level as f32, 66.0, move |_, h| {
                    (0..level)
                        .map(|i| {
                            let r = Rect::new(i as f32 * step + 21.0, 0.0, 2.0, h);
                            Item::fill(Path::rect(r), Fill::solid(TINT))
                        })
                        .collect()
                }));
            }
            cells.push(mini(cx, branch.person.as_ref(), &branch.name, Some(&detail)).flex(1.0));
            body.push(row(cells).place(Place::Center).min_height(66.0).whole());
        }
        vec![sheet(cx, 64.0, body)]
    }

    fn kinship(&self, cx: &Cx, page: &Page, groups: &Groups<Relative>) -> Vec<Sheet> {
        let mut body = vec![headed(cx, page)];
        for (i, (title, people)) in groups.iter().enumerate() {
            body.push(h2(title, if i == 0 { 0.0 } else { 22.0 }));
            let cells = people.iter().map(|(person, name)| match person {
                Some(p) => indexed(
                    column(vec![
                        FACE.shaped(Shape::Round(12.0)).portrait(p, 84.0, 84.0),
                        STRONG.size(14.0).linked(&p.name, cx.link_to(p)).top(6.0),
                        SMALL.t(&known(cx, p)),
                    ]),
                    p,
                ),
                None => column(vec![STRONG.size(14.0).t(name)]),
            });
            body.extend(rows(4, 18.0, 16.0, cells.collect()));
        }
        vec![sheet(cx, 56.0, body)]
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
        _: &Rc<Person>,
        rows: &[(String, usize, usize)],
        _: &[Vec<bool>],
    ) -> Vec<Sheet> {
        vec![counts(cx, page, rows)]
    }

    fn ends(&self, cx: &Cx, page: &Page, groups: &Groups<End>) -> Vec<Sheet> {
        let w = &cx.words;
        let mut body = vec![headed(cx, page)];
        for (title, people) in groups {
            body.push(h2(title, 14.0));
            for (person, name, path) in people {
                let mut lines = vec![H2.size(18.0).color(INK).linked(
                    person.as_ref().map_or(name.as_str(), |p| p.name.as_str()),
                    person.as_ref().and_then(|p| cx.link_to(p)),
                )];
                if let Some(p) = person {
                    lines.push(SMALL.t(&known(cx, p)));
                }
                lines.push(SMALL.size(14.0).t(&path.join(" › ")));
                let face = person
                    .as_ref()
                    .map_or_else(|| missing(64.0, 76.0), |p| FACE.portrait(p, 64.0, 76.0));
                let node = row(vec![
                    face,
                    column(lines).gap(2.0).flex(1.0),
                    pill(&w.t("Parents to find")),
                ])
                .gap(18.0)
                .place(Place::Center)
                .pads(10.0, 16.0, 10.0, 10.0)
                .radius(12.0)
                .whole()
                .bottom(13.0);
                let node = hair(Sides::All, node);
                body.push(match person {
                    Some(p) => indexed(node, p),
                    None => node,
                });
            }
        }
        vec![sheet(cx, 64.0, body)]
    }

    fn places(&self, cx: &Cx, _: &Page, places: &[PlaceCard]) -> Vec<Sheet> {
        places.iter().map(|p| place(cx, p)).collect()
    }

    fn records(&self, cx: &Cx, page: &Page, groups: &Groups<Rank>, footer: &str) -> Vec<Sheet> {
        vec![records(cx, page, groups, footer)]
    }

    fn notes(&self, cx: &Cx, page: &Page, grid: &Grid) -> Vec<Sheet> {
        vec![notes(cx, page, grid)]
    }

    fn tag(&self, cx: &Cx, page: &Page, name: &str, grids: &[Grid]) -> Vec<Sheet> {
        vec![tag(cx, page, name, grids)]
    }

    fn summary(&self, cx: &Cx, page: &Page, groups: &Groups<(String, String)>) -> Vec<Sheet> {
        vec![summary(cx, page, groups)]
    }

    fn plain(&self, cx: &Cx, _: &Page, title: &str, paras: &[Para]) -> Vec<Sheet> {
        let mut body = vec![head(cx, title, "")];
        body.extend(paras.iter().map(|p| prose(BODY).p(p).bottom(8.0)));
        vec![sheet(cx, 64.0, body)]
    }
}

fn cover(
    cx: &Cx,
    title: &str,
    subtitle: &str,
    footer: &str,
    image: Option<&super::people::Photo>,
) -> Sheet {
    let tall = cx.height * 0.623;
    let band = match image {
        Some(p) => photo(p, cx.width, tall, Shape::Round(0.0)),
        None => draw(cx.width, tall, |w, h| {
            let k = h / 700.0;
            let mut items = vec![Item::fill(
                Path::rect(Rect::new(0.0, 0.0, w, h)),
                Fill::solid(G),
            )];
            let left = (w - 770.0 * k) / 2.0;
            for (x, wide, high, gender, ink) in [
                (0.0, 270.0, 520.0, Gender::Female, Color::hex(0xa9cfc9)),
                (270.0, 300.0, 600.0, Gender::Male, TINT),
                (570.0, 200.0, 400.0, Gender::Other, SOFT),
            ] {
                let r = Rect::new(left + x * k, h - high * k, wide * k, high * k);
                items.push(silhouette(r, gender, Shape::Round(0.0), Ground::On(G), ink));
            }
            items
        }),
    };
    let room = cx.width - 2.0 * SIDE;
    let words = column(vec![
        TITLE.size(58.0).fitted(title, room, 2).t(title),
        BODY.size(20.0).color(MUTED).t(subtitle),
    ])
    .gap(16.0)
    .top(56.0);
    let rest = cx.height - tall - 56.0;
    let used = words.height_in(room) - 56.0;
    Sheet {
        margins: [0.0, SIDE, 0.0, SIDE],
        background: None,
        body: vec![
            column(vec![band]).page_wide(),
            words,
            column(vec![
                VALUE.size(15.0).t(footer),
                TINY.t(&cx.words.t("Made with Saga"))
                    .align(TextAlign::Center),
            ])
            .gap(24.0)
            .height((rest - used - 44.0).max(70.0))
            .justify(Place::End),
        ],
        head: None,
        foot: None,
    }
}

fn contents(cx: &Cx, page: &Page) -> Sheet {
    let (title, ..) = heading(page, &cx.words, cx.look.theme);
    let mut body = vec![TITLE.size(46.0).t(&title).bottom(40.0).with_next()];
    let lines: usize = cx.chapters.iter().map(|c| 1 + c.parts.len()).sum();
    let large = lines <= 9;
    for chapter in cx.chapters {
        body.push(chapter_row(cx, chapter, large));
        for (name, person, mark) in &chapter.parts {
            let page = cx.marks.get(mark).copied();
            let link = page.map(saga_chart::scene::Link::Page);
            let face = person.as_ref().map_or_else(
                || space(32.0, 32.0),
                |p| FACE.shaped(Shape::Oval).portrait(p, 32.0, 32.0),
            );
            body.push(
                row(vec![
                    face,
                    BODY.size(14.5).linked(name, link).flex(1.0),
                    STRONG
                        .color(G)
                        .linked(&page.map_or(String::new(), |p| (p + 1).to_string()), link),
                ])
                .gap(14.0)
                .place(Place::Center)
                .pads(4.0, 0.0, 4.0, 22.0)
                .whole(),
            );
        }
    }
    sheet(cx, 72.0, body)
}

fn chapter_row(cx: &Cx, chapter: &Chapter, large: bool) -> Node {
    let (w, h, name, number, pad) = if large {
        (104.0, 78.0, 19.0, 30.0, 15.0)
    } else {
        (54.0, 41.0, 15.5, 19.0, 3.5)
    };
    let page = cx.marks.get(&chapter.mark).copied();
    let link = page.map(saga_chart::scene::Link::Page);
    let photo = chapter.person.as_ref().filter(|p| p.photo.is_some());
    let face = match photo {
        Some(p) => FACE.shaped(Shape::Round(10.0)).portrait(p, w, h),
        None => {
            let size = h * 0.62;
            row(vec![icon(chapter.icon, size, G)])
                .width(w)
                .height(h)
                .justify(Place::Center)
                .place(Place::Center)
                .background(TINT)
                .radius(10.0)
        }
    };
    let mut lines = vec![H2.size(name).color(INK).linked(&chapter.title, link)];
    if !chapter.detail.is_empty() {
        lines.push(
            SMALL
                .size(if large { 14.0 } else { 13.0 })
                .t(&chapter.detail),
        );
    }
    let node = row(vec![
        face,
        column(lines).gap(2.0).flex(1.0),
        H2.size(number)
            .linked(&page.map_or(String::new(), |p| (p + 1).to_string()), link),
    ])
    .gap(24.0)
    .place(Place::Center)
    .pad(pad, 0.0)
    .whole();
    hair(Sides::Top, node)
}

/// The boxes in columns, a sheet for each page.
fn columns(cx: &Cx, title: Node, nodes: Vec<(Node, bool)>, count: usize, gap: f32) -> Vec<Sheet> {
    let wide = (inner(cx) - gap * (count - 1) as f32) / count as f32;
    let room = cx.height - 64.0 - 46.0 - 34.0;
    let first = room - title.height_in(inner(cx));
    let mut title = Some(title);
    let pages = flow(nodes, wide, count, first, room);
    let mut made: Vec<Sheet> = pages
        .into_iter()
        .map(|page| {
            let mut body: Vec<Node> = title.take().into_iter().collect();
            let mut cells: Vec<Node> = page.into_iter().map(|c| column(c).width(wide)).collect();
            cells.resize_with(count, || space(wide, 0.0));
            body.push(row(cells).gap(gap).whole());
            sheet(cx, 64.0, body)
        })
        .collect();
    if let Some(title) = title {
        made.push(sheet(cx, 64.0, vec![title]));
    }
    made
}

fn index(cx: &Cx, page: &Page) -> Vec<Sheet> {
    let mut nodes = Vec::new();
    let mut letter = String::new();
    for Mention { name, years, pages } in cx.index {
        let first: String = name
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_default();
        let new = first != letter;
        letter = first;
        let badge = if new {
            row(vec![H2.size(20.0).t(&letter)])
                .width(40.0)
                .height(40.0)
                .justify(Place::Center)
                .place(Place::Center)
                .background(TINT)
                .radius(10.0)
        } else {
            space(40.0, 0.0)
        };
        let mut numbers = Vec::new();
        for (i, page) in pages.iter().enumerate() {
            if i > 0 {
                numbers.push(STRONG.color(G).span(", "));
            }
            let mut span = STRONG.color(G).span(&(page + 1).to_string());
            span.link = Some(saga_chart::scene::Link::Page(*page));
            numbers.push(span);
        }
        let line = row(vec![
            BODY.size(14.5)
                .spans(match years {
                    Some(years) => {
                        vec![BODY.size(14.5).span(name), SMALL.span(&format!(" {years}"))]
                    }
                    None => vec![BODY.size(14.5).span(name)],
                })
                .flex(1.0),
            STRONG.spans(numbers).align(TextAlign::Right).width(76.0),
        ])
        .gap(8.0);
        let line = row(vec![badge, line.top(if new { 9.0 } else { 0.0 }).flex(1.0)]).gap(16.0);
        nodes.push((
            column(vec![line]).pads(if new { 14.0 } else { 0.0 }, 0.0, 5.0, 0.0),
            false,
        ));
    }
    columns(cx, headed(cx, page), nodes, 2, 44.0)
}

fn text(cx: &Cx, title: &str, top: &[Para], middle: &[Para], bottom: &[Para]) -> Sheet {
    let mut body = Vec::new();
    if !title.is_empty() {
        body.push(head(cx, title, ""));
    }
    let lead = Prose {
        plain: Type::new(FontId::PoppinsMedium, 27.0, G, 1.4),
        ..prose(BODY)
    };
    let mut middle = middle.iter();
    let leads: Vec<&Para> = if top.is_empty() {
        middle.next().into_iter().collect()
    } else {
        top.iter().collect()
    };
    for p in leads {
        body.push(lead.p(p).bottom(20.0));
    }
    let large = prose(Type::new(FontId::InterRegular, 17.0, INK, 1.7));
    for (i, p) in middle.enumerate() {
        body.push(
            large
                .p(p)
                .width(580.0)
                .top(if i == 0 { 16.0 } else { 20.0 }),
        );
    }
    for (i, p) in bottom.iter().enumerate() {
        let style = if i == 0 { STRONG.size(15.0) } else { SMALL };
        body.push(style.t(&p.text()).top(if i == 0 { 44.0 } else { 2.0 }));
    }
    sheet(cx, 96.0, body)
}

/// A label and what it says, side by side.
fn line_of(cx: &Cx, r: &Row, label: f32) -> Node {
    let _ = cx;
    let lines: Vec<Node> = r
        .lines
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i == 0 {
                prose(VALUE).p(p)
            } else {
                prose(SMALL).p(p)
            }
        })
        .collect();
    if r.label.is_empty() {
        return column(lines).gap(2.0);
    }
    row(vec![
        VALUE.color(MUTED).t(&r.label).width(label),
        column(lines).gap(1.0).flex(1.0),
    ])
    .gap(12.0)
}

fn sourced(sources: &Sources) -> Vec<Node> {
    if sources.lines.is_empty() {
        return Vec::new();
    }
    let mut body = vec![h2(&sources.title, 34.0)];
    for (number, text, page) in &sources.lines {
        body.push(
            row(vec![
                TINY.color(G)
                    .t(number)
                    .align(TextAlign::Right)
                    .width(if *page { 44.0 } else { 20.0 }),
                TINY.color(if *page { MUTED } else { INK })
                    .t(text)
                    .flex(1.0),
            ])
            .gap(8.0)
            .bottom(3.0),
        );
    }
    body
}

/// A paragraph of a note, its lines kept when they are fixed.
fn told(p: &Para, plain: Type) -> Node {
    prose(plain).p(p).bottom(8.0)
}

fn timeline(moments: Vec<(String, String, String)>, count: usize) -> Node {
    let cells: Vec<Node> = moments
        .iter()
        .map(|(year, label, detail)| {
            column(vec![
                draw(14.0, 14.0, |_, _| {
                    let r = Rect::new(0.0, 0.0, 14.0, 14.0);
                    vec![Item::fill(Path::ellipse(r), Fill::solid(G))]
                })
                .bottom(10.0),
                H2.size(22.0).fitted(year, 100.0, 1).t(year),
                STRONG.size(14.0).t(label),
                SMALL.t(detail),
            ])
            .gap(2.0)
            .flex(1.0)
        })
        .chain(std::iter::repeat_with(|| space(0.0, 0.0).flex(1.0)))
        .take(count)
        .collect();
    let line = draw(10.0, 2.0, |w, h| {
        let r = Rect::new(0.0, 0.0, w, h);
        vec![Item::fill(Path::rect(r), Fill::solid(LINE))]
    });
    column(vec![
        row(vec![line.flex(1.0)]).height(2.0).top(6.0).bottom(-8.0),
        row(cells).gap(10.0),
    ])
    .whole()
}

fn sheet_of(cx: &Cx, life: &Life) -> Vec<Sheet> {
    let w = &cx.words;
    let person = &life.person;
    let mut side = Vec::new();
    if !life.relation.is_empty() {
        side.push(pill(&life.relation).bottom(10.0));
    }
    let room = inner(cx) - 262.0;
    side.push(
        TITLE
            .size(46.0)
            .fitted(&person.name, room, 3)
            .spans(
                prose(TITLE.size(46.0).fitted(&person.name, room, 3))
                    .cited(&person.name, &life.name_sources),
            )
            .bottom(14.0),
    );
    for (label, value) in &life.facts {
        side.push(
            row(vec![
                VALUE.color(MUTED).t(label).width(92.0),
                VALUE.t(value).flex(1.0),
            ])
            .gap(10.0)
            .bottom(3.0),
        );
    }
    let top = row(vec![
        FACE.shaped(Shape::Round(14.0))
            .portrait(person, 230.0, 286.0),
        column(side).flex(1.0),
    ])
    .gap(32.0)
    .place(Place::End)
    .whole()
    .mark(format!("s:{}", person.handle));
    let mut body = vec![indexed(top, person)];

    let moments = life.timeline(w, 6);
    let shown = life
        .moments
        .iter()
        .filter(|m| moments.iter().any(|(_, l, _)| *l == m.label))
        .count();
    if moments.len() > 1 {
        body.push(h2(&w.t("Life|a person"), 34.0).bottom(16.0));
        body.push(timeline(moments, 6));
    }
    if life.parents.iter().any(Option::is_some) {
        body.push(h2(&w.t("Parents"), 28.0));
        let cells = life.parents.iter().zip([Gender::Male, Gender::Female]);
        let cells = cells.map(|(p, gender)| {
            let gender = p.as_ref().map_or(gender, |p| p.gender);
            let detail = p.as_ref().map(|p| known(cx, p)).unwrap_or_default();
            card(cx, p.as_ref(), &kin(w, gender, Kin::Parent), &detail)
        });
        body.extend(rows(2, 14.0, 14.0, cells.collect()));
    }
    for (i, union) in life.unions.iter().enumerate() {
        let title = if i == 0 { w.t("Family") } else { String::new() };
        if title.is_empty() {
            body.push(space(1.0, 14.0));
        } else {
            body.push(h2(&title, 28.0));
        }
        let mut cells = Vec::new();
        let married = union.wedding().map(|m| wedding(w, &m.fact));
        let married = married.filter(|d| !d.is_empty());
        if let Some(p) = &union.partner {
            let mut texts = vec![married.clone().unwrap_or_else(|| dates(w, p))];
            texts.push(cx.page_text(p));
            texts.retain(|t| !t.is_empty());
            let role = kin(w, p.gender, Kin::Partner);
            cells.push(card(cx, Some(p), &role, &texts.join(" · ")));
        }
        for child in &union.children {
            let role = kin(w, child.gender, Kin::Child);
            cells.push(card(cx, Some(child), &role, &known(cx, child)));
        }
        body.extend(rows(2, 14.0, 12.0, cells));
        // What the cards do not say of the couple.
        let mut lines = Vec::new();
        for m in &union.moments {
            let more = !m.sources.is_empty() || !m.more.is_empty() || !m.fact.place.is_empty();
            if more || !m.is(saga_model::eventtype::EventType::MARRIAGE) {
                lines.push(moment(cx, m));
            }
        }
        lines.extend(union.rows.iter().map(|r| line_of(cx, r, 150.0).bottom(6.0)));
        if let Some(first) = lines.first_mut() {
            *first = first.clone().top(14.0);
        }
        body.extend(lines);
    }
    let (quote, notes) = life.quote();
    if let Some(quote) = quote {
        let node = column(vec![prose(BODY.size(16.0)).p(quote)])
            .pad(14.0, 22.0)
            .background(TINT)
            .radius(12.0);
        body.push(node.whole().top(24.0));
    }
    let told_of = life.told(shown);
    if !told_of.is_empty() {
        body.push(h2(&w.t("Events"), 34.0));
        body.extend(told_of.into_iter().map(|m| moment(cx, m)));
    }
    for section in &life.sections {
        body.push(h2(&section.title, 30.0));
        body.extend(
            section
                .rows
                .iter()
                .map(|r| line_of(cx, r, 150.0).bottom(6.0)),
        );
    }
    if !notes.is_empty() {
        body.push(h2(&life.notes_title, 30.0));
        for (i, note) in notes.iter().enumerate() {
            if i > 0 {
                body.push(space(1.0, 10.0));
            }
            body.extend(note.iter().map(|p| told(p, BODY.size(14.5))));
        }
    }
    if !life.pictures.is_empty() {
        body.push(h2(&w.t("Pictures"), 30.0));
        let cells = life.pictures.iter().map(|(p, caption)| {
            let wide = (inner(cx) - 28.0) / 3.0;
            column(vec![
                photo(p, wide, 170.0, Shape::Round(12.0)),
                SMALL.t(caption).top(6.0),
            ])
        });
        body.extend(rows(3, 14.0, 16.0, cells.collect()));
    }
    body.extend(sourced(&life.sources));
    let mut made = vec![sheet(cx, 56.0, body)];
    if !life.stops.is_empty() {
        made.push(places_of(cx, life));
    }
    made.extend(acts(cx, life));
    made
}

/// An event told in full.
fn moment(cx: &Cx, m: &super::model::Moment) -> Node {
    let _ = cx;
    let mut lines = Vec::new();
    let line = m.line();
    let (first, second) = if line.is_empty() {
        (m.description.as_str(), "")
    } else {
        (line.as_str(), m.description.as_str())
    };
    lines.push(VALUE.spans(prose(VALUE).cited(first, &m.sources)));
    if !second.is_empty() {
        lines.push(SMALL.t(second));
    }
    lines.extend(m.more.iter().map(|p| prose(SMALL).p(p)));
    row(vec![
        VALUE.color(MUTED).t(&m.label).width(150.0),
        column(lines).gap(1.0).flex(1.0),
    ])
    .gap(12.0)
    .bottom(8.0)
}

/// The head of the map and of the records: a small portrait, the name and a title.
fn small_head(person: &Person, title: &str) -> Node {
    row(vec![
        FACE.shaped(Shape::Oval).portrait(person, 56.0, 56.0),
        column(vec![
            SMALL.size(14.0).t(&person.name),
            TITLE.size(34.0).t(title),
        ])
        .gap(2.0)
        .flex(1.0),
    ])
    .gap(16.0)
    .place(Place::Center)
    .bottom(28.0)
}

fn places_of(cx: &Cx, life: &Life) -> Sheet {
    let w = &cx.words;
    let look = MapLook {
        ground: Color::hex(0xedf4f2),
        pins: [G; 3],
        number: Color::WHITE,
        label: Type::new(FontId::InterSemiBold, 14.0, INK, 1.4),
        note: Type::new(FontId::InterRegular, 10.0, MUTED, 1.4),
        radius: 14.0,
    };
    let mut body = vec![
        small_head(&life.person, &w.t("The places of a life")),
        map(cx, &life.stops, inner(cx), 440.0, look).bottom(26.0),
    ];
    let cells = life.stops.iter().enumerate().map(|(i, stop)| {
        let number = row(vec![
            STRONG
                .size(15.0)
                .color(Color::WHITE)
                .t(&(i + 1).to_string()),
        ])
        .width(30.0)
        .height(30.0)
        .justify(Place::Center)
        .place(Place::Center)
        .background(G)
        .radius(15.0);
        let mut lines = vec![
            row(vec![
                number,
                H2.size(18.0).color(INK).t(&stop.name).flex(1.0),
            ])
            .gap(10.0)
            .place(Place::Center)
            .bottom(10.0),
        ];
        for (label, date) in &stop.moments {
            let mut texts = vec![STRONG.size(15.0).t(label)];
            if !date.is_empty() {
                texts.push(SMALL.t(date));
            }
            lines.push(hair(Sides::Top, column(texts).gap(1.0).pad(9.0, 0.0)));
        }
        column(lines)
    });
    body.extend(rows(3, 24.0, 18.0, cells.collect()));
    sheet(cx, 56.0, body)
}

fn acts(cx: &Cx, life: &Life) -> Vec<Sheet> {
    if life.acts.is_empty() {
        return Vec::new();
    }
    let paper = Some(Color::hex(0xddd2ba));
    let title = cx.words.t("Records|of a person");
    if cx.look.records == Records::PagePerRecord {
        let sheets = life.acts.iter().map(|act| {
            let mut words = vec![H2.t(&joined(&[&act.title, &act.when]))];
            if !act.text.is_empty() {
                words.push(BODY.size(14.0).t(&act.text));
            }
            if !act.source.is_empty() {
                words.push(TINY.t(&act.source));
            }
            let words = column(words).gap(5.0).top(16.0);
            let head = small_head(&life.person, &title);
            let used = head.height_in(inner(cx)) + words.height_in(inner(cx));
            let room = (cx.height - 56.0 - 46.0 - 34.0 - used).max(cx.height * 0.4);
            let image = whole(&act.photo, inner(cx), room, 6.0, paper).itself(Place::Center);
            sheet(cx, 56.0, vec![head, image, words])
        });
        return sheets.collect();
    }
    let mut body = vec![small_head(&life.person, &title)];
    for act in &life.acts {
        let mut words = vec![H2.t(&act.title)];
        if !act.when.is_empty() {
            words.push(STRONG.size(15.0).t(&act.when));
        }
        if !act.text.is_empty() {
            words.push(BODY.size(14.5).t(&act.text));
        }
        if !act.source.is_empty() {
            words.push(TINY.size(12.5).t(&act.source));
        }
        body.push(
            row(vec![
                row(vec![whole(&act.photo, 350.0, 290.0, 10.0, paper)])
                    .width(350.0)
                    .justify(Place::Center),
                column(words).gap(6.0).flex(1.0),
            ])
            .gap(26.0)
            .place(Place::Center)
            .whole()
            .bottom(22.0),
        );
    }
    vec![sheet(cx, 56.0, body)]
}

fn family(cx: &Cx, family: &Family) -> Sheet {
    let w = &cx.words;
    let firsts: Vec<&str> = family
        .partners
        .iter()
        .map(|p| p.person.first.as_str())
        .collect();
    let title = firsts.join(&format!(" {} ", w.t("and")));
    let mut head = vec![
        TITLE
            .size(42.0)
            .fitted(&title, 440.0, 2)
            .t(&title)
            .flex(1.0),
    ];
    if let Some(fact) = &family.wedding {
        let mut lines = vec![wedding(w, fact), fact.place.clone()];
        lines.retain(|l| !l.is_empty());
        let lines = lines.iter().map(|l| {
            STRONG
                .size(14.0)
                .color(G)
                .t(l)
                .align(TextAlign::Right)
                .itself(Place::End)
        });
        head.push(column(lines.collect()).width(210.0));
    }
    let mut top = row(head)
        .gap(16.0)
        .place(Place::End)
        .bottom(28.0)
        .whole()
        .with_next();
    for partner in &family.partners {
        top = top.mark(format!("f:{}", partner.person.handle));
    }
    let mut body = vec![top];
    let wide = (inner(cx) - 32.0) / 2.0;
    let mut cells: Vec<Node> = family
        .partners
        .iter()
        .map(|p| spouse(cx, p, wide))
        .collect();
    if cells.len() == 1 {
        cells.push(space(0.0, 0.0));
    }
    body.extend(rows(2, 32.0, 0.0, cells));
    if !family.children.is_empty() {
        let title = w.count("One child", "%s children", family.children.len());
        body.push(h2(&capital(&title), 34.0));
        let cells = family.children.iter().map(|c| kid(cx, c));
        body.extend(rows(3, 26.0, 22.0, cells.collect()));
    }
    for section in &family.sections {
        body.push(h2(&section.title, 30.0));
        body.extend(
            section
                .rows
                .iter()
                .map(|r| line_of(cx, r, 150.0).bottom(6.0)),
        );
    }
    if !family.notes.is_empty() {
        body.push(h2(&w.t("Notes"), 30.0));
        for note in &family.notes {
            body.extend(note.iter().map(|p| told(p, BODY.size(14.5))));
        }
    }
    body.extend(sourced(&family.sources));
    sheet(cx, 60.0, body)
}

fn spouse(cx: &Cx, partner: &Partner, wide: f32) -> Node {
    let person = &partner.person;
    let name = H2.size(25.0).color(INK).fitted(&person.name, wide, 2);
    let mut spans = prose(name).cited(&person.name, &partner.sources);
    spans[0].link = cx.link_to(person);
    let mut lines = vec![
        FACE.shaped(Shape::Round(14.0))
            .portrait(person, wide, 300.0),
        name.spans(spans).top(14.0).bottom(4.0),
    ];
    lines.extend(
        partner
            .rows
            .iter()
            .map(|r| line_of(cx, r, 84.0).bottom(4.0)),
    );
    indexed(column(lines), person)
}

fn kid(cx: &Cx, child: &Child) -> Node {
    let person = &child.person;
    let wide = (inner(cx) - 52.0) / 3.0;
    let mut lines = vec![
        FACE.shaped(Shape::Round(12.0))
            .portrait(person, wide, 180.0),
        STRONG
            .size(15.0)
            .linked(&person.name, cx.link_to(person))
            .top(8.0),
    ];
    // The rows give the dates: what is left is the page.
    let detail = if child.rows.is_empty() {
        known(cx, person)
    } else {
        cx.page_text(person)
    };
    if !detail.is_empty() {
        lines.push(SMALL.t(&detail));
    }
    for r in &child.rows {
        let texts: Vec<String> = r.lines.iter().map(Para::text).collect();
        let text = texts.join(", ");
        lines.push(TINY.t(&format!("{} : {text}", r.label)).top(1.0));
    }
    indexed(column(lines), person)
}

fn detailed(cx: &Cx, page: &Page, groups: &Groups<Entry>, sources: &Sources) -> Sheet {
    let w = &cx.words;
    let up = matches!(page, Page::Detailed { up: true, .. });
    let mut body = vec![headed(cx, page)];
    for (i, (title, entries)) in groups.iter().enumerate() {
        body.push(h2(title, if i == 0 { 0.0 } else { 26.0 }));
        for entry in entries {
            let label = if up {
                format!("Sosa {}", entry.number)
            } else {
                entry.number.clone()
            };
            let (fw, fh) = if up { (132.0, 158.0) } else { (96.0, 112.0) };
            let face = entry.person.as_ref().map_or_else(
                || missing(fw, fh),
                |p| FACE.shaped(Shape::Round(12.0)).portrait(p, fw, fh),
            );
            let mut text = entry.text.iter();
            let mut lines = vec![
                row(vec![
                    {
                        let name = H2.size(22.0).color(INK);
                        name.spans(prose(name).cited(&entry.name, &entry.sources))
                    },
                    pill(&label),
                ])
                .gap(12.0)
                .place(Place::Center),
            ];
            if let Some(first) = text.next() {
                lines.push(prose(BODY).p(first));
            }
            let mut top = row(vec![face, column(lines).gap(8.0).flex(1.0)])
                .gap(24.0)
                .place(Place::Center)
                .pads(18.0, 0.0, 6.0, 0.0)
                .whole();
            top = hair(Sides::Top, top);
            if let Some(p) = &entry.person {
                top = indexed(top.mark(format!("d:{}", p.handle)), p);
            }
            body.push(top);
            for p in text {
                let style = if p.style.ends_with("Header") {
                    STRONG
                } else {
                    BODY.size(14.5)
                };
                body.push(prose(style).p(p).top(4.0).bottom(4.0).left(fw + 24.0));
            }
            if !entry.children.is_empty() {
                let title = w.count("One child", "%s children", entry.children.len());
                body.push(SMALL.size(14.0).t(&title).top(8.0).bottom(8.0).with_next());
                let cells = entry
                    .children
                    .iter()
                    .map(|(p, name)| mini(cx, p.as_ref(), name, None));
                body.extend(rows(3, 14.0, 12.0, cells.collect()));
            }
            body.push(space(1.0, 16.0));
        }
    }
    body.extend(sourced(sources));
    sheet(cx, 64.0, body)
}

fn calendar(cx: &Cx, page: &Page, months: &Groups<Anniversary>, lines: &[String]) -> Vec<Sheet> {
    let mut nodes = Vec::new();
    for (month, days) in months {
        if days.is_empty() {
            continue;
        }
        let title = column(vec![H2.t(month)]).pads(12.0, 0.0, 10.0, 0.0);
        nodes.push((column(vec![hair(Sides::Top, title)]), true));
        let mut before = "";
        let last = days.len() - 1;
        for (i, event) in days.iter().enumerate() {
            let shown = if event.day == before { "" } else { &event.day };
            before = &event.day;
            let node = anniversary(event, shown);
            let node = match &event.person {
                Some(p) => indexed(node, p),
                None => node,
            };
            let below = if i == last { 26.0 } else { 9.0 };
            nodes.push((column(vec![node]).pads(0.0, 0.0, below, 0.0), false));
        }
    }
    let mut title = headed(cx, page);
    if !lines.is_empty() {
        let mut all = vec![title];
        all.extend(lines.iter().map(|l| SMALL.t(l)));
        title = column(all).bottom(20.0);
    }
    columns(cx, title, nodes, 3, 24.0)
}

fn anniversary(event: &Anniversary, day: &str) -> Node {
    let badge = if day.is_empty() {
        space(44.0, 0.0)
    } else {
        row(vec![H2.size(19.0).t(day)])
            .width(44.0)
            .height(44.0)
            .justify(Place::Center)
            .place(Place::Center)
            .background(TINT)
            .radius(10.0)
    };
    let sign = match event.kind {
        Kind::Birth | Kind::Holiday => "",
        Kind::Wedding => "⚭ ",
        Kind::Death => "† ",
    };
    let years = [event.year.as_str(), event.years.as_str()];
    let years: Vec<&str> = years.into_iter().filter(|t| !t.is_empty()).collect();
    let mut lines = vec![STRONG.size(14.0).t(&event.who)];
    let detail = format!("{sign}{}", years.join(" · "));
    if !detail.trim().is_empty() {
        let style = if event.round {
            Type::new(FontId::InterSemiBold, 13.0, G, 1.35)
        } else {
            SMALL
        };
        lines.push(style.t(&detail));
    }
    if !event.relation.is_empty() {
        lines.push(TINY.t(&event.relation));
    }
    row(vec![badge, column(lines).flex(1.0)])
        .gap(12.0)
        .place(Place::Center)
}

fn counts(cx: &Cx, page: &Page, rows: &[(String, usize, usize)]) -> Sheet {
    let w = &cx.words;
    let above = rows.get(1..).unwrap_or_default();
    let known: usize = above.iter().map(|r| r.1).sum();
    let possible = above.iter().fold(0usize, |n, r| n.saturating_add(r.2));
    let text = w.with("ancestors found out of %s possible", &possible.to_string());
    let mut body = vec![
        headed(cx, page),
        row(vec![
            TITLE.size(150.0).color(G).t(&known.to_string()),
            BODY.size(22.0).t(&text).width(290.0),
        ])
        .gap(28.0)
        .place(Place::Center)
        .bottom(44.0),
    ];
    let tight = above.len() > 6;
    for (label, found, possible) in above {
        let share = *found as f32 / (*possible).max(1) as f32;
        let bar = draw(10.0, 26.0, move |w, h| {
            let all = Rect::new(0.0, 0.0, w, h);
            let part = Rect::new(0.0, 0.0, (w * share).max(h), h);
            let mut items = vec![Item::fill(Path::rounded_rect(all, 8.0), Fill::solid(TINT))];
            if share > 0.0 {
                items.push(Item::fill(Path::rounded_rect(part, 8.0), Fill::solid(G)));
            }
            items
        });
        let missing = possible - found;
        let detail = if missing == 0 {
            w.t("All known")
        } else {
            w.count("One still to find", "%s still to find", missing)
        };
        let of = w
            .t("%s of %s|count")
            .replacen("%s", &found.to_string(), 1)
            .replacen("%s", &possible.to_string(), 1);
        body.push(
            column(vec![
                row(vec![H2.color(INK).t(label).flex(1.0), H2.t(&of)]),
                row(vec![bar.flex(1.0)]),
                SMALL.size(14.0).t(&detail),
            ])
            .gap(8.0)
            .whole()
            .bottom(if tight { 18.0 } else { 34.0 }),
        );
    }
    sheet(cx, 64.0, body)
}

fn place(cx: &Cx, place: &PlaceCard) -> Sheet {
    let w = &cx.words;
    let mut lines = vec![
        TITLE
            .size(52.0)
            .fitted(&place.name, 400.0, 2)
            .t(&place.name),
    ];
    if !place.region.is_empty() {
        lines.push(BODY.size(18.0).t(&place.region));
    }
    if let Some(at) = place.coordinates {
        lines.push(BODY.size(14.0).t(&cx.coordinates(at)).top(8.0));
    }
    let band = row(vec![pin(150.0, G, TINT), column(lines).gap(4.0).flex(1.0)])
        .gap(28.0)
        .place(Place::Center)
        .pad(32.0, 32.0)
        .background(TINT)
        .radius(16.0)
        .bottom(34.0)
        .whole();
    let mut body = vec![band];
    if !place.details.is_empty() {
        body.push(SMALL.t(&place.details.join("  ·  ")).bottom(18.0));
    }
    if !place.events.is_empty() {
        body.push(h2(&w.t("What happened there"), 0.0));
    }
    for event in &place.events {
        let mut cells = vec![
            TITLE.size(24.0).color(G).on_one_line(&event.year, 84.0),
            column(vec![
                STRONG.size(16.0).t(&event.kind),
                SMALL.size(14.0).t(&joined(&[&event.who, &event.date])),
            ])
            .gap(2.0)
            .flex(1.0),
        ];
        for person in event.people.iter().take(3) {
            cells.push(FACE.portrait(person, 52.0, 62.0));
        }
        let mut node = row(cells)
            .gap(12.0)
            .place(Place::Center)
            .pad(14.0, 0.0)
            .whole();
        for person in &event.people {
            node = indexed(node, person);
        }
        body.push(hair(Sides::Top, node));
    }
    sheet(cx, 64.0, body)
}

fn records(cx: &Cx, page: &Page, groups: &Groups<Rank>, footer: &str) -> Sheet {
    let mut body = vec![headed(cx, page)];
    for (i, (title, ranks)) in groups.iter().enumerate() {
        let Some((first, others)) = ranks.split_first() else {
            continue;
        };
        body.push(h2(title, if i == 0 { 0.0 } else { 26.0 }));
        let name = |(name, _, people): &Rank| {
            let names: Vec<&str> = people.iter().map(|p| p.name.as_str()).collect();
            if names.is_empty() {
                name.clone()
            } else {
                names.join(&format!(" {} ", cx.words.t("and")))
            }
        };
        let mark =
            |node: Node, (_, _, people): &Rank| people.iter().fold(node, |n, p| indexed(n, p));
        let white = Color::WHITE;
        let mut best = vec![
            column(vec![
                TITLE
                    .size(38.0)
                    .color(white)
                    .fitted(&first.1, 250.0, 2)
                    .t(&first.1),
                STRONG.size(17.0).color(white).t(&name(first)).top(14.0),
            ])
            .flex(1.0),
        ];
        if let Some(p) = first.2.iter().find(|p| p.photo.is_some()) {
            best.push(FACE.shaped(Shape::Oval).portrait(p, 72.0, 72.0));
        }
        let best = row(best)
            .gap(12.0)
            .place(Place::Center)
            .pad(18.0, 22.0)
            .background(G)
            .radius(14.0)
            .flex(1.3);
        let mut cells = vec![mark(best, first)];
        let others: Vec<Node> = others
            .iter()
            .map(|rank| {
                let node = column(vec![
                    H2.size(19.0).fitted(&rank.1, 220.0, 2).t(&rank.1),
                    BODY.size(14.5).t(&name(rank)),
                ])
                .gap(2.0)
                .pad(10.0, 18.0)
                .background(TINT)
                .radius(14.0)
                .flex(1.0);
                mark(node, rank)
            })
            .collect();
        if !others.is_empty() {
            cells.push(column(others).gap(10.0).flex(1.0));
        }
        body.push(row(cells).gap(12.0).whole());
    }
    if !footer.is_empty() {
        body.push(TINY.t(footer).top(26.0));
    }
    sheet(cx, 64.0, body)
}

/// The notes, each with what it is linked to.
fn notes(cx: &Cx, page: &Page, grid: &Grid) -> Sheet {
    let mut body = vec![headed(cx, page)];
    let mut current = String::new();
    for r in &grid.rows {
        let text = |i: usize| r.get(i).map(|v| v.0.clone()).unwrap_or_default();
        let note = text(0);
        if note != current {
            body.push(
                H2.size(21.0)
                    .color(INK)
                    .t(&note)
                    .top(if current.is_empty() { 0.0 } else { 24.0 })
                    .bottom(10.0)
                    .with_next(),
            );
            current = note;
        }
        body.push(
            row(vec![
                pill(&text(1)),
                BODY.size(14.0).t(&text(2)).flex(1.0),
                SMALL.t(&text(3)),
            ])
            .gap(10.0)
            .place(Place::Center)
            .bottom(8.0)
            .whole(),
        );
    }
    sheet(cx, 64.0, body)
}

fn tag(cx: &Cx, page: &Page, name: &str, grids: &[Grid]) -> Sheet {
    let (_, detail, ..) = heading(page, &cx.words, cx.look.theme);
    let mut body = vec![
        row(vec![
            icon(Icon::Tag, 44.0, G),
            TITLE.fitted(name, inner(cx) - 60.0, 2).t(name).flex(1.0),
        ])
        .gap(16.0)
        .place(Place::Center)
        .bottom(10.0),
        BODY.size(17.0).color(MUTED).t(&detail).bottom(30.0),
    ];
    for (i, grid) in grids.iter().enumerate() {
        body.push(h2(&grid.title, if i == 0 { 0.0 } else { 28.0 }));
        for r in &grid.rows {
            // The first column is an identifier, the second the name, the others what is known.
            let people: Vec<&Rc<Person>> = r.iter().filter_map(|v| v.1.as_ref()).collect();
            let values: Vec<&str> = r.iter().skip(1).map(|v| v.0.trim()).collect();
            let (name, rest) = values.split_first().unwrap_or((&"", &[]));
            let rest = joined(rest);
            let mut cells: Vec<Node> = people
                .iter()
                .take(2)
                .map(|p| FACE.portrait(p, 44.0, 52.0))
                .collect();
            let long = rest.chars().count() > 60 || name.chars().count() > 40;
            if long {
                let mut lines = vec![STRONG.size(15.0).t(name)];
                lines.push(SMALL.t(&rest));
                cells.push(column(lines).gap(2.0).flex(1.0));
            } else {
                cells.push(STRONG.size(15.0).t(name).flex(1.0));
                cells.push(SMALL.size(14.0).t(&rest));
            }
            let mut node = row(cells)
                .gap(14.0)
                .place(Place::Center)
                .pad(9.0, 0.0)
                .min_height(52.0)
                .whole();
            for p in people {
                node = indexed(node, p);
            }
            body.push(hair(Sides::Top, node));
        }
    }
    sheet(cx, 64.0, body)
}

fn summary(cx: &Cx, page: &Page, groups: &Groups<(String, String)>) -> Sheet {
    let mut body = vec![headed(cx, page)];
    // The first figure of each group, large; the others in lists.
    let mut cells = Vec::new();
    for (_, lines) in groups {
        if let Some((label, value)) = lines.first().filter(|l| !l.1.is_empty()) {
            let first = cells.is_empty();
            let (ground, big, ink) = if first {
                (G, Color::WHITE, Color::WHITE)
            } else {
                (TINT, G, INK)
            };
            cells.push(
                column(vec![
                    TITLE.size(54.0).color(big).fitted(value, 260.0, 1).t(value),
                    BODY.size(16.0).color(ink).t(label).top(6.0),
                ])
                .pad(18.0, 24.0)
                .background(ground)
                .radius(16.0),
            );
        }
    }
    body.extend(rows(2, 16.0, 16.0, cells));
    let figure = |i: usize| -> Option<(String, usize)> {
        let (label, value) = groups.first()?.1.get(i)?;
        Some((label.clone(), value.parse().ok()?))
    };
    if let (Some((men, m)), Some((women, f))) = (figure(1), figure(2)) {
        body.push(h2(&cx.words.t("Men and women"), 34.0));
        let share = m as f32 / (m + f).max(1) as f32;
        let bar = draw(10.0, 34.0, move |w, h| {
            let cut = w * share;
            let left = Rect::new(0.0, 0.0, cut - 1.5, h);
            let right = Rect::new(cut + 1.5, 0.0, w - cut - 1.5, h);
            vec![Item::Clip {
                clip: Path::rounded_rect(Rect::new(0.0, 0.0, w, h), 8.0),
                items: vec![
                    Item::fill(Path::rect(left), Fill::solid(G)),
                    Item::fill(Path::rect(right), Fill::solid(SOFT)),
                ],
            }]
        });
        body.push(row(vec![bar.flex(1.0)]).with_next());
        body.push(
            row(vec![
                STRONG.size(15.0).t(&format!("{men} : {m}")).flex(1.0),
                STRONG.size(15.0).t(&format!("{women} : {f}")),
            ])
            .top(10.0),
        );
    }
    for (title, lines) in groups {
        if lines.len() < 2 && lines.iter().all(|l| !l.1.is_empty()) {
            continue;
        }
        body.push(h2(title, 28.0));
        for (label, value) in lines {
            let node = row(vec![
                BODY.size(14.0).t(label).flex(1.0),
                STRONG.color(G).t(value),
            ])
            .gap(12.0)
            .pad(5.0, 0.0);
            body.push(hair(Sides::Top, node));
        }
    }
    sheet(cx, 64.0, body)
}
