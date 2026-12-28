//! The model that reads the handwriting of records, in the Preferences: its panel, and its installation, which goes on when the window is closed. A Saga addition (`port/plans/transcribe.md`): Gramps has nothing like it.
//!
//! What a model is, where its files come from and what of them is on the disk are `saga_transcribe::install`'s; the downloads are `saga_net::large_file`'s. Nothing is downloaded before the user asks for it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use gpui::{AnyElement, App, Context, Entity, Global, Role, div, prelude::*, px, rgb};
use saga_net::large_file::{self, DownloadError};
use saga_transcribe::install::{FOLDER, InstallError, Offer, RemoteFile, State, free_space};
use saga_transcribe::{Model, TranscribeError};

use crate::i18n::tr;
use crate::preferences::components::form::{heading, hint, row};
use crate::ui::form::{button, error_banner, link};
use crate::ui::theme;

/// `saga_transcribe::install::Fetch`, for a background thread.
pub type Fetch = Arc<
    dyn Fn(&RemoteFile, &Path, &dyn Fn(u64), &AtomicBool) -> Result<(), InstallError> + Send + Sync,
>;

/// The installation under way.
struct Run {
    held: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
}

/// The model Saga offers and its installation, one for the application.
pub struct Installation {
    offer: Offer,
    dir: PathBuf,
    fetch: Fetch,
    state: State,
    run: Option<Run>,
    error: Option<(String, String)>,
    /// "Remove" was pressed: the panel asks again.
    asking: bool,
}

struct Shared(Entity<Installation>);

impl Global for Shared {}

impl Installation {
    pub fn new(offer: Offer, dir: PathBuf, fetch: Fetch) -> Self {
        Installation {
            state: offer.state(&dir),
            offer,
            dir,
            fetch,
            run: None,
            error: None,
            asking: false,
        }
    }

    /// The application's: in the folder of Saga's data, from the Internet.
    pub fn shared(cx: &mut App) -> Entity<Self> {
        if let Some(shared) = cx.try_global::<Shared>() {
            return shared.0.clone();
        }
        let dir = PathBuf::from(&saga_calc::config::user_dirs().user_data).join(FOLDER);
        let installation = Installation::new(Offer::churro(), dir, Arc::new(download));
        Self::share(installation, cx)
    }

    /// Make `installation` the application's: for the tests, before the Preferences open.
    pub fn share(installation: Self, cx: &mut App) -> Entity<Self> {
        let entity = cx.new(|_| installation);
        cx.set_global(Shared(entity.clone()));
        entity
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// The model on the disk, installed from here or put there by the user.
    pub fn model(&self) -> Result<Model, TranscribeError> {
        Model::in_dir(&self.dir)
    }

    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    pub fn error(&self) -> Option<&(String, String)> {
        self.error.as_ref()
    }

    /// "Install" or "Resume": download what is missing, in the background.
    pub fn install(&mut self, cx: &mut Context<Self>) {
        if self.run.is_some() {
            return;
        }
        self.error = None;
        self.asking = false;
        let held = match self.state {
            State::Partial(held) => held,
            _ => 0,
        };
        let run = Run {
            held: Arc::new(AtomicU64::new(held)),
            cancel: Arc::new(AtomicBool::new(false)),
        };
        let (held, cancel) = (run.held.clone(), run.cancel.clone());
        let (offer, dir, fetch) = (self.offer.clone(), self.dir.clone(), self.fetch.clone());
        self.run = Some(run);
        let work = cx.background_executor().spawn(async move {
            offer.install(
                &dir,
                &|file, to, progress, cancel| fetch(file, to, progress, cancel),
                &|bytes| held.store(bytes, Ordering::Relaxed),
                &cancel,
            )
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| this.finish(result, cx));
        })
        .detach();
        // The bar moves while it runs.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
                let running = this.update(cx, |this, cx| {
                    cx.notify();
                    this.run.is_some()
                });
                if !matches!(running, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn finish(&mut self, result: Result<(), InstallError>, cx: &mut Context<Self>) {
        self.run = None;
        self.state = self.offer.state(&self.dir);
        self.error = result.err().and_then(|error| {
            let text = match error {
                InstallError::Cancelled => return None,
                InstallError::NoProgram => tr("Reading is not available on this computer."),
                InstallError::NoRoom { needed, free } => {
                    tr("The disk needs %(needed)s free, and has %(free)s.")
                        .replace("%(needed)s", &size(needed))
                        .replace("%(free)s", &size(free))
                }
                InstallError::Network(error) => format!(
                    "{}\n{error}",
                    tr("The download stopped. What has arrived is kept: resume when you like.")
                ),
                InstallError::Corrupt => {
                    tr("A file received is not the one expected. It was removed: try again.")
                }
                InstallError::Disk(error) => error,
            };
            Some((tr("The model is not installed"), text))
        });
        cx.notify();
    }

    /// "Stop": what has arrived is kept.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some(run) = &self.run {
            run.cancel.store(true, Ordering::Relaxed);
        }
        cx.notify();
    }

    /// "Remove", then "Remove" again.
    pub fn remove(&mut self, cx: &mut Context<Self>) {
        if self.run.is_some() {
            return;
        }
        if !self.asking {
            self.asking = true;
        } else {
            self.asking = false;
            self.error = self
                .offer
                .remove(&self.dir)
                .err()
                .map(|error| (tr("The model could not be removed"), error.to_string()));
            self.state = self.offer.state(&self.dir);
        }
        cx.notify();
    }

    fn keep(&mut self, cx: &mut Context<Self>) {
        self.asking = false;
        cx.notify();
    }
}

/// The download of a file of the model from the Internet.
pub fn download(
    file: &RemoteFile,
    to: &Path,
    progress: &dyn Fn(u64),
    cancel: &AtomicBool,
) -> Result<(), InstallError> {
    large_file::download(&file.url, to, file.size, &file.sha256, progress, cancel).map_err(
        |error| match error {
            DownloadError::Cancelled => InstallError::Cancelled,
            DownloadError::Network(error) => InstallError::Network(error),
            DownloadError::Disk(error) => InstallError::Disk(error),
            DownloadError::Corrupt => InstallError::Corrupt,
        },
    )
}

/// A size as the user reads it, "4,2 Go" in French: the translation gives the decimal sign with the unit.
fn size(bytes: u64) -> String {
    let tenths = (bytes + 50_000_000) / 100_000_000;
    tr("%(units)s.%(tenths)s GB")
        .replace("%(units)s", &(tenths / 10).to_string())
        .replace("%(tenths)s", &(tenths % 10).to_string())
}

/// The panel "Reading records" of the Preferences.
pub fn panel(installation: &Entity<Installation>, cx: &App) -> AnyElement {
    let this = installation.read(cx);
    let offer = &this.offer;
    let total = offer.size();
    let open = |id: &'static str, text: &str, page: &str| {
        let page = page.to_owned();
        link(id, text.to_owned()).on_click(move |_, _, cx| cx.open_url(&page))
    };
    let act = |id: &'static str,
               text: String,
               primary: bool,
               action: fn(&mut Installation, &mut Context<Installation>)| {
        let installation = installation.clone();
        button(id, text, primary).on_click(move |_, _, cx| installation.update(cx, action))
    };
    let status = |text: String| {
        div()
            .id("reading-status")
            .debug_selector(|| "reading-status".to_owned())
            .role(Role::Status)
            .aria_label(text.clone())
            .text_size(px(14.))
            .child(text)
    };
    let buttons = || div().flex().items_center().gap_2p5();
    let mut body = div().flex().flex_col().gap_3();
    if let Some(run) = &this.run {
        let held = run.held.load(Ordering::Relaxed);
        let text = if run.cancel.load(Ordering::Relaxed) {
            tr("Stopping…")
        } else if held >= total {
            tr("Checking the files…")
        } else {
            tr("Downloading: %(held)s of %(total)s")
                .replace("%(held)s", &size(held))
                .replace("%(total)s", &size(total))
        };
        body = body
            .child(status(text))
            .child(
                div()
                    .id("reading-bar")
                    .role(Role::ProgressIndicator)
                    .h(px(4.))
                    .w_full()
                    .rounded_full()
                    .bg(rgb(0xdfe6e3))
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(rgb(theme::ACCENT))
                            .w(gpui::relative((held as f64 / total.max(1) as f64) as f32)),
                    ),
            )
            .child(buttons().child(act("reading-stop", tr("Stop"), false, Installation::stop)))
            .child(hint(tr(
                "You can close this window and go on working. If you quit Saga, the download resumes from here when you ask for it.",
            )));
    } else if this.asking {
        body = body
            .child(status(tr(
                "Remove the model? To read a record again, it will have to be downloaded again.",
            )))
            .child(
                buttons()
                    .child(act(
                        "reading-remove",
                        tr("Remove"),
                        true,
                        Installation::remove,
                    ))
                    .child(act("reading-keep", tr("Cancel"), false, Installation::keep)),
            );
    } else {
        body = match this.state {
            State::Installed => body
                .child(status(tr("Installed")))
                .child(buttons().child(act(
                    "reading-remove",
                    tr("Remove"),
                    false,
                    Installation::remove,
                ))),
            State::Partial(held) => body
                .child(status(
                    tr("Stopped at %(held)s of %(total)s")
                        .replace("%(held)s", &size(held))
                        .replace("%(total)s", &size(total)),
                ))
                .child(
                    buttons()
                        .child(act(
                            "reading-install",
                            tr("Resume"),
                            true,
                            Installation::install,
                        ))
                        .child(act(
                            "reading-remove",
                            tr("Remove"),
                            false,
                            Installation::remove,
                        )),
                ),
            State::Absent if offer.program.is_none() => {
                body.child(status(tr("Reading is not available on this computer.")))
            }
            State::Absent => body
                .child(status(tr("Not installed")))
                .child(buttons().child(act(
                    "reading-install",
                    tr("Install (%s)").replace("%s", &size(total)),
                    true,
                    Installation::install,
                ))),
        };
    }
    div()
        .flex()
        .flex_col()
        .child(heading(tr("Reading records")))
        .child(hint(tr(
            "A model reads the handwriting of a record on this computer and gives a draft to correct. No image is sent over the Internet.",
        )))
        .children(error_banner(&this.error).map(|banner| div().pt_3().child(banner)))
        .child(row(
            tr("Model"),
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(open("reading-page", &offer.name, &offer.page))
                .child(hint(offer.author.clone())),
        ))
        .child(row(
            tr("License"),
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(open("reading-licence", &offer.licence, &offer.licence_page))
                .child(hint(tr(
                    "It allows research and evaluation only, and no commercial use.",
                ))),
        ))
        .child(row(
            tr("Space"),
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .pt(px(5.))
                        .text_size(px(14.))
                        .child(tr("%s to download").replace("%s", &size(total))),
                )
                .children(free_space(&this.dir).map(|free| {
                    hint(tr("%s free on this disk").replace("%s", &size(free)))
                })),
        ))
        .child(row(tr("Installation"), body))
        .into_any_element()
}
