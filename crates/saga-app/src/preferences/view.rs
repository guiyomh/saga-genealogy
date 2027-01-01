//! The Preferences window (D9): after gramps/gui/configure.py, `GrampsPreferences`, as a dialog over the main window.
//!
//! Gramps' eleven panels are listed in its order (`ConfigureDialog.__init__`: Data, General, Family Tree, Import, Limits, Colors, Symbols, ID Formats, Text, Warnings, Researcher). Saga draws the settings it reads: on Data, the name, date, place and coordinates formats, the age precision, the calendars, the leap day anniversaries, the status bar, "Consider single pa/matronymic as surname", the surname guessing and the default family relationship (`add_data_panel`); on General, "Remember last Family Tree" (`add_general_panel`) and the interface language (a Saga addition: Gramps takes it from the environment); on Family Tree, the home person, the base media path (`add_famtree_panel`), where the tree is stored and the backups; the tagging of imports (`add_import_panel`), the calculation limits (`add_limits_panel`), the colours of the graphical views (`add_color_panel`), the genealogical symbols (`add_symbols_panel`), the ID formats (`add_idformats_panel`, which apply to the open tree at once, as `update_gendb` does), the replacement texts (`add_text_panel`), the warnings (`add_warnings_panel`) and the researcher (`add_researcher_panel`). Three more panels, Saga additions, install the model that reads records (`crate::media::reading_model`), hold the search sites (`crate::search::web_search_sites`) and tell how to connect an AI assistant (`crate::preferences::assistant`). Deviations: `port/notes.md`, M7. Every change is written at once, as Gramps' `config.set` callbacks do.

mod appearance;
mod assistant;
mod data;
mod general;
mod name_formats;
mod place_formats;
pub mod records;
mod switches;

use std::path::PathBuf;
use std::sync::atomic::Ordering;

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Entity, EventEmitter, FontWeight, Role, Window, div, px, rgb, svg,
};
use gpui_component::input::{InputEvent, InputState};
use saga_calc::config::config;
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::preferences::components::form::hint;
use crate::preferences::panels::{
    COLORS, ID_FORMATS, LIMITS, Page, Panel, RESEARCHER, SYMBOLS, TEXTS,
};
use crate::settings::{
    BACKUP_PATH, FILE, backup_path, get_bool, get_int, get_text, parse_hex, saga_manager,
    scheme_color, set, set_language, set_scheme_color,
};
use crate::ui::form::{text_input, value};
use crate::ui::{fonts, theme};

/// The open tree, as the Family Tree panel shows it.
#[derive(Debug, Clone, Default)]
pub struct TreeInfo {
    pub title: String,
    pub path: String,
    /// The file's size, in bytes.
    pub size: u64,
    pub home: Option<(Handle, String)>,
    pub mediapath: Option<String>,
    /// The media folder in use, whatever sets it; `None` when its path cannot be read.
    pub media_folder: Option<PathBuf>,
    /// How many files of the tree are not in it yet, and where they are.
    pub media_elsewhere: Option<(usize, PathBuf)>,
    /// The tree's people, to change the home person.
    pub people: Vec<(Handle, String)>,
    pub readonly: bool,
    /// The tree is that of another computer, which shares it.
    pub visited: bool,
    pub records: records::Levels,
    /// The home person's primary name: the example of the name format editor.
    pub example: Option<saga_model::name::Name>,
}

/// What the window asks of the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreferencesEvent {
    Close,
    /// A setting that changes what the views show: they are drawn again.
    Changed,
    /// The ID formats changed: the open tree takes them (`update_gendb`).
    Prefixes,
    SetHome(Handle),
    /// The level from which a record is complete.
    RecordLevel(saga_calc::records::Level),
    /// The base media path, or `None` to clear it.
    MediaPath(Option<String>),
    /// "Choose…" of the base media path.
    ChooseMediaPath,
    /// Take the files that are still elsewhere to the media folder.
    MoveMedia,
    /// Open the media folder in the system's file manager.
    ShowMediaFolder,
    /// "Choose…" of the backup folder.
    ChooseBackupPath,
    /// The custom name formats changed: the open tree keeps them (`db.name_formats`).
    NameFormats(Vec<saga_calc::display_name::NameFormat>),
    /// Whether to look for new versions of Saga without being asked.
    CheckUpdates(bool),
    /// "Check now" of the new versions: the window closes for the answer.
    SearchUpdates,
}

/// A custom name format in the editor: its number and the field of its name, the format in the interface language.
pub struct NameRow {
    pub num: i64,
    pub text: Entity<InputState>,
    /// Why the text is not taken: a format that exists already, or one that cannot be read.
    pub error: Option<String>,
}

/// The place format editor (`EditPlaceFormat`): the format chosen and its fields.
pub struct PlaceEditor {
    pub index: usize,
    pub name: Entity<InputState>,
    pub levels: Entity<InputState>,
    pub language: Entity<InputState>,
    /// The levels cannot be read (`_validate`).
    pub error: bool,
}

/// The Preferences window.
pub struct Preferences {
    /// The panel asked for: its page is shown, scrolled to it.
    pub panel: Panel,
    scroll: gpui::ScrollHandle,
    pub tree: Option<TreeInfo>,
    /// The search of the home person, open after "Change…".
    pub home_query: Option<Entity<InputState>>,
    pub language_query: Entity<InputState>,
    language_scroll: gpui::ScrollHandle,
    /// The next drawing scrolls the list of languages to the one chosen.
    reveal_language: bool,
    mediapath: Entity<InputState>,
    fields: Vec<(&'static str, Entity<InputState>)>,
    /// The name format editor, open after "Edit…" (`DisplayNameEditor`).
    pub name_editor: Option<Vec<NameRow>>,
    /// The place format editor, open after "Edit…".
    pub place_editor: Option<PlaceEditor>,
    /// The colour fields, by key, in the order of `COLORS`.
    pub colors: Vec<(&'static str, Entity<InputState>)>,
    /// The model that reads records, shared by the application.
    reading: Entity<crate::media::reading_model::Installation>,
    /// The sites where a person is searched.
    pub sites: Entity<crate::search::web_search_sites::SearchSites>,
    /// The registers of the departments.
    pub archives: Entity<crate::search::web_search_archives::Archives>,
    /// What is chosen on "AI assistant".
    pub assistant: crate::preferences::assistant::Choice,
    /// Saga's command line, which an AI assistant starts.
    pub command_line: Option<PathBuf>,
}

impl EventEmitter<PreferencesEvent> for Preferences {}

impl Preferences {
    /// The window on `tree`; `sites` is where the search sites are kept.
    pub fn new(
        tree: Option<TreeInfo>,
        sites: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut fields = Vec::new();
        for (_, key) in LIMITS {
            let state = text_input(window, cx, &get_int(key).to_string(), String::new());
            cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event
                    && let Ok(number) = value(&state, cx).trim().parse::<i64>()
                {
                    set(key, number);
                    cx.emit(PreferencesEvent::Changed);
                }
            })
            .detach();
            fields.push((key, state));
        }
        for (_, key) in ID_FORMATS {
            let state = text_input(window, cx, &get_text(key), String::new());
            cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    set(key, value(&state, cx).trim().to_owned());
                    cx.emit(PreferencesEvent::Prefixes);
                }
            })
            .detach();
            fields.push((key, state));
        }
        for (_, key) in RESEARCHER {
            let state = text_input(window, cx, &get_text(key), String::new());
            cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    set(key, value(&state, cx));
                }
            })
            .detach();
            fields.push((key, state));
        }
        for (_, key) in TEXTS {
            let state = text_input(window, cx, &get_text(key), String::new());
            cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    set(key, value(&state, cx));
                    cx.emit(PreferencesEvent::Changed);
                }
            })
            .detach();
            fields.push((key, state));
        }
        for (_, key, _) in SYMBOLS {
            let state = text_input(window, cx, &get_text(key), String::new());
            cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    set(key, value(&state, cx));
                    cx.emit(PreferencesEvent::Changed);
                }
            })
            .detach();
            fields.push((key, state));
        }
        // `add_import_panel`: an empty tag format takes the default, and the tagging is turned off.
        const TAG: &str = "preferences.tag-on-import-format";
        if get_text(TAG).is_empty() {
            let default = config()
                .get_default(TAG)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default();
            set("preferences.tag-on-import", false);
            set(TAG, default);
        }
        let state = text_input(window, cx, &get_text(TAG), String::new());
        cx.subscribe(&state, |_, state, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                set(TAG, value(&state, cx));
            }
        })
        .detach();
        fields.push((TAG, state));
        // `set_backup_path`; an empty field is the default.
        let state = text_input(
            window,
            cx,
            &backup_path()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            tr("Next to the tree"),
        );
        cx.subscribe(&state, |_, state, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                let path = value(&state, cx).trim().to_owned();
                if path.is_empty() {
                    if let Ok(default) = config().get_default(BACKUP_PATH) {
                        set(BACKUP_PATH, default);
                    }
                } else {
                    set(BACKUP_PATH, path);
                }
            }
        })
        .detach();
        fields.push((BACKUP_PATH, state));
        let mut colors = Vec::new();
        for (_, key, _) in COLORS {
            let state = text_input(window, cx, &scheme_color(key, false), String::new());
            cx.subscribe(&state, move |_, state, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    let text = value(&state, cx);
                    if parse_hex(&text).is_some() && text.trim() != scheme_color(key, false) {
                        set_scheme_color(key, text.trim());
                        cx.emit(PreferencesEvent::Changed);
                    }
                    cx.notify();
                }
            })
            .detach();
            colors.push((key, state));
        }
        let mediapath = text_input(
            window,
            cx,
            tree.as_ref()
                .and_then(|t| t.mediapath.as_deref())
                .unwrap_or_default(),
            tr("Beside the tree"),
        );
        let language_query = text_input(window, cx, "", tr("Search a language"));
        cx.subscribe(&language_query, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.language_scroll.set_offset(gpui::Point::default());
                this.reveal_language = true;
                cx.notify();
            }
        })
        .detach();
        let reading = crate::media::reading_model::Installation::shared(cx);
        cx.observe(&reading, |_, _, cx| cx.notify()).detach();
        Preferences {
            panel: Panel::General,
            scroll: gpui::ScrollHandle::new(),
            tree,
            home_query: None,
            language_query,
            language_scroll: gpui::ScrollHandle::new(),
            reveal_language: true,
            mediapath,
            fields,
            name_editor: None,
            place_editor: None,
            colors,
            reading,
            sites: cx.new(|_| crate::search::web_search_sites::SearchSites::new(sites)),
            archives: cx
                .new(|cx| crate::search::web_search_archives::Archives::new(sites, window, cx)),
            assistant: crate::preferences::assistant::Choice::default(),
            command_line: std::env::current_exe()
                .ok()
                .and_then(|exe| crate::preferences::assistant::program_beside(&exe)),
        }
    }

    /// Show the page of a panel, scrolled to the panel.
    pub fn set_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        if panel.page() != self.panel.page() {
            self.scroll.set_offset(gpui::Point::default());
        }
        self.panel = panel;
        let at = panel
            .page()
            .panels()
            .iter()
            .position(|p| *p == panel)
            .unwrap_or_default();
        self.scroll.scroll_to_top_of_item(at);
        cx.notify();
    }

    /// The page shown.
    pub fn page(&self) -> Page {
        self.panel.page()
    }

    /// Show a page from its top.
    pub fn set_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.set_panel(page.panels()[0], cx);
    }

    /// The open tree changed (home person, media path, closed…).
    pub fn set_tree(
        &mut self,
        tree: Option<TreeInfo>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = tree
            .as_ref()
            .and_then(|t| t.mediapath.clone())
            .unwrap_or_default();
        if value(&self.mediapath, cx) != path {
            self.mediapath
                .update(cx, |state, cx| state.set_value(path, window, cx));
        }
        self.tree = tree;
        cx.notify();
    }

    /// The field of a setting, by key.
    pub fn field(&self, key: &str) -> Option<&Entity<InputState>> {
        self.fields.iter().find(|(k, _)| *k == key).map(|(_, s)| s)
    }

    /// The name format chosen, by number (`set_default_format`).
    pub fn set_name_format(&mut self, num: i64, cx: &mut Context<Self>) {
        set("preferences.name-format", num);
        saga_calc::display_name::displayer().set_default_format(num);
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// The date format chosen (`preferences.date-format`, then `_dateutils.set_format`).
    pub fn set_date_format(&mut self, index: usize, cx: &mut Context<Self>) {
        set("preferences.date-format", index as i64);
        {
            let manager = saga_manager();
            let mut m = manager.lock().unwrap_or_else(|e| e.into_inner());
            let _ = m.set("preferences.date-format-chosen", true);
            if FILE.load(Ordering::Relaxed) {
                let _ = m.save(None, None);
            }
        }
        saga_date::datehandler::set_format(index);
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// The place format chosen (`cb_place_fmt_changed`).
    pub fn set_place_format(&mut self, index: usize, cx: &mut Context<Self>) {
        set("preferences.place-format", index as i64);
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// "Consider single pa/matronymic as surname" (`cb_pa_sur_changed`).
    pub fn set_pat_as_surname(&mut self, on: bool, cx: &mut Context<Self>) {
        set("preferences.patronimic-surname", on);
        saga_calc::display_name::displayer().set_pat_as_surn(on);
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    pub fn set_surname_guessing(&mut self, index: usize, cx: &mut Context<Self>) {
        set("behavior.surname-guessing", index as i64);
        cx.notify();
    }

    pub fn set_family_relation(&mut self, code: i32, cx: &mut Context<Self>) {
        set("preferences.family-relation-type", i64::from(code));
        saga_model::config::update(|c| c.family_relation_type = code);
        cx.notify();
    }

    /// A setting kept as a number, and the views drawn again.
    pub fn set_number(&mut self, key: &str, number: i64, cx: &mut Context<Self>) {
        set(key, number);
        cx.emit(PreferencesEvent::Changed);
        cx.notify();
    }

    /// The backup folder chosen.
    pub fn set_backup_path(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        set(BACKUP_PATH, path.to_owned());
        if let Some(state) = self.field(BACKUP_PATH).cloned() {
            state.update(cx, |state, cx| state.set_value(path.to_owned(), window, cx));
        }
        cx.notify();
    }

    pub fn set_autoload(&mut self, on: bool, cx: &mut Context<Self>) {
        set("behavior.autoload", on);
        cx.notify();
    }

    /// The interface language, or `None` to follow the system: used at the next start.
    pub fn set_language(&mut self, code: Option<&str>, cx: &mut Context<Self>) {
        set_language(code);
        self.reveal_language = true;
        cx.notify();
    }

    /// "Change…" of the home person: the search opens, or closes.
    pub fn toggle_home_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.home_query = match self.home_query {
            Some(_) => None,
            None => {
                let query = text_input(window, cx, "", tr("Search a person"));
                cx.observe(&query, |_, _, cx| cx.notify()).detach();
                query.update(cx, |state, cx| state.focus(window, cx));
                Some(query)
            }
        };
        cx.notify();
    }

    pub fn choose_home(&mut self, handle: Handle, cx: &mut Context<Self>) {
        self.home_query = None;
        cx.emit(PreferencesEvent::SetHome(handle));
        cx.notify();
    }

    /// The base media path typed, written when the field is left or Enter pressed.
    pub fn apply_mediapath(&mut self, cx: &mut Context<Self>) {
        let path = value(&self.mediapath, cx).trim().to_owned();
        cx.emit(PreferencesEvent::MediaPath(
            (!path.is_empty()).then_some(path),
        ));
    }
}

// ---- Drawing ------------------------------------------------------------

impl Render for Preferences {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut nav = div()
            .w(px(250.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_0p5()
            .px_3()
            .py_3p5()
            .border_r_1()
            .border_color(rgb(theme::LINE));
        let shown = self.page();
        for page in Page::ALL {
            let on = page == shown;
            let key = page.key();
            nav = nav.child(
                div()
                    .id(gpui::ElementId::Name(format!("pref-page-{key}").into()))
                    .debug_selector(move || format!("pref-page-{key}"))
                    .role(Role::Tab)
                    .aria_label(page.title())
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .px_2p5()
                    .py(px(7.))
                    .rounded(px(8.))
                    .text_size(px(14.))
                    .cursor_pointer()
                    .when(on, |d| {
                        d.bg(rgb(0xe3efec))
                            .text_color(rgb(0x0b4f49))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_page(page, cx)))
                    .child(
                        svg()
                            .path(crate::ui::assets::icon(page.icon()))
                            .size(px(16.))
                            .flex_none()
                            .text_color(rgb(if on { 0x0b4f49 } else { theme::INK })),
                    )
                    .child(page.title()),
            );
        }
        // The panels of the page, one under the other; the first says that changes are saved at once (Gramps' tooltip on the window, shown as a line).
        let mut sections: Vec<AnyElement> = Vec::new();
        for (i, panel) in shown.panels().iter().copied().enumerate() {
            let content = match panel {
                Panel::Data => self.render_data(cx),
                Panel::Input => self.render_input(cx),
                Panel::General => self.render_general(cx),
                Panel::FamilyTree => self.render_tree(cx),
                Panel::Records => {
                    let tree = self.tree.as_ref();
                    records::panel(
                        tree.map(|t| &t.records),
                        tree.is_none_or(|t| t.readonly),
                        cx,
                    )
                }
                Panel::Backups => self.render_backups(cx),
                Panel::Limits | Panel::IdFormats | Panel::Researcher | Panel::Text => {
                    self.render_fields(panel)
                }
                Panel::Import => self.render_import(cx),
                Panel::Colors => self.render_colors(cx),
                Panel::Symbols => self.render_symbols(cx),
                Panel::Warnings => self.render_warnings(cx),
                Panel::Reading => crate::media::reading_model::panel(&self.reading, cx),
                Panel::Sites => self.sites.clone().into_any_element(),
                Panel::Archives => self.archives.clone().into_any_element(),
                Panel::Assistant => self.render_assistant(cx),
            };
            let key = panel.key();
            // Nothing is saved on the page of the assistants.
            let says_saved = i == 0 && panel != Panel::Assistant;
            sections.push(
                div()
                    .id(gpui::ElementId::Name(format!("pref-panel-{key}").into()))
                    .debug_selector(move || format!("pref-panel-{key}"))
                    .flex()
                    .flex_col()
                    .when(i > 0, |d| d.pt(px(28.)))
                    .when(says_saved && !get_bool("behavior.immediate-warn"), |d| {
                        d.child(
                            div()
                                .id("pref-immediate")
                                .debug_selector(|| "pref-immediate".to_owned())
                                .child(hint(tr("Any changes are saved immediately"))),
                        )
                    })
                    .child(content)
                    .into_any_element(),
            );
        }
        div()
            .id("preferences-scrim")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::rgba(0x16201f52))
            .child(
                div()
                    .id("preferences")
                    .debug_selector(|| "preferences".to_owned())
                    .role(Role::Dialog)
                    .aria_label(tr("Preferences"))
                    .occlude()
                    .w(gpui::relative(0.9))
                    .max_w(px(1000.))
                    .h(gpui::relative(0.88))
                    .max_h(px(780.))
                    .flex()
                    .flex_col()
                    .rounded(px(16.))
                    .bg(rgb(0xfbfbf9))
                    .shadow_lg()
                    .overflow_hidden()
                    .font_family(fonts::TEXT)
                    .text_color(rgb(theme::INK))
                    .child(
                        div()
                            .h(px(44.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .px_4()
                            .border_b_1()
                            .border_color(rgb(theme::LINE))
                            .bg(rgb(theme::PANEL))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .flex()
                                    .justify_center()
                                    .child(format!("{} · {}", tr("Preferences"), shown.title())),
                            )
                            .child(
                                crate::ui::form::button("preferences-close", tr("Close"), false)
                                    .on_click(
                                        cx.listener(|_, _, _, cx| cx.emit(PreferencesEvent::Close)),
                                    ),
                            ),
                    )
                    .child(
                        div().flex_1().min_h_0().flex().child(nav).child(
                            div()
                                .id("preferences-page")
                                .flex_1()
                                .min_w_0()
                                .overflow_y_scroll()
                                .track_scroll(&self.scroll)
                                .px(px(34.))
                                .py(px(22.))
                                .children(sections),
                        ),
                    ),
            )
    }
}
