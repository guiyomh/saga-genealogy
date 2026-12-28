//! "Download the web images" of the media screen: a Saga addition (`port/notes.md`, M8). The images of the media whose path is a URL are kept in the tree's media folder, and the files take the place of the URLs (`saga_usecases::media::keep_web_images`); their copies in the cache are then deleted. The sites are asked in the order and at the pace of the batch of record images (`saga_calc::tool::recordimagebatch`): the waits between two requests, the most images from each site, the sites that refuse.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{Context, Window};
use saga_calc::tool::recordimage::ImageError;
use saga_calc::tool::recordimagebatch::{Batch, Left, Outcome, Step, Why, web_site};
use saga_usecases::media::{self, MediaPaths, WebImage, WebMedia};

use crate::failure::Failure;
use crate::i18n::tr;
use crate::media::image_batch::{BatchLine, Problem, slow_text, wait_text};
use crate::media::record_image::error_text;
use crate::media::remote_media;
use crate::media::thumbnails::{SIZE_LARGE, SIZE_NORMAL, SIZE_SHEET, Thumbnails};
use crate::shell::{Section, Workspace};

/// Downloads the image at a URL.
pub type FetchWeb = Arc<dyn Fn(&str) -> Result<Vec<u8>, ImageError> + Send + Sync>;

/// The download running, or the last one.
#[derive(Debug, Clone, Default)]
pub struct WebBatch {
    /// Tells it from the downloads before.
    pub id: usize,
    pub total: usize,
    pub done: usize,
    /// The media that now have a file.
    pub kept: usize,
    /// The media left with their URL, and why.
    pub problems: Vec<Problem>,
    /// The folder of the files.
    pub folder: String,
    /// Left with their URL without being asked for: their site gave as many images as a batch takes, or was left.
    pub left: Vec<Left>,
    /// Why it waits, and for how long.
    pub wait: Option<(Duration, Why)>,
    /// "Stop" was clicked: what came already is kept.
    pub stopping: bool,
    pub ended: bool,
}

impl WebBatch {
    /// The progress while it runs, then the summary.
    pub fn line(&self) -> BatchLine {
        let (title, note) = if self.ended {
            let mut parts = Vec::new();
            if !self.problems.is_empty() {
                parts.push(tr("failed: %d").replace("%d", &self.problems.len().to_string()));
            }
            for (why, text) in [
                (
                    Left::Limit,
                    tr("left for another batch, to spare the archive: %d"),
                ),
                (
                    Left::Stopped,
                    tr("not asked for, the archive refusing or failing: %d"),
                ),
            ] {
                let count = self.left.iter().filter(|l| **l == why).count();
                if count > 0 {
                    parts.push(text.replace("%d", &count.to_string()));
                }
            }
            if self.kept > 0 {
                parts.push(tr("kept in %s").replace("%s", &self.folder));
            }
            (
                tr("Images downloaded: %d").replace("%d", &self.kept.to_string()),
                parts.join(" · "),
            )
        } else {
            let title = tr("Downloading the images: %(done)d of %(total)d")
                .replace("%(done)d", &self.done.to_string())
                .replace("%(total)d", &self.total.to_string());
            let note = match self.wait {
                _ if self.stopping => tr("Stopping…"),
                Some((wait, why)) => wait_text(wait, why),
                None => String::new(),
            };
            (title, note)
        };
        BatchLine {
            title,
            note,
            hint: (!self.ended).then(slow_text),
            share: self.done as f32 / self.total.max(1) as f32,
            running: !self.ended,
            stopping: self.stopping && !self.ended,
            problems: self.problems.clone(),
        }
    }
}

/// The copy of the image at a URL: the one in the cache, else downloaded now; with what the batch does next.
fn fetch(thumb_dir: &Path, url: &str, request: &FetchWeb) -> (Outcome, Result<PathBuf, Failure>) {
    if let Some(copy) = remote_media::cached(thumb_dir, url) {
        return (Outcome::Present { asked: false }, Ok(copy));
    }
    match request(url) {
        Ok(bytes) => match remote_media::store(thumb_dir, url, &bytes) {
            Ok(copy) => (Outcome::Downloaded, Ok(copy)),
            Err(error) => (Outcome::Failed, Err(error)),
        },
        Err(error) => {
            let outcome = match error {
                ImageError::Refused(_) => Outcome::Refused,
                ImageError::SlowDown(after) => Outcome::SlowDown(after.map(Duration::from_secs)),
                _ => Outcome::Failed,
            };
            (outcome, Err(error_text(&error).into()))
        }
    }
}

/// Copy the images fetched into the media folder; those that cannot be are problems.
fn save_all(
    paths: &MediaPaths,
    fetched: Vec<(WebMedia, PathBuf)>,
) -> (Vec<WebImage>, Vec<Problem>) {
    let mut images: Vec<WebImage> = Vec::new();
    let mut problems = Vec::new();
    for (web, file) in fetched {
        // Several media of one URL share its file.
        if let Some(same) = images.iter().find(|i| i.url == web.url) {
            images.push(WebImage {
                handle: web.handle,
                ..same.clone()
            });
            continue;
        }
        match media::save_web_image(paths, &web, &file) {
            Ok(image) => images.push(image),
            Err(error) => problems.push(problem(&web, error.to_string())),
        }
    }
    (images, problems)
}

fn problem(web: &WebMedia, reason: String) -> Problem {
    Problem {
        object: web.handle.clone(),
        label: if web.title.is_empty() {
            web.url.clone()
        } else {
            web.title.clone()
        },
        reason,
    }
}

/// Delete the copies of these URLs from the cache, with their thumbnails.
pub fn clean_cache(thumbs: &Thumbnails, urls: &[String]) {
    for url in urls {
        let Some(copy) = remote_media::cached(&thumbs.thumb_dir, url) else {
            continue;
        };
        for size in [SIZE_NORMAL, SIZE_LARGE, SIZE_SHEET] {
            let _ = std::fs::remove_file(thumbs.build_thumb_path(
                &saga_model::path::text(&copy),
                None,
                size,
            ));
        }
        if let Err(error) = std::fs::remove_file(&copy) {
            log::warn!("{}: {error}", copy.display());
        }
    }
}

impl Workspace {
    /// Show the download of the web images, or nothing, in the media screen.
    pub(crate) fn show_web_batch(&self, cx: &mut Context<Self>) {
        let line = self.web_batch.as_ref().map(WebBatch::line);
        if let Some(view) = self.list(Section::Media) {
            view.update(cx, |view, cx| {
                view.batch = line;
                cx.notify();
            });
        }
    }

    /// Change the download `id`, if it is still there, and show it.
    fn update_web_batch(
        &mut self,
        id: usize,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut WebBatch),
    ) {
        if let Some(batch) = self.web_batch.as_mut().filter(|b| b.id == id) {
            change(batch);
            self.show_web_batch(cx);
        }
    }

    /// "Download the web images": fetch them one at a time, at the pace of the batch of record images (a copy in the cache is used, without a request), copy them into the media folder, then change the media in one transaction. When the tree is closed meanwhile, nothing is changed.
    pub fn download_web_images(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.only_at_host(cx) {
            return;
        }
        if self.web_batch.as_ref().is_some_and(|b| !b.ended) {
            return;
        }
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        let wanted = media::web_media(&tree.db);
        if wanted.is_empty() {
            return;
        }
        let paths = MediaPaths::of(&tree.db);
        self.web_batches += 1;
        let id = self.web_batches;
        self.web_batch = Some(WebBatch {
            id,
            total: wanted.len(),
            ..WebBatch::default()
        });
        self.show_web_batch(cx);
        let (request, pace) = (self.web_request.clone(), self.image_pace.clone());
        let thumbs = Thumbnails::from_config();
        let executor = cx.background_executor().clone();
        cx.spawn_in(window, async move |this, cx| {
            let mut fetched = Vec::new();
            let sites: Vec<(String, usize)> = wanted.iter().map(|w| web_site(&w.url)).collect();
            let sites = sites.iter().map(|(key, limit)| (key.as_str(), *limit));
            let mut batch = Batch::new(sites, pace, executor.now());
            while this
                .read_with(cx, |ws, _| {
                    ws.web_batch
                        .as_ref()
                        .is_some_and(|b| b.id == id && !b.stopping)
                })
                .unwrap_or(false)
            {
                let item = match batch.next(executor.now()) {
                    Step::Done => break,
                    Step::Wait(wait, why) => {
                        let _ = this.update(cx, |ws, cx| {
                            ws.update_web_batch(id, cx, |b| b.wait = Some((wait, why)))
                        });
                        executor.timer(wait.min(Duration::from_millis(500))).await;
                        continue;
                    }
                    Step::Fetch(item) => item,
                };
                let web = &wanted[item];
                let (dir, url, request) =
                    (thumbs.thumb_dir.clone(), web.url.clone(), request.clone());
                let (outcome, result) = executor
                    .spawn(async move { fetch(&dir, &url, &request) })
                    .await;
                // A site that asks to slow down is asked again for the same image.
                let finished = batch.done(outcome, executor.now());
                let failed = match result {
                    Ok(file) => {
                        fetched.push((web.clone(), file));
                        None
                    }
                    Err(Failure(error)) => {
                        log::warn!("web image {}: {error}", web.url);
                        finished.then(|| problem(web, error))
                    }
                };
                let _ = this.update(cx, |ws, cx| {
                    ws.update_web_batch(id, cx, |b| {
                        b.wait = None;
                        b.done += usize::from(finished);
                        b.problems.extend(failed);
                    })
                });
            }
            let left: Vec<Left> = batch.left().iter().map(|&(_, why)| why).collect();
            let open = |ws: &Workspace| ws.web_batch.as_ref().is_some_and(|b| b.id == id);
            if !this.read_with(cx, |ws, _| open(ws)).unwrap_or(false) {
                return;
            }
            let (images, problems) = executor
                .spawn(async move { save_all(&paths, fetched) })
                .await;
            let kept = this.update_in(cx, |ws, window, cx| {
                if !open(ws) {
                    return false;
                }
                let Some(tree) = ws.tree.as_mut() else {
                    return false;
                };
                let result = media::keep_web_images(&mut tree.db, &images);
                let changed = matches!(result, Ok(Some(_)));
                let saved = ws.saved(result, window, cx);
                let folder = images
                    .first()
                    .and_then(|i| i.file.parent())
                    .map(|p: &Path| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                ws.update_web_batch(id, cx, |b| {
                    b.kept = if changed { images.len() } else { 0 };
                    b.folder = folder;
                    b.problems.extend(problems);
                    b.left = left;
                    b.ended = true;
                });
                saved && changed
            });
            if kept.unwrap_or(false) {
                let urls: Vec<String> = images.into_iter().map(|i| i.url).collect();
                executor
                    .spawn(async move { clean_cache(&thumbs, &urls) })
                    .await;
            }
        })
        .detach();
    }
}
