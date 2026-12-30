//! "Download the web images" of the media screen: a Saga addition (`port/notes.md`, M8). The images of the media whose path is a URL are kept in the tree's media folder, and the files take the place of the URLs (`saga_usecases::media::keep_web_images`); their copies in the cache are then deleted. The sites are asked in the order and at the pace of the batch of record images (`saga_calc::tool::recordimagebatch`): the waits between two requests, the most images from each site, the sites that refuse.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use saga_calc::tool::recordimage::ImageError;
use saga_calc::tool::recordimagebatch::{Left, Outcome, Why};
use saga_usecases::media::{self, MediaPaths, WebImage, WebMedia};

use crate::failure::Failure;
use crate::i18n::tr;
use crate::media::image_batch::{BatchLine, Problem, slow_text, wait_text};
use crate::media::remote_media;
use crate::media::remote_media::error_text;
use crate::media::thumbnails::{SIZE_LARGE, SIZE_NORMAL, SIZE_SHEET, Thumbnails};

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
pub(crate) fn fetch(
    thumb_dir: &Path,
    url: &str,
    request: &FetchWeb,
) -> (Outcome, Result<PathBuf, Failure>) {
    if let Some(copy) = remote_media::cached(thumb_dir, url) {
        return (Outcome::Present { asked: false }, Ok(copy));
    }
    match request(url) {
        Ok(bytes) => match remote_media::store(thumb_dir, url, &bytes) {
            Ok(copy) => {
                remote_media::remember(url, None);
                (Outcome::Downloaded, Ok(copy))
            }
            Err(error) => (Outcome::Failed, Err(error)),
        },
        Err(error) => {
            let outcome = match error {
                ImageError::Refused(_) => Outcome::Refused,
                ImageError::SlowDown(after) => Outcome::SlowDown(after.map(Duration::from_secs)),
                _ => Outcome::Failed,
            };
            remote_media::remember(url, Some(remote_media::Unreceived::of(&error)));
            (outcome, Err(error_text(&error).into()))
        }
    }
}

/// The images fetched, to be copied into the media folder; those that cannot be read are problems.
pub(crate) fn save_all(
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
        match media::web_image(paths, &web, &file) {
            Ok(image) => images.push(image),
            Err(error) => problems.push(problem(&web, error.to_string())),
        }
    }
    (images, problems)
}

pub(crate) fn problem(web: &WebMedia, reason: String) -> Problem {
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
