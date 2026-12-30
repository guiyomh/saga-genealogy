//! "Download the web images", run by the main window on the open tree; `crate::media::web_media` says what it did.

use std::time::Duration;

use gpui::{Context, Window};
use saga_calc::tool::recordimagebatch::{Batch, Left, Step, web_site};
use saga_usecases::media;
use saga_usecases::media::MediaPaths;

use crate::failure::Failure;
use crate::media::thumbnails::Thumbnails;
use crate::media::web_media::{WebBatch, clean_cache, fetch, problem, save_all};
use crate::shell::Workspace;
use crate::shell::section::Section;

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
        self.fetch_web_images(None, window, cx);
    }

    /// [`Self::download_web_images`], for the media `only` when it is given.
    pub(super) fn fetch_web_images(
        &mut self,
        only: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.only_at_host(cx) {
            return;
        }
        if self.web_batch.as_ref().is_some_and(|b| !b.ended) {
            return;
        }
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        let mut wanted = media::web_media(&tree.db);
        wanted.retain(|web| only.is_none_or(|only| web.handle == only));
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
                let folder = MediaPaths::of(&tree.db).base();
                let folder = folder.map(|p| p.display().to_string()).unwrap_or_default();
                let result = media::keep_web_images(&mut tree.db, &images);
                let changed = matches!(result, Ok(Some(_)));
                let saved = ws.saved(result, window, cx);
                ws.update_web_batch(id, cx, |b| {
                    b.kept = if changed { images.len() } else { 0 };
                    b.folder = folder;
                    b.problems.extend(problems);
                    b.left = left;
                    b.ended = true;
                });
                if !changed {
                    // The cards and the panel say why the images did not come.
                    if let Some(view) = ws.list(Section::Media) {
                        view.update(cx, |view, _| view.invalidate());
                    }
                    if ws.section() == Section::Media {
                        ws.refresh_section(cx);
                    }
                }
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
