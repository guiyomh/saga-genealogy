//! "Add a record" in the window: it opens the screen (`crate::media::add_record`), saves what it asks, on this computer or on the one that shares the tree, and says so with what may come next.

use saga_db::generic::DbGeneric;
use saga_model::eventtype::EventType;
use saga_model::sagatype::SagaType;
use saga_usecases::record_form::{self, FormImage, RecordForm};
use saga_usecases::record_image::take_download;

use super::*;
use crate::media::add_record::model::{Image, Start};
use crate::media::add_record::view::{AddRecordEvent, Request};
use crate::shell::sharing::sending::Outgoing;
use crate::tools::model::sources::normalize_wording;

/// How long the toast stays: long enough to read it and choose.
const TOAST: Duration = Duration::from_secs(15);

/// "Record saved", with "Another record on this view" and "Undo".
pub(crate) struct RecordToast {
    text: String,
    /// What another record of the same view starts with.
    next: Option<Start>,
    /// Which toast it is: an older one does not take it away.
    id: usize,
}

/// An image to send to the computer that has the tree; `None` for one of the tree.
fn outgoing(image: &Image) -> Option<Outgoing> {
    Some(match image {
        Image::Tree(_) => return None,
        Image::File(file) | Image::Pdf(file, _) => Outgoing::File(file.clone()),
        Image::Downloaded { name, bytes } => Outgoing::Image {
            name: name.clone(),
            bytes: bytes.clone(),
        },
    })
}

/// An image of this computer, as the record takes it.
fn here(db: &DbGeneric, image: &Image) -> std::io::Result<FormImage> {
    Ok(match image {
        Image::Tree(media) => FormImage::Tree(media.clone()),
        Image::File(file) | Image::Pdf(file, _) => {
            FormImage::File(RecordFile::Chosen(file.clone()))
        }
        Image::Downloaded { name, bytes } => take_download(db, name, bytes)?,
    })
}

/// The files sent, each in the place of its image among those of the tree: a PDF gave as many as it has scans.
fn in_place(images: &[Image], sent: Vec<RecordFile>) -> Vec<FormImage> {
    let mut sent = sent.into_iter().map(FormImage::File);
    let mut placed = Vec::new();
    for image in images {
        match image {
            Image::Tree(media) => placed.push(FormImage::Tree(media.clone())),
            _ => placed.extend(sent.by_ref().take(image.count())),
        }
    }
    placed
}

impl Workspace {
    /// The screen "Add a record", when it is open.
    pub fn add_record_view(&self) -> Option<&Entity<AddRecord>> {
        self.add_record.as_ref()
    }

    /// "+ Record" on an event of a person's sheet.
    pub fn add_record(
        &mut self,
        person: &Handle,
        event: &Handle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let start = Start {
            person: self.name_of(person).map(|name| (person.clone(), name)),
            event: Some(event.clone()),
            ..Start::default()
        };
        self.open_add_record(start, window, cx);
    }

    /// "Another record on this view", from the image: its source and its page are those of the records there.
    pub fn another_record(&mut self, media: &Handle, window: &mut Window, cx: &mut Context<Self>) {
        let start = Start {
            media: Some(media.clone()),
            ..Start::default()
        };
        self.open_add_record(start, window, cx);
    }

    fn name_of(&self, person: &str) -> Option<String> {
        let db = &self.tree.as_ref()?.db;
        let person = db.get_person_from_handle(person).ok()?;
        Some(crate::person::card::card(db, &person).name)
    }

    fn open_add_record(&mut self, start: Start, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.tree.as_ref().filter(|t| !t.readonly) else {
            return;
        };
        self.record_toast = None;
        let open = Self::open_tree(cx);
        let view = cx.new(|cx| AddRecord::new(start, open, &tree.db, window, cx));
        cx.subscribe_in(&view, window, |this, view, event, window, cx| match event {
            AddRecordEvent::Close => this.close_add_record(cx),
            AddRecordEvent::Save(request) => {
                this.save_record_asked(view, (**request).clone(), window, cx)
            }
        })
        .detach();
        window.focus(&gpui::Focusable::focus_handle(view.read(cx), cx), cx);
        self.add_record = Some(view);
        cx.notify();
    }

    fn close_add_record(&mut self, cx: &mut Context<Self>) {
        self.add_record = None;
        cx.notify();
    }

    /// Bring the images to the media folder of the tree, then save the record. On a guest's computer, those the tree has not are sent first.
    fn save_record_asked(
        &mut self,
        view: &Entity<AddRecord>,
        request: Request,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let outgoing: Vec<Outgoing> = if self.is_guest() {
            request.images.iter().filter_map(outgoing).collect()
        } else {
            Vec::new()
        };
        if outgoing.is_empty() {
            let Some(tree) = &self.tree else {
                return;
            };
            let images = request.images.iter().map(|image| here(&tree.db, image));
            return match images.collect::<std::io::Result<_>>() {
                Ok(images) => self.write_record(view, &request, images, window, cx),
                Err(error) => {
                    let error = (tr("Cannot save the record"), error.to_string());
                    view.update(cx, |view, cx| view.failed(Some(error), cx))
                }
            };
        }
        let view = view.clone();
        let record = Some(request.link.clone().unwrap_or_default());
        self.send_files(
            outgoing,
            record,
            window,
            cx,
            move |this, files, window, cx| {
                if files.is_empty() {
                    // The user was told why.
                    return view.update(cx, |view, cx| view.failed(None, cx));
                }
                let images = in_place(&request.images, files);
                this.write_record(&view, &request, images, window, cx)
            },
        );
    }

    fn write_record(
        &mut self,
        view: &Entity<AddRecord>,
        request: &Request,
        images: Vec<FormImage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tree) = self.tree.as_mut().filter(|t| !t.readonly) else {
            return;
        };
        let form = RecordForm {
            person: request.person.clone(),
            event: request.event.clone(),
            source: request.source.clone(),
            link: request.link.clone(),
            page: saga_usecases::labels::record_page("", &request.place, &request.number),
            confidence: request.confidence,
            note: request.note.clone(),
            images,
            frames: request.frames.clone(),
        };
        let added = match record_form::add(&mut tree.db, &form, &normalize_wording()) {
            Ok(Some(added)) => added,
            Ok(None) => {
                let error = (
                    tr("Cannot save the record"),
                    tr("The person or the event is not in the tree any more."),
                );
                return view.update(cx, |view, cx| view.failed(Some(error), cx));
            }
            Err(error) => {
                let error = match error {
                    edit::SaveError::Dialog { title, text } => (title, text),
                    edit::SaveError::Db(error) => (tr("Cannot save the record"), error.to_string()),
                };
                return view.update(cx, |view, cx| view.failed(Some(error), cx));
            }
        };
        let next = added.media.get(request.shown).map(|media| Start {
            media: Some(media.clone()),
            like: Some((request.source_title.clone(), request.place.clone())),
            link: request.link.clone(),
            kind: Some(request.kind),
            ..Start::default()
        });
        let who = self.name_of(&request.person).unwrap_or_default();
        let event = self.tree.as_ref().and_then(|tree| {
            let event = tree.db.get_event_from_handle(&added.event).ok()?;
            Some(gramps(&event.get_type().to_string()))
        });
        let event =
            event.unwrap_or_else(|| gramps(&EventType::from_value(request.kind).to_string()));
        self.changed(Some(added.message), cx);
        self.close_add_record(cx);
        match next {
            Some(next) if request.again => self.open_add_record(next, window, cx),
            next => {
                let text = tr("Record saved: %(event)s, %(person)s")
                    .replace("%(event)s", &event)
                    .replace("%(person)s", &who);
                self.show_record_toast(text, next, cx);
            }
        }
    }

    fn show_record_toast(&mut self, text: String, next: Option<Start>, cx: &mut Context<Self>) {
        self.record_toasts += 1;
        let id = self.record_toasts;
        self.record_toast = Some(RecordToast { text, next, id });
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TOAST).await;
            let _ = this.update(cx, |this, cx| {
                if this.record_toast.as_ref().is_some_and(|t| t.id == id) {
                    this.record_toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn render_record_toast(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let toast = self.record_toast.as_ref()?;
        let act = |id: &'static str, text: String| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::Button)
                .aria_label(text.clone())
                .flex_none()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .cursor_pointer()
                .hover(|d| d.underline())
                .child(text)
        };
        let next = toast.next.clone();
        Some(
            div()
                .id("record-toast")
                .debug_selector(|| "record-toast".to_owned())
                .role(Role::Status)
                .aria_label(toast.text.clone())
                .occlude()
                .absolute()
                .right(px(24.))
                .bottom(px(44.))
                .max_w(px(640.))
                .flex()
                .items_center()
                .gap_5()
                .px_4()
                .py_3()
                .rounded(px(12.))
                .bg(rgb(theme::INK))
                .text_size(px(14.))
                .text_color(rgb(theme::PANEL))
                .shadow_lg()
                .child(div().flex_1().min_w_0().child(toast.text.clone()))
                .children(next.map(|next| {
                    act("record-toast-another", tr("Another record on this view")).on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.open_add_record(next.clone(), window, cx)
                        }),
                    )
                }))
                .child(
                    act("record-toast-undo", tr("Undo"))
                        .on_click(cx.listener(|this, _, window, cx| this.undo(window, cx))),
                )
                .into_any_element(),
        )
    }

    /// Say that images were in the tree already, so that nobody looks for a second one.
    pub(super) fn say_reused(&mut self, known: usize, cx: &mut Context<Self>) {
        match known {
            0 => {}
            1 => self.toast(
                tr("This image is in the tree already. Saga uses it again: it was not added a second time."),
                cx,
            ),
            count => self.toast(
                tr("%d images are in the tree already. Saga uses them again: they were not added a second time.")
                    .replace("%d", &count.to_string()),
                cx,
            ),
        }
    }

    /// Open "Tidy the transcriptions", with its list.
    pub(super) fn tidy_transcriptions(&mut self, cx: &mut Context<Self>) {
        self.set_section(Section::Tools, cx);
        self.tools_view().clone().update(cx, |tools, cx| {
            tools.open(ToolId::Transcriptions, cx);
            tools.request(vec![ToolRequest::TranscriptionsPreview], cx);
        });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The images of a guest's record keep their order: the scans of a PDF stay together, before an image of the tree.
    #[test]
    fn the_files_sent_are_in_the_place_of_their_images() {
        let scan = |name: &str| RecordFile::Scan(name.into());
        let images = [
            Image::Pdf("two.pdf".into(), 2),
            Image::Tree("known".into()),
            Image::File("last.jpg".into()),
        ];
        let last = RecordFile::Chosen("last.jpg".into());
        let sent = vec![scan("1.jpg"), scan("2.jpg"), last.clone()];
        assert_eq!(
            in_place(&images, sent),
            [
                FormImage::File(scan("1.jpg")),
                FormImage::File(scan("2.jpg")),
                FormImage::Tree("known".into()),
                FormImage::File(last),
            ]
        );
        assert!(outgoing(&images[1]).is_none());
    }
}
