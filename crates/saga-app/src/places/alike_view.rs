//! "Places that look alike", opened from the list of places: each group of places that may be the same one written otherwise, to merge or to set aside as different places.
//!
//! A Saga addition (`port/notes.md`, M9, "Places that look alike"); the search is in `saga_calc::tool::alikeplaces`, and a merge goes through the dialog of `crate::places::places_view`. The mock-up was approved by the user.

use std::collections::HashSet;

use gpui::{
    Context, EventEmitter, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
    Role, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
    px, rgb,
};
use saga_calc::tool::alikeplaces::own_name;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::placetype::PlaceType;
use saga_usecases::places;

use crate::i18n::{gramps, tr};
use crate::places::places_view::{Item, item};
use crate::ui::form::{button, link};
use crate::ui::{fonts, theme};

/// The most groups shown at once; the next ones come as these are dealt with.
const SHOWN: usize = 50;

/// Places that look like the same one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// The name of the place the merge proposes to keep, without what follows it.
    pub name: String,
    pub items: Vec<Item>,
    /// Their names differ by one letter.
    pub slip: bool,
}

/// What the page asks of the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlikeEvent {
    Back,
    Merge(Vec<Handle>),
    /// They are different places: do not propose them together again.
    Different(Vec<Handle>),
    /// Propose again those said to be different.
    Forget,
}

/// The page of the places that look alike.
#[derive(Default)]
pub struct AlikeView {
    pub groups: Vec<Group>,
    /// How many groups were said to be different places.
    pub set_aside: usize,
    /// The places left out of the merge of their group.
    unticked: HashSet<Handle>,
}

impl EventEmitter<AlikeEvent> for AlikeView {}

impl AlikeView {
    /// Read the tree again.
    pub fn load(&mut self, db: &DbGeneric, cx: &mut Context<Self>) {
        let found = places::alike(db).unwrap_or_else(|error| {
            log::error!("places that look alike: {error}");
            Vec::new()
        });
        let unknown = PlaceType::default().to_string();
        self.groups = found
            .into_iter()
            .filter_map(|alike| {
                let best = places::best(db, &alike.handles)?;
                let mut handles = alike.handles;
                handles.sort_by_key(|h| *h != best);
                let mut items: Vec<Item> = handles.iter().filter_map(|h| item(db, h)).collect();
                // An unknown type alone says nothing.
                for item in items.iter_mut().filter(|i| i.context == unknown) {
                    item.context.clear();
                }
                Some(Group {
                    name: own_name(&db.get_place_from_handle(&best).ok()?),
                    items,
                    slip: alike.slip,
                })
            })
            .collect();
        self.set_aside = places::distinct(db).len();
        cx.notify();
    }

    /// Take a place in the merge of its group, or leave it out.
    pub fn toggle(&mut self, handle: &Handle, cx: &mut Context<Self>) {
        if !self.unticked.remove(handle) {
            self.unticked.insert(handle.clone());
        }
        cx.notify();
    }

    /// The places ticked in a group.
    pub fn ticked(&self, group: &Group) -> Vec<Handle> {
        group
            .items
            .iter()
            .map(|i| i.handle.clone())
            .filter(|h| !self.unticked.contains(h))
            .collect()
    }

    fn render_group(&self, at: usize, group: &Group, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = |text: String| {
            div()
                .text_size(px(12.))
                .text_color(rgb(theme::MUTED))
                .child(text)
        };
        let ticked = self.ticked(group);
        let ready = ticked.len() > 1;
        let all: Vec<Handle> = group.items.iter().map(|i| i.handle.clone()).collect();
        let lines = group.items.iter().enumerate().map(|(i, item)| {
            let handle = item.handle.clone();
            let id = format!("alike-{at}-tick-{i}");
            let selector = id.clone();
            let on = ticked.contains(&handle);
            div()
                .id(SharedString::from(id))
                .debug_selector(move || selector.clone())
                .role(Role::CheckBox)
                .aria_label(item.name.clone())
                .flex()
                .items_start()
                .gap_3()
                .py_1()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.toggle(&handle, cx)))
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(theme::MUTED))
                        .child(if on { "☑" } else { "☐" }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(item.name.clone())
                        .when(!item.context.is_empty(), |d| {
                            d.child(muted(item.context.clone()))
                        }),
                )
                .child(muted(item.uses.clone()).flex_none())
        });
        div()
            .id(SharedString::from(format!("alike-{at}")))
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL))
            .text_size(px(13.))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_3()
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(group.name.clone()),
                    )
                    .when(group.slip, |d| {
                        d.child(muted(tr("One letter of difference: check before merging.")))
                    }),
            )
            .children(lines)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        button(
                            format!("alike-{at}-different"),
                            tr("Different places"),
                            false,
                        )
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(AlikeEvent::Different(all.clone()))
                        })),
                    )
                    .child(
                        button(format!("alike-{at}-merge"), tr("Merge…"), ready)
                            .when(!ready, |d| d.text_color(rgb(theme::MUTED)).cursor_default())
                            .when(ready, |d| {
                                d.on_click(cx.listener(move |_, _, _, cx| {
                                    cx.emit(AlikeEvent::Merge(ticked.clone()))
                                }))
                            }),
                    ),
            )
    }
}

impl Render for AlikeView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hidden = self.groups.len().saturating_sub(SHOWN);
        let shown: Vec<_> = self
            .groups
            .iter()
            .take(SHOWN)
            .enumerate()
            .map(|(at, group)| self.render_group(at, group, cx).into_any_element())
            .collect();
        let muted = |text: String| div().text_color(rgb(theme::MUTED)).child(text);
        div()
            .id("alike-places")
            .debug_selector(|| "alike-places".to_owned())
            .role(Role::Main)
            .aria_label(tr("Places that look alike"))
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .text_size(px(13.))
            .child(
                div()
                    .max_w(px(900.))
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        // In a row, so that only its text answers to a click.
                        div().flex().child(
                            link("alike-back", format!("‹ {}", gramps("Places")))
                                .debug_selector(|| "alike-back".to_owned())
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(AlikeEvent::Back))),
                        ),
                    )
                    .child(
                        div()
                            .font_family(fonts::TITLE)
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr("Places that look alike")),
                    )
                    .child(muted(tr(
                        "The same name, whatever the capitals, the accents and the dashes, or one letter apart. Nothing is merged without you: untick the places that are not the same one.",
                    )))
                    .when(shown.is_empty(), |d| {
                        d.child(
                            div()
                                .py_6()
                                .child(tr("No places look alike any more.")),
                        )
                    })
                    .children(shown)
                    .when(hidden > 0, |d| {
                        d.child(muted(
                            tr("Groups left to show after these: %d").replace("%d", &hidden.to_string()),
                        ))
                    })
                    .when(self.set_aside > 0, |d| {
                        d.child(
                            div()
                                .flex()
                                .gap_2()
                                .child(muted(
                                    tr("Groups set aside as different places: %d")
                                        .replace("%d", &self.set_aside.to_string()),
                                ))
                                .child(
                                    link("alike-forget", tr("Propose them again"))
                                        .debug_selector(|| "alike-forget".to_owned())
                                        .on_click(cx.listener(|_, _, _, cx| {
                                            cx.emit(AlikeEvent::Forget)
                                        })),
                                ),
                        )
                    }),
            )
    }
}
