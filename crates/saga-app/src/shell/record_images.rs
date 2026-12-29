//! The images of records the window downloads, one by one or by batch.
//!
//! A part of [`Workspace`], the main window (`shell/mod.rs`), which says what it follows of Gramps; moved here whole.

use super::*;
use crate::shell::sharing::sending::Outgoing;

impl Workspace {
    /// The editors of a citation, shown or kept as drafts, take the media the tree has now: without it, saving them would take a new image away. That is not a change of theirs.
    pub fn refresh_citation_editors(&mut self, citation: &str, cx: &mut Context<Self>) {
        let Some(tree) = &self.tree else {
            return;
        };
        let editors: Vec<OpenEditor> = self
            .editors
            .iter()
            .map(|(_, editor, _)| editor)
            .chain(self.drafts.values())
            .cloned()
            .collect();
        for editor in editors {
            let OpenEditor::Record(record) = &editor else {
                continue;
            };
            if record.read(cx).citation().map(String::as_str) != Some(citation) {
                continue;
            }
            let changed = self.data_has_changed(&editor, cx);
            record.update(cx, |e, cx| e.image_kept(&tree.db, cx));
            if !changed {
                self.opened.insert(editor.id(), editor.state(cx));
            }
        }
    }

    /// "Download the record's image": fetch it on a background thread, then keep it as a media object of the citation (`crate::media::record_image`).
    pub fn download_record_image(
        &mut self,
        citation: Handle,
        link: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tree.as_ref().is_none_or(|t| t.readonly) {
            return;
        }
        let Some(request) = saga_calc::tool::recordimage::image_request(&link) else {
            return;
        };
        let task = cx
            .background_executor()
            .spawn(async move { saga_net::recordimage::fetch(&request) });
        cx.spawn_in(window, async move |this, cx| {
            let fetched = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.keep_record_image(&citation, &link, fetched, window, cx)
            });
        })
        .detach();
    }

    /// The batch of record images running, or the last one.
    pub fn image_batch(&self) -> Option<&ImageBatch> {
        self.image_batch.as_ref()
    }

    /// Show the batch of images, or nothing, in the sources screen.
    pub(super) fn show_image_batch(&self, cx: &mut Context<Self>) {
        let line = self.image_batch.as_ref().map(ImageBatch::line);
        if let Some(view) = self.lists.get(&Section::Sources) {
            view.update(cx, |view, cx| {
                view.batch = line;
                cx.notify();
            });
        }
    }

    /// Whether the batch `id` goes on: its tree is still open and nobody stopped it.
    fn image_batch_goes_on(&self, id: usize) -> bool {
        self.image_batch
            .as_ref()
            .is_some_and(|b| b.id == id && !b.stopping)
    }

    /// Change the batch `id`, if it is still there, and show it.
    fn update_image_batch(
        &mut self,
        id: usize,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut ImageBatch),
    ) {
        if let Some(batch) = self.image_batch.as_mut().filter(|b| b.id == id) {
            change(batch);
            self.show_image_batch(cx);
        }
    }

    /// "Download the images": those of the citations ticked in the sources screen, one at a time, at the pace of `saga_calc::tool::recordimagebatch`. An image already on the disk is attached without a download.
    pub fn download_images(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.only_at_host(cx) {
            return;
        }
        if self.image_batch.as_ref().is_some_and(ImageBatch::running) {
            return;
        }
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        let Some(view) = self.lists.get(&Section::Sources) else {
            return;
        };
        let selection = image_batch::selection(&tree.db, &view.read(cx).checked_objects());
        if selection.wanted.is_empty() {
            return;
        }
        self.image_batches += 1;
        let id = self.image_batches;
        let wanted = selection.wanted.clone();
        self.image_batch = Some(ImageBatch::new(id, selection));
        self.show_image_batch(cx);
        let (requests, pace) = (self.image_requests.clone(), self.image_pace.clone());
        let executor = cx.background_executor().clone();
        cx.spawn_in(window, async move |this, cx| {
            let sites = wanted.iter().filter_map(|w| batch_site(&w.link));
            let mut batch = Batch::new(sites, pace.clone(), executor.now());
            // The manifests read: the records of one register ask for it once.
            let mut manifests: HashMap<String, Vec<u8>> = HashMap::new();
            while this
                .read_with(cx, |ws, _| ws.image_batch_goes_on(id))
                .unwrap_or(false)
            {
                let item = match batch.next(executor.now()) {
                    Step::Done => break,
                    Step::Wait(wait, why) => {
                        let _ = this.update(cx, |ws, cx| {
                            ws.update_image_batch(id, cx, |b| b.wait = Some((wait, why)))
                        });
                        executor.timer(wait.min(Duration::from_millis(500))).await;
                        continue;
                    }
                    Step::Fetch(item) => item,
                };
                let _ = this.update(cx, |ws, cx| {
                    ws.update_image_batch(id, cx, |b| b.wait = None)
                });
                let Wanted { citation, link } = &wanted[item];
                // The image's address, from the link or from its register's manifest.
                let mut asked = false;
                let address = match image_request(link) {
                    None => Err(ImageError::NoImage),
                    Some(ImageRequest::Direct(address)) => Ok(address),
                    Some(ImageRequest::Manifest(request)) => {
                        let url = request.manifest.clone();
                        let manifest = match manifests.get(&url) {
                            Some(manifest) => Ok(manifest),
                            None => {
                                asked = true;
                                let fetch = requests.manifest.clone();
                                let address = url.clone();
                                executor
                                    .spawn(async move { fetch(&address) })
                                    .await
                                    .map(|manifest| &*manifests.entry(url).or_insert(manifest))
                            }
                        };
                        manifest.and_then(|manifest| read_manifest(manifest, &request))
                    }
                };
                let on_disk = address.as_ref().is_ok_and(|address| {
                    this.read_with(cx, |ws, _| ws.record_image_exists(link, &address.file_name))
                        .unwrap_or(false)
                });
                let fetched = match address {
                    Ok(address) if on_disk => Ok((address.file_name, None)),
                    Ok(_) if asked => {
                        // The manifest and the image are two requests to the same site: the other sites come first.
                        batch.done(Outcome::Located, executor.now());
                        continue;
                    }
                    Ok(address) => {
                        let fetch = requests.image.clone();
                        executor
                            .spawn(async move { fetch(&address) })
                            .await
                            .map(|image| (image.file_name, Some(image.bytes)))
                    }
                    Err(error) => Err(error),
                };
                let kept = this.update(cx, |ws, cx| {
                    ws.keep_batch_image(id, citation, link, fetched, asked, cx)
                });
                let Ok((outcome, report)) = kept else {
                    return;
                };
                if batch.done(outcome, executor.now()) {
                    let _ =
                        this.update(cx, |ws, cx| ws.report_batch_image(id, citation, report, cx));
                }
            }
            let _ = this.update(cx, |ws, cx| {
                ws.update_image_batch(id, cx, |b| {
                    let left = batch.left().iter().map(|&(_, why)| Report::Left(why));
                    b.reports.extend(left);
                    b.ended = true;
                    b.stopping = false;
                })
            });
        })
        .detach();
    }

    /// Whether the image of this name, of the record of `link`, is on the disk.
    fn record_image_exists(&self, link: &str, file_name: &str) -> bool {
        self.tree.as_ref().is_some_and(|tree| {
            saga_usecases::record_image::image_path(&MediaPaths::of(&tree.db), link, file_name)
                .is_file()
        })
    }

    /// Keep an image of the batch `id`, given by its name and its bytes (`None` when it is on the disk; `asked` when its manifest was asked for to know it): what the batch does next, and what its summary says.
    fn keep_batch_image(
        &mut self,
        id: usize,
        citation: &str,
        link: &str,
        fetched: Result<(String, Option<Vec<u8>>), ImageError>,
        asked: bool,
        cx: &mut Context<Self>,
    ) -> (Outcome, Report) {
        let (name, bytes) = match fetched {
            Ok(image) => image,
            Err(error) => {
                log::warn!("record image of {link}: {error:?}");
                let outcome = match error {
                    ImageError::Refused(_) => Outcome::Refused,
                    ImageError::SlowDown(after) => {
                        Outcome::SlowDown(after.map(Duration::from_secs))
                    }
                    _ => Outcome::Failed,
                };
                return (
                    outcome,
                    Report::Failed(crate::media::remote_media::error_text(&error)),
                );
            }
        };
        let (outcome, report) = match bytes {
            Some(_) => (Outcome::Downloaded, Report::Added),
            None => (Outcome::Present { asked }, Report::OnDisk),
        };
        // The tree was closed, or another opened, while the image came.
        let same = self.image_batch.as_ref().is_some_and(|b| b.id == id);
        let Some(tree) = self.tree.as_mut().filter(|_| same) else {
            return (outcome, report);
        };
        let kept = saga_usecases::record_image::keep(
            &mut tree.db,
            citation,
            link,
            &name,
            bytes.as_deref(),
        );
        match kept {
            Ok(Kept::Added(message) | Kept::Reused(message)) => {
                self.changed(Some(message), cx);
                self.refresh_citation_editors(citation, cx);
                (outcome, report)
            }
            Ok(Kept::Already) => (outcome, report),
            Ok(Kept::Gone) => (
                outcome,
                Report::Failed(tr("The citation is not in the tree any more.")),
            ),
            Err(edit::SaveError::Dialog { text, .. }) => (Outcome::Failed, Report::Failed(text)),
            Err(edit::SaveError::Db(error)) => (Outcome::Failed, Report::Failed(error.to_string())),
        }
    }

    /// Add what came of a citation to the batch `id`.
    fn report_batch_image(
        &mut self,
        id: usize,
        citation: &str,
        report: Report,
        cx: &mut Context<Self>,
    ) {
        let label = match (&report, &self.tree) {
            (Report::Failed(_), Some(tree)) => image_batch::label(&tree.db, citation),
            _ => String::new(),
        };
        self.update_image_batch(id, cx, |batch| {
            if let Report::Failed(reason) = &report {
                batch.problems.push(Problem {
                    object: citation.to_owned(),
                    label,
                    reason: reason.clone(),
                });
            }
            batch.reports.push(report);
        });
    }

    /// Keep the image fetched for a citation, or tell why there is none.
    pub fn keep_record_image(
        &mut self,
        citation: &str,
        link: &str,
        fetched: Result<
            saga_calc::tool::recordimage::RecordImage,
            saga_calc::tool::recordimage::ImageError,
        >,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // On a guest's computer the image goes to the one that shares the tree first.
        let fetched = match fetched {
            Ok(image) if self.is_guest() => {
                let citation = citation.to_owned();
                let image = Outgoing::Image {
                    name: image.file_name,
                    bytes: image.bytes,
                };
                let record = Some(link.to_owned());
                return self.send_files(
                    vec![image],
                    record,
                    window,
                    cx,
                    move |this, files, window, cx| {
                        if !this.attach_record_images(&citation, &files, window, cx) {
                            this.download_ended(cx);
                        }
                    },
                );
            }
            fetched => fetched,
        };
        let Some(tree) = &mut self.tree else {
            return;
        };
        let result = match fetched {
            Ok(image) => saga_usecases::record_image::attach(&mut tree.db, citation, link, &image),
            Err(error) => {
                log::warn!("record image of {link}: {error:?}");
                Err(crate::media::record_image::error_dialog(&error))
            }
        };
        let kept = self.saved(result, window, cx);
        self.refresh_citation_editors(citation, cx);
        if !kept {
            self.download_ended(cx);
        }
    }

    /// No image was kept: the detail stays, and its button comes back.
    fn download_ended(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = self.lists.get(&self.section) {
            view.update(cx, |view, cx| {
                view.downloading = false;
                cx.notify();
            });
        }
    }
}
