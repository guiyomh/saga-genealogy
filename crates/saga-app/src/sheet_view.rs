//! The person sheet of the D1 mockup, drawn: a header (name, ID, Sosa number, relationship to the home person, civil status), one scrolling page (names, civil status, events, associations, media) and, on the right, the families and the notes. Every person on it is a link to their sheet.
//!
//! Read only in batch 2: the add and edit controls of the mockup come with editing, in batch 4.

use std::path::PathBuf;

use gpui::{
    AnyElement, App, ClickEvent, FontWeight, ObjectFit, Role, SharedString, Stateful, Window, div,
    img, prelude::*, px, rgb,
};
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
use crate::sheet::{CitationLine, EventLine, MediaLine, PersonCard, PersonSheet, Sourcing};
use crate::{fonts, theme};

/// What a click on a person does: open their sheet.
pub type Navigate = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The media of a sheet or family: the cached thumbnail of a line (`crate::thumbnails`), and what a click on the line at an index does (open the document view, D5).
pub struct MediaNav<'a> {
    pub thumb: &'a dyn Fn(&MediaLine) -> Option<PathBuf>,
    pub open: &'a dyn Fn(usize) -> Navigate,
}

/// A media thumbnail: the cached picture, cropped to the reference's region, or a blank card while it is being made or when there is none.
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
            .child(img(path).size_full().object_fit(ObjectFit::Cover))
            .into_any_element(),
        None => frame.into_any_element(),
    }
}

/// Colours of D1 that the other screens do not use.
pub(crate) mod colors {
    pub const SUBTLE: u32 = 0xf7f8f6;
    pub const RULE: u32 = 0xe3e6e2;
    pub const TEXT_2: u32 = 0x3d474f;
    pub const MUTED_2: u32 = 0x5d6670;
    pub const PARTIAL: u32 = 0xd39b3a;
    pub const NONE: u32 = 0xc2410c;
    pub const NONE_TEXT: u32 = 0x9a3412;
    pub const CHIP_BORDER: u32 = 0xb7d6cf;
    pub const CHIP_TEXT: u32 = 0x0b4f49;
    pub const BAR_OFF: u32 = 0xe3e6e2;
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

pub(crate) fn section_title(text: String) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_3()
        .mb_2()
        .child(
            div()
                .font_family(fonts::TITLE)
                .text_size(px(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(text),
        )
        .child(div().flex_1().h(px(1.)).bg(rgb(colors::RULE)))
}

pub(crate) fn section(id: &'static str, title: String) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .role(Role::Region)
        .aria_label(title.clone())
        .flex()
        .flex_col()
        .gap_2()
        .child(section_title(title))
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
        .child(confidence_bars(id, best))
        .child(div().flex_1().min_w_0().child(text))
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

fn render_names(sheet: &PersonSheet) -> impl IntoElement {
    let mut names = section("sheet-names", tr("Names"));
    for name in &sheet.names {
        names = names.child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .py_1()
                .border_b_1()
                .border_color(rgb(0xeceeec))
                .child(div().w(px(150.)).child(caption(name.type_name.clone())))
                .child(
                    div()
                        .text_size(px(14.))
                        .text_color(rgb(theme::INK))
                        .when(name.primary, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .child(name.name.clone()),
                ),
        );
    }
    names
}

fn render_vitals(sheet: &PersonSheet) -> impl IntoElement {
    let mut vitals = section("sheet-vitals", tr("Civil status"));
    if sheet.vitals.is_empty() {
        vitals = vitals.child(
            div()
                .text_size(px(14.))
                .text_color(rgb(theme::MUTED))
                .child(tr("No birth or death is recorded.")),
        );
    }
    for (i, vital) in sheet.vitals.iter().enumerate() {
        let event = &vital.event;
        vitals = vitals.child(
            div()
                .flex()
                .gap_5()
                .p_3()
                .rounded(px(12.))
                .bg(rgb(colors::SUBTLE))
                .child(
                    div()
                        .w(px(180.))
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(caption(vital.kind.clone()))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::INK))
                                .child(event.date.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(colors::TEXT_2))
                                .child(event.place.clone()),
                        ),
                )
                .child(div().flex_1().min_w_0().pt_0p5().child(citations_line(
                    SharedString::from(format!("vital{i}-conf")),
                    &event.citations,
                ))),
        );
    }
    vitals
}

/// The editing actions of the sheet, when the tree can be changed: open the D7 editor on an event (or a new one), open the person editor.
pub struct SheetEdit<'a> {
    pub event: &'a dyn Fn(Option<Handle>) -> Navigate,
    pub person: &'a dyn Fn() -> Navigate,
    /// Open the family editor on a family, or on a new one: with the person as child (`add_parents`), or as spouse (`add_spouse`).
    pub family: &'a dyn Fn(FamilyEdit) -> Navigate,
    /// "Merge with…": the search for the other person, then the merge (D11).
    pub merge: &'a dyn Fn() -> Navigate,
}

/// What the family editor opens on, from the sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FamilyEdit {
    Family(Handle),
    Parents,
    Spouse,
    /// The Reorder Relationships dialog.
    Reorder,
}

fn edit_button(id: SharedString, label: String, on_click: Navigate) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex_none()
        .px_2()
        .rounded_md()
        .text_size(px(13.))
        .text_color(rgb(theme::ACCENT))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .on_click(on_click)
        .child("✎")
}

fn render_events(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
) -> impl IntoElement {
    let mut events = section("sheet-events", gramps("Events"));
    for (i, event) in sheet.events.iter().enumerate() {
        let key = format!("ev{i}");
        let mut title = div().flex().flex_wrap().gap_x_1().text_size(px(15.)).child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(event.type_name.clone()),
        );
        if !event.place.is_empty() {
            title = title.child(
                div()
                    .text_color(rgb(colors::TEXT_2))
                    .child(format!("· {}", event.place)),
            );
        }
        if let Some(role) = &event.role {
            title = title.child(
                div()
                    .text_color(rgb(colors::MUTED_2))
                    .child(format!("({role})")),
            );
        }
        events = events.child(
            div()
                .id(SharedString::from(key.clone()))
                .role(Role::ListItem)
                .flex()
                .gap_5()
                .px_4()
                .py_3()
                .rounded(px(12.))
                .hover(|d| d.bg(rgb(colors::SUBTLE)))
                .child(
                    div()
                        .w(px(120.))
                        .flex_none()
                        .text_right()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(event.date.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(title)
                        .when(!event.description.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(colors::TEXT_2))
                                    .child(event.description.clone()),
                            )
                        })
                        .children(participants_line(event, &key, nav))
                        .child(citations_line(
                            SharedString::from(format!("{key}-conf")),
                            &event.citations,
                        )),
                )
                .children(edit.map(|edit| {
                    edit_button(
                        SharedString::from(format!("{key}-edit")),
                        tr("Edit event"),
                        (edit.event)(Some(event.handle.clone())),
                    )
                })),
        );
    }
    if let Some(edit) = edit {
        events = events.child(
            div()
                .id("sheet-event-add")
                .role(Role::Button)
                .aria_label(tr("Add an event…"))
                .px_4()
                .py_2()
                .text_size(px(14.))
                .text_color(rgb(theme::ACCENT))
                .cursor_pointer()
                .hover(|d| d.underline())
                .on_click((edit.event)(None))
                .child(tr("Add an event…")),
        );
    }
    events
}

fn render_associations(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
) -> Option<impl IntoElement> {
    if sheet.associations.is_empty() {
        return None;
    }
    let mut associations = section("sheet-associations", tr("Associations"));
    for (i, association) in sheet.associations.iter().enumerate() {
        associations = associations.child(
            div()
                .flex()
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
                )),
        );
    }
    Some(associations)
}

fn render_media(sheet: &PersonSheet, nav: Option<&MediaNav>) -> Option<impl IntoElement> {
    if sheet.media.is_empty() {
        return None;
    }
    let mut media = section("sheet-media", tr("Photos and documents"));
    let mut grid = div().flex().flex_wrap().gap_4();
    for (index, item) in sheet.media.iter().enumerate() {
        let thumb = nav.and_then(|nav| (nav.thumb)(item));
        let mut card = div()
            .id(SharedString::from(format!("sheet-media-{index}")))
            .role(Role::Button)
            .aria_label(item.title.clone())
            .w(px(220.))
            .flex()
            .flex_col()
            .gap_1()
            .child(thumbnail(thumb, 220., 120.))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::INK))
                    .child(item.title.clone()),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(colors::MUTED_2))
                    .child(item.path.clone()),
            );
        if let Some(nav) = nav {
            card = card.cursor_pointer().on_click((nav.open)(index));
        }
        grid = grid.child(card);
    }
    media = media.child(grid);
    Some(media)
}

fn render_families(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    family_nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
) -> impl IntoElement {
    let mut panel = div()
        .id("sheet-families")
        .role(Role::Complementary)
        .aria_label(gramps("Families"))
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded(px(14.))
        .bg(rgb(theme::PANEL))
        .child(caption(gramps("Families")));
    for (f, family) in sheet.parents.iter().enumerate() {
        let mut cards = div().flex().gap_2();
        for (p, parent) in [&family.father, &family.mother].into_iter().enumerate() {
            if let Some(parent) = parent {
                cards = cards.child(person_card(
                    SharedString::from(format!("par{f}-{p}")),
                    parent,
                    true,
                    nav,
                ));
            }
        }
        let mut siblings = div()
            .flex()
            .flex_wrap()
            .gap_x_1()
            .text_size(px(12.))
            .text_color(rgb(colors::TEXT_2));
        if !family.marriage.is_empty() {
            siblings = siblings.child(format!("⚭ {}", family.marriage));
        }
        if !family.siblings.is_empty() {
            siblings = siblings.child(format!("· {}", tr("siblings:")));
            for (s, sibling) in family.siblings.iter().enumerate() {
                siblings = siblings.child(person_link(
                    SharedString::from(format!("sib{f}-{s}")),
                    sibling,
                    nav,
                ));
            }
        }
        panel = panel.child(
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(colors::MUTED_2))
                                .child(tr("Parents")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .child(family_link(
                                    SharedString::from(format!("parfam{f}")),
                                    &family.handle,
                                    family_nav,
                                ))
                                .children(edit.map(|edit| {
                                    edit_button(
                                        SharedString::from(format!("parfam{f}-edit")),
                                        tr("Edit Family"),
                                        (edit.family)(FamilyEdit::Family(family.handle.clone())),
                                    )
                                })),
                        ),
                )
                .child(cards)
                .child(siblings),
        );
    }
    for (u, union) in sheet.unions.iter().enumerate() {
        let mut block = div()
            .flex()
            .flex_col()
            .gap_1p5()
            .pt_3()
            .border_t_1()
            .border_color(rgb(0xeceeec))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .px_2()
                            .rounded(px(6.))
                            .bg(rgb(theme::ACCENT_TINT))
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(colors::CHIP_TEXT))
                            .child(tr("Union %d").replace("%d", &(u + 1).to_string())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(rgb(colors::MUTED_2))
                            .child(union.relationship.clone()),
                    )
                    .child(family_link(
                        SharedString::from(format!("unionfam{u}")),
                        &union.handle,
                        family_nav,
                    ))
                    .children(edit.map(|edit| {
                        edit_button(
                            SharedString::from(format!("unionfam{u}-edit")),
                            tr("Edit Family"),
                            (edit.family)(FamilyEdit::Family(union.handle.clone())),
                        )
                    })),
            );
        if let Some(spouse) = &union.spouse {
            block = block.child(person_card(
                SharedString::from(format!("sp{u}")),
                spouse,
                false,
                nav,
            ));
        }
        if !union.marriage.is_empty() {
            block = block.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(colors::TEXT_2))
                    .child(format!("⚭ {}", union.marriage)),
            );
        }
        let mut kids = div()
            .ml_3()
            .pl_2()
            .border_l_2()
            .border_color(rgb(0xcfd6d2))
            .flex()
            .flex_col();
        for (k, child) in union.children.iter().enumerate() {
            kids = kids.child(
                div()
                    .id(SharedString::from(format!("kid{u}-{k}")))
                    .role(Role::Link)
                    .aria_label(format!("{} {}", child.name, child.years))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_0p5()
                    .rounded(px(7.))
                    .text_size(px(13.))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(nav(child.handle.clone()))
                    .child(
                        div()
                            .size(px(7.))
                            .rounded_full()
                            .bg(rgb(theme::gender_color(child.gender))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_color(rgb(theme::INK))
                            .child(child.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(colors::MUTED_2))
                            .child(child.years.clone()),
                    ),
            );
        }
        panel = panel.child(block.when(!union.children.is_empty(), |d| d.child(kids)));
    }
    if sheet.parents.is_empty() && sheet.unions.is_empty() {
        panel = panel.child(
            div()
                .text_size(px(13.))
                .text_color(rgb(theme::MUTED))
                .child(tr("No family is recorded.")),
        );
    }
    if let Some(edit) = edit {
        let action = |id: &'static str, text: String, what: FamilyEdit| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(text.clone())
                .text_size(px(13.))
                .text_color(rgb(theme::ACCENT))
                .cursor_pointer()
                .hover(|d| d.underline())
                .on_click((edit.family)(what))
                .child(text)
        };
        panel = panel.child(
            div()
                .flex()
                .gap_4()
                .pt_2()
                .child(action(
                    "sheet-add-parents",
                    tr("Add parents…"),
                    FamilyEdit::Parents,
                ))
                .child(action(
                    "sheet-add-spouse",
                    tr("Add a spouse…"),
                    FamilyEdit::Spouse,
                ))
                .when(sheet.parents.len() > 1 || sheet.unions.len() > 1, |d| {
                    d.child(action("sheet-reorder", tr("Reorder…"), FamilyEdit::Reorder))
                }),
        );
    }
    panel
}

fn render_notes(sheet: &PersonSheet) -> Option<impl IntoElement> {
    if sheet.notes.is_empty() {
        return None;
    }
    let mut notes = div()
        .id("sheet-notes")
        .role(Role::Complementary)
        .aria_label(gramps("Notes"))
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded(px(14.))
        .bg(rgb(theme::PANEL))
        .child(caption(gramps("Notes")));
    for note in &sheet.notes {
        notes = notes.child(
            div()
                .text_size(px(14.))
                .line_height(px(21.))
                .text_color(rgb(colors::TEXT_2))
                .child(note.clone()),
        );
    }
    Some(notes)
}

fn render_header(sheet: &PersonSheet, nav: &dyn Fn(Handle) -> Navigate) -> impl IntoElement {
    let chip = || {
        div()
            .flex()
            .items_center()
            .gap_1p5()
            .px_2p5()
            .py_0p5()
            .rounded(px(8.))
            .border_1()
            .text_size(px(14.))
    };
    let mut badges = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_3()
        .mt_1()
        .child(
            chip()
                .bg(rgb(theme::ACCENT_TINT))
                .border_color(rgb(colors::CHIP_BORDER))
                .text_color(rgb(colors::CHIP_TEXT))
                .child(
                    div()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("ID"),
                )
                .child(sheet.gramps_id.clone()),
        );
    if let Some(sosa) = &sheet.sosa {
        let mut badge = chip()
            .bg(rgb(theme::PANEL))
            .border_color(rgb(theme::LINE))
            .text_color(rgb(colors::TEXT_2))
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(colors::CHIP_TEXT))
                    .child("SOSA"),
            )
            .child(
                div()
                    .text_color(rgb(theme::INK))
                    .child(sosa.number.to_string()),
            );
        if sosa.number > 1 {
            badge = badge
                .child(tr("of"))
                .child(person_link("sosa-of".into(), &sosa.of, nav));
        } else {
            badge = badge.child(tr("home person"));
        }
        badges = badges.child(badge);
    }
    if let Some((relationship, of)) = &sheet.relationship {
        badges = badges.child(
            div()
                .flex()
                .gap_1()
                .text_size(px(14.))
                .text_color(rgb(colors::TEXT_2))
                .child(relationship.clone())
                .child(tr("of"))
                .child(person_link("relationship-of".into(), of, nav)),
        );
    }
    let sourcing = sheet.sourcing;
    badges = badges.child(
        chip()
            .id("civil-status")
            .role(Role::Status)
            .aria_label(sourcing_label(sourcing))
            .bg(rgb(theme::PANEL))
            .border_color(rgb(theme::LINE))
            .text_color(rgb(sourcing_color(sourcing)))
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Civil status").to_uppercase()),
            )
            .child(
                div()
                    .size(px(10.))
                    .flex_none()
                    .rounded_full()
                    .bg(rgb(sourcing_color(sourcing))),
            )
            .child(match sourcing {
                Sourcing::Complete => tr("complete"),
                Sourcing::Partial => tr("partial"),
                Sourcing::None => tr("no source"),
            }),
    );
    let initials: String = sheet
        .card
        .name
        .split([' ', ','])
        .filter_map(|w| w.chars().next())
        .filter(|c| c.is_alphabetic())
        .take(2)
        .collect();
    div()
        .flex()
        .items_center()
        .gap_5()
        .child(
            div()
                .size(px(88.))
                .flex_none()
                .rounded(px(18.))
                .bg(rgb(0xdfe9e6))
                .flex()
                .items_center()
                .justify_center()
                .font_family(fonts::TITLE)
                .text_size(px(30.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::gender_color(sheet.card.gender)))
                .child(initials),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .id("sheet-name")
                        .role(Role::Heading)
                        .font_family(fonts::TITLE)
                        .text_size(px(34.))
                        .line_height(px(38.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(sheet.card.name.clone()),
                )
                .child(
                    div()
                        .text_size(px(15.))
                        .text_color(rgb(colors::TEXT_2))
                        .child(
                            [sheet.gender_name.clone(), sheet.card.years.clone()]
                                .into_iter()
                                .filter(|s| !s.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · "),
                        ),
                )
                .child(badges),
        )
}

/// The whole sheet: header, page and side column.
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

/// The sheet; `nav` opens a person's sheet, `family_nav` a family's view.
pub fn render(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    family_nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
    media: Option<&MediaNav>,
) -> AnyElement {
    div()
        .id("sheet")
        .role(Role::Main)
        .aria_label(sheet.card.name.clone())
        .flex_1()
        .h_full()
        .min_w_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_4()
        .px_7()
        .py_5()
        .child(
            div()
                .flex()
                .items_start()
                .child(div().flex_1().min_w_0().child(render_header(sheet, nav)))
                .children(edit.map(|edit| {
                    div()
                        .id("sheet-merge-person")
                        .debug_selector(|| "sheet-merge-person".to_owned())
                        .role(Role::Button)
                        .aria_label(tr("Merge with…"))
                        .flex_none()
                        .px_2()
                        .rounded_md()
                        .text_size(px(13.))
                        .text_color(rgb(theme::ACCENT))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click((edit.merge)())
                        .child(tr("Merge with…"))
                }))
                .children(edit.map(|edit| {
                    edit_button(
                        "sheet-edit-person".into(),
                        tr("Edit Person…"),
                        (edit.person)(),
                    )
                })),
        )
        .child(
            div()
                .flex()
                .gap_5()
                .items_start()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_9()
                        .px_8()
                        .pt_7()
                        .pb_9()
                        .rounded(px(14.))
                        .bg(rgb(theme::PANEL))
                        .child(render_names(sheet))
                        .child(render_vitals(sheet))
                        .child(render_events(sheet, nav, edit))
                        .children(render_associations(sheet, nav))
                        .children(render_media(sheet, media)),
                )
                .child(
                    div()
                        .w(px(380.))
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap_5()
                        .child(render_families(sheet, nav, family_nav, edit))
                        .children(render_notes(sheet)),
                ),
        )
        .into_any_element()
}
