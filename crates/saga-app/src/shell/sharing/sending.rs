//! The files added to a tree another computer shares: they are sent there first, then the change that adds them is made as on any tree. A Saga addition (`port/notes.md`, M9).

use std::path::PathBuf;

use gpui::{Context, Entity, Window};
use saga_net::share::{FileSent, MAX_FILE, Refusal};
use saga_usecases::edit::SaveError;
use saga_usecases::media::RecordFile;
use saga_usecases::record_image::{is_pdf, pdf_scans};

use crate::failure::Failure;
use crate::i18n::tr;
use crate::records::event_block::{AddBlockImages, EventPage};
use crate::sharing::collaboration::Role;
use crate::sharing::joint_editing::refusal_text;
use crate::sharing::parts::with_name;
use crate::sharing::shared_media::Sender;
use crate::shell::Workspace;

/// What a guest sends.
pub(crate) enum Outgoing {
    /// A file the user chose.
    File(PathBuf),
    /// The image of a record, downloaded.
    Image { name: String, bytes: Vec<u8> },
}

impl Outgoing {
    fn name(&self) -> String {
        match self {
            Outgoing::File(path) => {
                let name = path.file_name().unwrap_or_default();
                name.to_string_lossy().into_owned()
            }
            Outgoing::Image { name, .. } => name.clone(),
        }
    }

    /// Send it; a PDF of a record gives its scans, which are sent in its place. It reads the disk and waits for the other computer.
    fn send(self, sender: &Sender, record: Option<&str>) -> Result<Vec<RecordFile>, Failure> {
        let send = |name: String, record: Option<&str>, bytes: &[u8]| {
            let sent = FileSent {
                name,
                record: record.map(str::to_owned),
            };
            let file = sender.send(&sent, bytes);
            file.map_err(|refusal| Failure(refusal_text(&refusal)))
        };
        match self {
            Outgoing::File(pdf) if record.is_some() && is_pdf(&pdf) => {
                let scans = pdf_scans(&pdf).map_err(|error| match error {
                    SaveError::Dialog { text, .. } => Failure(text),
                    SaveError::Db(error) => error.into(),
                })?;
                let stem = pdf.file_stem().unwrap_or_default().to_string_lossy();
                let scans = scans.into_iter().map(|scan| {
                    let name = format!("{stem}.{}", scan.extension);
                    send(name, record, &scan.bytes).map(RecordFile::Scan)
                });
                scans.collect()
            }
            Outgoing::File(ref path) => {
                // Before a long one is read.
                if std::fs::metadata(path)?.len() > MAX_FILE {
                    return Err(Failure(refusal_text(&Refusal::TooLong)));
                }
                let file = send(self.name(), None, &std::fs::read(path)?)?;
                Ok(vec![RecordFile::Chosen(file)])
            }
            Outgoing::Image { name, bytes } => {
                let file = send(name, record, &bytes)?;
                Ok(vec![RecordFile::Scan(file)])
            }
        }
    }
}

impl Workspace {
    /// Whether the open tree is on another computer.
    pub(crate) fn is_guest(&self) -> bool {
        matches!(self.collaboration.role, Role::Guest(_))
    }

    /// Give `then` the files the user chose, as they can be added to the tree: at once on the computer that has it, and once they are sent on a guest's. `record` is the address of the record they are the images of, empty when it is not known, or `None` for other files. `then` gets nothing when they could not be sent, which the user is told.
    pub(crate) fn with_files(
        &mut self,
        files: Vec<PathBuf>,
        record: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Vec<RecordFile>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.is_guest() {
            let files = files.into_iter().map(Outgoing::File).collect();
            self.send_files(files, record, window, cx, then);
        } else {
            let files = files.into_iter().map(RecordFile::Chosen).collect();
            then(self, files, window, cx);
        }
    }

    /// Send files to the computer that shares the tree, one after the other, then go on as [`Self::with_files`] says. All of them or none: the ones sent before a failure are deleted there at the end of the sharing.
    pub(crate) fn send_files(
        &mut self,
        files: Vec<Outgoing>,
        record: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Vec<RecordFile>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let Role::Guest(visit) = &self.collaboration.role else {
            return;
        };
        let refusal = if !visit.write {
            Some(Refusal::ReadOnly)
        } else if visit.waiting {
            Some(Refusal::Cut)
        } else {
            None
        };
        if let Some(refusal) = refusal {
            self.toast(refusal_text(&refusal), cx);
            return then(self, Vec::new(), window, cx);
        }
        let (sender, host) = (visit.media.sender(), visit.host().to_owned());
        let session = self.collaboration.session;
        let total = files.len();
        cx.spawn_in(window, async move |this, cx| {
            let mut sent = Vec::new();
            let mut failure = None;
            for (index, file) in files.into_iter().enumerate() {
                let name = file.name();
                let text = tr("Sending to the computer of %s: file %1$d of %2$d…")
                    .replace("%1$d", &(index + 1).to_string())
                    .replace("%2$d", &total.to_string());
                let _ = this.update(cx, |this, cx| {
                    this.toast_while_done(with_name(&text, &host), cx)
                });
                let (sender, record) = (sender.clone(), record.clone());
                let send = async move { file.send(&sender, record.as_deref()) };
                match cx.background_executor().spawn(send).await {
                    Ok(files) => sent.extend(files),
                    Err(error) => {
                        failure = Some(
                            tr("Nothing was added. “%(name)s”: %(why)s")
                                .replace("%(name)s", &name)
                                .replace("%(why)s", &error.0),
                        );
                        sent.clear();
                        break;
                    }
                }
            }
            let _ = this.update_in(cx, |this, window, cx| {
                // The visit is over: the files are of no other tree.
                if this.collaboration.session != session {
                    return;
                }
                match failure {
                    Some(text) => this.toast(text, cx),
                    None => {
                        this.collaboration.toast = None;
                        cx.notify();
                    }
                }
                then(this, sent, window, cx);
            });
        })
        .detach();
    }

    /// Add to the events of a page the images chosen for them.
    pub(crate) fn follow_images<P: EventPage>(
        &mut self,
        page: &Entity<P>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe_in(
            page,
            window,
            |this, page, chosen: &AddBlockImages, window, cx| {
                let Some(tree) = &this.tree else {
                    return;
                };
                let key = chosen.block.clone();
                let record = page.update(cx, |page, cx| {
                    let block = page.blocks().iter().find(|b| *b.key == *key)?;
                    let link = block.record_link(&tree.db, page.type_of(block, cx));
                    page.block_mut(&key)?.coming += 1;
                    Some(link)
                });
                let page = page.clone();
                this.with_files(
                    chosen.files.clone(),
                    record,
                    window,
                    cx,
                    move |_, files, _, cx| {
                        page.update(cx, |page, cx| {
                            if let Some(block) = page.block_mut(&key) {
                                block.coming -= 1;
                                block.images.extend(files);
                                cx.notify();
                            }
                        });
                    },
                );
            },
        )
        .detach();
    }
}
