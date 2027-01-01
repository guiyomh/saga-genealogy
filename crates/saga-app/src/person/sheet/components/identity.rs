//! The head of the sheet: the portrait, the names, the chips, the light of the records, the tags, the other names; and the attributes.

use gpui::{
    AnyElement, ExternalPaths, FontWeight, ObjectFit, Role, Stateful, div, img, prelude::*, px, rgb,
};

use crate::i18n::{gramps, tr};
use crate::person::sheet::components::actions::{NamesFrame, SheetEdit};
use crate::person::sheet::components::layout::part;
use crate::person::sheet::components::media::MediaNav;
use crate::person::sheet::components::names::{add_name, render_other_names};
use crate::person::sheet::components::sources::sourcing_color;
use crate::person::sheet::model::{PersonSheet, Sourcing};
use crate::ui::picture::icon;
use crate::ui::selectable::selectable;
use crate::ui::tags::TagMarks;
use crate::ui::{colors, fonts, theme};

/// The surname in capitals, then the suffix.
pub(crate) fn surname_line(sheet: &PersonSheet) -> String {
    [sheet.surnames.to_uppercase(), sheet.suffix.clone()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Who the person is: their names, the surname in capitals on its line, their chips, their tags, their other names, their birth, their death and their occupations.
/// `watch` is laid over the names (`pinned::watch_name`).
pub(crate) fn render_identity(
    sheet: &PersonSheet,
    tags: TagMarks,
    (names, edit): (NamesFrame, Option<&SheetEdit>),
    watch: impl IntoElement,
) -> impl IntoElement {
    let name = |id: &'static str, text: String| {
        div()
            .font_family(fonts::TITLE)
            .text_size(px(32.))
            .line_height(px(40.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme::INK))
            .child(selectable(id, text))
    };
    let fact = |id: &'static str, name: &str, text: String| {
        div()
            .debug_selector(move || format!("sheet-{id}"))
            .flex()
            .items_start()
            .gap_2p5()
            .text_size(px(15.))
            .line_height(px(22.))
            .text_color(rgb(colors::TEXT_2))
            .child(div().mt(px(3.)).child(icon(name, 16., theme::ACCENT)))
            .child(div().flex_1().min_w_0().child(selectable(id, text)))
    };
    let add_name = add_name(edit, &names);
    let surname = surname_line(sheet);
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
                    .child(selectable("title", sheet.title.clone())),
            )
        })
        .child(
            div()
                .id("sheet-name")
                .debug_selector(|| "sheet-name".to_owned())
                .role(Role::Heading)
                .relative()
                .child(watch)
                .when(!sheet.given.is_empty(), |d| {
                    d.child(name("given", sheet.given.clone()))
                })
                .when(!surname.is_empty(), |d| d.child(name("surname", surname)))
                .when(nameless, |d| {
                    d.child(name("nameless", sheet.card.name.clone()))
                }),
        )
        .when(!sheet.nick.is_empty(), |d| {
            d.child(
                div()
                    .id("sheet-nick")
                    .debug_selector(|| "sheet-nick".to_owned())
                    .text_size(px(16.))
                    .text_color(rgb(colors::TEXT_2))
                    .child(selectable(
                        "nick",
                        tr("known as “%s”").replace("%s", &sheet.nick),
                    )),
            )
        })
        .child(div().my_1().child(render_badges(sheet, "sheet")))
        .when(
            sheet.private || !sheet.tags.is_empty() || tags.add.is_some() || add_name.is_some(),
            |d| d.child(render_marks(sheet, tags).children(add_name)),
        )
        .children(render_other_names(sheet, edit, names))
        .children(
            sheet
                .birth_text
                .clone()
                .map(|text| fact("birth-text", "birth", text)),
        )
        .children(
            sheet
                .death_text
                .clone()
                .map(|text| fact("death-text", "death", text)),
        )
        .when(!sheet.occupations.is_empty(), |d| {
            d.child(fact("occupations", "person", sheet.occupations.join(", ")))
        })
}

/// The person's photo (`crate::media::record_media::portrait`), which a click opens; or their initials, where a click or a file dropped gives them one.
pub(crate) fn render_portrait(
    sheet: &PersonSheet,
    media: Option<&MediaNav>,
    edit: Option<&SheetEdit>,
) -> impl IntoElement {
    let photo = media.and_then(|media| (media.thumb)(sheet.portrait.as_ref()?));
    let open = media.and_then(|media| {
        let shown = &sheet.portrait.as_ref()?.handle;
        let own = sheet.all_media().iter().position(|m| m.handle == *shown)?;
        Some((media.open)(own))
    });
    let add = edit.filter(|_| sheet.portrait.is_none());
    let frame = div()
        .id("sheet-portrait")
        .debug_selector(|| "sheet-portrait".to_owned())
        .w(px(150.))
        .self_start()
        .min_h(px(150.))
        .max_h(px(216.))
        .flex_none()
        .rounded(px(10.))
        .overflow_hidden()
        .bg(rgb(0xdfe9e6))
        .flex()
        .items_center()
        .justify_center();
    if let Some(path) = photo {
        // Whole, on the colour of the frame: a face is not cut.
        return frame
            .when_some(open, |d, open| {
                d.role(Role::Button)
                    .aria_label(tr("Open the photo"))
                    .cursor_pointer()
                    .on_click(open)
            })
            .child(
                img(path)
                    .w(px(150.))
                    .max_h(px(216.))
                    .rounded(px(10.))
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
        .when_some(add, |d, edit| {
            d.role(Role::Button)
                .aria_label(tr("Add a photo"))
                .border_2()
                .border_dashed()
                .border_color(rgb(colors::ZONE_BORDER))
                .bg(rgb(colors::ZONE))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::ACCENT_TINT)))
                .drag_over::<ExternalPaths>(|style, _, _, _| style.bg(rgb(theme::ACCENT_TINT)))
                .on_drop((edit.drop_portrait)())
                .on_click((edit.add_portrait)())
        })
        .child(initials)
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(if add.is_some() {
                    theme::ACCENT
                } else {
                    theme::MUTED
                }))
                .child(if add.is_some() {
                    tr("Add a photo")
                } else {
                    gramps("Photo")
                }),
        )
}

/// The header's chips: the Sosa number and the generation, or the home person, then the gender and the ID with its copy button. `prefix` names them: the head of the sheet and the bar pinned at its top both have them.
pub(crate) fn render_badges(sheet: &PersonSheet, prefix: &'static str) -> Stateful<gpui::Div> {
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
        .debug_selector(move || format!("{prefix}-badges"));
    if let Some(sosa) = &sheet.sosa {
        badges = badges.child(chip(true).child(format!("Sosa {}", sosa.number)));
        badges = if sosa.number == 1 {
            // The home person, said at once (a Saga addition): Gramps marks it only in its views' Home button.
            badges.child(
                chip(true)
                    .id("sheet-home-tag")
                    .debug_selector(move || format!("{prefix}-home-tag"))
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
    let (tint, ink) = match sheet.todo.sourcing {
        Sourcing::Complete => (theme::ACCENT_TINT, colors::CHIP_TEXT),
        Sourcing::Partial => (0xfdf1d8, 0x6b4708),
        Sourcing::None => (0xfbe6da, colors::NONE_TEXT),
    };
    badges
        .child(
            chip(false)
                .id("sheet-records-tag")
                .debug_selector(move || format!("{prefix}-records-tag"))
                .role(Role::Status)
                .aria_label(sheet.todo.label())
                .bg(rgb(tint))
                .text_color(rgb(ink))
                .child(
                    div()
                        .size(px(9.))
                        .flex_none()
                        .rounded_full()
                        .bg(rgb(sourcing_color(sheet.todo.sourcing))),
                )
                .child(sheet.todo.label()),
        )
        .child(chip(false).child(sheet.gender_name.clone()))
        .child(
            chip(false)
                .child(selectable("saga-id", sheet.saga_id.clone()))
                .child(
                    div()
                        .id("sheet-copy-id")
                        .debug_selector(move || format!("{prefix}-copy-id"))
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

/// The line of `marks` in the head of the sheet.
fn render_marks(sheet: &PersonSheet, tags: TagMarks) -> Stateful<gpui::Div> {
    div()
        .id("sheet-marks")
        .debug_selector(|| "sheet-marks".to_owned())
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .children(marks(sheet, tags, "sheet"))
}

/// The padlock of a private person, then the person's tags, each in its colour. `prefix` as for `render_badges`.
pub(crate) fn marks(sheet: &PersonSheet, tags: TagMarks, prefix: &'static str) -> Vec<AnyElement> {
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
    let private = sheet.private.then(|| {
        pill()
            .id("sheet-private")
            .debug_selector(move || format!("{prefix}-private"))
            .border_color(rgb(colors::PRIVATE))
            .text_color(rgb(colors::PRIVATE))
            .child(icon("lock", 13., colors::PRIVATE))
            .child(tr("Private"))
            .into_any_element()
    });
    let own = sheet.tags.iter().enumerate().map(|(i, (name, color))| {
        let selector = format!("{prefix}-tag-{i}");
        pill()
            .id(gpui::ElementId::Name(selector.clone().into()))
            .debug_selector(move || selector.clone())
            .border_color(rgb(color.unwrap_or(theme::LINE)))
            .text_color(rgb(colors::TEXT_2))
            .when_some(*color, |d, color| {
                d.child(div().size(px(8.)).rounded_full().bg(rgb(color)))
            })
            .child(name.clone())
            .into_any_element()
    });
    private
        .into_iter()
        .chain(own)
        .chain(tags.elements(prefix))
        .collect()
}

/// The person's attributes, a line each: the type, the value, and whether a source backs it. `None` without attributes.
pub(crate) fn render_attributes(sheet: &PersonSheet) -> Option<Stateful<gpui::Div>> {
    if sheet.attributes.is_empty() {
        return None;
    }
    let mut attributes = part("sheet-attributes", gramps("Attributes"), Vec::new());
    for (i, line) in sheet.attributes.iter().enumerate() {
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
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(selectable(format!("attribute-{i}"), line.value.clone())),
                )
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
