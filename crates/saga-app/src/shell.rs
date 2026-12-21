//! The main window: the left rail, the welcome screen when no tree is open, and the person list of the open tree.
//!
//! The welcome screen is what Gramps does with its empty database (gramps/gen/db/dummydb.py, `n/a`): the open tree is an `Option`, and without one the window offers New, Open and the recent trees. The person sheet, family, tree, search and import views come in the next batches (`port/plans/etape-7.md`).

use std::ops::Range;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui::{
    Context, Entity, FontWeight, PathPromptOptions, PromptLevel, Role, SharedString,
    UniformListScrollHandle, Window, div, prelude::*, px, rgb, uniform_list,
};
use gpui_component::input::{Input, InputEvent, InputState};

use crate::app::{self, error_dialog};
use crate::i18n::{gramps, tr};
use crate::session::{self, OpenError, Tree};
use crate::{fonts, theme};

/// The height of a person list row.
pub const ROW_HEIGHT: f32 = 30.;

/// The sections of the left rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Person,
    Family,
    Tree,
    Search,
    Exchange,
}

impl Section {
    const ALL: [Section; 5] = [
        Section::Person,
        Section::Family,
        Section::Tree,
        Section::Search,
        Section::Exchange,
    ];

    fn label(self) -> String {
        match self {
            Section::Person => tr("Person"),
            Section::Family => tr("Family"),
            Section::Tree => tr("Tree"),
            Section::Search => tr("Search"),
            Section::Exchange => tr("Import and export"),
        }
    }

    /// Available in this batch.
    fn enabled(self) -> bool {
        self == Section::Person
    }
}

/// The main window's view.
pub struct Workspace {
    tree: Option<Tree>,
    /// A tree being opened on a background thread.
    opening: Option<PathBuf>,
    /// Indexes into `tree.people` of the rows the filter keeps.
    filtered: Vec<usize>,
    filter: Entity<InputState>,
    list_scroll: UniformListScrollHandle,
    selected: Option<String>,
    section: Section,
    status: SharedString,
}

impl Workspace {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr("Filter by name or ID")));
        cx.subscribe_in(&filter, window, |this, state, event: &InputEvent, _, cx| {
            if let InputEvent::Change = event {
                let text = state.read(cx).value().to_lowercase();
                this.apply_filter(&text);
                cx.notify();
            }
        })
        .detach();
        cx.on_app_quit(|this, _| {
            if let Some(tree) = this.tree.take() {
                tree.close();
            }
            async {}
        })
        .detach();
        Workspace {
            tree: None,
            opening: None,
            filtered: Vec::new(),
            filter,
            list_scroll: UniformListScrollHandle::new(),
            selected: None,
            section: Section::Person,
            status: SharedString::default(),
        }
    }

    /// The open tree.
    pub fn tree(&self) -> Option<&Tree> {
        self.tree.as_ref()
    }

    /// The rows the list shows, in order.
    pub fn visible_rows(&self) -> Vec<&session::ListRow> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        self.filtered.iter().map(|&i| &tree.people[i]).collect()
    }

    /// The selected person's handle.
    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// Select a person of the list.
    pub fn select(&mut self, handle: &str, cx: &mut Context<Self>) {
        self.selected = Some(handle.to_owned());
        cx.notify();
    }

    /// Keep the rows whose name or ID contains `text` (lower case).
    pub fn apply_filter(&mut self, text: &str) {
        let Some(tree) = &self.tree else {
            self.filtered.clear();
            return;
        };
        self.filtered = if text.is_empty() {
            (0..tree.people.len()).collect()
        } else {
            tree.people
                .iter()
                .enumerate()
                .filter(|(_, row)| row.search.contains(text))
                .map(|(i, _)| i)
                .collect()
        };
    }

    /// Show a tree that has been opened, or the error that kept it closed. A locked tree asks whether to break the lock, as gramps/gui/dbman.py does.
    pub fn loaded(
        &mut self,
        path: PathBuf,
        result: Result<Tree, OpenError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opening = None;
        match result {
            Ok(tree) => self.set_tree(tree, window, cx),
            Err(error @ OpenError::Locked(_)) => {
                let answer = window.prompt(
                    PromptLevel::Warning,
                    &error.title(),
                    Some(&error.message()),
                    &[tr("Break lock").as_str(), gramps("Cancel").as_str()],
                    cx,
                );
                cx.spawn_in(window, async move |this, cx| {
                    if answer.await == Ok(0) {
                        let _ = this.update_in(cx, |this, window, cx| {
                            this.open_path(path, true, window, cx)
                        });
                    }
                })
                .detach();
            }
            Err(error) => {
                if matches!(error, OpenError::Missing(_)) {
                    saga_db::recentfiles::remove_filename(&path.to_string_lossy());
                    app::set_menus(cx);
                }
                error_dialog(window, &error, cx);
            }
        }
        cx.notify();
    }

    /// Replace the open tree.
    pub fn set_tree(&mut self, tree: Tree, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(old) = self.tree.take() {
            old.close();
        }
        window.set_window_title(&format!("{} — Saga", tree.title));
        self.status =
            SharedString::from(tr("People: %d").replace("%d", &tree.people.len().to_string()));
        self.selected = tree.people.first().map(|row| row.row.handle.clone());
        self.tree = Some(tree);
        let text = self.filter.read(cx).value().to_lowercase();
        self.apply_filter(&text);
        app::set_menus(cx);
        cx.notify();
    }

    /// File > Close.
    pub fn close_tree(&mut self, cx: &mut Context<Self>) {
        if let Some(tree) = self.tree.take() {
            tree.close();
        }
        self.filtered.clear();
        self.selected = None;
        self.status = SharedString::default();
        cx.notify();
    }

    /// Open the tree at `path` on a background thread; the window stays responsive.
    pub fn open_path(
        &mut self,
        path: PathBuf,
        force_unlock: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree.as_ref().is_some_and(|tree| tree.path == path) {
            return;
        }
        self.opening = Some(path.clone());
        self.status =
            SharedString::from(tr("Opening %s…").replace("%s", &path.display().to_string()));
        cx.notify();
        let (tx, rx) = mpsc::channel();
        let thread_path = path.clone();
        std::thread::spawn(move || {
            let started = Instant::now();
            let result = session::read_tree(&thread_path, force_unlock);
            let _ = tx.send((result, started.elapsed()));
        });
        cx.spawn_in(window, async move |this, cx| {
            let (result, took) = loop {
                match rx.try_recv() {
                    Ok(message) => break message,
                    Err(mpsc::TryRecvError::Empty) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(10))
                            .await;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            };
            log::info!("opened {} in {} ms", path.display(), took.as_millis());
            let _ = this.update_in(cx, |this, window, cx| {
                let result = result.and_then(session::open_prepared);
                this.loaded(path, result, window, cx)
            });
        })
        .detach();
    }

    /// File > Open…: the platform's file dialog, then [`Self::open_path`].
    pub fn open_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from(tr("Open"))),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.open_path(path, false, window, cx)
                });
            }
        })
        .detach();
    }

    /// File > New Family Tree…: the platform's save dialog, then a new `.saga` file.
    pub fn new_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let directory = dirs_home();
        let path = cx.prompt_for_new_path(&directory, Some(&format!("{}.saga", tr("Family Tree"))));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = path.await {
                let _ = this.update_in(cx, |this, window, cx| match session::create_tree(&path) {
                    Ok(tree) => this.set_tree(tree, window, cx),
                    Err(error) => error_dialog(window, &error, cx),
                });
            }
        })
        .detach();
    }

    fn render_rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rail = div()
            .id("rail")
            .role(Role::Navigation)
            .aria_label(tr("Views"))
            .w(px(168.))
            .h_full()
            .flex()
            .flex_col()
            .gap_1()
            .p_3()
            .bg(rgb(theme::PANEL))
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .child(
                div()
                    .px_2()
                    .pb_4()
                    .font_family(fonts::TITLE)
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::ACCENT))
                    .child("Saga"),
            );
        for section in Section::ALL {
            let active = self.section == section && self.tree.is_some();
            let enabled = section.enabled() && self.tree.is_some();
            rail = rail.child(
                div()
                    .id(SharedString::from(format!("rail-{section:?}")))
                    .role(Role::Button)
                    .aria_label(section.label())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_sm()
                    .when(active, |d| {
                        d.bg(rgb(theme::ACCENT_TINT)).text_color(rgb(theme::ACCENT))
                    })
                    .when(!active && enabled, |d| {
                        d.text_color(rgb(theme::INK))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                    })
                    .when(!enabled, |d| d.text_color(rgb(theme::LINE)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if enabled {
                            this.section = section;
                            cx.notify();
                        }
                    }))
                    .child(section.label()),
            );
        }
        rail
    }

    fn render_welcome(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |id: &'static str, label: String| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label.clone())
                .px_4()
                .py_2()
                .rounded_md()
                .bg(rgb(theme::ACCENT))
                .text_color(rgb(theme::PANEL))
                .text_sm()
                .cursor_pointer()
                .child(label)
        };
        let mut recent = div()
            .id("recent")
            .role(Role::List)
            .aria_label(tr("Recent family trees"))
            .flex()
            .flex_col()
            .w(px(460.))
            .rounded_md()
            .border_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(theme::PANEL));
        let items = session::recent_trees();
        if items.is_empty() {
            recent = recent.child(
                div()
                    .p_4()
                    .text_sm()
                    .text_color(rgb(theme::MUTED))
                    .child(tr("No recent family tree")),
            );
        }
        for (i, item) in items.into_iter().enumerate() {
            let path = PathBuf::from(&item.path);
            recent = recent.child(
                div()
                    .id(("recent-item", i))
                    .role(Role::ListItem)
                    .aria_label(item.name.clone())
                    .flex()
                    .flex_col()
                    .px_4()
                    .py_2()
                    .when(i > 0, |d| d.border_t_1().border_color(rgb(theme::LINE)))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_path(path.clone(), false, window, cx)
                    }))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::INK))
                            .child(item.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::MUTED))
                            .child(item.path.clone()),
                    ),
            );
        }
        div()
            .id("welcome")
            .role(Role::Main)
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_6()
            .child(
                div()
                    .font_family(fonts::TITLE)
                    .text_3xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::INK))
                    .child(tr("Welcome to Saga")),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(
                        button("welcome-new", tr("New Family Tree…"))
                            .on_click(cx.listener(|this, _, window, cx| this.new_tree(window, cx))),
                    )
                    .child(
                        button("welcome-open", tr("Open…")).on_click(
                            cx.listener(|this, _, window, cx| this.open_dialog(window, cx)),
                        ),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::ACCENT))
                    .child(tr("Open Recent").to_uppercase()),
            )
            .child(recent)
            .when_some(self.opening.as_ref(), |d, _| {
                d.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::MUTED))
                        .child(self.status.clone()),
                )
            })
    }

    fn render_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected.clone();
        div()
            .id("people")
            .role(Role::List)
            .aria_label(gramps("People"))
            .w(px(340.))
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::PANEL))
            .border_r_1()
            .border_color(rgb(theme::LINE))
            .child(div().p_3().child(Input::new(&self.filter)))
            .child(
                div()
                    .px_3()
                    .pb_2()
                    .text_xs()
                    .text_color(rgb(theme::MUTED))
                    .child(tr("People: %d").replace("%d", &self.filtered.len().to_string())),
            )
            .child(
                uniform_list(
                    "people-list",
                    self.filtered.len(),
                    cx.processor(move |this, range: Range<usize>, _window, cx| {
                        let Some(tree) = &this.tree else {
                            return Vec::new();
                        };
                        range
                            .map(|i| {
                                let row = &tree.people[this.filtered[i]];
                                let handle = row.row.handle.clone();
                                let is_selected = selected.as_deref() == Some(handle.as_str());
                                div()
                                    .id(i)
                                    .role(Role::ListItem)
                                    .aria_label(format!("{} {}", row.label, row.row.gramps_id))
                                    .h(px(ROW_HEIGHT))
                                    .px_3()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_sm()
                                    .cursor_pointer()
                                    .when(is_selected, |d| d.bg(rgb(theme::ACCENT_TINT)))
                                    .hover(|d| d.bg(rgb(theme::HOVER)))
                                    .on_click(
                                        cx.listener(move |this, _, _, cx| this.select(&handle, cx)),
                                    )
                                    .child(
                                        div()
                                            .size(px(8.))
                                            .rounded_full()
                                            .bg(rgb(theme::gender_color(row.row.gender))),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_color(rgb(theme::INK))
                                            .child(row.label.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(theme::MUTED))
                                            .child(row.row.gramps_id.clone()),
                                    )
                            })
                            .collect()
                    }),
                )
                .track_scroll(&self.list_scroll)
                .flex_1(),
            )
    }

    fn render_person(&self) -> impl IntoElement {
        let person = self.tree.as_ref().and_then(|tree| {
            let handle = self.selected.as_deref()?;
            tree.people.iter().find(|row| row.row.handle == handle)
        });
        div()
            .id("person")
            .role(Role::Main)
            .flex_1()
            .h_full()
            .p_8()
            .when_some(person, |d, row| {
                d.child(
                    div()
                        .font_family(fonts::TITLE)
                        .text_2xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child(format!("{} {}", row.row.given_name, row.row.surname)),
                )
                .child(
                    div()
                        .mt_1()
                        .text_xs()
                        .text_color(rgb(theme::ACCENT))
                        .child(row.row.gramps_id.clone()),
                )
            })
    }
}

/// The user's home directory, where New… proposes to save.
fn dirs_home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = if self.tree.is_some() {
            div()
                .flex()
                .flex_1()
                .overflow_hidden()
                .child(self.render_list(cx))
                .child(self.render_person())
                .into_any_element()
        } else {
            self.render_welcome(cx).into_any_element()
        };
        div()
            .id("workspace")
            .role(Role::Application)
            .aria_label("Saga")
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(theme::BG))
            .font_family(fonts::TEXT)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .overflow_hidden()
                    .child(self.render_rail(cx))
                    .child(body),
            )
            .child(
                div()
                    .id("status")
                    .role(Role::Status)
                    .h(px(26.))
                    .px_4()
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_color(rgb(theme::LINE))
                    .bg(rgb(theme::PANEL))
                    .text_xs()
                    .text_color(rgb(theme::MUTED))
                    .child(self.status.clone()),
            )
    }
}
