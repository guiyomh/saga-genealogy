//! The person sheet of the D1 mockup, drawn: a header (name, ID, Sosa number, relationship to the home person, civil status), one scrolling page (names, civil status, events, associations, media) and, on the right, the families and the notes. Every person on it is a link to their sheet.
//!
//! Read only in batch 2: the add and edit controls of the mockup come with editing, in batch 4.

use std::path::PathBuf;

use gpui::{
    AnyElement, App, ClickEvent, FontWeight, ObjectFit, Role, SharedString, Stateful, Window,
    anchored, deferred, div, img, prelude::*, px, rgb, svg,
};
use saga_model::baseobj::Handle;

use crate::i18n::{gramps, tr};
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
        .debug_selector(move || id.to_owned())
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

/// The names, as D1 lists them: the type, the name, then its date and where it appears; each has its edit button, and "+ Name" adds one. `form` is the open name form (`crate::name_form`), with the index of the name it edits (`None` for a new one): it takes the place of that name.
fn render_names(
    sheet: &PersonSheet,
    edit: Option<&SheetEdit>,
    form: Option<(Option<usize>, AnyElement)>,
) -> impl IntoElement {
    let (form_at, mut form) = match form {
        Some((at, element)) => (Some(at), Some(element)),
        None => (None, None),
    };
    let mut names = div()
        .id("sheet-names")
        .debug_selector(|| "sheet-names".to_owned())
        .role(Role::Region)
        .aria_label(tr("Names"))
        .flex()
        .flex_col()
        .gap_2()
        .child(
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
                        .child(tr("Names")),
                )
                .child(div().flex_1().h(px(1.)).bg(rgb(colors::RULE)))
                .children(edit.filter(|_| form_at.is_none()).map(|edit| {
                    div()
                        .id("sheet-add-name")
                        .debug_selector(|| "sheet-add-name".to_owned())
                        .role(Role::Button)
                        .aria_label(tr("+ Name"))
                        .px_1()
                        .rounded_md()
                        .text_size(px(13.))
                        .text_color(rgb(theme::ACCENT))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click((edit.name)(None))
                        .child(tr("+ Name"))
                })),
        );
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

/// A card of the civil status, as D1 draws it: the kind with its icon, the date, the place (and what follows it), the sources, then what the card adds (the spouse of a marriage), and the edit button.
fn civil_card(
    key: &str,
    icon: &str,
    kind: String,
    event: &EventLine,
    after_place: Option<String>,
    extra: Option<AnyElement>,
    on_edit: Option<Navigate>,
) -> impl IntoElement {
    let mut middle = div().flex_1().min_w(px(220.)).flex().flex_col().gap_2();
    if let Some(extra) = extra {
        middle = middle.child(extra);
    }
    if event.citations.is_empty() {
        middle = middle.child(citations_line(
            SharedString::from(format!("{key}-conf")),
            &event.citations,
        ));
    }
    for (k, citation) in event.citations.iter().enumerate() {
        // "Source: …", as D1 words it, with the confidence of the citation.
        middle = middle.child(
            div()
                .flex()
                .items_start()
                .gap_2()
                .text_size(px(13.))
                .text_color(rgb(colors::TEXT_2))
                .child(
                    svg()
                        .path(crate::assets::icon("source"))
                        .mt(px(2.))
                        .size(px(14.))
                        .flex_none()
                        .text_color(rgb(colors::MUTED_2)),
                )
                .child(div().flex_1().min_w_0().child(linked_text(
                    SharedString::from(format!("{key}-source{k}")),
                    format!("{} {}", tr("Source:"), citation.text),
                )))
                .children(record_links(
                    SharedString::from(format!("{key}-record{k}")),
                    &citation.links,
                ))
                .child(div().mt(px(2.)).child(confidence_bars(
                    SharedString::from(format!("{key}-conf{k}")),
                    Some(citation.confidence),
                ))),
        );
    }
    let place = [Some(event.place.clone()), after_place]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    div()
        .id(SharedString::from(key.to_owned()))
        .flex()
        .flex_wrap()
        .items_start()
        .gap_x_5()
        .gap_y_3()
        .p_4()
        .rounded(px(14.))
        .bg(rgb(colors::SUBTLE))
        .child(
            div()
                .w(px(200.))
                .flex_none()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .size(px(28.))
                                .flex_none()
                                .rounded(px(8.))
                                .bg(rgb(theme::ACCENT_TINT))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    svg()
                                        .path(crate::assets::icon(icon))
                                        .size(px(16.))
                                        .text_color(rgb(theme::ACCENT)),
                                ),
                        )
                        .child(caption(kind)),
                )
                .child(
                    div()
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(if event.date_words.is_empty() {
                            event.date.clone()
                        } else {
                            event.date_words.clone()
                        }),
                )
                .children(event.gregorian.as_ref().map(|(calendar, gregorian)| {
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(colors::MUTED_2))
                        .child(format!("{calendar} · {gregorian}"))
                }))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(colors::TEXT_2))
                        .child(place),
                ),
        )
        .child(middle)
        .children(on_edit.map(|on_edit| {
            square_edit_button(
                SharedString::from(format!("{key}-edit")),
                tr("Edit event"),
                on_edit,
            )
        }))
}

/// The spouse of a marriage in its civil status card: "with" the spouse, their occupation and parents, their death; a click opens their sheet.
fn spouse_box(key: &str, spouse: &SpouseSummary, nav: &dyn Fn(Handle) -> Navigate) -> AnyElement {
    let card = &spouse.card;
    let mut parents = div()
        .flex()
        .flex_wrap()
        .gap_x_1()
        .text_size(px(13.))
        .text_color(rgb(colors::TEXT_2));
    if let Some(occupation) = &spouse.occupation {
        parents = parents.child(occupation.clone());
    }
    let named: Vec<(usize, &PersonCard)> = [&spouse.father, &spouse.mother]
        .into_iter()
        .enumerate()
        .filter_map(|(p, c)| c.as_ref().map(|c| (p, c)))
        .collect();
    if !named.is_empty() {
        if spouse.occupation.is_some() {
            parents = parents.child("·");
        }
        parents = parents.child(match card.gender {
            g if g == saga_model::person::Person::MALE => tr("son of"),
            g if g == saga_model::person::Person::FEMALE => tr("daughter of"),
            _ => tr("child of"),
        });
        for (n, (p, parent)) in named.iter().enumerate() {
            if n > 0 {
                parents = parents.child(tr("and"));
            }
            parents = parents.child(person_link(
                SharedString::from(format!("{key}-parent{p}")),
                parent,
                nav,
            ));
        }
    }
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .px_3()
        .py_2()
        .rounded(px(10.))
        .bg(rgb(theme::PANEL))
        .border_l_3()
        .border_color(rgb(theme::gender_color(card.gender)))
        .child(
            div()
                .id(SharedString::from(format!("{key}-spouse")))
                .debug_selector({
                    let key = key.to_owned();
                    move || format!("{key}-spouse")
                })
                .flex()
                .items_baseline()
                .gap_2()
                .cursor_pointer()
                .on_click(nav(card.handle.clone()))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(colors::MUTED_2))
                        .child(tr("with")),
                )
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::ACCENT))
                        .child(card.name.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(rgb(colors::MUTED_2))
                        .child(card.years.clone()),
                )
                .child(div().text_color(rgb(colors::MUTED_2)).child("›")),
        )
        .when(spouse.occupation.is_some() || !named.is_empty(), |d| {
            d.child(parents)
        })
        .children(spouse.death.as_ref().map(|death| {
            div()
                .text_size(px(13.))
                .text_color(rgb(colors::TEXT_2))
                .child(format!("† {death}"))
        }))
        .into_any_element()
}

fn render_vitals(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
) -> impl IntoElement {
    let mut vitals = section("sheet-vitals", tr("Civil status"));
    if sheet.vitals.is_empty() && sheet.marriages.is_empty() {
        vitals = vitals.child(
            div()
                .text_size(px(14.))
                .text_color(rgb(theme::MUTED))
                .child(tr("No birth or death is recorded.")),
        );
    }
    // The marriages come after the birth and baptism, before the death and burial.
    let split = sheet
        .vitals
        .iter()
        .position(|v| v.icon == "death" || v.icon == "burial")
        .unwrap_or(sheet.vitals.len());
    let vital = |i: usize| {
        let vital = &sheet.vitals[i];
        civil_card(
            &format!("vital{i}"),
            vital.icon,
            vital.kind.clone(),
            &vital.event,
            vital.age.clone(),
            None,
            edit.map(|edit| (edit.event)(Some(vital.event.handle.clone()))),
        )
        .into_any_element()
    };
    for i in 0..split {
        vitals = vitals.child(vital(i));
    }
    for (k, marriage) in sheet.marriages.iter().enumerate() {
        let key = format!("marriage{k}");
        vitals = vitals.child(civil_card(
            &key,
            "marriage",
            marriage.event.type_name.clone(),
            &marriage.event,
            None,
            marriage
                .spouse
                .as_ref()
                .map(|spouse| spouse_box(&key, spouse, nav)),
            // A family event is edited with its family, as Gramps' EditFamily does.
            edit.map(|edit| (edit.family)(FamilyEdit::Family(marriage.family.clone()))),
        ));
    }
    for i in split..sheet.vitals.len() {
        vitals = vitals.child(vital(i));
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
    Parents,
    Spouse,
    /// The Reorder Relationships dialog.
    Reorder,
}

/// The edit button of a civil status card, as D1 draws it: a square with a pencil.
fn square_edit_button(id: SharedString, label: String, on_click: Navigate) -> impl IntoElement {
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(label)
        .size(px(34.))
        .flex_none()
        .ml_auto()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(9.))
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(0xd5dadf))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .on_click(on_click)
        .child(
            svg()
                .path(crate::assets::icon("edit"))
                .size(px(15.))
                .text_color(rgb(theme::ACCENT)),
        )
}

fn edit_button(id: SharedString, label: String, on_click: Navigate) -> impl IntoElement {
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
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
                    .min_w_0()
                    .max_w_full()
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
                        .w(px(100.))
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

/// The associations; with `edit`, each has its edit button and "+ Association" adds one. `form` is the open association form (`crate::association_form`), with the index of the association it edits (`None` for a new one): it takes the place of that association, or comes last.
fn render_associations(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
    form: Option<(Option<usize>, AnyElement)>,
) -> Option<impl IntoElement> {
    if sheet.associations.is_empty() && edit.is_none() {
        return None;
    }
    let (form_at, mut form) = match form {
        Some((at, element)) => (Some(at), Some(element)),
        None => (None, None),
    };
    let mut associations = section("sheet-associations", tr("Associations"));
    if let Some(edit) = edit.filter(|_| form_at.is_none()) {
        associations = associations.child(
            div().flex().child(
                div()
                    .id("sheet-add-association")
                    .debug_selector(|| "sheet-add-association".to_owned())
                    .role(Role::Button)
                    .aria_label(tr("+ Association"))
                    .px_1()
                    .rounded_md()
                    .text_size(px(13.))
                    .text_color(rgb(theme::ACCENT))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click((edit.association)(None))
                    .child(tr("+ Association")),
            ),
        );
    }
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
    let mut media = section("sheet-media", tr("Photos and documents"));
    if let Some(edit) = edit {
        media = media.child(
            div().flex().child(
                div()
                    .id("sheet-add-media")
                    .debug_selector(|| "sheet-add-media".to_owned())
                    .role(Role::Button)
                    .aria_label(tr("+ Document"))
                    .px_1()
                    .rounded_md()
                    .text_size(px(13.))
                    .text_color(rgb(theme::ACCENT))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click((edit.add_media)())
                    .child(tr("+ Document")),
            ),
        );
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

/// A media of the sheet: its thumbnail, its title and a note under it; a click opens it in the document view.
fn media_card(
    index: usize,
    item: &MediaLine,
    note: &str,
    nav: Option<&MediaNav>,
) -> impl IntoElement {
    let thumb = nav.and_then(|nav| (nav.thumb)(item));
    let selector = format!("sheet-media-{index}");
    let mut card = div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(item.title.clone())
        .w(px(220.))
        .flex()
        .flex_col()
        .gap_1()
        .child(thumbnail(thumb, 220., 120.))
        // A media without a title of its own is titled by its path: it is written once.
        .when(item.title != note, |d| {
            d.child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::INK))
                    .line_clamp(2)
                    .child(item.title.clone()),
            )
        })
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(colors::MUTED_2))
                .line_clamp(2)
                .child(note.to_owned()),
        );
    if let Some(nav) = nav {
        card = card.cursor_pointer().on_click((nav.open)(index));
    }
    card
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
            // A long place wraps inside the panel instead of running out of it.
            siblings = siblings.child(
                div()
                    .id(SharedString::from(format!("parents{f}-marriage")))
                    .debug_selector(move || format!("parents{f}-marriage"))
                    .min_w_0()
                    .max_w_full()
                    .child(format!("⚭ {}", family.marriage)),
            );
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
                    .min_w_0()
                    .max_w_full()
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

/// The map of the person's places, between the families and the notes: after Gramps' Geography view of one person (gramps/plugins/view/geoperson.py).
fn render_map(sheet: &PersonSheet, map: Option<AnyElement>) -> Option<impl IntoElement> {
    if sheet.places.is_empty() {
        return None;
    }
    let map = map?;
    Some(
        div()
            .id("sheet-map")
            .debug_selector(|| "sheet-map".to_owned())
            .role(Role::Complementary)
            .aria_label(gramps("Places"))
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .rounded(px(14.))
            .bg(rgb(theme::PANEL))
            .child(caption(format!(
                "{} · {}",
                gramps("Places"),
                sheet.places.len()
            )))
            .child(
                div()
                    .h(px(240.))
                    .flex()
                    .rounded(px(10.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(theme::LINE))
                    .child(map),
            ),
    )
}

fn render_notes(sheet: &PersonSheet, edit: Option<&SheetEdit>) -> Option<impl IntoElement> {
    if sheet.notes.is_empty() && edit.is_none() {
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
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(caption(gramps("Notes")))
                .children(edit.map(|edit| {
                    div()
                        .id("sheet-add-note-link")
                        .debug_selector(|| "sheet-add-note-link".to_owned())
                        .role(Role::Button)
                        .aria_label(tr("+ Note"))
                        .px_1()
                        .rounded_md()
                        .text_size(px(13.))
                        .text_color(rgb(theme::ACCENT))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click((edit.person)())
                        .child(tr("+ Note"))
                })),
        );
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

/// The person's photo: the thumbnail of `crate::sheet::portrait`, with its region.
fn photo(sheet: &PersonSheet, media: Option<&MediaNav>) -> Option<PathBuf> {
    (media?.thumb)(sheet.portrait.as_ref()?)
}

/// The header's badges: the ID, the Sosa number, the relationship to the home person and the civil status, on one line under the header, across the sheet, wrapping when it is narrow.
fn render_badges(sheet: &PersonSheet, nav: &dyn Fn(Handle) -> Navigate) -> impl IntoElement {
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
        .id("sheet-badges")
        .debug_selector(|| "sheet-badges".to_owned())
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
                .child(sheet.saga_id.clone())
                .child({
                    let id = sheet.saga_id.clone();
                    div()
                        .id("sheet-copy-id")
                        .debug_selector(|| "sheet-copy-id".to_owned())
                        .role(Role::Button)
                        .aria_label(tr("Copy the ID"))
                        .ml_1()
                        .p_0p5()
                        .rounded(px(5.))
                        .bg(rgb(theme::PANEL))
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::HOVER)))
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(id.clone()))
                        })
                        .child(
                            svg()
                                .path(crate::assets::icon("copy"))
                                .size(px(13.))
                                .text_color(rgb(colors::CHIP_TEXT)),
                        )
                }),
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
        }
        badges = badges.child(badge);
        if sosa.number == 1 {
            // The home person, said at once (a Saga addition): Gramps marks it only in its views' Home button.
            badges = badges.child(
                chip()
                    .id("sheet-home-tag")
                    .debug_selector(|| "sheet-home-tag".to_owned())
                    .bg(rgb(theme::ACCENT))
                    .border_color(rgb(theme::ACCENT))
                    .text_color(rgb(theme::PANEL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("⌂")
                    .child(tr("Home person of the tree")),
            );
        }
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
            .debug_selector(|| "civil-status".to_owned())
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
            })
            .when(!sheet.vitals.is_empty(), |d| {
                let cited = sheet
                    .vitals
                    .iter()
                    .filter(|v| !v.event.citations.is_empty())
                    .count();
                d.child(div().text_color(rgb(colors::TEXT_2)).child(format!(
                            "· {}",
                            tr("%(cited)d/%(total)d sourced")
                                .replace("%(cited)d", &cited.to_string())
                                .replace("%(total)d", &sheet.vitals.len().to_string())
                        )))
            }),
    );
    badges
}

/// The header: the photo or the initials, the name, the gender and the years.
fn render_header(sheet: &PersonSheet, photo: Option<PathBuf>) -> impl IntoElement {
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
                .overflow_hidden()
                .map(|d| match photo {
                    Some(path) => d.child(
                        gpui::img(path)
                            .size(px(88.))
                            .object_fit(gpui::ObjectFit::Contain),
                    ),
                    // No photo: the initials, and the word "Photo" saying where it goes, as D1 draws it.
                    None => d.flex_col().gap_0p5().child(initials).child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::MUTED))
                            .child(gramps("Photo")),
                    ),
                }),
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
                ),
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

/// What the workspace adds around the sheet: "Show in the tree", the open name form with the index of the name it edits, and the width the sheet has.
pub struct SheetFrame {
    pub in_tree: Option<Navigate>,
    /// "Reports": the Reports section, on this person.
    pub reports: Option<Navigate>,
    /// "Relationship with…": the Relationship Calculator, about this person.
    pub relationship: Option<Navigate>,
    pub name_form: Option<(Option<usize>, AnyElement)>,
    /// The open association form, with the index of the association it edits.
    pub association_form: Option<(Option<usize>, AnyElement)>,
    pub width: f32,
    /// The map of the person's places (`crate::place_map::PlaceMap`, compact), drawn when the sheet has places.
    pub map: Option<AnyElement>,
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

/// The actions of the header, as D1 draws them: "Show in the tree", "Edit", and "Add…" with its menu; under them, "Relationship with…", "Merge with…", "Set Home Person" and "Delete Person…".
fn render_actions(
    sheet: &PersonSheet,
    in_tree: Option<Navigate>,
    reports: Option<Navigate>,
    relationship: Option<Navigate>,
    edit: Option<&SheetEdit>,
) -> impl IntoElement {
    let link = |id: &'static str, text: String, on_click: Navigate| {
        div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .role(Role::Button)
            .aria_label(text.clone())
            .px_2()
            .rounded_md()
            .text_size(px(13.))
            .text_color(rgb(theme::ACCENT))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .on_click(on_click)
            .child(text)
    };
    let mut buttons = div().flex().items_center().gap_2();
    if let Some(in_tree) = in_tree {
        buttons = buttons.child(
            header_button("sheet-in-tree", false)
                .aria_label(tr("Show in the tree"))
                .on_click(in_tree)
                .child(tr("Show in the tree")),
        );
    }
    if let Some(reports) = reports {
        buttons = buttons.child(
            header_button("sheet-reports", false)
                .aria_label(tr("Reports"))
                .on_click(reports)
                .child(tr("Reports")),
        );
    }
    let mut links = div().flex().justify_end().gap_1();
    if let Some(relationship) = relationship {
        links = links.child(link(
            "sheet-relationship",
            tr("Relationship with…"),
            relationship,
        ));
    }
    if let Some(edit) = edit {
        buttons = buttons
            .child(
                header_button("sheet-edit-person", false)
                    .aria_label(tr("Edit Person…"))
                    .on_click((edit.person)())
                    .child(
                        svg()
                            .path(crate::assets::icon("edit"))
                            .size(px(14.))
                            .text_color(rgb(theme::ACCENT)),
                    )
                    .child(tr("Edit")),
            )
            .child(
                div()
                    .relative()
                    .child(
                        header_button("sheet-add", true)
                            .aria_label(tr("Add…"))
                            .on_click((edit.toggle_add)())
                            .child(tr("Add…"))
                            .child(
                                svg()
                                    .path(crate::assets::icon("chevron-down"))
                                    .size(px(14.))
                                    .text_color(rgb(theme::PANEL)),
                            ),
                    )
                    .when(edit.add_open, |d| d.child(render_add_menu(edit))),
            );
        links = links.child(link(
            "sheet-merge-person",
            tr("Merge with…"),
            (edit.merge)(),
        ));
        if sheet.sosa.as_ref().is_none_or(|s| s.number != 1) {
            links = links.child(link(
                "sheet-set-home",
                format!("⌂ {}", crate::shell::menu_label("Set _Home Person")),
                (edit.set_home)(),
            ));
        }
        // Delete, also in Edit > Delete Person… (a Saga addition on the sheet): Gramps asks first (`delete_person_question`).
        links = links.child(
            link("sheet-delete-person", tr("Delete Person…"), (edit.delete)())
                .text_color(rgb(theme::DANGER)),
        );
    }
    div()
        .flex()
        .flex_col()
        .items_end()
        .gap_2()
        .child(buttons)
        .child(links)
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
    };
    let menu = div()
        .id("sheet-add-menu")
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
        .on_mouse_down_out((edit.close_add)())
        .child(item(
            "sheet-add-event",
            tr("Event"),
            tr("birth, occupation, census…"),
            (edit.event)(None),
        ))
        .child(item(
            "sheet-add-union",
            tr("Union"),
            tr("marriage, spouse, children"),
            (edit.family)(FamilyEdit::Spouse),
        ))
        .child(item(
            "sheet-add-parents",
            tr("Parents"),
            tr("father, mother, siblings"),
            (edit.family)(FamilyEdit::Parents),
        ))
        .child(item(
            "sheet-menu-association",
            tr("Association"),
            tr("godparent, witness, friend…"),
            (edit.association)(None),
        ))
        .child(item(
            "sheet-add-note",
            gramps("Note"),
            tr("research note"),
            (edit.person)(),
        ));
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

/// The content width from which the sheet has two columns, the families column at the right of the main one; under it, the families column goes below.
pub const TWO_COLUMNS: f32 = 920.;

/// The sheet; `nav` opens a person's sheet, `family_nav` a family's view; `width` is the width the sheet has, for its layout.
pub fn render(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    family_nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
    media: Option<&MediaNav>,
    frame: SheetFrame,
) -> AnyElement {
    let SheetFrame {
        in_tree,
        reports,
        relationship,
        name_form,
        association_form,
        width,
        map,
    } = frame;
    let wide = width >= TWO_COLUMNS;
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
                .flex_wrap()
                .items_start()
                .gap_y_2()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(300.))
                        .child(render_header(sheet, photo(sheet, media))),
                )
                .child(render_actions(sheet, in_tree, reports, relationship, edit)),
        )
        // Under the photo's width and its gap: aligned with the name.
        .child(div().pl(px(108.)).child(render_badges(sheet, nav)))
        .child(
            div()
                .id("sheet-columns")
                .flex()
                .gap_5()
                .map(|d| if wide { d.items_start() } else { d.flex_col() })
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
                        .child(render_names(sheet, edit, name_form))
                        .child(render_vitals(sheet, nav, edit))
                        .child(render_events(sheet, nav, edit))
                        .children(render_associations(sheet, nav, edit, association_form))
                        .children(render_media(sheet, media, edit)),
                )
                .child(
                    div()
                        .id("sheet-aside")
                        .debug_selector(|| "sheet-aside".to_owned())
                        .map(|d| {
                            if wide {
                                d.w(px(380.)).flex_none()
                            } else {
                                d.w_full()
                            }
                        })
                        .flex()
                        .flex_col()
                        .gap_5()
                        .child(render_families(sheet, nav, family_nav, edit))
                        .children(render_map(sheet, map))
                        .children(render_notes(sheet, edit)),
                ),
        )
        .into_any_element()
}
