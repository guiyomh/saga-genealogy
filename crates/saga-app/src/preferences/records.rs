//! "Records to find" in the Preferences: from which level a record is complete, and whether the sheet unfolds what is to be done (`crate::todo`).

use std::sync::atomic::Ordering;

use gpui::{AnyElement, Context, FontWeight, Role, SharedString, div, prelude::*, px, rgb};
use saga_calc::records::Level;
use saga_calc::records::score::{Board, board};
use saga_db::DbGeneric;

use super::{FILE, Preferences, PreferencesEvent, heading, hint, saga_manager};
use crate::i18n::tr;
use crate::todo::model::level_choice;
use crate::ui::theme;

/// The level of the open tree, and how many records of the ancestors have reached each one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Levels {
    pub wanted: Level,
    pub reached: Vec<(Level, usize)>,
    pub total: usize,
}

impl Levels {
    pub fn of(db: &DbGeneric) -> Self {
        let board = match db.get_default_handle() {
            Some(home) if !home.is_empty() => board(db, &home),
            _ => Board {
                wanted: saga_calc::records::wanted(db),
                ..Board::default()
            },
        };
        Levels {
            wanted: board.wanted,
            reached: Level::ALL.map(|level| (level, board.count(level))).to_vec(),
            total: board.records.len(),
        }
    }
}

/// The key of the panel "To do" of a person's sheet.
pub(super) const SHEET_OPEN: &str = "interface.sheet-todo-open";

/// Whether the panel "To do" of a person's sheet is unfolded: it is, until the user folds it.
pub fn sheet_todo_open() -> bool {
    let manager = saga_manager();
    let m = manager.lock().unwrap_or_else(|e| e.into_inner());
    m.get(SHEET_OPEN).map_or(true, |v| v.truth())
}

pub fn set_sheet_todo_open(open: bool) {
    let manager = saga_manager();
    let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
    let _ = m.set(SHEET_OPEN, open);
    if FILE.load(Ordering::Relaxed) {
        let _ = m.save(None, None);
    }
}

/// "A record is complete when it is…".
pub(super) fn panel(
    levels: Option<&Levels>,
    readonly: bool,
    cx: &mut Context<Preferences>,
) -> AnyElement {
    let panel = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(heading(tr("Records to find")));
    let Some(levels) = levels else {
        return panel
            .child(hint(tr(
                "These settings are those of the open tree: open one to change them.",
            )))
            .into_any_element();
    };
    let choices = levels.reached.iter().map(|(level, count)| {
        let level = *level;
        let on = level == levels.wanted;
        let selector = format!("pref-level-{}", level.key());
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .role(Role::RadioButton)
            .aria_label(level_choice(level))
            .flex()
            .items_center()
            .gap_3()
            .px_3p5()
            .py_2p5()
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(if on { theme::ACCENT } else { theme::LINE }))
            .bg(rgb(if on { theme::ACCENT_TINT } else { theme::PANEL }))
            .text_size(px(14.))
            .child(
                div()
                    .size(px(16.))
                    .flex_none()
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(if on { theme::ACCENT } else { 0xb8bfbb }))
                    .bg(rgb(theme::PANEL))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(on, |d| {
                        d.child(div().size(px(8.)).rounded_full().bg(rgb(theme::ACCENT)))
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(level_choice(level)),
                    )
                    .child(hint(
                        tr("%(done)d records of %(total)d today")
                            .replace("%(done)d", &count.to_string())
                            .replace("%(total)d", &levels.total.to_string()),
                    )),
            )
            .when(!readonly, |d| {
                d.cursor_pointer().on_click(
                    cx.listener(move |_, _, _, cx| cx.emit(PreferencesEvent::RecordLevel(level))),
                )
            })
    });
    panel
        .child(
            div()
                .text_size(px(14.))
                .child(tr("A record is complete when it is:")),
        )
        .children(choices)
        .child(hint(tr(
            "The score, the list “To do” and the lights follow this choice. It is kept with the tree: everyone who shares it sees the same score.",
        )))
        .into_any_element()
}
