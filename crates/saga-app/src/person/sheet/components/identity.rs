//! The head of the sheet: the portrait, the names, the chips, the tags, the light of the civil status; and the attributes.

use gpui::{FontWeight, ObjectFit, Role, Stateful, div, img, prelude::*, px, rgb};

use crate::i18n::{gramps, tr};
use crate::person::sheet::components::layout::part;
use crate::person::sheet::components::media::MediaNav;
use crate::person::sheet::components::sources::{sourcing_color, sourcing_label};
use crate::person::sheet::model::{PersonSheet, Sourcing};
use crate::ui::picture::icon;
use crate::ui::tags::TagMarks;
use crate::ui::text::small_text;
use crate::ui::{colors, fonts, theme};

/// Who the person is: their names, the surname in capitals on its line, their chips, their birth, their death and their occupations.
pub(crate) fn render_identity(sheet: &PersonSheet, tags: TagMarks) -> impl IntoElement {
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

/// The person's photo (`crate::person::sheet::model::portrait`), or their initials.
pub(crate) fn render_portrait(sheet: &PersonSheet, media: Option<&MediaNav>) -> impl IntoElement {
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

/// The light of the civil status, under the buttons: how much of it is sourced, then each of its events.
pub(crate) fn render_civil_status(sheet: &PersonSheet) -> impl IntoElement {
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

/// The person's attributes, a line each: the type, the value, and whether a source backs it. `None` without attributes.
pub(crate) fn render_attributes(sheet: &PersonSheet) -> Option<Stateful<gpui::Div>> {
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
