//! What every theme of a book draws: one function per kind of page.
//!
//! Saga's own (`port/notes.md`, M8). A theme is a [`Layout`]; [`sheets`] reads a page of the model and asks the theme for it, so that a new kind of page is a new function every theme must have, and a new theme a new `impl`.

use std::rc::Rc;

use saga_chart::boxes::Sheet;

use super::kit::Cx;
use super::model::{
    Anniversary, Branch, Entry, Family, Grid, Groups, Life, Page, PlaceCard, Sources,
};
use super::people::{Person, Photo};
use super::record::Para;

/// A numbered ancestor: the number, the person when known, and the name.
pub(super) type Numbered = (String, Option<Rc<Person>>, String);
/// A relative: the person when known, and the name.
pub(super) type Relative = (Option<Rc<Person>>, String);
/// The end of a line: the person when known, the name, and the way up to them.
pub(super) type End = (Option<Rc<Person>>, String, Vec<String>);
/// A rank of a record: its name, its value and its people.
pub(super) type Rank = (String, String, Vec<Rc<Person>>);

/// How a theme lays out each kind of page; each answers the sheets it fills. `page` is the page itself, for its heading.
pub(super) trait Layout {
    /// The cover of the book.
    fn cover(
        &self,
        cx: &Cx,
        page: &Page,
        title: &str,
        subtitle: &str,
        footer: &str,
        photo: Option<&Photo>,
    ) -> Vec<Sheet>;
    /// The table of contents.
    fn contents(&self, cx: &Cx, page: &Page) -> Vec<Sheet>;
    /// The index of the people.
    fn index(&self, cx: &Cx, page: &Page) -> Vec<Sheet>;
    /// A page of text of the user.
    fn text(
        &self,
        cx: &Cx,
        page: &Page,
        title: &str,
        top: &[Para],
        middle: &[Para],
        bottom: &[Para],
    ) -> Vec<Sheet>;
    /// The sheets of a person.
    fn life(&self, cx: &Cx, page: &Page, life: &Life) -> Vec<Sheet>;
    /// The sheet of a union.
    fn family(&self, cx: &Cx, page: &Page, family: &Family) -> Vec<Sheet>;
    /// The ancestors by number.
    fn numbered(&self, cx: &Cx, page: &Page, groups: &Groups<Numbered>) -> Vec<Sheet>;
    /// The ancestors or the descendants told one by one.
    fn detailed(
        &self,
        cx: &Cx,
        page: &Page,
        up: bool,
        groups: &Groups<Entry>,
        sources: &Sources,
    ) -> Vec<Sheet>;
    /// The descendants as a tree.
    fn tree(&self, cx: &Cx, page: &Page, rows: &[Branch]) -> Vec<Sheet>;
    /// The relatives of a person, by kinship.
    fn kinship(&self, cx: &Cx, page: &Page, groups: &Groups<Relative>) -> Vec<Sheet>;
    /// The birthdays and anniversaries.
    fn calendar(
        &self,
        cx: &Cx,
        page: &Page,
        months: &Groups<Anniversary>,
        lines: &[String],
    ) -> Vec<Sheet>;
    /// How many ancestors are known.
    fn counts(
        &self,
        cx: &Cx,
        page: &Page,
        of: &Rc<Person>,
        rows: &[(String, usize, usize)],
        tree: &[Vec<bool>],
    ) -> Vec<Sheet>;
    /// Where the lines stop.
    fn ends(&self, cx: &Cx, page: &Page, groups: &Groups<End>) -> Vec<Sheet>;
    /// The places, one sheet each.
    fn places(&self, cx: &Cx, page: &Page, places: &[PlaceCard]) -> Vec<Sheet>;
    /// The records of the family.
    fn records(&self, cx: &Cx, page: &Page, groups: &Groups<Rank>, footer: &str) -> Vec<Sheet>;
    /// The notes and what they are about.
    fn notes(&self, cx: &Cx, page: &Page, grid: &Grid) -> Vec<Sheet>;
    /// What bears a tag.
    fn tag(&self, cx: &Cx, page: &Page, name: &str, grids: &[Grid]) -> Vec<Sheet>;
    /// The numbers of the tree.
    fn summary(&self, cx: &Cx, page: &Page, groups: &Groups<(String, String)>) -> Vec<Sheet>;
    /// A report without a page of its own.
    fn plain(&self, cx: &Cx, page: &Page, title: &str, paras: &[Para]) -> Vec<Sheet>;
}

/// The sheets of a page in a theme.
pub(super) fn sheets(layout: &dyn Layout, page: &Page, cx: &Cx) -> Vec<Sheet> {
    match page {
        Page::Cover {
            title,
            subtitle,
            footer,
            photo,
            ..
        } => layout.cover(cx, page, title, subtitle, footer, photo.as_ref()),
        Page::Contents => layout.contents(cx, page),
        Page::Index => layout.index(cx, page),
        Page::Text {
            title,
            top,
            middle,
            bottom,
            ..
        } => layout.text(cx, page, title, top, middle, bottom),
        Page::Life(life) => layout.life(cx, page, life),
        Page::Family(family) => layout.family(cx, page, family),
        Page::Numbered { groups, .. } => layout.numbered(cx, page, groups),
        Page::Detailed {
            up,
            groups,
            sources,
            ..
        } => layout.detailed(cx, page, *up, groups, sources),
        Page::Tree { rows, .. } => layout.tree(cx, page, rows),
        Page::Kinship { groups, .. } => layout.kinship(cx, page, groups),
        Page::Calendar { months, lines, .. } => layout.calendar(cx, page, months, lines),
        Page::Counts { of, rows, tree, .. } => layout.counts(cx, page, of, rows, tree),
        Page::Ends { groups, .. } => layout.ends(cx, page, groups),
        Page::Places(places) => layout.places(cx, page, places),
        Page::Records { groups, footer, .. } => layout.records(cx, page, groups, footer),
        Page::Notes(grid) => layout.notes(cx, page, grid),
        Page::Tag { name, grids, .. } => layout.tag(cx, page, name, grids),
        Page::Summary { groups, .. } => layout.summary(cx, page, groups),
        Page::Plain { title, paras, .. } => layout.plain(cx, page, title, paras),
    }
}
