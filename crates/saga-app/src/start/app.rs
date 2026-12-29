//! The application: start-up, what the actions of the menus (`crate::shell::menus`) do, and their shortcuts.
//!
//! Start-up shows the splash screen at once, reads the preferences, looks for a new version of Saga if the user agreed to it, and opens the tree given on the command line (or the last one, when `behavior.autoload` is set, as `ArgHandler.handle_args_gui` in gramps/cli/arghandler.py) on a background thread, then opens the main window and closes the splash screen, which stays no longer.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gpui::{
    App, AsyncApp, Bounds, Global, KeyBinding, SharedString, Task, WindowBounds, WindowHandle,
    WindowOptions, prelude::*, px, size,
};
use gpui_component::Root;
use gpui_component::input::Copy;
use saga_usecases::tree::OpenError;

use crate::i18n::tr;
use crate::session::{self, PreparedTree};
use crate::shell::Workspace;
use crate::shell::menus::{
    About, AddEvent, AddPerson, CheckForUpdates, ClearRecent, CloseTree, DeletePerson, EditPerson,
    ExportFile, GoBack, GoForward, GoHome, ImportFile, NewTree, OpenPreferences, OpenRecent,
    OpenTree, Quit, Redo, RenameTree, SagaApp, Search, SetHomePerson, Undo, set_menus,
    with_workspace,
};
use crate::start::APP_ID;
use crate::start::splash::{self, Splash};
use crate::ui::selectable::copy_selection;
use crate::ui::{fonts, theme};

/// A shortcut with the platform's command modifier: ⌘ on macOS, Ctrl elsewhere. GPUI's `secondary-` alias is not accepted by `KeyBinding::new` (it panics), only by `Keystroke::parse_with_os`.
macro_rules! shortcut {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

/// The modifier of Gramps' navigation shortcuts (`mod_key` of gramps/gen/constfunc.py): Ctrl on macOS, Alt elsewhere.
macro_rules! nav_shortcut {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("ctrl-", $key)
        } else {
            concat!("alt-", $key)
        }
    };
}

/// The tree the system asked Saga to open, until the main window opens it. Of several files, the last: Saga has one tree open.
#[derive(Clone, Default)]
pub struct AskedTree(Rc<RefCell<Option<PathBuf>>>);

impl Global for AskedTree {}

impl AskedTree {
    pub fn ask(&self, path: PathBuf) {
        *self.0.borrow_mut() = Some(path);
    }

    pub fn is_waiting(&self) -> bool {
        self.0.borrow().is_some()
    }
}

/// The path of a `file:` URL, as macOS gives the files to open: `file:///Users/me/Arbre%20famille.saga`.
pub fn file_url_path(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let path = &rest.as_bytes()[rest.find('/')?..];
    let mut decoded = Vec::with_capacity(path.len());
    let mut at = 0;
    while at < path.len() {
        let hex = (path[at] == b'%')
            .then(|| path.get(at + 1..at + 3))
            .flatten()
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        decoded.push(hex.unwrap_or(path[at]));
        at += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8(decoded).ok().map(PathBuf::from)
}

/// Open the tree the system asked for, if the main window is there to show it.
pub fn open_asked_tree(cx: &mut App) {
    if cx.global::<SagaApp>().window.is_none() {
        return;
    }
    let Some(path) = cx
        .try_global::<AskedTree>()
        .and_then(|asked| asked.0.borrow_mut().take())
    else {
        return;
    };
    cx.activate(true);
    with_workspace(cx, move |ws, window, cx| {
        // The same file may be named another way: opened again, it would be locked by this very window.
        let asked = path.canonicalize().ok();
        let open = ws.tree().and_then(|tree| tree.path.canonicalize().ok());
        if asked.is_none() || asked != open {
            ws.open_path(path, false, window, cx)
        }
    });
}

/// Run the application, opening `tree` if given, then the trees the system asks for: macOS sends the file double-clicked in the Finder to the application, where Linux gives it on the command line.
pub fn run(tree: Option<PathBuf>) {
    let asked = AskedTree::default();
    let running: Rc<RefCell<Option<AsyncApp>>> = Rc::default();
    let application = gpui_platform::application().with_assets(crate::ui::assets::Assets);
    application.on_open_urls({
        let (asked, running) = (asked.clone(), running.clone());
        move |urls| {
            let Some(path) = urls.iter().rev().find_map(|url| file_url_path(url)) else {
                return;
            };
            asked.ask(path);
            // Before the start, the main window opens it (`start`).
            if let Some(cx) = &*running.borrow() {
                cx.update(open_asked_tree);
            }
        }
    });
    application.run(move |cx: &mut App| {
        // The language comes from the preferences (D9), else from the environment, and on macOS the system settings: read here, not in `init`, which tests call in a process they share.
        crate::settings::use_file();
        match crate::settings::chosen_language() {
            Some(code) => crate::i18n::init_language(&code),
            None => crate::i18n::init(),
        }
        crate::i18n::use_date_format();
        init(cx);
        crate::start::dock::show_logo();
        cx.set_global(asked);
        *running.borrow_mut() = Some(cx.to_async());
        start(tree, cx);
    });
}

/// What every window needs: components, fonts, theme, actions, shortcuts, menus. The translations are chosen before ([`crate::i18n::init`]).
pub fn init(cx: &mut App) {
    gpui_component::init(cx);
    fonts::load(cx);
    theme::apply(cx);
    cx.set_global(SagaApp::default());
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &About, cx| with_workspace(cx, |ws, _, cx| ws.show_about(cx)));
    cx.on_action(|_: &CheckForUpdates, cx| with_workspace(cx, |ws, _, cx| ws.look_for_updates(cx)));
    cx.on_action(|_: &OpenPreferences, cx| {
        with_workspace(cx, |ws, window, cx| ws.open_preferences(window, cx))
    });
    cx.on_action(|_: &NewTree, cx| with_workspace(cx, |ws, window, cx| ws.new_tree(window, cx)));
    cx.on_action(|_: &OpenTree, cx| {
        with_workspace(cx, |ws, window, cx| ws.open_dialog(window, cx))
    });
    cx.on_action(|_: &CloseTree, cx| with_workspace(cx, |ws, _, cx| ws.close_tree(cx)));
    cx.on_action(|action: &OpenRecent, cx| {
        let path = PathBuf::from(&action.path);
        with_workspace(cx, move |ws, window, cx| {
            ws.open_path(path, false, window, cx)
        });
    });
    cx.on_action(|_: &ImportFile, cx| {
        with_workspace(cx, |ws, window, cx| ws.import_dialog(window, cx))
    });
    cx.on_action(|_: &ExportFile, cx| {
        with_workspace(cx, |ws, _, cx| {
            ws.set_section(crate::shell::section::Section::Exchange, cx)
        })
    });
    cx.on_action(|_: &RenameTree, cx| {
        with_workspace(cx, |ws, window, cx| ws.rename_dialog(window, cx))
    });
    cx.on_action(|_: &Undo, cx| with_workspace(cx, |ws, window, cx| ws.undo(window, cx)));
    cx.on_action(|_: &Redo, cx| with_workspace(cx, |ws, window, cx| ws.redo(window, cx)));
    cx.on_action(|_: &AddPerson, cx| {
        with_workspace(cx, |ws, window, cx| ws.edit_person(None, window, cx))
    });
    cx.on_action(|_: &EditPerson, cx| {
        with_workspace(cx, |ws, window, cx| {
            let selected = ws.selected().map(str::to_owned);
            if selected.is_some() {
                ws.edit_person(selected, window, cx)
            }
        })
    });
    cx.on_action(|_: &AddEvent, cx| {
        with_workspace(cx, |ws, window, cx| {
            if let Some(handle) = ws.selected().map(str::to_owned) {
                ws.edit_event(
                    saga_usecases::edit::EventTarget::Person(handle),
                    None,
                    window,
                    cx,
                )
            }
        })
    });
    cx.on_action(|_: &Search, cx| with_workspace(cx, |ws, window, cx| ws.open_search(window, cx)));
    cx.on_action(|_: &DeletePerson, cx| {
        with_workspace(cx, |ws, window, cx| ws.delete_person(window, cx))
    });
    cx.on_action(|_: &GoBack, cx| with_workspace(cx, |ws, _, cx| ws.go_back(cx)));
    cx.on_action(|_: &GoForward, cx| with_workspace(cx, |ws, _, cx| ws.go_forward(cx)));
    cx.on_action(|_: &SetHomePerson, cx| {
        with_workspace(cx, |ws, _, cx| {
            if let Some(handle) = ws.selected().map(str::to_owned) {
                ws.set_home_person(&handle, cx)
            }
        })
    });
    cx.on_action(|_: &GoHome, cx| with_workspace(cx, |ws, _, cx| ws.go_home(cx)));
    cx.on_action(|_: &Copy, cx| with_workspace(cx, |_, window, cx| copy_selection(window, cx)));
    cx.on_action(|_: &ClearRecent, cx| {
        session::clear_recent_trees();
        set_menus(cx);
    });
    cx.bind_keys([
        KeyBinding::new(shortcut!("n"), NewTree, None),
        KeyBinding::new(shortcut!("o"), OpenTree, None),
        KeyBinding::new(shortcut!("shift-i"), ImportFile, None),
        KeyBinding::new(shortcut!("w"), CloseTree, None),
        KeyBinding::new(shortcut!("q"), Quit, None),
        KeyBinding::new(shortcut!("c"), Copy, None),
        KeyBinding::new(shortcut!("z"), Undo, None),
        KeyBinding::new(shortcut!("shift-z"), Redo, None),
        KeyBinding::new(shortcut!("shift-n"), AddPerson, None),
        KeyBinding::new(shortcut!("e"), EditPerson, None),
        KeyBinding::new(shortcut!("k"), Search, None),
        KeyBinding::new(shortcut!(","), OpenPreferences, None),
        KeyBinding::new(nav_shortcut!("left"), GoBack, None),
        KeyBinding::new(nav_shortcut!("right"), GoForward, None),
        KeyBinding::new(nav_shortcut!("home"), GoHome, None),
    ]);
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    set_menus(cx);
}

/// What the start-up thread tells the interface.
enum Startup {
    Status(String),
    Done(
        Option<(PathBuf, Result<PreparedTree, OpenError>)>,
        Option<mpsc::Receiver<crate::shell::updates::Found>>,
    ),
}

/// Show the splash screen, then the main window.
fn start(argument: Option<PathBuf>, cx: &mut App) {
    crate::tree::tree_settings::use_file();
    let shown = Instant::now();
    let splash = splash::open(cx);
    cx.activate(true);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(Startup::Status(tr("Loading preferences…")));
        let answer = crate::shell::updates::ask_at_start();
        drop(saga_calc::config::config());
        let updates = answer.map(|answer| {
            crate::shell::updates::wait_at_start(
                answer,
                splash::LONGEST_WAIT,
                splash::PAUSE,
                |text| {
                    let _ = tx.send(Startup::Status(text));
                },
            )
        });
        let result = session::tree_to_open_at_start(argument).map(|path| {
            let _ = tx.send(Startup::Status(
                tr("Opening %s…").replace("%s", &path.display().to_string()),
            ));
            let started = Instant::now();
            let result = session::read_tree(&path, false);
            log::info!(
                "read {} in {} ms",
                path.display(),
                started.elapsed().as_millis()
            );
            (path, result)
        });
        let _ = tx.send(Startup::Done(result, updates));
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let splash = match splash.await {
            Ok(splash) => Some(splash),
            Err(error) => {
                log::error!("cannot open the splash screen: {error:#}");
                None
            }
        };
        let (result, updates) = loop {
            match rx.try_recv() {
                Ok(Startup::Status(text)) => {
                    if let Some(splash) = splash {
                        let _ =
                            splash.update(cx, |view: &mut Splash, _, cx| view.set_status(text, cx));
                    }
                }
                Ok(Startup::Done(result, updates)) => break (result, updates),
                Err(mpsc::TryRecvError::Empty) => {
                    cx.background_executor()
                        .timer(Duration::from_millis(10))
                        .await;
                }
                Err(mpsc::TryRecvError::Disconnected) => break (None, None),
            }
        };
        let window = cx.update(|cx| {
            // The tree the user double-clicked comes in place of the last one.
            let asked = cx.try_global::<AskedTree>();
            let result = result.filter(|_| !asked.is_some_and(AskedTree::is_waiting));
            open_main_window(result, cx)
        });
        match window.await {
            Ok(_) => {
                log::info!(
                    "main window open {} ms after start",
                    shown.elapsed().as_millis()
                );
                cx.update(open_asked_tree);
                cx.update(|cx| with_workspace(cx, |ws, _, cx| ws.updates_at_start(updates, cx)));
            }
            Err(error) => log::error!("cannot open the main window: {error:#}"),
        }
        if let Some(splash) = splash {
            let _ = splash.update(cx, |_, window, _| window.remove_window());
        }
    })
    .detach();
}

/// The main window's minimum size.
pub const MIN_WIDTH: f32 = 960.;
pub const MIN_HEIGHT: f32 = 600.;

/// Open the main window, with the tree read at start, if any. The task gives the window once it is open.
pub fn open_main_window(
    start: Option<(PathBuf, Result<PreparedTree, OpenError>)>,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<Root>>> {
    let bounds = Bounds::centered(None, size(px(1280.), px(820.)), cx);
    let window = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            app_id: Some(APP_ID.to_owned()),
            // Under this size the views no longer fit (a Saga addition): the rail, the people list and a sheet of one column.
            window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(SharedString::from("Saga")),
                ..Default::default()
            }),
            ..Default::default()
        },
        move |window, cx| {
            let workspace = cx.new(|cx| Workspace::new(window, cx));
            cx.global_mut::<SagaApp>().workspace = Some(workspace.downgrade());
            if let Some((path, result)) = start {
                let result = result.and_then(session::open_prepared);
                workspace.update(cx, |ws, cx| ws.loaded(path, result, window, cx));
            }
            cx.new(|cx| Root::new(workspace, window, cx))
        },
    );
    cx.spawn(async move |cx: &mut AsyncApp| {
        let handle = window.await?;
        cx.update(|cx| cx.global_mut::<SagaApp>().window = Some(handle));
        Ok(handle)
    })
}
