//! The new versions of Saga (`saga_app::shell::updates`, `saga_app::start::updates`), headless: the question of the first start, the notice of the rail, the windows and what leaves for the browser. No test asks GitHub: each gives its own versions.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::settings::{self, UpdateCheck};
use saga_app::shell::Workspace;
use saga_app::shell::welcome::Dialog;
use saga_app::start::updates::model::{UpdateDialog, changelog, system};
use saga_calc::releases::{PAGE, ReadError, Release, System, Version, read};
use saga_net::releases::ReleasesError;

/// The settings are those of the process: these tests take turns.
static SETTINGS: Mutex<()> = Mutex::new(());

fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

/// A version with a file for each system.
fn release(number: &str) -> Release {
    let files = [
        format!("Saga-{number}.dmg"),
        format!("Saga-{number}-setup.exe"),
        format!("saga-genealogy_{number}_amd64.deb"),
    ]
    .map(|name| {
        serde_json::json!({
            "name": name,
            "browser_download_url": format!("https://github.com/guiyomh/saga-genealogy/releases/download/v{number}/{name}"),
            "size": 52_700_000,
        })
    });
    let list = serde_json::json!([{
        "tag_name": format!("v{number}"),
        "draft": false,
        "body": "## What is new\n\n- **To do**: the records to find.\n\n---\n\n## Nouveautés\n\n- **À faire** : les actes à trouver.\n",
        "assets": files,
    }]);
    read(list.to_string().as_bytes()).unwrap().remove(0)
}

struct Test {
    ws: Entity<Workspace>,
    cx: VisualTestContext,
    /// How many times GitHub would have been asked.
    asked: Arc<AtomicUsize>,
    _turn: MutexGuard<'static, ()>,
}

/// The window of version 0.4.0 with new settings, where the versions out are `out`; `None` is a failure.
#[expect(
    clippy::await_holding_lock,
    reason = "the turn lasts the whole test, which one thread runs"
)]
async fn open(cx: &mut TestAppContext, height: f32, out: Option<Vec<&'static str>>) -> Test {
    let turn = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    settings::set_update_check(UpdateCheck::NotAsked);
    settings::set_update_found("", 0);
    settings::set_update_hidden("");
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let window = cx
        .update(|cx| {
            let options = gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::new(
                    gpui::Point::default(),
                    gpui::size(gpui::px(1280.), gpui::px(height)),
                ))),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let ws = window.root(&mut cx).unwrap();
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    ws.update(&mut cx, |ws, cx| {
        ws.updates.current = version("0.4.0");
        ws.updates.fetch = Arc::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
            match &out {
                Some(out) => Ok(out.iter().map(|number| release(number)).collect()),
                None => Err(ReleasesError::Unreadable(ReadError::NotAList)),
            }
        });
        cx.notify();
    });
    cx.run_until_parked();
    Test {
        ws,
        cx,
        asked,
        _turn: turn,
    }
}

impl Test {
    fn shown(&mut self, id: &'static str) -> bool {
        self.cx.debug_bounds(id).is_some()
    }

    fn click(&mut self, id: &'static str) {
        let point = self.cx.debug_bounds(id).expect(id).center();
        self.cx.simulate_click(point, Modifiers::none());
        self.cx.run_until_parked();
    }

    fn start(&mut self) {
        self.ws
            .update(&mut self.cx, |ws, cx| ws.updates_at_start(cx));
        self.cx.run_until_parked();
    }

    fn dialog(&self) -> Option<UpdateDialog> {
        match self.ws.read_with(&self.cx, |ws, cx| ws.dialog(cx)) {
            Some(Dialog::Update(dialog)) => Some(dialog),
            _ => None,
        }
    }

    /// Let the search, on a thread of its own, answer.
    fn wait(&mut self, done: impl Fn(&mut Test) -> bool) {
        for _ in 0..200 {
            if done(self) {
                return;
            }
            self.cx
                .background_executor
                .advance_clock(Duration::from_millis(50));
            self.cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the search did not answer");
    }

    fn wait_dialog(&mut self) -> UpdateDialog {
        self.wait(|t| t.dialog() != Some(UpdateDialog::Searching));
        self.dialog().expect("a window of the new versions")
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::Relaxed)
    }
}

#[gpui::test]
async fn nothing_is_asked_before_the_user_agrees(cx: &mut TestAppContext) {
    let mut t = open(cx, 1000., Some(vec!["0.5.0", "0.4.0"])).await;
    t.start();
    assert!(t.shown("update-question"));
    assert_eq!(t.asked(), 0);
    t.click("update-yes");
    assert!(!t.shown("update-question"));
    assert_eq!(settings::update_check(), UpdateCheck::Daily);
    t.wait(|t| t.shown("update-notice"));
    assert_eq!(t.asked(), 1);
    // The search of the start opens no window by itself.
    assert_eq!(t.dialog(), None);
    assert_eq!(settings::update_known(), "0.5.0");

    // Another start the same day announces it without asking again.
    t.start();
    assert_eq!(t.asked(), 1);
    assert!(t.shown("update-notice"));
}

#[gpui::test]
async fn a_no_is_kept(cx: &mut TestAppContext) {
    let mut t = open(cx, 1000., Some(vec!["0.5.0"])).await;
    t.start();
    t.click("update-no");
    assert_eq!(settings::update_check(), UpdateCheck::Never);
    t.start();
    assert!(!t.shown("update-question"));
    assert!(!t.shown("update-notice"));
    assert_eq!(t.asked(), 0);
}

#[gpui::test]
async fn a_closed_notice_comes_back_with_the_next_version(cx: &mut TestAppContext) {
    let mut t = open(cx, 1000., Some(vec!["0.5.0"])).await;
    settings::set_update_check(UpdateCheck::Daily);
    t.start();
    t.wait(|t| t.shown("update-notice"));
    t.click("update-hide");
    assert!(!t.shown("update-notice"));
    // The cross is over the notice, which opens the news: it does not open them.
    assert_eq!(t.dialog(), None);
    t.start();
    assert!(!t.shown("update-notice"));
    settings::set_update_found("0.6.0", settings::update_last_check());
    t.start();
    assert!(t.shown("update-notice"));
}

#[gpui::test]
async fn a_version_already_installed_is_not_announced(cx: &mut TestAppContext) {
    let mut t = open(cx, 1000., Some(vec!["0.4.0", "0.3.0"])).await;
    settings::set_update_check(UpdateCheck::Never);
    // What was found by the version before this one.
    settings::set_update_found("0.4.0", 1);
    t.start();
    assert!(!t.shown("update-notice"));
    t.ws.update(&mut t.cx, |ws, cx| ws.look_for_updates(cx));
    assert_eq!(t.dialog(), Some(UpdateDialog::Searching));
    assert_eq!(t.wait_dialog(), UpdateDialog::UpToDate);
    // The window of "up to date" also turns the daily search on.
    t.click("update-daily");
    assert_eq!(settings::update_check(), UpdateCheck::Daily);
    t.click("update-changelog");
    assert_eq!(t.cx.opened_url().as_deref(), Some(changelog()));
    t.click("update-close");
    assert_eq!(t.dialog(), None);
}

#[gpui::test]
async fn the_news_lead_to_the_file_and_to_the_steps(cx: &mut TestAppContext) {
    // A low window: the notice is on one line, and is itself the button.
    let mut t = open(cx, 700., Some(vec!["0.5.0", "0.4.1", "0.4.0"])).await;
    settings::set_update_check(UpdateCheck::Never);
    settings::set_update_found("0.5.0", 1);
    t.start();
    t.click("update-see");
    let UpdateDialog::News(news) = t.wait_dialog() else {
        panic!("the news");
    };
    let numbers: Vec<String> = news.iter().map(|r| r.version.to_string()).collect();
    assert_eq!(numbers, ["0.5.0", "0.4.1"]);
    // All of the window is in sight, its buttons too.
    let buttons = t.cx.debug_bounds("update-download").unwrap();
    assert!(f32::from(buttons.bottom()) < 700.);
    t.click("update-download");
    match system() {
        Some(system) => {
            let package = news[0].package(system).unwrap().clone();
            assert_eq!(t.cx.opened_url(), Some(package.url.clone()));
            assert_eq!(t.dialog(), Some(UpdateDialog::Install(package, system)));
            if system == System::Linux {
                t.click("update-copy");
                let copied = t.cx.read_from_clipboard().and_then(|item| item.text());
                assert_eq!(
                    copied.as_deref(),
                    Some("sudo apt install ./saga-genealogy_0.5.0_amd64.deb")
                );
            }
            t.click("update-versions");
        }
        None => assert_eq!(t.dialog(), None),
    }
    assert_eq!(t.cx.opened_url().as_deref(), Some(PAGE));
}

#[gpui::test]
async fn a_failure_is_said_only_to_who_asked(cx: &mut TestAppContext) {
    let mut t = open(cx, 1000., None).await;
    settings::set_update_check(UpdateCheck::Daily);
    t.start();
    t.wait(|t| t.asked() == 1);
    t.cx.background_executor
        .advance_clock(Duration::from_millis(500));
    t.cx.run_until_parked();
    assert_eq!(t.dialog(), None);
    // It does not count as a search: the next start tries again.
    assert_eq!(settings::update_last_check(), 0);

    t.ws.update(&mut t.cx, |ws, cx| ws.look_for_updates(cx));
    assert!(matches!(t.wait_dialog(), UpdateDialog::Failed(_)));
    t.click("update-retry");
    t.wait(|t| t.asked() == 3);
    assert!(matches!(t.wait_dialog(), UpdateDialog::Failed(_)));
}

#[gpui::test]
async fn an_answer_that_comes_late_opens_nothing(cx: &mut TestAppContext) {
    let mut t = open(cx, 1000., Some(vec!["0.5.0"])).await;
    settings::set_update_check(UpdateCheck::Never);
    t.ws.update(&mut t.cx, |ws, cx| ws.look_for_updates(cx));
    t.cx.run_until_parked();
    t.click("update-close");
    t.wait(|t| t.shown("update-notice"));
    assert_eq!(t.dialog(), None);
}

#[gpui::test]
async fn the_menu_and_the_preferences_look_for_updates(cx: &mut TestAppContext) {
    let mut t = open(cx, 1000., Some(vec!["0.5.0"])).await;
    t.click("rail-more");
    t.click("rail-menu-updates");
    assert!(!t.shown("rail-menu"));
    assert!(matches!(t.wait_dialog(), UpdateDialog::News(_)));
    t.click("update-close");

    t.ws.update_in(&mut t.cx, |ws, window, cx| ws.open_preferences(window, cx));
    t.cx.run_until_parked();
    t.click("pref-updates");
    assert_eq!(settings::update_check(), UpdateCheck::Daily);
    t.click("pref-updates");
    assert_eq!(settings::update_check(), UpdateCheck::Never);
    t.click("pref-updates-now");
    assert!(t.ws.read_with(&t.cx, |ws, _| ws.preferences().is_none()));
    assert!(matches!(t.wait_dialog(), UpdateDialog::News(_)));
    assert_eq!(t.asked(), 2);
}

/// Pre-releases are announced too, and the version after its trials.
#[gpui::test]
async fn a_trial_is_announced(cx: &mut TestAppContext) {
    let mut t = open(cx, 1000., Some(vec!["0.5.0-rc2"])).await;
    settings::set_update_check(UpdateCheck::Daily);
    t.start();
    t.wait(|t| t.shown("update-notice"));
    t.click("update-hide");
    settings::set_update_found("0.5.0", settings::update_last_check());
    t.start();
    assert!(t.shown("update-notice"));
}

/// In a low window, the foot of the rail stays in sight under the question.
#[gpui::test]
async fn the_foot_of_the_rail_stays_in_a_low_window(cx: &mut TestAppContext) {
    let mut t = open(cx, 600., Some(vec!["0.5.0"])).await;
    let foot = |t: &mut Test| f32::from(t.cx.debug_bounds("rail-more").unwrap().bottom());
    assert!(foot(&mut t) <= 600.);
    t.start();
    assert!(t.shown("update-yes"));
    assert!(foot(&mut t) <= 600.);
}
