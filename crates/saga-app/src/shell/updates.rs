//! The new versions of Saga in the main window: when it looks for them, the notice above the foot of the rail, and its windows (`crate::start::updates`).
//!
//! Once agreed to, GitHub is asked at each start, while the splash screen is shown, then once a day while Saga stays open.
//!
//! Nothing is asked of GitHub before the user says so: by the menu, or by answering yes, once, to the question of the rail.

use std::sync::mpsc::{Receiver, channel};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::ClipboardItem;
use saga_calc::releases::{PAGE, Release, Version, newer};
use saga_net::releases::ReleasesError;

use super::*;
use crate::preferences::components::form::check;
use crate::settings::{self as stored, UpdateCheck};
use crate::shell::welcome::{Dialog, act};
use crate::start::updates::dialogs;
use crate::start::updates::model::{self, UpdateDialog};
use crate::ui::picture::icon;

/// What gives the versions that are out: GitHub, or a test's own.
pub type Fetch = Arc<dyn Fn() -> Found + Send + Sync>;

/// The versions that are out, or why they are not known.
pub type Found = Result<Vec<Release>, ReleasesError>;

/// Ask for the versions as soon as Saga starts, on a background thread, if the user agreed to it. The main window takes the answer ([`Workspace::updates_at_start`]).
pub fn ask_at_start() -> Option<Receiver<Found>> {
    (stored::update_check() == UpdateCheck::Automatic)
        .then(|| crate::background::thread(saga_net::releases::fetch))
}

/// The step of the splash screen before the tree opens: wait for `answer`, `longest` at most, show with `status` what it says and leave it `pause` to be read. The receiver given back has the answer, or still waits for it; a failure is not shown and holds nothing. Blocking: run it on a background thread.
pub fn wait_at_start(
    answer: Receiver<Found>,
    longest: Duration,
    pause: Duration,
    status: impl Fn(String),
) -> Receiver<Found> {
    status(tr("Looking for a new version…"));
    let Ok(found) = answer.recv_timeout(longest) else {
        return answer;
    };
    if let Ok(releases) = &found {
        let current = model::current();
        let news = releases.iter().find(|release| release.version > current);
        status(match news {
            Some(news) => tr("Saga %s is available").replace("%s", &news.version.to_string()),
            None => tr("Saga is up to date"),
        });
        std::thread::sleep(pause);
    }
    let (tx, answer) = channel();
    let _ = tx.send(found);
    answer
}

/// How often a window that stays open looks whether a search is due. Shorter than the time between two searches: a computer asleep does not count its hours, and a search that failed is tried again.
const LOOK: Duration = Duration::from_secs(3600);

/// What the window knows of the new versions.
pub struct Updates {
    /// What answers the searches; a test gives its own.
    pub fetch: Fetch,
    /// The version that runs; a test takes another.
    pub current: Version,
    /// The newest version known, when it is newer than the one that runs.
    known: Option<Version>,
    /// The version whose notice the user closed.
    hidden: Option<Version>,
    /// The question of the first start is in the rail.
    asking: bool,
    /// The number of the last search started: only its answer counts.
    search: usize,
    /// The searches of a window that stays open.
    later: Option<gpui::Task<()>>,
}

impl Default for Updates {
    fn default() -> Self {
        Updates {
            fetch: Arc::new(saga_net::releases::fetch),
            current: model::current(),
            known: None,
            hidden: None,
            asking: false,
            search: 0,
            later: None,
        }
    }
}

impl Updates {
    /// The newest version, when it is newer than the one that runs.
    pub fn known(&self) -> Option<&Version> {
        self.known.as_ref()
    }

    /// The version the rail announces.
    pub fn announced(&self) -> Option<&Version> {
        self.known()
            .filter(|known| self.hidden.as_ref() != Some(*known))
    }

    /// Whether the rail asks if Saga may look for new versions.
    pub fn asking(&self) -> bool {
        self.asking
    }
}

/// Seconds since 1970.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// Under this height of the window, the rail has no room for a whole notice beside all its sections.
const TALL: f32 = 900.;

impl Workspace {
    /// At the start: announce the version found earlier, then look for a new one if the user agreed to it, or ask them. `started` is the search that [`ask_at_start`] began.
    pub fn updates_at_start(&mut self, started: Option<Receiver<Found>>, cx: &mut Context<Self>) {
        let version = |text: String| Version::parse(&text);
        self.updates.known =
            version(stored::update_known()).filter(|known| *known > self.updates.current);
        self.updates.hidden = version(stored::update_hidden());
        match stored::update_check() {
            UpdateCheck::NotAsked => self.updates.asking = true,
            UpdateCheck::Automatic => match started {
                Some(answer) => self.wait_for_updates(answer, cx),
                None => self.search_updates(cx),
            },
            UpdateCheck::Never => {}
        }
        self.updates.later = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK).await;
                if this.update(cx, |this, cx| this.updates_later(cx)).is_err() {
                    return;
                }
            }
        }));
        cx.notify();
    }

    /// Look for a new version once a day while Saga stays open.
    fn updates_later(&mut self, cx: &mut Context<Self>) {
        // The user's own search, whose window waits for its answer, is not replaced.
        let searching = self.dialog(cx) == Some(Dialog::Update(UpdateDialog::Searching));
        if stored::update_check() == UpdateCheck::Automatic
            && model::is_due(stored::update_last_check(), now())
            && !searching
        {
            self.search_updates(cx);
        }
    }

    /// The answer to the question of the rail, or the box of the preferences. A yes looks for a new version at once.
    pub fn check_updates_automatically(&mut self, automatic: bool, cx: &mut Context<Self>) {
        let first = self.updates.asking;
        self.updates.asking = false;
        stored::set_update_check(if automatic {
            UpdateCheck::Automatic
        } else {
            UpdateCheck::Never
        });
        if automatic && first {
            self.search_updates(cx);
        }
        cx.notify();
    }

    /// Saga > Check for Updates…: look for a new version, and say what was found.
    pub fn look_for_updates(&mut self, cx: &mut Context<Self>) {
        self.show_dialog(Some(Dialog::Update(UpdateDialog::Searching)), cx);
        self.search_updates(cx);
    }

    /// Ask for the versions on a background thread. The answer goes into the window that waits for it, if there is one; a search of the start says nothing when it fails.
    fn search_updates(&mut self, cx: &mut Context<Self>) {
        let fetch = self.updates.fetch.clone();
        self.wait_for_updates(crate::background::thread(move || fetch()), cx);
    }

    fn wait_for_updates(&mut self, rx: Receiver<Found>, cx: &mut Context<Self>) {
        self.updates.search += 1;
        let search = self.updates.search;
        cx.spawn(async move |this, cx| {
            let every = Duration::from_millis(50);
            let Some(answer) = crate::background::answer(&rx, every, cx, |_| {}).await else {
                return;
            };
            let _ = this.update(cx, |this, cx| this.updates_found(search, answer, cx));
        })
        .detach();
    }

    fn updates_found(&mut self, search: usize, answer: Found, cx: &mut Context<Self>) {
        // A later search was started: its answer is the one that counts.
        if search != self.updates.search {
            return;
        }
        let waiting = self.dialog(cx) == Some(Dialog::Update(UpdateDialog::Searching));
        let found = match answer {
            Ok(releases) => {
                let news = newer(releases, &self.updates.current);
                self.updates.known = news.first().map(|release| release.version.clone());
                let known = self.updates.known().map(Version::to_string);
                stored::set_update_found(&known.unwrap_or_default(), now());
                if news.is_empty() {
                    UpdateDialog::UpToDate
                } else {
                    UpdateDialog::News(news)
                }
            }
            Err(error) => {
                log::warn!("cannot look for a new version: {error}");
                UpdateDialog::Failed(error.to_string())
            }
        };
        if waiting {
            self.show_dialog(Some(Dialog::Update(found)), cx);
        }
        cx.notify();
    }

    /// Close the notice of the rail until the next version; the menu keeps a mark.
    pub fn hide_update(&mut self, cx: &mut Context<Self>) {
        self.updates.hidden = self.updates.known.clone();
        if let Some(version) = &self.updates.known {
            stored::set_update_hidden(&version.to_string());
        }
        cx.notify();
    }

    /// Download the newest version in the browser and say how to install it; without a file for this system, open the page of the versions.
    fn download_update(&mut self, cx: &mut Context<Self>) {
        let Some(Dialog::Update(UpdateDialog::News(releases))) = self.dialog(cx) else {
            return;
        };
        let file = model::system()
            .and_then(|system| Some((releases.first()?.package(system)?.clone(), system)));
        match file {
            Some((package, system)) => {
                cx.open_url(&package.url);
                let install = UpdateDialog::Install(package, system);
                self.show_dialog(Some(Dialog::Update(install)), cx);
            }
            None => {
                cx.open_url(PAGE);
                self.show_dialog(None, cx);
            }
        }
    }

    /// The window of the new versions.
    pub(super) fn render_update_dialog(
        &self,
        dialog: &UpdateDialog,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let automatic = stored::update_check() == UpdateCheck::Automatic;
        let at_start = check(
            "update-automatic".to_owned(),
            tr("Check at each start, then once a day"),
            automatic,
        )
        .on_click(
            cx.listener(move |this, _, _, cx| this.check_updates_automatically(!automatic, cx)),
        )
        .into_any_element();
        let command = match dialog {
            UpdateDialog::Install(package, system) => model::steps(*system, &package.name)
                .into_iter()
                .find_map(|step| step.command),
            _ => None,
        };
        let actions = dialogs::Actions {
            close: act(cx, |this, _, cx| this.show_dialog(None, cx)),
            search: act(cx, |this, _, cx| this.look_for_updates(cx)),
            download: act(cx, |this, _, cx| this.download_update(cx)),
            quit: act(cx, |_, _, cx| cx.quit()),
            copy: act(cx, move |_, _, cx| {
                if let Some(command) = &command {
                    cx.write_to_clipboard(ClipboardItem::new_string(command.clone()));
                }
            }),
            changelog: act(cx, |_, _, cx| cx.open_url(model::changelog())),
            versions: act(cx, |_, _, cx| cx.open_url(PAGE)),
        };
        dialogs::render(
            dialog,
            &self.updates.current,
            model::system(),
            at_start,
            self.viewport_height,
            actions,
        )
    }

    /// Whether the question of the rail takes the place of the box "Collaboration": in a low window, there is room for one of them.
    pub(super) fn question_replaces_collaboration(&self) -> bool {
        self.updates.asking
            && !self.rail_collapsed
            && self.viewport_height < TALL
            && matches!(
                self.collaboration.role,
                crate::sharing::collaboration::Role::Alone
            )
    }

    /// The notice of the rail: the question of the first start, or the version that is available.
    pub(super) fn render_update_notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let folded = self.rail_collapsed;
        if self.updates.asking {
            return (!folded).then(|| self.render_update_question(cx));
        }
        let version = self.updates.announced()?;
        let text = tr("Saga %s is available").replace("%s", &version.to_string());
        let see = cx.listener(|this: &mut Self, _: &gpui::ClickEvent, _, cx| {
            this.look_for_updates(cx);
        });
        if folded {
            let tip = SharedString::from(text.clone());
            return Some(
                div()
                    .id("update-see")
                    .debug_selector(|| "update-see".to_owned())
                    .role(Role::Button)
                    .aria_label(text)
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .p_1p5()
                    .rounded_md()
                    .bg(rgb(NOTICE))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::ACCENT_TINT)))
                    .on_click(see)
                    .child(icon("download", 20., theme::ACCENT))
                    .into_any_element(),
            );
        }
        let tall = self.viewport_height >= TALL;
        let hide = tr("Hide until the next version");
        let tip = SharedString::from(hide.clone());
        let close = div()
            .id("update-hide")
            .debug_selector(|| "update-hide".to_owned())
            .role(Role::Button)
            .aria_label(hide)
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .size(px(20.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::ACCENT_TINT)))
            .on_click(cx.listener(|this, _, _, cx| {
                // The notice under the cross opens the news.
                cx.stop_propagation();
                this.hide_update(cx)
            }))
            .child(icon("close", 12., theme::MUTED));
        let notice = div()
            .id("update-notice")
            .debug_selector(|| "update-notice".to_owned())
            .role(Role::Status)
            .aria_label(text.clone())
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .p_2p5()
            .rounded(px(12.))
            .bg(rgb(NOTICE))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::ACCENT))
                            .child(text),
                    )
                    .child(close),
            );
        Some(if tall {
            notice
                .child(notice_button("update-see", tr("See and install"), true).on_click(see))
                .into_any_element()
        } else {
            // In a low window the notice is its own button.
            div()
                .id("update-see")
                .debug_selector(|| "update-see".to_owned())
                .role(Role::Button)
                .aria_label(tr("See and install"))
                .w_full()
                .flex_none()
                .cursor_pointer()
                .on_click(see)
                .child(
                    notice.gap_0().child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(theme::ACCENT))
                            .child(format!("{} ›", tr("See and install"))),
                    ),
                )
                .into_any_element()
        })
    }

    fn render_update_question(&self, cx: &mut Context<Self>) -> AnyElement {
        let question = tr("Be told of new versions?");
        div()
            .id("update-question")
            .debug_selector(|| "update-question".to_owned())
            .role(Role::Group)
            .aria_label(question.clone())
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_1p5()
            .p_2p5()
            .rounded(px(12.))
            .bg(rgb(theme::BG))
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(question),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(rgb(theme::MUTED))
                    .child(tr(
                        "Saga asks GitHub at each start, then once a day. Nothing of your tree is sent.",
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap_1p5()
                    .child(
                        notice_button("update-yes", tr("Yes"), true)
                            .flex_1()
                            .on_click(
                                cx.listener(|this, _, _, cx| this.check_updates_automatically(true, cx)),
                            ),
                    )
                    .child(
                        notice_button("update-no", tr("No"), false)
                            .flex_1()
                            .on_click(
                                cx.listener(|this, _, _, cx| this.check_updates_automatically(false, cx)),
                            ),
                    ),
            )
            .into_any_element()
    }
}

/// The ground of the notice: that of a tree one shares.
const NOTICE: u32 = 0xeaf3f1;

/// A button of the notice.
fn notice_button(id: &'static str, text: String, primary: bool) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .role(Role::Button)
        .aria_label(text.clone())
        .flex()
        .justify_center()
        .px_2()
        .py_1()
        .rounded(px(8.))
        .border_1()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .map(|d| match primary {
            true => d
                .bg(rgb(theme::ACCENT))
                .border_color(rgb(theme::ACCENT))
                .text_color(rgb(theme::PANEL)),
            false => d
                .bg(rgb(theme::PANEL))
                .border_color(rgb(theme::LINE))
                .hover(|d| d.bg(rgb(theme::HOVER))),
        })
        .child(text)
}
