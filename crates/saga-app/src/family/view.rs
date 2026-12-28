//! The family view of the D6 mockup, drawn: both spouses under their parents, the marriage band in the family's colours (`color_graph_family`), the children in the family's order with their relationship to each parent, the other unions of each spouse, and on the right the family's events with their sources, the witnesses, the notes and the media.
//!
//! With batch 4, the header has Edit Family, which opens the family editor (`crate::family::family_editor`, where children are added and reordered), and Delete Family….

use gpui::{AnyElement, FontWeight, Role, SharedString, div, prelude::*, px, rgb};
use saga_model::baseobj::Handle;

use crate::family::model::{ChildLine, FamilySheet, Spouse};
use crate::i18n::{gramps, tr};
use crate::person::sheet::components::media::MediaNav;
use crate::person::sheet::components::people::{
    family_link, participants_line, person_card, person_link,
};
use crate::person::sheet::components::sources::citations_line;
use crate::person::sheet::model::PersonCard;
use crate::ui::click::Navigate;
use crate::ui::text::caption;
use crate::ui::{colors, fonts, theme};

/// The initials of a displayed name ("Surname, Given" gives "GS").
fn initials(name: &str) -> String {
    let (surname, given) = name.split_once(", ").unwrap_or(("", name));
    [given, surname]
        .iter()
        .filter_map(|part| part.chars().find(|c| c.is_alphabetic()))
        .flat_map(char::to_uppercase)
        .collect()
}

/// The text of a union's rank: "Union 2 of 3".
fn rank_text(spouse: &Spouse) -> String {
    tr("Union %d of %d")
        .replacen("%d", &spouse.rank.to_string(), 1)
        .replacen("%d", &spouse.unions.to_string(), 1)
}

fn spouse_card(
    id: &'static str,
    spouse: &Spouse,
    nav: &dyn Fn(Handle) -> Navigate,
) -> impl IntoElement {
    let edge = theme::gender_color(spouse.card.gender);
    div()
        .id(id)
        .role(Role::Link)
        .aria_label(format!("{} {}", spouse.card.name, spouse.card.years))
        .flex()
        .gap_3()
        .px_4()
        .py_3()
        .rounded(px(14.))
        .bg(rgb(colors::SUBTLE))
        .border_l_4()
        .border_color(rgb(edge))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .on_click(nav(spouse.card.handle.clone()))
        .child(
            div()
                .size(px(54.))
                .flex_none()
                .rounded(px(12.))
                .bg(rgb(theme::PANEL))
                .text_color(rgb(edge))
                .font_weight(FontWeight::SEMIBOLD)
                .flex()
                .items_center()
                .justify_center()
                .child(initials(&spouse.card.name)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .font_family(fonts::TITLE)
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(spouse.card.name.clone()),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(colors::TEXT_2))
                        .child(spouse.card.years.clone()),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(colors::MUTED_2))
                        .child(rank_text(spouse)),
                ),
        )
}

/// A Saga addition: a small arrow on the edge of a card, to the parents' family of a grandparent (up) or to a child's own family (down). The card under it opens the person; the arrow opens the family.
fn family_arrow(
    id: SharedString,
    label: String,
    up: bool,
    on_click: Navigate,
) -> gpui::Stateful<gpui::Div> {
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(label)
        .absolute()
        .size(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::LINE))
        .text_size(px(11.))
        .text_color(rgb(theme::ACCENT))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::ACCENT_TINT)))
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            on_click(event, window, cx);
        })
        .child(if up { "▴" } else { "▾" })
}

/// One side of the couple: the spouse's parents, then the spouse.
fn side(
    key: &'static str,
    title: &str,
    spouse: Option<&Spouse>,
    nav: &dyn Fn(Handle) -> Navigate,
    family_nav: &dyn Fn(Handle) -> Navigate,
) -> impl IntoElement {
    let mut column = div().flex_1().min_w_0().flex().flex_col().gap_2();
    let Some(spouse) = spouse else {
        return column.child(
            div()
                .p_4()
                .rounded(px(14.))
                .border_1()
                .border_dashed()
                .border_color(rgb(0xb9c4c0))
                .text_color(rgb(colors::MUTED_2))
                .child(gramps(title)),
        );
    };
    let given = spouse
        .card
        .name
        .split_once(", ")
        .map_or(spouse.card.name.as_str(), |(_, given)| given);
    column = column.child(caption(tr("Parents of %s").replace("%s", given)));
    let mut parents = div().flex().gap_2();
    let ups = [&spouse.father_up, &spouse.mother_up];
    for (p, parent) in [&spouse.father, &spouse.mother].into_iter().enumerate() {
        parents = parents.child(match parent {
            Some(parent) => div()
                .relative()
                .flex_1()
                .min_w_0()
                .flex()
                .child(person_card(
                    SharedString::from(format!("{key}-gp{p}")),
                    parent,
                    true,
                    nav,
                ))
                .children(ups[p].clone().map(|up| {
                    family_arrow(
                        SharedString::from(format!("{key}-gp{p}-up")),
                        tr("Show the parents of %s").replace("%s", &parent.name),
                        true,
                        family_nav(up),
                    )
                    .top(px(-10.))
                    .right(px(14.))
                }))
                .into_any_element(),
            None => div()
                .flex_1()
                .px_3()
                .py_1p5()
                .rounded(px(9.))
                .border_1()
                .border_dashed()
                .border_color(rgb(0xb9c4c0))
                .text_size(px(12.))
                .text_color(rgb(colors::MUTED_2))
                .child(gramps(if p == 0 { "Father" } else { "Mother" }))
                .into_any_element(),
        });
    }
    column
        .child(parents)
        .child(div().ml(px(84.)).w(px(2.)).h(px(14.)).bg(rgb(0xcfd6d2)))
        .child(spouse_card(
            if key == "f" { "spouse-f" } else { "spouse-m" },
            spouse,
            nav,
        ))
}

/// The relationship of a child to each parent, as a chip: nothing to say when both are birth ones.
fn relation_chip(child: &ChildLine) -> Option<impl IntoElement> {
    if child.birth {
        return None;
    }
    let text = if child.father_relation == child.mother_relation {
        child.father_relation.clone()
    } else {
        format!(
            "{} {} · {} {}",
            gramps("Father"),
            child.father_relation.to_lowercase(),
            gramps("Mother"),
            child.mother_relation.to_lowercase()
        )
    };
    Some(
        div()
            .px_1p5()
            .rounded(px(5.))
            .bg(rgb(0xfdf0dc))
            .text_size(px(11.))
            .text_color(rgb(0x8a4b00))
            .child(text),
    )
}

fn child_card(
    index: usize,
    child: &ChildLine,
    nav: &dyn Fn(Handle) -> Navigate,
    family_nav: &dyn Fn(Handle) -> Navigate,
) -> impl IntoElement {
    let card: &PersonCard = &child.card;
    let given = card
        .name
        .split_once(", ")
        .map_or(card.name.as_str(), |(_, given)| given)
        .to_owned();
    div()
        .id(SharedString::from(format!("child-{index}")))
        .role(Role::Link)
        .aria_label(format!("{} {}", card.name, card.years))
        .w(px(150.))
        .relative()
        .flex()
        .flex_col()
        .gap_0p5()
        .px_3()
        .py_2()
        .rounded(px(12.))
        .bg(rgb(colors::SUBTLE))
        .border_t_3()
        .border_color(rgb(theme::gender_color(card.gender)))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::HOVER)))
        .on_click(nav(card.handle.clone()))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(given),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(colors::TEXT_2))
                .child(card.years.clone()),
        )
        .children(relation_chip(child))
        .children(child.family.clone().map(|family| {
            family_arrow(
                SharedString::from(format!("child-{index}-down")),
                tr("Show the family of %s").replace("%s", &card.name),
                false,
                family_nav(family),
            )
            .bottom(px(-10.))
            .left(px(150. / 2. - 10.))
        }))
}

fn marriage_band(sheet: &FamilySheet) -> impl IntoElement {
    let title = if sheet.marriage.is_empty() {
        sheet.relationship.clone()
    } else {
        format!("⚭ {}", sheet.marriage)
    };
    div()
        .id("marriage")
        .role(Role::Group)
        .aria_label(title.clone())
        .mx_auto()
        .w(px(470.))
        .flex()
        .flex_col()
        .gap_1()
        .px_4()
        .py_2()
        .rounded(px(12.))
        .bg(rgb(sheet.fill))
        .border_1()
        .border_color(rgb(sheet.border))
        .child(
            div()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(title),
        )
        .child(citations_line(
            SharedString::from("marriage-sources"),
            &sheet.marriage_citations,
        ))
}

fn other_unions(
    sheet: &FamilySheet,
    nav: &dyn Fn(Handle) -> Navigate,
    family_nav: &dyn Fn(Handle) -> Navigate,
) -> Vec<AnyElement> {
    let mut rows = Vec::new();
    for (s, spouse) in [&sheet.father, &sheet.mother]
        .into_iter()
        .flatten()
        .enumerate()
    {
        for (u, union) in spouse.other_unions.iter().enumerate() {
            let key = format!("other{s}-{u}");
            let mut line = div()
                .flex()
                .flex_wrap()
                .flex_1()
                .gap_x_1()
                .child(tr("%s has another union:").replace("%s", &spouse.card.name));
            match &union.spouse {
                Some(partner) => {
                    line = line.child(tr("with")).child(person_link(
                        SharedString::from(format!("{key}-sp")),
                        partner,
                        nav,
                    ));
                }
                None => line = line.child(tr("spouse unknown")),
            }
            if !union.marriage.is_empty() {
                line = line.child(format!("(⚭ {})", union.marriage));
            }
            line = line.child(format!(
                "· {}",
                tr("children: %d").replace("%d", &union.children.to_string())
            ));
            rows.push(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_2p5()
                    .rounded(px(10.))
                    .bg(rgb(colors::SUBTLE))
                    .text_size(px(13.))
                    .text_color(rgb(colors::TEXT_2))
                    .child(line)
                    .child(family_link(
                        SharedString::from(key),
                        &union.handle,
                        family_nav,
                    ))
                    .into_any_element(),
            );
        }
    }
    rows
}

fn aside(
    sheet: &FamilySheet,
    nav: &dyn Fn(Handle) -> Navigate,
    media_nav: Option<&MediaNav>,
    wide: bool,
) -> impl IntoElement {
    let rule = || div().h(px(1.)).bg(rgb(0xeceeec));
    let mut panel = div()
        .id("family-aside")
        .role(Role::Complementary)
        .aria_label(tr("Family events and sources"))
        .map(|d| {
            if wide {
                d.w(px(340.)).flex_none()
            } else {
                d.w_full()
            }
        })
        .flex()
        .flex_col()
        .gap_4()
        .p_5()
        .rounded(px(14.))
        .bg(rgb(theme::PANEL))
        .child(caption(tr("Family events")));
    if sheet.events.is_empty() {
        panel = panel.child(
            div()
                .text_size(px(13.))
                .text_color(rgb(colors::MUTED_2))
                .child(tr("No event.")),
        );
    }
    for (e, event) in sheet.events.iter().enumerate() {
        let key = format!("fev{e}");
        let mut title = event.type_name.clone();
        if let Some(role) = &event.role {
            title = format!("{title} ({role})");
        }
        panel = panel.child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .gap_2()
                        .text_size(px(14.))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(event.date.clone()),
                )
                .when(!event.place.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(colors::MUTED_2))
                            .child(event.place.clone()),
                    )
                })
                .when(!event.description.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(colors::TEXT_2))
                            .child(event.description.clone()),
                    )
                })
                .child(citations_line(
                    SharedString::from(format!("{key}-src")),
                    &event.citations,
                ))
                .children(participants_line(event, &key, nav)),
        );
    }
    if !sheet.notes.is_empty() {
        panel = panel.child(rule()).child(caption(gramps("Notes")));
        for note in &sheet.notes {
            panel = panel.child(
                div()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(rgb(colors::TEXT_2))
                    .child(note.clone()),
            );
        }
    }
    if !sheet.media.is_empty() {
        panel = panel
            .child(rule())
            .child(caption(tr("Photos and documents")));
        for (index, media) in sheet.media.iter().enumerate() {
            let thumb = media_nav.and_then(|nav| (nav.thumb)(media));
            let mut line = div()
                .id(SharedString::from(format!("family-media-{index}")))
                .role(Role::Button)
                .aria_label(media.title.clone())
                .flex()
                .items_center()
                .gap_3()
                .child(crate::ui::picture::thumbnail(thumb, 56., 42.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .text_size(px(13.))
                        .child(media.title.clone())
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(colors::MUTED_2))
                                .child(media.path.clone()),
                        ),
                );
            if let Some(nav) = media_nav {
                line = line.cursor_pointer().on_click((nav.open)(index));
            }
            panel = panel.child(line);
        }
    }
    panel
}

/// The family view; `nav` opens a person's sheet, `family_nav` another family's view.
/// The content width from which the family view has two columns, the family's events at the right; under it, they go below.
pub const TWO_COLUMNS: f32 = 1040.;

pub fn render(
    sheet: &FamilySheet,
    nav: &dyn Fn(Handle) -> Navigate,
    family_nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<(Navigate, Navigate, Navigate)>,
    media: Option<&MediaNav>,
    tags: crate::ui::tags::TagMarks,
    width: f32,
) -> AnyElement {
    let wide = width >= TWO_COLUMNS;
    let name = |s: &Option<Spouse>| {
        s.as_ref()
            .map(|s| s.card.name.clone())
            .unwrap_or_else(|| "?".to_owned())
    };
    let title = format!("{} ⚭ {}", name(&sheet.father), name(&sheet.mother));
    let header = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_3()
        .child(
            div()
                .font_family(fonts::TITLE)
                .text_size(px(24.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::INK))
                .child(title.clone()),
        )
        .child(
            div()
                .px_2()
                .rounded(px(8.))
                .bg(rgb(theme::ACCENT_TINT))
                .border_1()
                .border_color(rgb(colors::CHIP_BORDER))
                .text_size(px(13.))
                .text_color(rgb(colors::CHIP_TEXT))
                .child(format!("ID {}", sheet.saga_id)),
        )
        .child(
            div()
                .px_2()
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(0xd5dadf))
                .bg(rgb(theme::PANEL))
                .text_size(px(13.))
                .child(sheet.relationship.clone()),
        )
        .when(sheet.private, |d| {
            d.child(
                div()
                    .id("family-private")
                    .debug_selector(|| "family-private".to_owned())
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(colors::PRIVATE))
                    .text_size(px(13.))
                    .text_color(rgb(colors::PRIVATE))
                    .child(crate::ui::picture::icon("lock", 13., colors::PRIVATE))
                    .child(tr("Private")),
            )
        })
        .children(sheet.tags.iter().enumerate().map(|(i, (name, color))| {
            let selector = format!("family-tag-{i}");
            div()
                .id(gpui::ElementId::Name(selector.clone().into()))
                .debug_selector(move || selector.clone())
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(color.unwrap_or(0xd5dadf)))
                .text_size(px(13.))
                .when_some(*color, |d, color| {
                    d.child(div().size(px(8.)).rounded_full().bg(rgb(color)))
                })
                .child(name.clone())
        }))
        .children(tags.elements("family"))
        .children(edit.map(|(edit, delete, merge)| {
            let action = |id: &'static str, text: String, on_click: Navigate| {
                div()
                    .id(id)
                    .role(Role::Button)
                    .aria_label(text.clone())
                    .px_3()
                    .py_1()
                    .rounded(px(8.))
                    .text_size(px(13.))
                    .text_color(rgb(theme::ACCENT))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(on_click)
                    .child(text)
            };
            div()
                .flex()
                .gap_1()
                .child(action(
                    "family-edit",
                    format!("✎ {}", tr("Edit Family")),
                    edit,
                ))
                .child(
                    action("family-delete", tr("Delete Family…"), delete)
                        .text_color(rgb(theme::DANGER)),
                )
                .child(
                    action("family-merge", tr("Merge with…"), merge)
                        .debug_selector(|| "family-merge".to_owned()),
                )
        }));
    let mut children = div().flex().flex_wrap().gap_3();
    for (k, child) in sheet.children.iter().enumerate() {
        children = children.child(child_card(k, child, nav, family_nav));
    }
    let main = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap_4()
        .px_6()
        .py_5()
        .rounded(px(14.))
        .bg(rgb(theme::PANEL))
        .child(
            div()
                .flex()
                .gap_6()
                .child(side("f", "Father", sheet.father.as_ref(), nav, family_nav))
                .child(side("m", "Mother", sheet.mother.as_ref(), nav, family_nav)),
        )
        .child(marriage_band(sheet))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap_2()
                .child(caption(format!(
                    "{} · {}",
                    gramps("Children"),
                    sheet.children.len()
                )))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(colors::MUTED_2))
                        .child(tr("in the family's order")),
                ),
        )
        .child(if sheet.children.is_empty() {
            div()
                .text_size(px(13.))
                .text_color(rgb(colors::MUTED_2))
                .child(tr("No child."))
                .into_any_element()
        } else {
            children.into_any_element()
        })
        .children(other_unions(sheet, nav, family_nav));
    div()
        .id("family")
        .role(Role::Main)
        .aria_label(title)
        .flex_1()
        .h_full()
        .min_w_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_4()
        .px_7()
        .py_5()
        .child(header)
        .child(
            div()
                .flex()
                .gap_5()
                .map(|d| if wide { d.items_start() } else { d.flex_col() })
                .child(main)
                .child(aside(sheet, nav, media, wide)),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::initials;

    #[test]
    fn initials_of_a_name() {
        assert_eq!(initials("Delorme, Augustin"), "AD");
        assert_eq!(initials("Garner von Zieliński, Lewis Anderson Sr"), "LG");
        assert_eq!(initials("Augustin"), "A");
        assert_eq!(initials(", ?"), "");
    }
}
