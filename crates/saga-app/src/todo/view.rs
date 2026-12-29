//! The "To do" screen, drawn: the score of the ancestors with its branches, then the records to be found and the tasks, to be finished, noted, and where the lines stop. It asks the window for everything it does not do itself ([`TodoEvent`]).

use std::collections::HashMap;

use gpui::{
    AnyElement, Context, EventEmitter, FontWeight, ListAlignment, ListOffset, ListState, Role,
    SharedString, Window, div, list, prelude::*, px, relative, rgb,
};
use saga_calc::records::Level;
use saga_calc::records::score::{Board, Branch, board, percent};
use saga_db::DbGeneric;
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::todo::components::item::{Do, item_actions, item_text};
use crate::todo::model::{
    self, Group, Grouping, Item, Lists, Row, Tab, branch_name, count_label, level_choice,
    level_reached, level_rule,
};
use crate::ui::click::Navigate;
use crate::ui::form::chip;
use crate::ui::picture::icon;
use crate::ui::text::{muted, text_action};
use crate::ui::{colors, fonts, theme};

/// What the screen asks of the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TodoEvent {
    /// Show the sheet of a person.
    Show(Handle),
    /// Something to do about a record of a person.
    Do(Do, Handle, Box<Item>),
    /// The level from which a record is complete.
    SetLevel(Level),
}

/// A line of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Score,
    Tabs,
    /// There is nothing in the list.
    Empty,
    /// A group, by its place.
    Group(usize),
    /// A line of the list, by its place.
    Row(usize),
}

pub struct TodoView {
    /// Whose ancestors they are; `None` without a home person.
    root: Option<String>,
    board: Board,
    lists: Lists,
    writable: bool,
    tab: Tab,
    grouping: Grouping,
    /// The branch shown alone.
    branch: Option<u8>,
    /// The groups the user has opened or closed.
    opened: HashMap<(Grouping, u32), bool>,
    choosing: bool,
    groups: Vec<Group>,
    lines: Vec<Line>,
    scroll: ListState,
}

impl EventEmitter<TodoEvent> for TodoView {}

impl Default for TodoView {
    fn default() -> Self {
        TodoView {
            root: None,
            board: Board::default(),
            lists: Lists::default(),
            writable: false,
            tab: Tab::default(),
            grouping: Grouping::default(),
            branch: None,
            opened: HashMap::new(),
            choosing: false,
            groups: Vec::new(),
            lines: Vec::new(),
            scroll: ListState::new(0, ListAlignment::Top, px(400.)),
        }
    }
}

impl TodoView {
    /// Read the tree again.
    pub fn load(&mut self, db: &DbGeneric, writable: bool, cx: &mut Context<Self>) {
        self.writable = writable;
        let root = db
            .get_default_handle()
            .and_then(|h| db.get_person_from_handle(&h).ok());
        match &root {
            Some(root) => {
                self.board = board(db, root.handle.as_deref().unwrap_or_default());
            }
            None => {
                self.board = Board::default();
            }
        }
        self.lists = model::lists(db, root.as_ref(), &self.board);
        self.root = root.map(|root| crate::person::card::card(db, &root).name);
        if self.tab == Tab::Finish && self.board.wanted == Level::Sourced {
            self.tab = Tab::Find;
        }
        if !self
            .board
            .branches
            .iter()
            .any(|b| Some(b.sosa) == self.branch)
        {
            self.branch = None;
        }
        self.arrange(cx);
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    /// The lines of the list shown, in the branch shown.
    pub fn rows(&self) -> Vec<&Row> {
        let rows = self.lists.rows(self.tab);
        self.groups
            .iter()
            .flat_map(|group| group.rows.iter().map(|i| &rows[*i]))
            .collect()
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.arrange(cx);
    }

    pub fn set_grouping(&mut self, grouping: Grouping, cx: &mut Context<Self>) {
        self.grouping = grouping;
        self.arrange(cx);
    }

    /// Show a branch alone, or all of them.
    pub fn set_branch(&mut self, branch: Option<u8>, cx: &mut Context<Self>) {
        self.branch = branch;
        self.arrange(cx);
    }

    /// How many lines of a group are tasks.
    fn tasks(&self, group: &Group) -> usize {
        let rows = self.lists.rows(self.tab);
        let of_task = |i: &&usize| rows[**i].item.as_ref().is_some_and(Item::is_task);
        group.rows.iter().filter(of_task).count()
    }

    /// The first two groups are open until the user says otherwise, and those with a task: the user looks for what they wrote.
    fn is_open(&self, at: usize) -> bool {
        let key = (self.grouping, self.groups[at].key);
        self.opened
            .get(&key)
            .copied()
            .unwrap_or_else(|| at < 2 || self.tasks(&self.groups[at]) > 0)
    }

    fn toggle(&mut self, at: usize, cx: &mut Context<Self>) {
        let open = self.is_open(at);
        let key = (self.grouping, self.groups[at].key);
        self.opened.insert(key, !open);
        self.arrange(cx);
    }

    /// Lay the lines out again, the page staying where it is.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        self.groups = model::groups(
            self.lists.rows(self.tab),
            &self.board.branches,
            self.grouping,
            self.branch,
        );
        let mut lines = vec![Line::Score, Line::Tabs];
        if self.groups.is_empty() {
            lines.push(Line::Empty);
        }
        for (at, group) in self.groups.iter().enumerate() {
            lines.push(Line::Group(at));
            if self.is_open(at) {
                lines.extend(group.rows.iter().map(|row| Line::Row(*row)));
            }
        }
        let top = self.scroll.logical_scroll_top();
        self.scroll.reset(lines.len());
        self.scroll.scroll_to(ListOffset {
            item_ix: top.item_ix.min(lines.len() - 1),
            ..top
        });
        self.lines = lines;
        cx.notify();
    }

    fn render_line(&mut self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let line = match self.lines.get(at) {
            Some(Line::Score) => self.render_score(cx).into_any_element(),
            Some(Line::Tabs) => self.render_tabs(cx).into_any_element(),
            Some(Line::Empty) => div()
                .px_4()
                .py_6()
                .child(muted(match self.tab {
                    Tab::Find => tr("Every record has a source, and no task is left."),
                    Tab::Finish => tr("Nothing is left to finish."),
                    Tab::Searches => tr("You have not noted anything yet."),
                    Tab::Ends => tr("Every line goes on."),
                }))
                .into_any_element(),
            Some(Line::Group(group)) => self.render_group(*group, cx).into_any_element(),
            Some(Line::Row(row)) => self.render_row(*row, cx).into_any_element(),
            None => div().into_any_element(),
        };
        div()
            .px_7()
            .child(div().max_w(px(1180.)).child(line))
            .into_any_element()
    }

    /// Why there is no score.
    fn nobody(&self) -> Option<String> {
        match &self.root {
            None => Some(tr(
                "The tree has no home person yet: choose one, and Saga lists the records of their ancestors.",
            )),
            Some(root) if self.board.ancestors.is_empty() => {
                Some(tr("The tree has no ancestor of %s yet.").replace("%s", root))
            }
            Some(_) => None,
        }
    }

    fn render_score(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(text) = self.nobody() {
            return div()
                .pt_6()
                .flex()
                .flex_col()
                .gap_2()
                .child(page_title())
                .child(muted(text));
        }
        let total = self.board.records.len();
        let wanted = self.board.wanted;
        let done = self.board.count(wanted);
        let bars = Level::ALL
            .into_iter()
            .filter(|level| *level <= wanted)
            .map(|level| {
                let count = self.board.count(level);
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .mt_2()
                    .text_size(px(14.))
                    .child(div().w(px(160.)).flex_none().child(level_reached(level)))
                    .child(bar(&[(count, theme::ACCENT)], total))
                    .child(
                        div()
                            .w(px(40.))
                            .flex_none()
                            .text_right()
                            .font_weight(FontWeight::MEDIUM)
                            .child(count.to_string()),
                    )
            });
        let choices = self.choosing.then(|| {
            div()
                .flex()
                .flex_col()
                .gap_1p5()
                .my_2()
                .children(Level::ALL.into_iter().map(|level| {
                    chip(
                        format!("todo-level-{}", level.key()),
                        level_choice(level),
                        level == wanted,
                    )
                    .debug_selector(move || format!("todo-level-{}", level.key()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choosing = false;
                        cx.emit(TodoEvent::SetLevel(level));
                        cx.notify();
                    }))
                }))
        });
        let score = div()
            .flex_1()
            .min_w(px(320.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .gap_3()
                    .child(
                        div()
                            .id("todo-percent")
                            .debug_selector(|| "todo-percent".to_owned())
                            .font_family(fonts::TITLE)
                            .text_size(px(44.))
                            .line_height(px(50.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::ACCENT))
                            .child(percent_text(done, total)),
                    )
                    .child(
                        div().font_weight(FontWeight::MEDIUM).child(
                            tr("%(done)d complete records of %(total)d")
                                .replace("%(done)d", &done.to_string())
                                .replace("%(total)d", &total.to_string()),
                        ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .text_size(px(14.))
                    .text_color(rgb(colors::TEXT_2))
                    .child(level_rule(wanted))
                    .when(self.writable, |d| {
                        d.child(text_action(
                            "todo-level",
                            tr("Change"),
                            Box::new(cx.listener(|this, _, _, cx| {
                                this.choosing = !this.choosing;
                                cx.notify();
                            })),
                        ))
                    }),
            )
            .children(choices)
            .children(bars);
        let mut branches = Vec::new();
        for branch in &self.board.branches {
            branches.push(self.render_branch(branch, cx).into_any_element());
        }
        div()
            .pt_6()
            .child(page_title())
            .children(
                self.root
                    .as_ref()
                    .map(|root| muted(tr("The ancestors of %s").replace("%s", root))),
            )
            .child(
                div()
                    .mt_4()
                    .p_6()
                    .flex()
                    .flex_wrap()
                    .gap_x_10()
                    .gap_y_6()
                    .rounded(px(14.))
                    .bg(rgb(theme::PANEL))
                    .child(score)
                    .when(!self.board.branches.is_empty(), |d| {
                        d.child(
                            div()
                                .flex_1()
                                .min_w(px(460.))
                                .child(
                                    div()
                                        .font_family(fonts::TITLE)
                                        .text_size(px(16.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme::ACCENT))
                                        .child(tr("By branch")),
                                )
                                .children(branches),
                        )
                    }),
            )
    }

    fn render_branch(&self, branch: &Branch, cx: &mut Context<Self>) -> impl IntoElement {
        let sosa = branch.sosa;
        let on = self.branch == Some(sosa);
        let selector = format!("todo-branch{sosa}");
        let done = percent_text(branch.complete, branch.total);
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .role(Role::Button)
            .aria_label(format!("{}, {done}", branch_name(branch)))
            .flex()
            .items_center()
            .gap_3()
            .mt_1()
            .px_2p5()
            .py_2()
            .rounded(px(9.))
            .text_size(px(14.))
            .cursor_pointer()
            .when(on, |d| d.bg(rgb(theme::ACCENT_TINT)))
            .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
            .on_click(cx.listener(move |this, _, _, cx| {
                let next = (this.branch != Some(sosa)).then_some(sosa);
                this.set_branch(next, cx);
            }))
            .child(
                div()
                    .w(px(170.))
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM)
                    .child(branch_name(branch)),
            )
            .child(bar(
                &[
                    (branch.complete, theme::ACCENT),
                    (branch.sourced - branch.complete, colors::PARTIAL),
                ],
                branch.total,
            ))
            .child(
                div()
                    .w(px(48.))
                    .flex_none()
                    .text_right()
                    .font_weight(FontWeight::MEDIUM)
                    .child(done),
            )
            .child(
                div()
                    .w(px(120.))
                    .flex_none()
                    .text_size(px(13.))
                    .text_color(rgb(colors::MUTED_2))
                    .child(branch.since.map_or_else(String::new, |year| {
                        tr("Goes back to %s").replace("%s", &year.to_string())
                    })),
            )
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = |tab| {
            let rows = self.lists.rows(tab).iter();
            rows.filter(|row| model::in_branch(row, self.branch))
                .count()
        };
        let tabs = Tab::ALL
            .into_iter()
            .filter(|tab| *tab != Tab::Finish || self.board.wanted > Level::Sourced)
            .map(|tab| {
                chip(
                    format!("todo-tab-{tab:?}"),
                    tab.label(count(tab)),
                    tab == self.tab,
                )
                .debug_selector(move || format!("todo-tab-{tab:?}"))
                .on_click(cx.listener(move |this, _, _, cx| this.set_tab(tab, cx)))
            });
        let groupings = [
            (Grouping::Generation, tr("Generation")),
            (Grouping::Branch, tr("Branch")),
        ]
        .map(|(grouping, text)| {
            chip(
                format!("todo-by-{grouping:?}"),
                text,
                grouping == self.grouping,
            )
            .debug_selector(move || format!("todo-by-{grouping:?}"))
            .on_click(cx.listener(move |this, _, _, cx| this.set_grouping(grouping, cx)))
        });
        div()
            .pt_5()
            .pb_2()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .children(tabs)
                    .when(self.branch.is_some(), |d| {
                        d.child(text_action(
                            "todo-all-branches",
                            tr("Show every branch"),
                            Box::new(cx.listener(|this, _, _, cx| this.set_branch(None, cx))),
                        ))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .text_size(px(14.))
                    .text_color(rgb(colors::TEXT_2))
                    .child(tr("Group by"))
                    .children(groupings),
            )
    }

    fn render_group(&self, at: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let group = &self.groups[at];
        let open = self.is_open(at);
        let selector = format!("todo-group{}", group.key);
        let tasks = self.tasks(group);
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector.clone())
            .role(Role::Button)
            .aria_label(group.title.clone())
            .aria_expanded(open)
            .flex()
            .items_center()
            .gap_3()
            .mt_2()
            .px_3p5()
            .py_2()
            .rounded(px(9.))
            .bg(rgb(0xe9ece8))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::ACCENT_TINT)))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(at, cx)))
            .child(icon(
                if open { "chevron-down" } else { "expand" },
                13.,
                theme::ACCENT,
            ))
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(group.title.clone()),
            )
            .child(muted(count_label(self.tab, group.rows.len(), tasks)))
    }

    fn render_row(&self, at: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let row = &self.lists.rows(self.tab)[at];
        let key = format!("todo{at}");
        let person = row.person.clone();
        let name = format!("{key}-name");
        let who = div()
            .flex_1()
            .min_w(px(200.))
            .child(
                div()
                    .id(SharedString::from(name.clone()))
                    .debug_selector(move || name.clone())
                    .role(Role::Link)
                    .aria_label(row.name.clone())
                    .text_size(px(14.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::ACCENT))
                    .cursor_pointer()
                    .hover(|d| d.underline())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(TodoEvent::Show(person.clone()));
                    }))
                    .child(row.name.clone()),
            )
            .child(muted(row.who.clone()));
        let what = match (&row.item, &row.stop) {
            (Some(item), _) => {
                item_text(item.title.clone(), item.known.clone(), None, Some(item.dot))
            }
            (None, Some((title, text))) => item_text(title.clone(), text.clone(), None, None),
            (None, None) => div(),
        };
        let actions = row.item.as_ref().map(|item| {
            item_actions(&key, item, &|what| {
                if !self.writable && what != Do::Search {
                    return None;
                }
                let (person, item) = (row.person.clone(), Box::new(item.clone()));
                let click: Navigate = Box::new(cx.listener(move |_, _, _, cx| {
                    cx.emit(TodoEvent::Do(what, person.clone(), item.clone()));
                }));
                Some(click)
            })
        });
        div()
            .id(SharedString::from(key.clone()))
            .debug_selector(move || key.clone())
            .role(Role::ListItem)
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_5()
            .gap_y_2()
            .px_3p5()
            .py_2p5()
            .bg(rgb(theme::PANEL))
            .border_b_1()
            .border_color(rgb(colors::RULE))
            .child(who)
            .child(what.flex_1().min_w(px(240.)))
            .child(
                div()
                    .min_w(px(280.))
                    .flex_none()
                    .ml_auto()
                    .flex()
                    .justify_end()
                    .children(actions),
            )
    }
}

fn page_title() -> gpui::Div {
    div()
        .font_family(fonts::TITLE)
        .text_size(px(26.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(tr("To do"))
}

fn percent_text(done: usize, total: usize) -> String {
    tr("%s%").replace("%s", &percent(done, total).to_string())
}

/// A bar filled by counts of `total`, each in its colour.
fn bar(parts: &[(usize, u32)], total: usize) -> gpui::Div {
    div()
        .flex_1()
        .min_w(px(60.))
        .h(px(8.))
        .flex()
        .rounded(px(4.))
        .overflow_hidden()
        .bg(rgb(theme::LINE))
        .children(parts.iter().map(|(count, color)| {
            div()
                .h_full()
                .w(relative(*count as f32 / total.max(1) as f32))
                .bg(rgb(*color))
        }))
}

impl Render for TodoView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = div()
            .id("todo")
            .debug_selector(|| "todo".to_owned())
            .role(Role::Main)
            .aria_label(tr("To do"))
            .flex_1()
            .h_full()
            .min_w_0()
            .font_family(fonts::TEXT)
            .text_size(px(14.))
            .text_color(rgb(theme::INK));
        let nothing = self.lists.rows(Tab::Searches).is_empty();
        if let Some(text) = self.nobody().filter(|_| nothing) {
            return page.child(
                div()
                    .p_7()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(page_title())
                    .child(muted(text)),
            );
        }
        page.child(
            list(
                self.scroll.clone(),
                cx.processor(|this, at, _, cx| this.render_line(at, cx)),
            )
            .size_full()
            .pb_7(),
        )
    }
}
