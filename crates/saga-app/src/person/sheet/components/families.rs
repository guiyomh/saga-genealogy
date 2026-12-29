//! The family on the sheet: the parents, the unions, the grandparents.

use gpui::{AnyElement, Role, SharedString, div, prelude::*, px, rgb};
use saga_model::baseobj::Handle;
use saga_model::person::Person;

use crate::i18n::{gramps, tr};
use crate::person::card::PersonCard;
use crate::person::home_link::Side;
use crate::person::sheet::components::actions::{FamilyEdit, SheetEdit};
use crate::person::sheet::components::layout::{block_title, edit_button};
use crate::person::sheet::components::people::{family_link, person_link, person_row};
use crate::person::sheet::model::{PersonSheet, SpouseSummary};
use crate::ui::click::Navigate;
use crate::ui::colors;
use crate::ui::selectable::selectable;
use crate::ui::text::{small_text, text_action};

/// The family: the parents with the siblings, then the half-siblings, and the unions with the children, then the grandparents with the uncles and aunts, in two columns when the page is wide.
pub(crate) fn render_families(
    sheet: &PersonSheet,
    nav: &dyn Fn(Handle) -> Navigate,
    family_nav: &dyn Fn(Handle) -> Navigate,
    edit: Option<&SheetEdit>,
    wide: bool,
) -> impl IntoElement {
    let couple = |family: &'_ crate::person::sheet::model::ParentFamily| -> Vec<PersonCard> {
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

    for (h, half) in sheet.half_siblings.iter().enumerate() {
        parents.push(render_family(
            FamilyBlock {
                key: format!("half{h}"),
                title: match half.side {
                    Side::Father => tr("Other union of the father"),
                    Side::Mother => tr("Other union of the mother"),
                },
                handle: &half.handle,
                couple: half.other_parent.iter().collect(),
                summary: None,
                marriage: half.marriage.clone(),
                caption: Some(tr("Half-siblings")),
                children: &half.children,
            },
            nav,
            family_nav,
            edit,
        ));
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

/// A family of the page: a couple with a click to its view and its editor, their marriage, then the children under it.
struct FamilyBlock<'a> {
    /// What its elements are named after: `parents0`, `half0`, `union0`, `grandparents0`.
    key: String,
    title: String,
    handle: &'a Handle,
    couple: Vec<&'a PersonCard>,
    /// Under the couple: who the spouse was.
    summary: Option<AnyElement>,
    marriage: String,
    /// What the children are to the person: "Siblings", "Half-siblings", "Uncles and aunts".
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
            small_text(selectable(
                format!("{key}-marriage-text"),
                format!("⚭ {}", block.marriage),
            ))
            .debug_selector(move || selector.clone()),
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
                spouse.death.as_ref().map(|death| {
                    small_text(selectable(format!("{key}-death"), format!("† {death}")))
                }),
            )
            .into_any_element(),
    )
}
