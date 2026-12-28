//! The person sheet, drawn: one page on one panel, in the order of the design the user approved on 2026-12-25 ("D"; `port/notes.md`, M9). Who the person is, with the light of their civil status; their family up to the grandparents; their life on a line of time; their places; their photos and records; their link with the home person; their names, associations and notes. Every person on it is a link to their sheet.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, FontWeight, ObjectFit, Pixels, Role, SharedString,
    Stateful, Window, anchored, canvas, deferred, div, img, prelude::*, px, rgb, svg,
};
use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::home_link::{HomeLink, Side};
use crate::i18n::{gramps, tr};
use crate::life::{LifeLine, LifeWhat};
use crate::sheet::{
    CitationLine, EventLine, MediaLine, PersonCard, PersonSheet, Sourcing, SpouseSummary,
};
use crate::{fonts, theme};

/// What a click on a person does: open their sheet.
pub type Navigate = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What a click outside an element does (`on_mouse_down_out`).
pub type MouseDownOut = Box<dyn Fn(&gpui::MouseDownEvent, &mut Window, &mut App)>;

/// The media of a sheet or family: the cached thumbnail of a line (`crate::thumbnails`), and what a click on the line at an index does (open the document view, D5).
pub struct MediaNav<'a> {
    pub thumb: &'a dyn Fn(&MediaLine) -> Option<PathBuf>,
    pub open: &'a dyn Fn(usize) -> Navigate,
}

/// A media thumbnail: the cached picture, cropped to the reference's region and shown whole in the frame, or a blank card while it is being made or when there is none.
pub fn thumbnail(path: Option<PathBuf>, width: f32, height: f32) -> AnyElement {
    let frame = div()
        .w(px(width))
        .h(px(height))
        .flex_none()
        .rounded(px(10.))
        .overflow_hidden()
        .bg(rgb(0xefe8da));
    match path {
        Some(path) => frame
            .child(img(path).size_full().object_fit(ObjectFit::Contain))
            .into_any_element(),
        None => frame.into_any_element(),
    }
}

/// Colours of the sheet that the other screens do not use.
pub(crate) mod colors {
    pub(crate) const SUBTLE: u32 = 0xf7f8f6;
    pub(crate) const RULE: u32 = 0xe3e6e2;
    pub(crate) const TEXT_2: u32 = 0x3d474f;
    pub(crate) const MUTED_2: u32 = 0x5d6670;
    pub(crate) const PARTIAL: u32 = 0xd39b3a;
    pub(crate) const NONE: u32 = 0xc2410c;
    pub(crate) const NONE_TEXT: u32 = 0x9a3412;
    pub(crate) const CHIP_BORDER: u32 = 0xb7d6cf;
    pub(crate) const CHIP_TEXT: u32 = 0x0b4f49;
    pub(crate) const BAR_OFF: u32 = 0xe3e6e2;
    pub(crate) const PRIVATE: u32 = 0x9a5a12;
}

/// The colour of a sourcing level, for the dots of the list and the badge of the sheet.
pub fn sourcing_color(sourcing: Sourcing) -> u32 {
    match sourcing {
        Sourcing::Complete => theme::ACCENT,
        Sourcing::Partial => colors::PARTIAL,
        Sourcing::None => colors::NONE,
    }
}

/// What a sourcing level means, for the screen reader and the badge.
pub fn sourcing_label(sourcing: Sourcing) -> String {
    match sourcing {
        Sourcing::Complete => tr("Civil status complete and sourced"),
        Sourcing::Partial => tr("Civil status partly sourced"),
        Sourcing::None => tr("Civil status without source"),
    }
}

pub(crate) fn caption(text: String) -> impl IntoElement {
    div()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(colors::MUTED_2))
        .child(text.to_uppercase())
}

/// A link to a person: their name, in the accent colour.
pub(crate) fn person_link(
    id: SharedString,
    card: &PersonCard,
    nav: &dyn Fn(Handle) -> Navigate,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Link)
        .aria_label(card.name.clone())
        .text_color(rgb(theme::ACCENT))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|d| d.underline())
        .on_click(nav(card.handle.clone()))
        .child(card.name.clone())
}

/// A person card: a coloured edge for the gender, the name and the years.
pub(crate) fn person_card(
    id: SharedString,
    card: &PersonCard,
    top_edge: bool,
    nav: &dyn Fn(Handle) -> Navigate,
) -> impl IntoElement {
    let edge = rgb(theme::gender_color(card.gender));
    div()
        .id(id)
        .role(Role::Link)
        .aria_label(format!("{} {}", card.name, card.years))
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .px_3()
        .py_1p5()
        .rounded(px(9.))
        .bg(rgb(colors::SUBTLE))
        .when(top_edge, |d| d.border_t_3().border_color(edge))
        .when(!top_edge, |d| d.border_l_3().border_color(edge))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .on_click(nav(card.handle.clone()))
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(card.name.clone()),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(colors::MUTED_2))
                .child(card.years.clone()),
        )
}

/// Five bars, as many lit as the confidence level plus one.
pub(crate) fn confidence_bars(id: SharedString, level: Option<i64>) -> impl IntoElement {
    let lit = level.map(|l| l + 1).unwrap_or(0);
    let label = match level {
        Some(level) => saga_calc::string::conf_strings()
            .into_iter()
            .find(|(l, _)| *l == level)
            .map(|(_, name)| gramps(&name))
            .unwrap_or_default(),
        None => tr("No source"),
    };
    div()
        .id(id)
        .role(Role::Image)
        .aria_label(label)
        .flex()
        .gap(px(2.))
        .children((0..5).map(move |i| {
            div()
                .w(px(4.))
                .h(px(12.))
                .rounded(px(2.))
                .bg(rgb(if i < lit {
                    theme::ACCENT
                } else {
                    colors::BAR_OFF
                }))
        }))
}

pub(crate) fn citations_line(id: SharedString, citations: &[CitationLine]) -> impl IntoElement {
    let best = citations.iter().map(|c| c.confidence).max();
    let text = if citations.is_empty() {
        tr("No source: to be researched")
    } else {
        citations
            .iter()
            .map(|c| c.text.clone())
            .collect::<Vec<_>>()
            .join(" · ")
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(13.))
        .text_color(rgb(if citations.is_empty() {
            colors::NONE_TEXT
        } else {
            colors::TEXT_2
        }))
        .child(confidence_bars(id.clone(), best))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(linked_text(SharedString::from(format!("{id}-text")), text)),
        )
}

/// "Open the record ↗": one link per web address of a citation's notes, opened in the browser.
pub(crate) fn record_links(id: SharedString, links: &[String]) -> Vec<AnyElement> {
    links
        .iter()
        .enumerate()
        .map(|(i, url)| {
            let url = url.clone();
            div()
                .id(SharedString::from(format!("{id}-{i}")))
                .flex_none()
                .text_color(rgb(theme::ACCENT))
                .cursor_pointer()
                .hover(|d| d.underline())
                .on_click(move |_, _, cx: &mut App| cx.open_url(&url))
                .child(tr("Open the record ↗"))
                .into_any_element()
        })
        .collect()
}

/// The byte ranges of the web addresses (http and https) of a text, without the punctuation that ends a sentence.
pub fn url_ranges(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut ranges = Vec::new();
    let mut from = 0;
    while let Some(found) = ["https://", "http://"]
        .iter()
        .filter_map(|scheme| text[from..].find(scheme))
        .min()
    {
        let start = from + found;
        let len = text[start..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '<' | '>'))
            .unwrap_or(text.len() - start);
        let url =
            text[start..start + len].trim_end_matches(['.', ',', ';', ':', ')', ']', '!', '?']);
        if url.len() > "https://".len() {
            ranges.push(start..start + url.len());
        }
        from = start + len.max(1);
    }
    ranges
}

/// A text whose web addresses are links, opened in the browser (a Saga addition: Gramps shows a citation's page as plain text).
pub(crate) fn linked_text(id: SharedString, text: String) -> AnyElement {
    let ranges = url_ranges(&text);
    if ranges.is_empty() {
        return div().child(text).into_any_element();
    }
    let urls: Vec<String> = ranges.iter().map(|r| text[r.clone()].to_owned()).collect();
    let style = gpui::HighlightStyle {
        color: Some(rgb(theme::ACCENT).into()),
        underline: Some(gpui::UnderlineStyle {
            thickness: px(1.),
            ..Default::default()
        }),
        ..Default::default()
    };
    let highlights: Vec<_> = ranges.iter().map(|r| (r.clone(), style)).collect();
    gpui::InteractiveText::new(id, gpui::StyledText::new(text).with_highlights(highlights))
        .on_click(ranges, move |index, _, cx| cx.open_url(&urls[index]))
        .into_any_element()
}

pub(crate) fn participants_line(
    event: &EventLine,
    key: &str,
    nav: &dyn Fn(Handle) -> Navigate,
) -> Option<impl IntoElement> {
    if event.participants.is_empty() {
        return None;
    }
    let mut line = div()
        .flex()
        .flex_wrap()
        .gap_x_1()
        .text_size(px(13.))
        .text_color(rgb(colors::TEXT_2))
        .child(tr("With:"));
    for (i, (card, role)) in event.participants.iter().enumerate() {
        line = line
            .child(person_link(
                SharedString::from(format!("{key}-p{i}")),
                card,
                nav,
            ))
            .child(
                div()
                    .text_color(rgb(colors::MUTED_2))
                    .child(format!("({role})")),
            );
    }
    Some(line)
}

/// The names, : the type, the name, then its date and where it appears; each has its edit button, and "+ Name" adds one. `form` is the open name form (`crate::name_form`), with the index of the name it edits (`None` for a new one): it takes the place of that name.
fn render_names(
    sheet: &PersonSheet,
    edit: Option<&SheetEdit>,
    form: Option<(Option<usize>, AnyElement)>,
) -> impl IntoElement {
    let (form_at, mut form) = match form {
        Some((at, element)) => (Some(at), Some(element)),
        None => (None, None),
    };
    let add = edit.filter(|_| form_at.is_none()).map(|edit| {
        text_action("sheet-add-name", tr("+ Name"), (edit.name)(None)).into_any_element()
    });
    let mut names = part("sheet-names", tr("Names"), add.into_iter().collect());
    for (i, name) in sheet.names.iter().enumerate() {
        if form_at == Some(Some(i))
            && let Some(form) = form.take()
        {
            names = names.child(form);
            continue;
        }
        let detail = [name.source.clone(), name.date.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        names = names.child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .py_1p5()
                .border_b_1()
                .border_color(rgb(0xeceeec))
                .child(
                    div()
                        .w(px(150.))
                        .flex_none()
                        .child(caption(name.type_name.clone())),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .gap_x_1()
                        .text_size(px(14.))
                        .child(
                            div()
                                .text_color(rgb(theme::INK))
                                .when(name.primary, |d| d.font_weight(FontWeight::SEMIBOLD))
                                .child(name.name.clone()),
                        )
                        .when(!detail.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_color(rgb(colors::TEXT_2))
                                    .child(format!("· {detail}")),
                            )
                        }),
                )
                .children(edit.filter(|_| form_at.is_none()).map(|edit| {
                    edit_button(
                        SharedString::from(format!("sheet-edit-name-{i}")),
                        tr("Edit the name"),
                        (edit.name)(Some(i)),
                    )
                })),
        );
    }
    if let Some(form) = form {
        names = names.child(form);
    }
    names
}

/// The editing actions of the sheet, when the tree can be changed: open the D7 editor on an event (or a new one), open the person editor.
pub struct SheetEdit<'a> {
    pub event: &'a dyn Fn(Option<Handle>) -> Navigate,
    pub person: &'a dyn Fn() -> Navigate,
    /// Open the family editor on a family, or on a new one: with the person as child (`add_parents`), or as spouse (`add_spouse`).
    pub family: &'a dyn Fn(FamilyEdit) -> Navigate,
    /// "Merge with…": the search for the other person, then the merge (D11).
    pub merge: &'a dyn Fn() -> Navigate,
    /// Open the name form on a name of the sheet (by index, the primary name first), or on a new one.
    pub name: &'a dyn Fn(Option<usize>) -> Navigate,
    /// Open the association form on an association (by index in the person's list), or on a new one.
    pub association: &'a dyn Fn(Option<usize>) -> Navigate,
    /// "Set Home Person", offered when the person is not the home person already.
    pub set_home: &'a dyn Fn() -> Navigate,
    /// "Delete Person…": Gramps' question, then the deletion.
    pub delete: &'a dyn Fn() -> Navigate,
    /// "+ Document": files added to the person's gallery.
    pub add_media: &'a dyn Fn() -> Navigate,
    /// Whether the menu of "Add…" is open, what opens or closes it, and what closes it on a click outside.
    pub add_open: bool,
    pub toggle_add: &'a dyn Fn() -> Navigate,
    pub close_add: &'a dyn Fn() -> MouseDownOut,
}

/// What the family editor opens on, from the sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FamilyEdit {
    Family(Handle),
    /// A family, on one of its events.
    Event(Handle, Handle),
    Parents,
    Spouse,
    /// The Reorder Relationships dialog.
    Reorder,
}

fn edit_button(id: SharedString, label: String, on_click: Navigate) -> impl IntoElement {
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(label)
        .flex_none()
        .p_1p5()
        .rounded_md()
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .on_click(on_click)
        .child(icon("edit", 14., theme::MUTED))
}

/// The associations; with `edit`, each has its edit button and "+ Association" adds one. `form` is the open association form (`crate::association_form`), with the index of the association it edits (`None` for a new one): it takes the place of that association, or comes last.
fn render_associations(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
    form: Option<(Option<usize>, AnyElement)>,
) -> Option<Stateful<gpui::Div>> {
    if sheet.associations.is_empty() && edit.is_none() {
        return None;
    }
    let (form_at, mut form) = match form {
        Some((at, element)) => (Some(at), Some(element)),
        None => (None, None),
    };
    let add = edit.filter(|_| form_at.is_none()).map(|edit| {
        text_action(
            "sheet-add-association",
            tr("+ Association"),
            (edit.association)(None),
        )
        .into_any_element()
    });
    let mut associations = part(
        "sheet-associations",
        tr("Associations"),
        add.into_iter().collect(),
    );
    for (i, association) in sheet.associations.iter().enumerate() {
        if form_at == Some(Some(association.index))
            && let Some(form) = form.take()
        {
            associations = associations.child(form);
            continue;
        }
        let index = association.index;
        associations = associations.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_2()
                .rounded(px(10.))
                .bg(rgb(colors::SUBTLE))
                .text_size(px(14.))
                .child(
                    div()
                        .text_color(rgb(colors::MUTED_2))
                        .child(association.relation.clone()),
                )
                .child(person_link(
                    SharedString::from(format!("assoc{i}")),
                    &association.person,
                    nav,
                ))
                .child(div().flex_1())
                .children(edit.filter(|_| form_at.is_none()).map(|edit| {
                    edit_button(
                        SharedString::from(format!("sheet-edit-association-{i}")),
                        tr("Edit the association"),
                        (edit.association)(Some(index)),
                    )
                })),
        );
    }
    if let Some(form) = form {
        associations = associations.child(form);
    }
    Some(associations)
}

fn render_media(
    sheet: &PersonSheet,
    nav: Option<&MediaNav>,
    edit: Option<&SheetEdit>,
) -> Option<impl IntoElement> {
    if sheet.media.is_empty() && sheet.records.is_empty() && edit.is_none() {
        return None;
    }
    let add = edit.map(|edit| {
        text_action("sheet-add-media", tr("+ Document"), (edit.add_media)()).into_any_element()
    });
    let mut media = part(
        "sheet-media",
        tr("Photos and records"),
        add.into_iter().collect(),
    );
    if sheet.media.is_empty() && sheet.records.is_empty() {
        media = media.child(small_text(tr("No document yet.")));
    }
    let mut grid = div().flex().flex_wrap().gap_4();
    for (index, item) in sheet.media.iter().enumerate() {
        grid = grid.child(media_card(index, item, &item.path, nav));
    }
    media = media.child(grid);
    if !sheet.records.is_empty() {
        let mut grid = div().flex().flex_wrap().gap_4();
        for (i, record) in sheet.records.iter().enumerate() {
            // Their place in `PersonSheet::all_media`, after the person's own.
            let index = sheet.media.len() + i;
            grid = grid.child(media_card(index, &record.line, &record.note(), nav));
        }
        media = media.child(
            div()
                .id("sheet-records")
                .debug_selector(|| "sheet-records".to_owned())
                .flex()
                .flex_col()
                .gap_2()
                .child(caption(tr("Records")))
                .child(grid),
        );
    }
    Some(media)
}

/// The height of the pictures of "Photos and records".
const TILE: f32 = 150.;

/// A media of the sheet: its picture, as wide as its shape asks, its title and a note under it; a click opens it in the document view.
fn media_card(
    index: usize,
    item: &MediaLine,
    note: &str,
    nav: Option<&MediaNav>,
) -> impl IntoElement {
    let thumb = nav.and_then(|nav| (nav.thumb)(item));
    let selector = format!("sheet-media-{index}");
    // The text takes the width of the picture, without widening the card.
    let line = |size: f32, text: String| {
        div()
            .w_0()
            .min_w_full()
            .text_size(px(size))
            .line_clamp(2)
            .child(text)
    };
    let mut card = div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(item.title.clone())
        .min_w(px(120.))
        .flex()
        .flex_col()
        .gap_1()
        .child(match thumb {
            Some(path) => div()
                .flex()
                .child(
                    img(path)
                        .h(px(TILE))
                        .max_w(px(280.))
                        .rounded(px(8.))
                        .object_fit(ObjectFit::Cover),
                )
                .into_any_element(),
            None => thumbnail(None, TILE, TILE),
        })
        // A media without a title of its own is titled by its path: it is written once.
        .when(item.title != note, |d| {
            d.child(
                line(14., item.title.clone())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::INK)),
            )
        })
        .child(line(12., note.to_owned()).text_color(rgb(colors::MUTED_2)));
    if let Some(nav) = nav {
        card = card.cursor_pointer().on_click((nav.open)(index));
    }
    card
}

/// A link to the family view of a family.
pub(crate) fn family_link(
    id: SharedString,
    handle: &Handle,
    family_nav: &dyn Fn(Handle) -> Navigate,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Link)
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::ACCENT))
        .cursor_pointer()
        .hover(|d| d.underline())
        .on_click(family_nav(handle.clone()))
        .child(tr("Family view ›"))
}

/// The history on the timeline (`crate::history`): whether it is shown, what the tables have, and what the clicks do.
pub struct HistoryFrame<'a> {
    pub shown: bool,
    pub toggle: Navigate,
    pub data: Option<&'a crate::history::SheetHistory>,
    /// The item of the line whose panel is open.
    pub open: Option<&'a str>,
    /// Opens or closes the panel of a line.
    pub open_line: &'a dyn Fn(String) -> Navigate,
    /// Hides an event on every sheet.
    pub hide: &'a dyn Fn(String) -> Navigate,
    /// Asks Wikidata: for what is missing, or again for everything.
    pub search: &'a dyn Fn(bool) -> Navigate,
    /// Where a running search stands, and whether it was asked to stop.
    pub searching: Option<(crate::tools::LookupProgress, bool)>,
    /// Stops the running search.
    pub stop: &'a dyn Fn() -> Navigate,
    /// Why the last search ended early.
    pub error: Option<String>,
}

/// The colours of history on the timeline: ochre, apart from the green of the person's own events.
const HISTORY_INK: u32 = 0x7d5a14;
const HISTORY_TINT: u32 = 0xf7f1e3;

/// What the workspace adds around the sheet: where its menu goes, the open forms, and the width the sheet has.
pub struct SheetFrame<'a> {
    /// "Show in the tree".
    pub in_tree: &'a dyn Fn() -> Navigate,
    /// "Reports": the Reports section, on this person.
    pub reports: &'a dyn Fn() -> Navigate,
    /// "Relationship with…": the Relationship Calculator, about this person.
    pub relationship: &'a dyn Fn() -> Navigate,
    /// "Search on other sites…", on the whole life or on one event; `None` for someone who may be alive.
    pub search: Option<&'a dyn Fn(Option<Handle>) -> Navigate>,
    /// Opens or closes the menu "•••".
    pub toggle_more: &'a dyn Fn() -> Navigate,
    /// When that menu is open, what closes it on a click outside.
    pub more: Option<MouseDownOut>,
    /// Someone else is editing the person: "Edit" and "Add…" are shown, but closed.
    pub locked: bool,
    /// Whether the life shows the events of the close family, and what changes it.
    pub with_family: bool,
    pub toggle_family: Navigate,
    /// The history among the events of the life.
    pub history: HistoryFrame<'a>,
    /// Where the page is scrolled, and where its associations are drawn, which the menu "Add…" scrolls to.
    pub scroll: &'a gpui::ScrollHandle,
    pub associations: &'a Rc<Cell<Bounds<Pixels>>>,
    /// The open name form, with the index of the name it edits.
    pub name_form: Option<(Option<usize>, AnyElement)>,
    /// "+ Tag" and the open tag form.
    pub tags: TagMarks,
    /// The open association form, with the index of the association it edits.
    pub association_form: Option<(Option<usize>, AnyElement)>,
    pub width: f32,
    /// The map of the person's places (`crate::place_map::PlaceMap`, compact), drawn when the sheet has places.
    pub map: Option<AnyElement>,
}

/// What sets the tags of a sheet: "+ Tag", and the open tag form (`Workspace::render_tag_form`), which takes its place.
#[derive(Default)]
pub struct TagMarks {
    pub add: Option<Navigate>,
    pub form: Option<AnyElement>,
}

impl TagMarks {
    /// "+ Tag" while the form is closed, then the form: `prefix` names them ("sheet-add-tag").
    pub fn elements(self, prefix: &str) -> Vec<AnyElement> {
        match (self.form, self.add) {
            (Some(form), _) => vec![form],
            (None, Some(add)) => {
                vec![text_action(format!("{prefix}-add-tag"), tr("+ Tag"), add).into_any_element()]
            }
            (None, None) => Vec::new(),
        }
    }
}

/// A button of the sheet's header: outlined, or filled for the main one.
fn header_button(id: &'static str, primary: bool) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Button)
        .flex()
        .items_center()
        .gap_1p5()
        .px_4()
        .py_1p5()
        .rounded(px(10.))
        .text_size(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .map(|d| {
            if primary {
                d.bg(rgb(theme::ACCENT))
                    .text_color(rgb(theme::PANEL))
                    .hover(|d| d.opacity(0.9))
            } else {
                d.bg(rgb(theme::PANEL))
                    .border_1()
                    .border_color(rgb(0xd5dadf))
                    .text_color(rgb(theme::INK))
                    .hover(|d| d.bg(rgb(theme::HOVER)))
            }
        })
}

/// A link to a person with the mark of their gender before it and their years after it.
fn person_row(id: SharedString, card: &PersonCard, nav: &dyn Fn(Handle) -> Navigate) -> gpui::Div {
    let square = card.gender == Person::MALE;
    let selector = id.to_string();
    div()
        .flex()
        .items_start()
        .gap_2()
        .text_size(px(14.))
        .line_height(px(20.))
        .child(
            div()
                .mt(px(6.))
                .size(px(8.))
                .flex_none()
                .rounded(px(if square { 1.5 } else { 4. }))
                .bg(rgb(theme::gender_color(card.gender))),
        )
        .child(
            div()
                .min_w_0()
                .flex()
                .flex_wrap()
                .gap_x_1p5()
                .child(
                    div()
                        .debug_selector(move || selector.clone())
                        .min_w_0()
                        .max_w_full()
                        .child(person_link(id, card, nav)),
                )
                .child(
                    div()
                        .text_color(rgb(colors::MUTED_2))
                        .child(card.years.clone()),
                ),
        )
}

/// A text of the page's second line: muted and small.
fn small_text(text: String) -> gpui::Div {
    div()
        .min_w_0()
        .max_w_full()
        .text_size(px(13.))
        .text_color(rgb(colors::MUTED_2))
        .child(text)
}

/// An action written as a link, "+ Event".
pub(crate) fn text_action(
    id: impl Into<SharedString>,
    text: String,
    on_click: Navigate,
) -> Stateful<gpui::Div> {
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(text.clone())
        .flex_none()
        .px_1()
        .rounded_md()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::ACCENT))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .on_click(on_click)
        .child(text)
}

/// The title of a part of the page, a rule after it, then its actions.
fn part_title(text: String, actions: Vec<AnyElement>) -> gpui::Div {
    title_of_size(text, 20., actions)
}

/// The title of a block of the family: smaller, since it shares the width of the page with another.
fn block_title(text: String, actions: Vec<AnyElement>) -> gpui::Div {
    title_of_size(text, 18., actions)
}

pub(crate) fn title_of_size(text: String, size: f32, actions: Vec<AnyElement>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .mb_2()
        .child(
            div()
                .min_w_0()
                .font_family(fonts::TITLE)
                .text_size(px(size))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::ACCENT))
                .child(text),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(12.))
                .h(px(1.))
                .bg(rgb(colors::RULE)),
        )
        .children(actions)
}

/// A part of the page.
fn part(id: &'static str, title: String, actions: Vec<AnyElement>) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Region)
        .aria_label(title.clone())
        .flex()
        .flex_col()
        .gap_2()
        .child(part_title(title, actions))
}

pub(crate) fn icon(name: &str, size: f32, color: u32) -> impl IntoElement {
    svg()
        .path(crate::assets::icon(name))
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

/// A family of the page: a couple with a click to its view and its editor, their marriage, then the children under it.
struct FamilyBlock<'a> {
    /// What its elements are named after: `parents0`, `union0`, `grandparents0`.
    key: String,
    title: String,
    handle: &'a Handle,
    couple: Vec<&'a PersonCard>,
    /// Under the couple: who the spouse was.
    summary: Option<AnyElement>,
    marriage: String,
    /// What the children are to the person: "Siblings", "Uncles and aunts".
    caption: Option<String>,
    children: &'a [PersonCard],
}

fn render_family(
    block: FamilyBlock,
    nav: &dyn Fn(Handle) -> Navigate,
    family_nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
) -> AnyElement {
    let key = block.key;
    let mut actions = vec![
        family_link(
            SharedString::from(format!("{key}-view")),
            block.handle,
            family_nav,
        )
        .into_any_element(),
    ];
    if let Some(edit) = edit {
        actions.push(
            edit_button(
                SharedString::from(format!("{key}-edit")),
                tr("Edit Family"),
                (edit.family)(FamilyEdit::Family(block.handle.clone())),
            )
            .into_any_element(),
        );
    }
    let mut lines = div().flex().flex_col().gap_1();
    for (p, card) in block.couple.into_iter().enumerate() {
        lines = lines.child(person_row(
            SharedString::from(format!("{key}-person{p}")),
            card,
            nav,
        ));
    }
    let mut under = div()
        .pl_4()
        .flex()
        .flex_col()
        .gap_1()
        .children(block.summary);
    if !block.marriage.is_empty() {
        let selector = format!("{key}-marriage");
        under = under.child(
            small_text(format!("⚭ {}", block.marriage)).debug_selector(move || selector.clone()),
        );
    }
    if !block.children.is_empty() {
        under = under.children(block.caption.map(small_text));
        for (c, child) in block.children.iter().enumerate() {
            under = under.child(person_row(
                SharedString::from(format!("{key}-child{c}")),
                child,
                nav,
            ));
        }
    }
    div()
        .flex()
        .flex_col()
        .child(block_title(block.title, actions))
        .child(lines.child(under))
        .into_any_element()
}

/// Who a spouse was: their occupation and parents, their death.
fn spouse_summary(
    key: &str,
    spouse: &SpouseSummary,
    nav: &dyn Fn(Handle) -> Navigate,
) -> Option<AnyElement> {
    let named: Vec<(usize, &PersonCard)> = [&spouse.father, &spouse.mother]
        .into_iter()
        .enumerate()
        .filter_map(|(p, c)| c.as_ref().map(|c| (p, c)))
        .collect();
    if spouse.occupation.is_none() && named.is_empty() && spouse.death.is_none() {
        return None;
    }
    let mut line = div()
        .flex()
        .flex_wrap()
        .gap_x_1()
        .text_size(px(13.))
        .text_color(rgb(colors::TEXT_2))
        .children(spouse.occupation.clone());
    if !named.is_empty() {
        if spouse.occupation.is_some() {
            line = line.child("·");
        }
        line = line.child(match spouse.card.gender {
            Person::MALE => tr("son of"),
            Person::FEMALE => tr("daughter of"),
            _ => tr("child of"),
        });
        for (n, (p, parent)) in named.iter().enumerate() {
            if n > 0 {
                line = line.child(tr("and"));
            }
            line = line.child(person_link(
                SharedString::from(format!("{key}-parent{p}")),
                parent,
                nav,
            ));
        }
    }
    Some(
        div()
            .flex()
            .flex_col()
            .when(spouse.occupation.is_some() || !named.is_empty(), |d| {
                d.child(line)
            })
            .children(
                spouse
                    .death
                    .as_ref()
                    .map(|death| small_text(format!("† {death}"))),
            )
            .into_any_element(),
    )
}

/// The family: the parents with the siblings and the unions with the children, then the grandparents with the uncles and aunts, in two columns when the page is wide.
fn render_families(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    family_nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
    wide: bool,
) -> impl IntoElement {
    let couple = |family: &'_ crate::sheet::ParentFamily| -> Vec<PersonCard> {
        [&family.father, &family.mother]
            .into_iter()
            .flatten()
            .cloned()
            .collect()
    };
    let empty = |title: String, text: String| {
        div()
            .flex()
            .flex_col()
            .child(block_title(title, Vec::new()))
            .child(small_text(text))
            .into_any_element()
    };
    let numbered = |title: String, index: usize, count: usize| {
        if count > 1 {
            format!("{title} {}", index + 1)
        } else {
            title
        }
    };

    let mut parents: Vec<AnyElement> = Vec::new();
    for (f, family) in sheet.parents.iter().enumerate() {
        let cards = couple(family);
        parents.push(render_family(
            FamilyBlock {
                key: format!("parents{f}"),
                title: numbered(tr("Parents"), f, sheet.parents.len()),
                handle: &family.handle,
                couple: cards.iter().collect(),
                summary: None,
                marriage: family.marriage.clone(),
                caption: Some(tr("Siblings")),
                children: &family.siblings,
            },
            nav,
            family_nav,
            edit,
        ));
    }
    if parents.is_empty() {
        parents.push(empty(tr("Parents"), tr("No parents are recorded.")));
    }

    let mut unions: Vec<AnyElement> = Vec::new();
    for (u, union) in sheet.unions.iter().enumerate() {
        let key = format!("union{u}");
        let title = match (sheet.unions.len(), union.children.is_empty()) {
            (1, true) => tr("Union"),
            (1, false) => tr("Union and children"),
            _ => tr("Union %d").replace("%d", &(u + 1).to_string()),
        };
        let marriage = [union.relationship.clone(), union.marriage.clone()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        unions.push(render_family(
            FamilyBlock {
                title,
                handle: &union.handle,
                couple: union.spouse.iter().collect(),
                summary: union
                    .summary
                    .as_ref()
                    .and_then(|summary| spouse_summary(&key, summary, nav)),
                marriage,
                caption: None,
                children: &union.children,
                key,
            },
            nav,
            family_nav,
            edit,
        ));
    }
    if unions.is_empty() {
        unions.push(empty(tr("Union"), tr("No union is recorded.")));
    }

    let mut grandparents: Vec<AnyElement> = Vec::new();
    for (g, side) in sheet.grandparents.iter().enumerate() {
        let cards = couple(&side.family);
        if cards.is_empty() {
            continue;
        }
        grandparents.push(render_family(
            FamilyBlock {
                key: format!("grandparents{g}"),
                title: match side.side {
                    Side::Father => tr("Paternal grandparents"),
                    Side::Mother => tr("Maternal grandparents"),
                },
                handle: &side.family.handle,
                couple: cards.iter().collect(),
                summary: None,
                marriage: side.family.marriage.clone(),
                caption: Some(tr("Uncles and aunts")),
                children: &side.family.siblings,
            },
            nav,
            family_nav,
            edit,
        ));
    }

    let column = |blocks: Vec<AnyElement>| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_6()
            .children(blocks)
    };
    let row = || {
        div()
            .flex()
            .gap_x_8()
            .gap_y_6()
            .when(!wide, |d| d.flex_col())
    };
    let mut families = div()
        .id("sheet-families")
        .debug_selector(|| "sheet-families".to_owned())
        .role(Role::Region)
        .aria_label(gramps("Families"))
        .flex()
        .flex_col()
        .gap_6()
        .child(
            row()
                .child(column(parents).debug_selector(|| "sheet-parents".to_owned()))
                .child(column(unions).debug_selector(|| "sheet-unions".to_owned())),
        );
    if !grandparents.is_empty() {
        // One side alone keeps its half of the page.
        let alone = grandparents.len() == 1 && wide;
        families = families.child(
            row()
                .children(grandparents.into_iter().map(|block| column(vec![block])))
                .when(alone, |d| d.child(div().flex_1().min_w_0())),
        );
    }
    if let Some(edit) = edit {
        let action = |id: &'static str, text: String, what: FamilyEdit| {
            text_action(id, text, (edit.family)(what))
        };
        families = families.child(
            div()
                .flex()
                .flex_wrap()
                .gap_x_4()
                .child(action(
                    "sheet-family-parents",
                    tr("Add parents…"),
                    FamilyEdit::Parents,
                ))
                .child(action(
                    "sheet-family-spouse",
                    tr("Add a spouse…"),
                    FamilyEdit::Spouse,
                ))
                .when(sheet.parents.len() > 1 || sheet.unions.len() > 1, |d| {
                    d.child(action("sheet-reorder", tr("Reorder…"), FamilyEdit::Reorder))
                }),
        );
    }
    families
}

/// The sources of an event of the timeline, each with its confidence and the links to its record; without one, the search for the record on other sites.
fn event_sources(
    key: &str,
    event: &EventLine,
    search: Option<&dyn Fn(Option<Handle>) -> Navigate>,
) -> Vec<AnyElement> {
    if event.citations.is_empty() {
        return vec![
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_1p5()
                .text_size(px(13.))
                .text_color(rgb(colors::NONE_TEXT))
                .child(icon("search", 13., colors::NONE_TEXT))
                .child(tr("No source: to be researched"))
                .children(search.map(|search| {
                    text_action(
                        format!("{key}-search"),
                        format!("{} ›", tr("Search for this record")),
                        search(Some(event.handle.clone())),
                    )
                }))
                .into_any_element(),
        ];
    }
    event
        .citations
        .iter()
        .enumerate()
        .map(|(k, citation)| {
            div()
                .flex()
                .items_start()
                .gap_1p5()
                .text_size(px(13.))
                .text_color(rgb(colors::MUTED_2))
                .child(div().mt(px(3.)).child(icon("source", 13., colors::MUTED_2)))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x_2()
                        .child(div().min_w_0().max_w_full().child(linked_text(
                            SharedString::from(format!("{key}-source{k}")),
                            citation.text.clone(),
                        )))
                        .children(record_links(
                            SharedString::from(format!("{key}-record{k}")),
                            &citation.links,
                        ))
                        .child(confidence_bars(
                            SharedString::from(format!("{key}-conf{k}")),
                            Some(citation.confidence),
                        )),
                )
                .into_any_element()
        })
        .collect()
}

/// An event of the person or of one of their families on the timeline.
fn own_event(
    sheet: &PersonSheet,
    line: &LifeWhat,
    nav: &dyn Fn(Handle) -> Navigate,
    media: Option<&MediaNav>,
    edit: Option<&SheetEdit>,
    search: Option<&dyn Fn(Option<Handle>) -> Navigate>,
) -> gpui::Div {
    let LifeWhat::Own {
        event: index,
        family,
        spouse,
        records,
        ..
    } = line
    else {
        return div();
    };
    let event = &sheet.events[*index];
    let key = format!("ev{index}");
    let mut title = div()
        .flex()
        .flex_wrap()
        .gap_x_1()
        .text_size(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::INK))
        .child(event.type_name.clone());
    if let Some(spouse) = spouse {
        let selector = format!("{key}-spouse");
        title =
            title
                .child(tr("with"))
                .child(
                    div()
                        .debug_selector(move || selector.clone())
                        .child(person_link(
                            SharedString::from(format!("{key}-spouse")),
                            spouse,
                            nav,
                        )),
                );
    }
    if let Some(role) = &event.role {
        title = title.child(
            div()
                .font_weight(FontWeight::NORMAL)
                .text_color(rgb(colors::MUTED_2))
                .child(format!("({role})")),
        );
    }
    let date = if event.date_words.is_empty() {
        event.date.clone()
    } else {
        event.date_words.clone()
    };
    let gregorian = event
        .gregorian
        .as_ref()
        .map(|(calendar, gregorian)| format!("{calendar} · {gregorian}"));
    let when = [Some(date), gregorian, Some(event.place.clone())]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let edit_with = || {
        edit.map(|edit| match family {
            // A family event is edited with its family, as Gramps' EditFamily does.
            Some(family) => (edit.family)(FamilyEdit::Event(family.clone(), event.handle.clone())),
            None => (edit.event)(Some(event.handle.clone())),
        })
    };
    let text = |text: String| {
        div()
            .text_size(px(14.))
            .text_color(rgb(colors::TEXT_2))
            .child(text)
    };
    let images = records
        .iter()
        .filter_map(|r| {
            let nav = media?;
            let path = (nav.thumb)(&sheet.records[*r].line)?;
            let selector = format!("{key}-image{r}");
            Some(
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .role(Role::Button)
                    .aria_label(sheet.records[*r].line.title.clone())
                    .flex_none()
                    .rounded(px(8.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .cursor_pointer()
                    // Its place in `PersonSheet::all_media`, after the person's own.
                    .on_click((nav.open)(sheet.media.len() + r))
                    .child(
                        img(path)
                            .h(px(96.))
                            .max_w(px(190.))
                            .object_fit(ObjectFit::Cover),
                    ),
            )
        })
        .collect::<Vec<_>>();
    div()
        .flex()
        .flex_wrap()
        .items_start()
        .gap_3()
        .child(
            div()
                .flex_1()
                .min_w(px(220.))
                .flex()
                .flex_col()
                .gap_0p5()
                .child(title)
                .when(!when.is_empty(), |d| d.child(text(when)))
                .when(!event.description.is_empty(), |d| {
                    d.child(text(event.description.clone()))
                })
                .children(participants_line(event, &key, nav))
                // The record of an event they only witnessed is not theirs.
                .children(event_sources(
                    &key,
                    event,
                    search.filter(|_| event.role.is_none()),
                )),
        )
        .children(images)
        .when(event.citations.is_empty(), |d| {
            d.children(edit_with().map(|on_click| {
                let selector = format!("{key}-add-source");
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector.clone())
                    .role(Role::Button)
                    .aria_label(tr("+ Record"))
                    .flex_none()
                    .px_3()
                    .py_1()
                    .rounded(px(9.))
                    .border_1()
                    .border_color(rgb(0xd5dadf))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::INK))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(on_click)
                    .child(tr("+ Record"))
            }))
        })
        .children(edit_with().map(|on_click| {
            edit_button(
                SharedString::from(format!("{key}-edit")),
                tr("Edit event"),
                on_click,
            )
        }))
}

/// The panel of a line of history: its dates, what took place near the person, its article, and how to hide it.
fn history_panel(line: &crate::history::HistoryLine, frame: &HistoryFrame) -> gpui::Div {
    let link = line.link.clone();
    div()
        .flex()
        .flex_col()
        .gap_1()
        .pt_2()
        .mt_2()
        .border_t_1()
        .border_color(rgb(0xe6dcc3))
        .text_size(px(13.))
        .text_color(rgb(colors::TEXT_2))
        .child(line.dates.clone())
        .children(line.local.iter().map(|(year, title)| {
            div()
                .flex()
                .gap_2()
                .child(
                    div()
                        .w(px(36.))
                        .flex_none()
                        .text_color(rgb(colors::MUTED_2))
                        .child(year.clone()),
                )
                .child(div().min_w_0().child(title.clone()))
        }))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x_3()
                .pt_1()
                .child(text_action(
                    SharedString::from(format!("history-{}-read", line.id)),
                    tr("Read on Wikipedia ↗"),
                    Box::new(move |_, _, cx: &mut App| cx.open_url(&link)),
                ))
                .child(text_action(
                    SharedString::from(format!("history-{}-hide", line.id)),
                    tr("Hide this event"),
                    (frame.hide)(line.id.clone()),
                )),
        )
}

/// A line of history: what took place in the countries and regions of the person while they lived.
fn history_content(line: &crate::history::HistoryLine, frame: &HistoryFrame) -> impl IntoElement {
    let open = frame.open == Some(line.id.as_str());
    let selector = format!("history-{}", line.id);
    div()
        .px_3()
        .py_1p5()
        .rounded(px(8.))
        .bg(rgb(HISTORY_TINT))
        .flex()
        .flex_col()
        .child(
            div()
                .id(SharedString::from(selector.clone()))
                .debug_selector(move || selector.clone())
                .role(Role::Button)
                .aria_label(line.title.clone())
                .cursor_pointer()
                .flex()
                .flex_col()
                .on_click((frame.open_line)(line.id.clone()))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_baseline()
                        .gap_x_2()
                        .child(
                            div()
                                .text_size(px(14.))
                                .line_height(px(22.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(HISTORY_INK))
                                .child(line.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(colors::MUTED_2))
                                .child(line.scope.clone()),
                        ),
                )
                .children(line.summary.clone().map(|summary| {
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(rgb(colors::TEXT_2))
                        .child(summary)
                })),
        )
        .when(open, |d| d.child(history_panel(line, frame)))
}

/// Under the timeline: what was not searched yet, with the button that asks Wikidata, and where the history shown comes from.
fn history_foot(frame: &HistoryFrame) -> Option<gpui::Div> {
    let data = frame.data?;
    let mut foot = div().flex().flex_col().gap_2().pt_1();
    let mut any = false;
    if let Some((progress, stopping)) = &frame.searching {
        any = true;
        foot = foot.child(
            div()
                .debug_selector(|| "sheet-history-searching".to_owned())
                .px_4()
                .py_3()
                .rounded(px(10.))
                .bg(rgb(HISTORY_TINT))
                .child(crate::tools_view::history_progress(
                    "sheet-history",
                    progress,
                    *stopping,
                    (frame.stop)(),
                )),
        );
    } else if !data.missing_names.is_empty() || (data.asked.is_none() && !data.missing.is_empty()) {
        any = true;
        let what = if data.missing_names.is_empty() {
            tr("The history of the world has not been searched yet.")
        } else {
            tr("The history of %s has not been searched yet.").replace("%s", &data.missing_names)
        };
        foot = foot.child(
            div()
                .debug_selector(|| "sheet-history-ask".to_owned())
                .flex()
                .flex_wrap()
                .items_center()
                .gap_3()
                .px_4()
                .py_3()
                .rounded(px(10.))
                .bg(rgb(HISTORY_TINT))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(260.))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(14.))
                                .text_color(rgb(theme::INK))
                                .child(what),
                        )
                        .child(small_text(tr(
                            "Saga sends Wikidata the code or the name of these places, never the name nor the dates of the person.",
                        ))),
                )
                .child(
                    div()
                        .id("sheet-history-search")
                        .debug_selector(|| "sheet-history-search".to_owned())
                        .role(Role::Button)
                        .flex_none()
                        .px_3()
                        .py_1p5()
                        .rounded_md()
                        .bg(rgb(HISTORY_INK))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::PANEL))
                        .cursor_pointer()
                        .on_click((frame.search)(false))
                        .child(tr("Search the history of these places")),
                ),
        );
    }
    if let Some(error) = &frame.error {
        any = true;
        foot = foot.child(
            small_text(tr("The search stopped: %s").replace("%s", error))
                .debug_selector(|| "sheet-history-error".to_owned()),
        );
    }
    if let Some(asked) = &data.asked
        && frame.searching.is_none()
    {
        any = true;
        let text = if data.known_names.is_empty() {
            tr("History of the world from Wikidata, searched on %(date)s.")
        } else {
            tr("History of %(places)s from Wikidata, searched on %(date)s.")
                .replace("%(places)s", &data.known_names)
        }
        .replace("%(date)s", asked);
        foot = foot.child(
            div()
                .debug_selector(|| "sheet-history-source".to_owned())
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x_2()
                .child(small_text(text))
                .child(text_action(
                    "sheet-history-again",
                    tr("Search again"),
                    (frame.search)(true),
                )),
        );
    }
    any.then_some(foot)
}

/// A line of "Their life": an event of the person or of their family, or one of history.
enum LifeRow<'a> {
    Event(usize, &'a LifeLine),
    History(&'a crate::history::HistoryLine),
}

/// "Their life": the events on a line of time, those of the close family among them when `with_family`, and those of history when it is shown.
fn render_life(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    media: Option<&MediaNav>,
    edit: Option<&SheetEdit>,
    (with_family, toggle_family): (bool, Navigate),
    history: HistoryFrame,
    search: Option<&dyn Fn(Option<Handle>) -> Navigate>,
) -> impl IntoElement {
    let mut actions = vec![
        crate::tools_view::checkbox("sheet-with-family", tr("With their family"), with_family)
            .flex_none()
            .on_click(toggle_family)
            .into_any_element(),
    ];
    let HistoryFrame { shown, toggle, .. } = history;
    let history = HistoryFrame {
        toggle: Box::new(|_, _, _| {}),
        ..history
    };
    actions.push(
        crate::tools_view::checkbox("sheet-with-history", tr("With history"), shown)
            .flex_none()
            .on_click(toggle)
            .into_any_element(),
    );
    if let Some(edit) = edit {
        actions.push(
            text_action("sheet-event-add", tr("+ Event"), (edit.event)(None)).into_any_element(),
        );
    }
    let mut life = part("sheet-life", tr("Their life"), actions);
    let mut lines: Vec<LifeRow> = sheet
        .life
        .iter()
        .enumerate()
        .filter(|(_, line)| with_family || matches!(line.what, LifeWhat::Own { .. }))
        .map(|(index, line)| LifeRow::Event(index, line))
        .collect();
    if lines.is_empty() {
        return life.child(small_text(tr("No event is recorded.")));
    }
    if let Some(data) = history.data.filter(|_| shown) {
        // A line of history goes before the first event that comes after its start; the events without a date stay last.
        for line in &data.lines {
            let at = lines
                .iter()
                .position(|row| match row {
                    LifeRow::Event(_, event) => event.sort == 0 || event.sort > line.sort,
                    LifeRow::History(other) => other.sort > line.sort,
                })
                .unwrap_or(lines.len());
            lines.insert(at, LifeRow::History(line));
        }
    }
    let last = lines.len() - 1;
    let mut list = div().flex().flex_col();
    for (n, row) in lines.into_iter().enumerate() {
        let own =
            matches!(row, LifeRow::Event(_, line) if matches!(line.what, LifeWhat::Own { .. }));
        let past = matches!(row, LifeRow::History(_));
        // The middle of the mark, where the line of time starts and stops.
        let middle = if own { 18. } else { 11. };
        let mark = match &row {
            LifeRow::Event(_, line) => match &line.what {
                LifeWhat::Own { icon: name, .. } => div()
                    .size(px(36.))
                    .rounded_full()
                    .bg(rgb(theme::ACCENT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(name, 18., theme::PANEL)),
                LifeWhat::Relative { .. } => div()
                    .mt(px(5.))
                    .ml(px(12.))
                    .size(px(12.))
                    .rounded_full()
                    .bg(rgb(theme::PANEL))
                    .border_2()
                    .border_color(rgb(0x9aa5a0)),
            },
            LifeRow::History(_) => div()
                .mt(px(6.))
                .ml(px(13.))
                .size(px(10.))
                .rounded(px(2.))
                .bg(rgb(HISTORY_INK)),
        };
        let rail = div()
            .relative()
            .w(px(36.))
            .flex_none()
            .child(
                div()
                    .absolute()
                    .left(px(17.))
                    .w(px(2.))
                    .bg(rgb(colors::RULE))
                    .top(px(if n == 0 { middle } else { 0. }))
                    .map(|d| {
                        if n == last {
                            d.h(px(if n == 0 { 0. } else { middle }))
                        } else {
                            d.bottom_0()
                        }
                    }),
            )
            .child(mark);
        let (selector, year, age, content) = match &row {
            LifeRow::Event(index, line) => {
                let content = match &line.what {
                    what @ LifeWhat::Own { .. } => own_event(sheet, what, nav, media, edit, search)
                        .pt_1()
                        .into_any_element(),
                    LifeWhat::Relative { text, person } => div()
                        .flex()
                        .flex_wrap()
                        .gap_x_1()
                        .text_size(px(14.))
                        .line_height(px(22.))
                        .text_color(rgb(colors::MUTED_2))
                        .child(text.clone())
                        .child(person_link(
                            SharedString::from(format!("life{index}-person")),
                            person,
                            nav,
                        ))
                        .into_any_element(),
                };
                (
                    format!("life{index}"),
                    line.year.clone(),
                    line.age.clone(),
                    content,
                )
            }
            LifeRow::History(line) => (
                format!("life-history-{}", line.id),
                line.years.clone(),
                line.age.clone(),
                history_content(line, &history).into_any_element(),
            ),
        };
        let year_color = match (own, past) {
            (true, _) => theme::INK,
            (_, true) => HISTORY_INK,
            _ => colors::MUTED_2,
        };
        list = list.child(
            div()
                .id(SharedString::from(selector.clone()))
                .debug_selector(move || selector.clone())
                .role(Role::ListItem)
                .flex()
                .gap_4()
                .child(
                    div()
                        .w(px(108.))
                        .flex_none()
                        .flex()
                        .flex_col()
                        .items_end()
                        .whitespace_nowrap()
                        .text_right()
                        .pb_2p5()
                        .when(own, |d| d.pt_1())
                        .child(
                            div()
                                .text_size(px(if own { 16. } else { 14. }))
                                .line_height(px(22.))
                                .when(own, |d| d.font_weight(FontWeight::SEMIBOLD))
                                .text_color(rgb(year_color))
                                .child(year),
                        )
                        .children(age.map(|age| {
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(rgb(colors::MUTED_2))
                                .child(age)
                        })),
                )
                .child(rail)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pb(px(if own { 24. } else { 16. }))
                        .child(content),
                ),
        );
    }
    life = life.child(list);
    if shown {
        life = life.children(history_foot(&history));
    }
    life
}

/// "Their places": the map of the person's places, after Gramps' Geography view of one person (gramps/plugins/view/geoperson.py), with the list of the places and what took place there.
fn render_places(
    sheet: &PersonSheet,
    map: Option<AnyElement>,
    wide: bool,
) -> Option<impl IntoElement> {
    if sheet.place_lines.is_empty() && sheet.places.is_empty() {
        return None;
    }
    let map = map.filter(|_| !sheet.places.is_empty()).map(|map| {
        div()
            .id("sheet-map")
            .debug_selector(|| "sheet-map".to_owned())
            .h(px(300.))
            .when(wide, |d| d.flex_1().min_w_0())
            .flex()
            .rounded(px(10.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(theme::LINE))
            .child(map)
    });
    let mut list = div()
        .id("sheet-places")
        .debug_selector(|| "sheet-places".to_owned())
        .flex()
        .flex_col()
        .when(wide && map.is_some(), |d| {
            d.w(px(280.))
                .flex_none()
                .max_h(px(300.))
                .overflow_y_scroll()
        });
    for (p, place) in sheet.place_lines.iter().enumerate() {
        list = list.child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .py_2()
                .when(p > 0, |d| d.border_t_1().border_color(rgb(0xeceeec)))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::ACCENT))
                        .child(place.title.clone()),
                )
                .children(place.events.iter().map(|(name, kind, year)| {
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_size(px(13.))
                        .text_color(rgb(colors::TEXT_2))
                        .child(icon(name, 14., theme::ACCENT))
                        .child(format!("{kind} {year}"))
                })),
        );
    }
    Some(
        part("sheet-where", tr("Their places"), Vec::new()).child(
            div()
                .flex()
                .gap_6()
                .when(!wide, |d| d.flex_col())
                .children(map)
                .child(list),
        ),
    )
}

/// A relationship without the article the French calculator puts before it, for a list: "le grand-père" is "grand-père" there.
pub fn without_article(relation: &str) -> &str {
    if !crate::i18n::current_language().starts_with("fr") {
        return relation;
    }
    ["le ", "la ", "l'", "l’"]
        .iter()
        .find_map(|article| relation.strip_prefix(article))
        .unwrap_or(relation)
}

/// "Link with the home person": what the person is to them, then everyone from one to the other.
fn render_home_link(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    in_tree: Navigate,
) -> impl IntoElement {
    let section = part(
        "sheet-home-link",
        tr("Link with the home person"),
        vec![text_action("sheet-link-in-tree", tr("Show in the tree"), in_tree).into_any_element()],
    );
    let sentence = || {
        div()
            .flex()
            .flex_wrap()
            .gap_x_1()
            .text_size(px(14.))
            .text_color(rgb(colors::TEXT_2))
    };
    let (relationship, home, side, steps) = match &sheet.home_link {
        HomeLink::NoHome => {
            return section.child(sentence().child(tr("The tree has no home person yet.")));
        }
        HomeLink::Home => {
            return section.child(sentence().child(tr("This is the home person of the tree.")));
        }
        HomeLink::Unrelated(home) => {
            return section.child(
                sentence()
                    .child(tr("No relationship is known with the home person,"))
                    .child(person_link("link-home".into(), home, nav)),
            );
        }
        HomeLink::Related {
            relationship,
            home,
            side,
            steps,
        } => (relationship, home, side, steps),
    };
    let capital = |text: &str| {
        let mut letters = text.chars();
        letters
            .next()
            .map(|first| first.to_uppercase().chain(letters).collect::<String>())
            .unwrap_or_default()
    };
    let last = steps.len().saturating_sub(1);
    let mut list = div().flex().flex_col();
    for (s, step) in steps.iter().enumerate() {
        let end = s == 0 || s == last;
        let selector = format!("link{s}");
        let relation = if s == last {
            tr("Home person of the tree")
        } else if step.common {
            format!(
                "{} · {}",
                capital(without_article(&step.relation)),
                tr("common ancestor")
            )
        } else {
            capital(without_article(&step.relation))
        };
        list = list.child(
            div()
                .debug_selector(move || selector.clone())
                .flex()
                .items_center()
                .gap_3()
                .pl_3()
                .pr_4()
                .rounded(px(8.))
                .when(s == 0, |d| d.bg(rgb(0xecf4f2)))
                .child(
                    div()
                        .relative()
                        .w(px(14.))
                        .min_h(px(40.))
                        .self_stretch()
                        .flex_none()
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .absolute()
                                .left(px(6.))
                                .w(px(2.))
                                .bg(rgb(0xcfd6d2))
                                .top(gpui::relative(if s == 0 { 0.5 } else { 0. }))
                                .bottom(gpui::relative(if s == last { 0.5 } else { 0. })),
                        )
                        .child(
                            div()
                                .relative()
                                .size(px(14.))
                                .rounded_full()
                                .border_2()
                                .border_color(rgb(theme::ACCENT))
                                .bg(rgb(if end { theme::ACCENT } else { theme::PANEL })),
                        ),
                )
                .child(div().flex_1().min_w_0().child(person_row(
                    SharedString::from(format!("link{s}-person")),
                    &step.card,
                    nav,
                )))
                .child(
                    div()
                        .w(gpui::relative(0.3))
                        .text_size(px(13.))
                        .text_color(rgb(colors::TEXT_2))
                        .child(relation),
                )
                .child(
                    div()
                        .w(px(84.))
                        .flex_none()
                        .text_right()
                        .text_size(px(13.))
                        .text_color(rgb(colors::MUTED_2))
                        .children(step.sosa.map(|number| format!("Sosa {number}"))),
                ),
        );
    }
    section
        .child(
            sentence()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(capital(relationship)),
                )
                .child(tr("of the home person,"))
                .child(person_link("link-home".into(), home, nav))
                .children(side.map(|side| {
                    let side = match side {
                        Side::Father => tr("on their father's side"),
                        Side::Mother => tr("on their mother's side"),
                    };
                    format!("({side})")
                })),
        )
        .child(list)
}

fn render_notes(sheet: &PersonSheet, edit: Option<&SheetEdit>) -> Option<impl IntoElement> {
    if sheet.notes.is_empty() && edit.is_none() {
        return None;
    }
    let mut notes = part(
        "sheet-notes",
        gramps("Notes"),
        edit.map(|edit| {
            text_action("sheet-add-note-link", tr("+ Note"), (edit.person)()).into_any_element()
        })
        .into_iter()
        .collect(),
    );
    if sheet.notes.is_empty() {
        notes = notes.child(small_text(tr("No note yet.")));
    }
    for (i, note) in sheet.notes.iter().enumerate() {
        notes = notes.child(
            div()
                .text_size(px(14.))
                .line_height(px(21.))
                .text_color(rgb(colors::TEXT_2))
                .child(linked_text(
                    SharedString::from(format!("sheet-note-{i}")),
                    note.clone(),
                )),
        );
    }
    Some(notes)
}

/// The header's chips: the Sosa number and the generation, or the home person, then the gender and the ID with its copy button.
fn render_badges(sheet: &PersonSheet) -> impl IntoElement {
    let chip = |tinted: bool| {
        div()
            .flex()
            .items_center()
            .gap_1()
            .h(px(26.))
            .px_2p5()
            .rounded(px(7.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .map(|d| {
                if tinted {
                    d.bg(rgb(theme::ACCENT_TINT))
                        .text_color(rgb(colors::CHIP_TEXT))
                } else {
                    d.bg(rgb(0xeff1ee)).text_color(rgb(colors::TEXT_2))
                }
            })
    };
    let mut badges = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .id("sheet-badges")
        .debug_selector(|| "sheet-badges".to_owned());
    if let Some(sosa) = &sheet.sosa {
        badges = badges.child(chip(true).child(format!("Sosa {}", sosa.number)));
        badges = if sosa.number == 1 {
            // The home person, said at once (a Saga addition): Gramps marks it only in its views' Home button.
            badges.child(
                chip(true)
                    .id("sheet-home-tag")
                    .debug_selector(|| "sheet-home-tag".to_owned())
                    .bg(rgb(theme::ACCENT))
                    .text_color(rgb(theme::PANEL))
                    .child("⌂")
                    .child(tr("Home person of the tree")),
            )
        } else {
            badges.child(
                chip(false)
                    .child(tr("Generation %s").replace("%s", &sosa.generation().to_string())),
            )
        };
    }
    let id = sheet.saga_id.clone();
    badges
        .child(chip(false).child(sheet.gender_name.clone()))
        .child(
            chip(false).child(sheet.saga_id.clone()).child(
                div()
                    .id("sheet-copy-id")
                    .debug_selector(|| "sheet-copy-id".to_owned())
                    .role(Role::Button)
                    .aria_label(tr("Copy the ID"))
                    .p_0p5()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::PANEL)))
                    .on_click(move |_, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(id.clone()))
                    })
                    .child(icon("copy", 13., colors::MUTED_2)),
            ),
        )
}

/// The person's photo (`crate::sheet::portrait`), or their initials.
fn render_portrait(sheet: &PersonSheet, media: Option<&MediaNav>) -> impl IntoElement {
    let photo = media.and_then(|media| (media.thumb)(sheet.portrait.as_ref()?));
    let frame = div()
        .w(px(150.))
        .h(px(if photo.is_some() { 216. } else { 150. }))
        .flex_none()
        .rounded(px(10.))
        .overflow_hidden()
        .bg(rgb(0xdfe9e6))
        .flex()
        .items_center()
        .justify_center();
    if let Some(path) = photo {
        // Whole, on the colour of the frame: a face is not cut.
        return frame.child(
            img(path)
                .w(px(150.))
                .h(px(216.))
                .object_fit(ObjectFit::Contain),
        );
    }
    let initials: String = sheet
        .card
        .name
        .split([' ', ','])
        .filter_map(|w| w.chars().next())
        .filter(|c| c.is_alphabetic())
        .take(2)
        .collect();
    frame
        .flex_col()
        .gap_0p5()
        .font_family(fonts::TITLE)
        .text_size(px(42.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::gender_color(sheet.card.gender)))
        .child(initials)
        // The word "Photo" says where it goes.
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::MUTED))
                .child(gramps("Photo")),
        )
}

/// The padlock of a private person, then the person's tags, each in its colour.
fn render_marks(sheet: &PersonSheet, tags: TagMarks) -> impl IntoElement {
    let pill = || {
        div()
            .flex()
            .items_center()
            .gap_1()
            .h(px(26.))
            .px_2p5()
            .rounded(px(13.))
            .border_1()
            .text_size(px(13.))
    };
    div()
        .id("sheet-marks")
        .debug_selector(|| "sheet-marks".to_owned())
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .when(sheet.private, |d| {
            d.child(
                pill()
                    .id("sheet-private")
                    .debug_selector(|| "sheet-private".to_owned())
                    .border_color(rgb(colors::PRIVATE))
                    .text_color(rgb(colors::PRIVATE))
                    .child(icon("lock", 13., colors::PRIVATE))
                    .child(tr("Private")),
            )
        })
        .children(sheet.tags.iter().enumerate().map(|(i, (name, color))| {
            let selector = format!("sheet-tag-{i}");
            pill()
                .id(gpui::ElementId::Name(selector.clone().into()))
                .debug_selector(move || selector.clone())
                .border_color(rgb(color.unwrap_or(theme::LINE)))
                .text_color(rgb(colors::TEXT_2))
                .when_some(*color, |d, color| {
                    d.child(div().size(px(8.)).rounded_full().bg(rgb(color)))
                })
                .child(name.clone())
        }))
        .children(tags.elements("sheet"))
}

/// The person's attributes, a line each: the type, the value, and whether a source backs it. `None` without attributes.
fn render_attributes(sheet: &PersonSheet) -> Option<Stateful<gpui::Div>> {
    if sheet.attributes.is_empty() {
        return None;
    }
    let mut attributes = part("sheet-attributes", gramps("Attributes"), Vec::new());
    for line in &sheet.attributes {
        attributes = attributes.child(
            div()
                .flex()
                .gap_4()
                .py_1p5()
                .border_b_1()
                .border_color(rgb(colors::RULE))
                .text_size(px(15.))
                .child(
                    div()
                        .w(px(220.))
                        .flex_none()
                        .text_color(rgb(theme::MUTED))
                        .child(line.kind.clone()),
                )
                .child(div().flex_1().min_w_0().child(line.value.clone()))
                .when(line.sourced, |d| {
                    d.child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(theme::MUTED))
                            .child(tr("sourced")),
                    )
                }),
        );
    }
    Some(attributes)
}

/// Who the person is: their names, the surname in capitals on its line, their chips, their birth, their death and their occupations.
fn render_identity(sheet: &PersonSheet, tags: TagMarks) -> impl IntoElement {
    let name = |text: String| {
        div()
            .font_family(fonts::TITLE)
            .text_size(px(32.))
            .line_height(px(40.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme::INK))
            .child(text)
    };
    let fact = |name: &str, text: String| {
        div()
            .flex()
            .items_start()
            .gap_2p5()
            .text_size(px(15.))
            .line_height(px(22.))
            .text_color(rgb(colors::TEXT_2))
            .child(div().mt(px(3.)).child(icon(name, 16., theme::ACCENT)))
            .child(div().flex_1().min_w_0().child(text))
    };
    let surname = [sheet.surnames.to_uppercase(), sheet.suffix.clone()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let nameless = sheet.given.is_empty() && surname.is_empty();
    div()
        .flex()
        .flex_col()
        .gap_1p5()
        .when(!sheet.title.is_empty(), |d| {
            d.child(
                div()
                    .id("sheet-title")
                    .debug_selector(|| "sheet-title".to_owned())
                    .text_size(px(15.))
                    .text_color(rgb(theme::MUTED))
                    .child(sheet.title.clone()),
            )
        })
        .child(
            div()
                .id("sheet-name")
                .debug_selector(|| "sheet-name".to_owned())
                .role(Role::Heading)
                .when(!sheet.given.is_empty(), |d| {
                    d.child(name(sheet.given.clone()))
                })
                .when(!surname.is_empty(), |d| d.child(name(surname)))
                .when(nameless, |d| d.child(name(sheet.card.name.clone()))),
        )
        .when(!sheet.nick.is_empty(), |d| {
            d.child(
                div()
                    .id("sheet-nick")
                    .debug_selector(|| "sheet-nick".to_owned())
                    .text_size(px(16.))
                    .text_color(rgb(colors::TEXT_2))
                    .child(tr("known as “%s”").replace("%s", &sheet.nick)),
            )
        })
        .child(div().my_1().child(render_badges(sheet)))
        .when(
            sheet.private || !sheet.tags.is_empty() || tags.add.is_some(),
            |d| d.child(render_marks(sheet, tags)),
        )
        .children(sheet.birth_text.clone().map(|text| fact("birth", text)))
        .children(sheet.death_text.clone().map(|text| fact("death", text)))
        .when(!sheet.occupations.is_empty(), |d| {
            d.child(fact("person", sheet.occupations.join(", ")))
        })
}

/// The light of the civil status, under the buttons: how much of it is sourced, then each of its events.
fn render_civil_status(sheet: &PersonSheet) -> impl IntoElement {
    let sourcing = sheet.sourcing;
    let dot = |color: u32, size: f32| {
        div()
            .size(px(size))
            .flex_none()
            .rounded_full()
            .bg(rgb(color))
    };
    let cited = sheet
        .vitals
        .iter()
        .filter(|v| !v.event.citations.is_empty())
        .count();
    let mut card = div()
        .id("civil-status")
        .debug_selector(|| "civil-status".to_owned())
        .role(Role::Status)
        .aria_label(sourcing_label(sourcing))
        .w_full()
        .flex()
        .flex_col()
        .gap_1p5()
        .p_3()
        .rounded(px(10.))
        .bg(rgb(colors::SUBTLE))
        .border_1()
        .border_color(rgb(theme::LINE))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(dot(sourcing_color(sourcing), 12.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(match sourcing {
                            Sourcing::Complete => tr("Civil status sourced"),
                            Sourcing::Partial => tr("Civil status partial"),
                            Sourcing::None => tr("Civil status unsourced"),
                        }),
                )
                .when(!sheet.vitals.is_empty(), |d| {
                    d.child(
                        small_text(
                            tr("%(cited)d/%(total)d sourced")
                                .replace("%(cited)d", &cited.to_string())
                                .replace("%(total)d", &sheet.vitals.len().to_string()),
                        )
                        .flex_none(),
                    )
                }),
        );
    if sheet.vitals.is_empty() {
        return card.child(small_text(tr("No birth or death is recorded.")));
    }
    card = card.child(div().h(px(1.)).bg(rgb(colors::RULE)));
    for (i, vital) in sheet.vitals.iter().enumerate() {
        let sourced = !vital.event.citations.is_empty();
        let (text, color, dot_color) = if sourced {
            (tr("With a source"), colors::TEXT_2, theme::ACCENT)
        } else {
            (tr("To be researched"), colors::NONE_TEXT, colors::NONE)
        };
        card = card.child(
            div()
                .debug_selector(move || format!("vital{i}"))
                .flex()
                .items_center()
                .gap_2()
                .text_size(px(13.))
                .text_color(rgb(colors::TEXT_2))
                .child(icon(vital.icon, 14., colors::MUTED_2))
                .child(div().flex_1().min_w_0().child(vital.kind.clone()))
                .child(div().text_color(rgb(color)).child(text))
                .child(dot(dot_color, 8.)),
        );
    }
    card
}

/// The buttons of the page: "Edit", "Add…" with its menu, and "•••" with the rest.
fn render_actions(
    sheet: &PersonSheet,
    frame: &mut SheetFrame<'_>,
    edit: Option<&SheetEdit>,
) -> impl IntoElement {
    let mut buttons = div().flex().items_center().justify_end().gap_2();
    if let Some(edit) = edit {
        buttons = buttons
            .child(
                header_button("sheet-edit-person", false)
                    .aria_label(tr("Edit Person…"))
                    .on_click((edit.person)())
                    .child(icon("edit", 14., theme::ACCENT))
                    .child(saga_usecases::i18n::word_in(
                        &crate::i18n::current_language(),
                        "Edit|button",
                    )),
            )
            .child(
                div()
                    .relative()
                    .child(
                        header_button("sheet-add", true)
                            .aria_label(tr("Add…"))
                            .on_click((edit.toggle_add)())
                            .child(tr("Add…")),
                    )
                    .when(edit.add_open, |d| d.child(render_add_menu(edit))),
            );
    }
    if frame.locked {
        let closed = |id: &'static str, text: String| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(tr("%s (locked)").replace("%s", &text))
                .flex()
                .items_center()
                .gap_1p5()
                .px_4()
                .py_1p5()
                .rounded(px(10.))
                .border_1()
                .border_color(rgb(0xd5dadf))
                .bg(rgb(theme::BG))
                .text_size(px(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::MUTED))
                .child(icon("lock", 14., theme::MUTED))
                .child(text)
        };
        let edit = saga_usecases::i18n::word_in(&crate::i18n::current_language(), "Edit|button");
        buttons = buttons
            .child(closed("sheet-edit-locked", edit.to_string()))
            .child(closed("sheet-add-locked", tr("Add…")));
    }
    let menu = frame.more.take();
    buttons.child(
        div()
            .relative()
            .child(
                header_button("sheet-more", false)
                    .aria_label(tr("Other actions"))
                    .on_click((frame.toggle_more)())
                    .child("•••"),
            )
            .children(menu.map(|close| render_more_menu(sheet, frame, edit, close))),
    )
}

/// The frame of the menus of the header, under their button.
fn header_menu(id: &'static str, close: MouseDownOut, items: Vec<AnyElement>) -> impl IntoElement {
    let menu = div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .occlude()
        .role(Role::Menu)
        .w(px(300.))
        .p_1p5()
        .flex()
        .flex_col()
        .rounded(px(12.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::LINE))
        .shadow_lg()
        .on_mouse_down_out(close)
        .children(items);
    div().absolute().top_full().right_0().child(
        deferred(
            anchored()
                .anchor(gpui::Anchor::TopRight)
                .snap_to_window()
                .child(div().mt_1().child(menu)),
        )
        .with_priority(1),
    )
}

/// The menu "•••": the tree, the reports, the relationship with someone, the search on other sites, the home person, the merge, then the deletion, apart and in red. A tree open for reading only offers the first four.
fn render_more_menu(
    sheet: &PersonSheet,
    frame: &SheetFrame,
    edit: Option<&SheetEdit>,
    close: MouseDownOut,
) -> impl IntoElement {
    let item = |id: &'static str, text: String, color: u32, on_click: Navigate| {
        div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .role(Role::MenuItem)
            .aria_label(text.clone())
            .px_4()
            .py_2()
            .rounded(px(8.))
            .text_size(px(14.))
            .text_color(rgb(color))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .on_click(on_click)
            .child(text)
            .into_any_element()
    };
    let mut items = vec![
        item(
            "sheet-in-tree",
            tr("Show in the tree"),
            theme::INK,
            (frame.in_tree)(),
        ),
        item(
            "sheet-reports",
            tr("Reports"),
            theme::INK,
            (frame.reports)(),
        ),
        item(
            "sheet-relationship",
            tr("Relationship with…"),
            theme::INK,
            (frame.relationship)(),
        ),
    ];
    if let Some(search) = frame.search {
        items.push(item(
            "sheet-web-search",
            tr("Search on other sites…"),
            theme::INK,
            search(None),
        ));
    }
    if let Some(edit) = edit {
        if sheet.home_link != HomeLink::Home {
            items.push(item(
                "sheet-set-home",
                crate::shell::menu_label("Set _Home Person"),
                theme::INK,
                (edit.set_home)(),
            ));
        }
        items.push(item(
            "sheet-merge-person",
            tr("Merge with…"),
            theme::INK,
            (edit.merge)(),
        ));
        items.push(
            div()
                .my_1()
                .h(px(1.))
                .bg(rgb(colors::RULE))
                .into_any_element(),
        );
        // Delete, also in Edit > Delete Person… (a Saga addition on the sheet): Gramps asks first (`delete_person_question`).
        items.push(item(
            "sheet-delete-person",
            tr("Delete Person…"),
            theme::DANGER,
            (edit.delete)(),
        ));
    }
    header_menu("sheet-more-menu", close, items)
}

/// The menu of "Add…": what can be added to the person, each with a line saying what it is.
fn render_add_menu(edit: &SheetEdit) -> impl IntoElement {
    let item = |id: &'static str, title: String, detail: String, on_click: Navigate| {
        div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .role(Role::MenuItem)
            .aria_label(title.clone())
            .flex()
            .flex_col()
            .px_4()
            .py_2()
            .rounded(px(8.))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .on_click(on_click)
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::INK))
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(theme::MUTED))
                    .child(detail),
            )
            .into_any_element()
    };
    let items = vec![
        item(
            "sheet-add-event",
            tr("Event"),
            tr("birth, occupation, census…"),
            (edit.event)(None),
        ),
        item(
            "sheet-add-union",
            tr("Union"),
            tr("marriage, spouse, children"),
            (edit.family)(FamilyEdit::Spouse),
        ),
        item(
            "sheet-add-parents",
            tr("Parents"),
            tr("father, mother, siblings"),
            (edit.family)(FamilyEdit::Parents),
        ),
        item(
            "sheet-menu-association",
            tr("Association"),
            tr("godparent, witness, friend…"),
            (edit.association)(None),
        ),
        item(
            "sheet-add-note",
            gramps("Note"),
            tr("research note"),
            (edit.person)(),
        ),
    ];
    header_menu("sheet-add-menu", (edit.close_add)(), items)
}

/// The content width from which the sheet has two columns: the families side by side, the places beside their map, the light at the right of the name; under it, they go one below the other.
pub const TWO_COLUMNS: f32 = 920.;

/// The sheet; `nav` opens a person's sheet, `family_nav` a family's view.
pub fn render(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    family_nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
    media: Option<&MediaNav>,
    mut frame: SheetFrame,
) -> AnyElement {
    let wide = frame.width >= TWO_COLUMNS;
    let actions = render_actions(sheet, &mut frame, edit).into_any_element();
    let link_in_tree = (frame.in_tree)();
    let SheetFrame {
        name_form,
        tags,
        association_form,
        map,
        with_family,
        toggle_family,
        history,
        search,
        scroll,
        associations,
        ..
    } = frame;
    let identity = div()
        .flex()
        .gap_x_7()
        .gap_y_5()
        .when(!wide, |d| d.flex_col())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .gap_7()
                .child(render_portrait(sheet, media))
                .child(div().flex_1().min_w_0().child(render_identity(sheet, tags))),
        )
        .child(
            div()
                .when(wide, |d| d.w(px(280.)).flex_none())
                .flex()
                .flex_col()
                .gap_4()
                .child(actions)
                .child(render_civil_status(sheet)),
        );
    div()
        .id("sheet")
        .role(Role::Main)
        .aria_label(sheet.card.name.clone())
        .flex_1()
        .h_full()
        .min_w_0()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .flex()
        .flex_col()
        .px_7()
        .py_5()
        .child(
            div()
                .debug_selector(|| "sheet-page".to_owned())
                .flex_none()
                .flex()
                .flex_col()
                .gap_9()
                .px_8()
                .pt_7()
                .pb_9()
                .rounded(px(14.))
                .bg(rgb(theme::PANEL))
                .child(identity.pb_8().border_b_1().border_color(rgb(colors::RULE)))
                .child(render_families(sheet, nav, family_nav, edit, wide))
                .children(render_attributes(sheet))
                .child(render_life(
                    sheet,
                    nav,
                    media,
                    edit,
                    (with_family, toggle_family),
                    history,
                    search,
                ))
                .children(render_places(sheet, map, wide))
                .children(render_media(sheet, media, edit))
                .child(render_home_link(sheet, nav, link_in_tree))
                .child(render_names(sheet, edit, name_form))
                .children(
                    render_associations(sheet, nav, edit, association_form).map(|part| {
                        let drawn = associations.clone();
                        part.relative().child(
                            canvas(move |bounds, _, _| drawn.set(bounds), |_, _, _, _| {})
                                .absolute()
                                .size_full(),
                        )
                    }),
                )
                .children(render_notes(sheet, edit)),
        )
        .into_any_element()
}
