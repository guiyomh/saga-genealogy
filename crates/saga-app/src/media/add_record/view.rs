//! "Add a record": the step that chooses the image, then the image to frame beside the few fields of the record. The window saves it (`saga_usecases::record_form::add`).

mod choose;
mod fields;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent, PathPromptOptions,
    Role, Window, div, prelude::*, px, rgb,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use saga_calc::tool::normalizesources::{link_source, register_of};
use saga_calc::tool::recordimage::{ImageError, ImageRequest, RecordImage, image_request};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::mediaref::Rect;
use saga_usecases::media::{MediaPaths, known_file};
use saga_usecases::record_form::{RecordEvent, RecordSource};

use crate::failure::Failure;
use crate::i18n::tr;
use crate::media::add_record::model::{
    EventChoice, Images, OnImage, Preview, Start, TreeImage, event_choices, last_source_title,
    on_image, tree_images,
};
use crate::media::document::made_thumbs;
use crate::media::record_picture::{PictureEvent, RecordPicture};
use crate::media::remote_media::error_text;
use crate::media::thumbnails::Thumbnails;
use crate::open_tree::OpenTree;
use crate::records::event_block::{is_link, named};
use crate::tools::model::sources::normalize_wording;
use crate::ui::form::{text_input, value};
use crate::ui::{fonts, theme};

/// The record to save: a [`saga_usecases::record_form::RecordForm`] whose images are not in the media folder yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub person: Handle,
    pub event: RecordEvent,
    pub kind: i32,
    pub source: RecordSource,
    /// The title of the source, for another record of the same view.
    pub source_title: String,
    pub link: Option<String>,
    pub place: String,
    pub number: String,
    pub confidence: i64,
    pub note: String,
    pub images: Images,
    /// The frame of the record on each image that has one.
    pub frames: Vec<(usize, Rect)>,
    /// The image shown, which another record of the same view would be on.
    pub shown: usize,
    /// Go on with another record of this view.
    pub again: bool,
}

/// What the screen asks of the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddRecordEvent {
    Close,
    Save(Box<Request>),
}

/// The step shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Where the image comes from.
    Image,
    /// The link of the record is asked.
    Link,
    /// An image of the tree is chosen.
    Tree,
    /// The fields, beside the image when there is one.
    Fields,
}

/// Where the source proposed comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Proposed {
    Last,
    Link,
    Image,
    Before,
}

/// Downloads the image of a record; another one for the tests.
pub type Fetch = Arc<dyn Fn(&ImageRequest) -> Result<RecordImage, ImageError> + Send + Sync>;

/// The screen.
pub struct AddRecord {
    tree: OpenTree,
    focus: FocusHandle,
    pub step: Step,
    pub person: Option<(Handle, String)>,
    /// Whether the person is asked: they were not known when the screen opened.
    ask_person: bool,
    who: Entity<InputState>,
    /// The people of the tree, once one is looked for.
    people: Vec<(Handle, String)>,
    pub events: Vec<EventChoice>,
    pub event: Option<usize>,
    /// Whether the event is asked.
    ask_event: bool,
    /// The type of the event of the record before.
    kind: Option<i32>,
    pub images: Images,
    preview: Preview,
    pub picture: Entity<RecordPicture>,
    /// The tree has the image already.
    pub reused: bool,
    /// The frame of the record on each image that has one, by the place of the image.
    pub frames: BTreeMap<usize, Rect>,
    link_input: Entity<InputState>,
    /// The link of the record, once it is accepted.
    pub link: Option<String>,
    /// The image is being downloaded.
    pub downloading: bool,
    /// Something the user should know: no image could be downloaded.
    pub notice: Option<String>,
    query: Entity<InputState>,
    found: Vec<TreeImage>,
    thumbs: HashMap<Handle, PathBuf>,
    sources: Vec<(Handle, String)>,
    /// The title of the source of each register of the tree, by its key.
    registers: HashMap<String, String>,
    /// The title of the source cited last.
    last: Option<String>,
    source: Entity<InputState>,
    /// The source as Saga proposed it.
    proposed: Option<(String, Proposed)>,
    place: Entity<InputState>,
    number: Entity<InputState>,
    more: bool,
    pub confidence: i64,
    note: Entity<TextareaState>,
    pub error: Option<(String, String)>,
    pub fetch: Fetch,
    /// It is being saved: a second click does nothing.
    saving: bool,
}

impl EventEmitter<AddRecordEvent> for AddRecord {}

impl Focusable for AddRecord {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AddRecord {
    pub fn new(
        start: Start,
        tree: OpenTree,
        db: &DbGeneric,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = |window: &mut Window, cx: &mut Context<Self>, placeholder: String| {
            text_input(window, cx, "", placeholder)
        };
        let query = field(window, cx, tr("Title of the image"));
        cx.subscribe(&query, |this, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.search_images(cx);
            }
        })
        .detach();
        let link_input = field(window, cx, "https://…".to_owned());
        cx.subscribe_in(
            &link_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = event {
                    this.use_link(window, cx);
                }
            },
        )
        .detach();
        let who = field(window, cx, tr("Name of the person"));
        cx.subscribe(&who, |this, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.load_people(cx);
            }
        })
        .detach();
        let picture = cx.new(|cx| RecordPicture::wide(Vec::new(), cx));
        cx.subscribe(&picture, |this, picture, event: &PictureEvent, cx| {
            match event {
                PictureEvent::Framed(index, rect) => this.set_frame(*index, *rect, cx),
                PictureEvent::Picked(_) => {}
                PictureEvent::Expand => picture.update(cx, |p, cx| {
                    p.expanded = !p.expanded;
                    cx.notify();
                }),
            }
            cx.notify();
        })
        .detach();
        let mut sources = Vec::new();
        let mut registers = HashMap::new();
        for source in db.iter_sources().filter_map(Result::ok) {
            if let Some(register) = register_of(&source) {
                registers.insert(register, source.title.clone());
            }
            if let Some(handle) = source.handle {
                sources.push((handle, source.title));
            }
        }
        sources.sort_by(|a, b| a.1.cmp(&b.1));
        let mut view = AddRecord {
            tree,
            focus: cx.focus_handle(),
            step: Step::Image,
            ask_person: start.person.is_none(),
            person: None,
            who,
            people: Vec::new(),
            events: Vec::new(),
            event: None,
            ask_event: start.event.is_none(),
            kind: start.kind,
            images: Images::None,
            preview: Preview::default(),
            picture,
            reused: false,
            frames: BTreeMap::new(),
            link_input,
            link: start.link,
            downloading: false,
            notice: None,
            query,
            found: tree_images(db, ""),
            thumbs: HashMap::new(),
            sources,
            registers,
            last: last_source_title(db),
            source: field(window, cx, tr("Title of the source")),
            proposed: None,
            place: field(window, cx, tr("view 122")),
            number: field(window, cx, String::new()),
            more: false,
            confidence: Citation::CONF_NORMAL,
            note: cx.new(|cx| TextareaState::new(window, cx).rows(3)),
            error: None,
            fetch: Arc::new(saga_net::recordimage::fetch),
            saving: false,
        };
        view.make_thumbs(MediaPaths::of(db), cx);
        if let Some((person, name)) = start.person {
            view.set_person(db, person, name);
            if let Some(event) = start.event {
                let known = RecordEvent::Known(event);
                view.event = view.events.iter().position(|e| e.event == known);
            }
        }
        if let Some((source, place)) = &start.like {
            view.propose(source.clone(), Proposed::Before, window, cx);
            view.place
                .update(cx, |s, cx| s.set_value(place.clone(), window, cx));
        }
        if let Some(media) = start.media {
            let known = on_image(db, &media);
            view.use_tree_image(media, known, window, cx);
        }
        view
    }

    // ---- Who and what -------------------------------------------------------

    fn set_person(&mut self, db: &DbGeneric, person: Handle, name: String) {
        self.events = event_choices(db, &person);
        // The event of the same type as the record before, the only one the user would have to choose.
        self.event = self
            .kind
            .and_then(|kind| self.events.iter().position(|e| e.kind == kind));
        self.person = Some((person, name));
    }

    /// The people of the tree, for the search.
    fn load_people(&mut self, cx: &mut Context<Self>) {
        if self.people.is_empty()
            && let Some(tree) = self.tree.tree(cx)
        {
            let people = tree.people.iter().map(|p| {
                let label = format!("{} ({})", p.label, p.row.saga_id);
                (p.row.handle.clone(), label)
            });
            self.people = people.collect();
        }
        cx.notify();
    }

    /// Choose the person of the record.
    pub fn choose_person(&mut self, person: Handle, name: String, cx: &mut Context<Self>) {
        let tree = self.tree.clone();
        if let Some(tree) = tree.tree(cx) {
            self.set_person(&tree.db, person, name);
        }
        cx.notify();
    }

    // ---- The image ----------------------------------------------------------

    fn search_images(&mut self, cx: &mut Context<Self>) {
        let query = value(&self.query, cx);
        if let Some(tree) = self.tree.tree(cx) {
            self.found = tree_images(&tree.db, &query);
            self.make_thumbs(MediaPaths::of(&tree.db), cx);
        }
        cx.notify();
    }

    /// The thumbnails of the images found, made in the background.
    fn make_thumbs(&self, paths: MediaPaths, cx: &mut Context<Self>) {
        let lines: Vec<_> = self.found.iter().map(|image| image.line.clone()).collect();
        let task = cx
            .background_executor()
            .spawn(async move { made_thumbs(&paths, &Thumbnails::from_config(), &lines) });
        cx.spawn(async move |this, cx| {
            let made = task.await;
            let _ = this.update(cx, |this, cx| {
                this.thumbs.extend(made);
                cx.notify();
            });
        })
        .detach();
    }

    /// Show the images of `preview`, the first one ready to be framed.
    fn show(
        &mut self,
        images: Images,
        preview: Preview,
        others: Vec<(Rect, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let files = preview.files.clone();
        let some = !files.is_empty();
        self.picture.update(cx, |picture, cx| {
            picture.set_files(files, 0, cx);
            picture.set_others(others, cx);
            if some {
                picture.start_framing(0, cx);
            }
        });
        self.images = images;
        // The files of the preview before are removed.
        self.preview = preview;
        self.frames.clear();
        self.step = Step::Fields;
        if self.proposed.is_none()
            && let Some(last) = self.last.clone()
        {
            self.propose(last, Proposed::Last, window, cx);
        }
        cx.notify();
    }

    /// An image of the tree: with the source and the page of the record it shows already.
    fn use_tree_image(
        &mut self,
        media: Handle,
        known: OnImage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let by_link = matches!(self.proposed, Some((_, Proposed::Link | Proposed::Before)));
        if let Some((source, place)) = known.cited.filter(|_| !by_link) {
            self.propose(source, Proposed::Image, window, cx);
            self.place
                .update(cx, |s, cx| s.set_value(place, window, cx));
        }
        let preview = Preview::of(known.file.into_iter().collect());
        self.show(Images::Tree(vec![media]), preview, known.frames, window, cx);
    }

    /// Choose an image of the tree.
    pub fn choose_tree_image(
        &mut self,
        media: &Handle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(known) = self.tree.tree(cx).map(|tree| on_image(&tree.db, media)) {
            self.use_tree_image(media.clone(), known, window, cx);
        }
    }

    /// Take the files chosen or dropped: images the tree has already are used again, and a PDF gives its scans.
    pub fn choose_files(
        &mut self,
        files: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if files.is_empty() {
            return;
        }
        self.error = None;
        match Preview::chosen(&files) {
            Ok(preview) => self.use_preview(Images::Files(files), preview, window, cx),
            Err(Failure(text)) => {
                self.error = Some((tr("The image could not be read."), text));
                cx.notify();
            }
        }
    }

    /// Show the images of files, or those of the tree when it has them all.
    fn use_preview(
        &mut self,
        images: Images,
        preview: Preview,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tree = self.tree.tree(cx);
        let known: Option<Vec<Handle>> = tree.and_then(|tree| {
            let files = preview.files.iter();
            files.map(|file| known_file(&tree.db, file)).collect()
        });
        match known.as_deref() {
            Some([media]) => {
                let media = media.clone();
                self.choose_tree_image(&media, window, cx);
                self.reused = true;
            }
            Some(media @ [_, ..]) => {
                self.reused = true;
                self.show(
                    Images::Tree(media.to_vec()),
                    preview,
                    Vec::new(),
                    window,
                    cx,
                );
            }
            _ => {
                self.reused = false;
                self.show(images, preview, Vec::new(), window, cx);
            }
        }
    }

    /// Open the file dialog.
    fn pick_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(tr("Add an image").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(files))) = paths.await {
                let _ = this.update_in(cx, |this, window, cx| this.choose_files(files, window, cx));
            }
        })
        .detach();
    }

    // ---- The link -----------------------------------------------------------

    /// Take the link typed: its source and its page, and its image when the site gives it.
    pub fn use_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.downloading {
            return;
        }
        let link = value(&self.link_input, cx).trim().to_owned();
        let shown = is_link(&link)
            .then(|| link_source(&link, &normalize_wording()))
            .flatten();
        let Some(shown) = shown else {
            self.error = Some((
                tr("Cannot save the record"),
                tr("The link is not a web address."),
            ));
            cx.notify();
            return;
        };
        self.error = None;
        let title = match &shown.register {
            Some(register) => {
                let known = self.registers.get(register).cloned();
                known.unwrap_or_else(|| shown.site.clone())
            }
            None => shown.site.clone(),
        };
        self.propose(title, Proposed::Link, window, cx);
        self.place
            .update(cx, |s, cx| s.set_value(shown.page, window, cx));
        self.link = Some(link.clone());
        let Some(request) = image_request(&link) else {
            self.notice = Some(tr(
                "This site does not give its images to Saga. You can add the image yourself.",
            ));
            return self.show(Images::None, Preview::default(), Vec::new(), window, cx);
        };
        self.downloading = true;
        cx.notify();
        let fetch = self.fetch.clone();
        let task = cx
            .background_executor()
            .spawn(async move { fetch(&request) });
        cx.spawn_in(window, async move |this, cx| {
            let fetched = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                // Another choice was made since.
                if std::mem::take(&mut this.downloading) && this.step == Step::Link {
                    this.downloaded(fetched, window, cx);
                }
            });
        })
        .detach();
    }

    fn downloaded(
        &mut self,
        fetched: Result<RecordImage, ImageError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let preview = fetched
            .map_err(|error| error_text(&error))
            .and_then(|image| {
                let preview = Preview::downloaded(&image.file_name, &image.bytes);
                Ok((image, preview.map_err(|Failure(text)| text)?))
            });
        match preview {
            Ok((RecordImage { bytes, file_name }, preview)) => {
                let images = Images::Downloaded {
                    name: file_name,
                    bytes,
                };
                self.use_preview(images, preview, window, cx);
            }
            Err(why) => {
                self.notice = Some(
                    tr("The image could not be downloaded: %s You can add it yourself.")
                        .replace("%s", &why),
                );
                self.show(Images::None, Preview::default(), Vec::new(), window, cx);
            }
        }
    }

    // ---- The fields ---------------------------------------------------------

    /// Propose a source, which the user may change.
    fn propose(
        &mut self,
        title: String,
        from: Proposed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.source
            .update(cx, |s, cx| s.set_value(title.clone(), window, cx));
        self.proposed = Some((title, from));
    }

    /// Type the source, the page and the number; for the tests.
    pub fn type_fields(
        &mut self,
        source: Option<&str>,
        place: &str,
        number: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let fields = [
            (&self.source, source),
            (&self.place, Some(place)),
            (&self.number, Some(number)),
        ];
        for (field, text) in fields {
            if let Some(text) = text {
                field.update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
            }
        }
    }

    /// Type the link of the record; for the tests.
    pub fn type_link(&mut self, link: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.step = Step::Link;
        self.link_input
            .update(cx, |s, cx| s.set_value(link.to_owned(), window, cx));
    }

    /// The fields as they are: the source, the page and the number.
    pub fn fields(&self, cx: &App) -> (String, String, String) {
        let text = |field| value(field, cx).trim().to_owned();
        (text(&self.source), text(&self.place), text(&self.number))
    }

    /// Frame the record on the image at `index`: its frames on the others stay.
    pub fn set_frame(&mut self, index: usize, rect: Rect, cx: &mut Context<Self>) {
        self.frames.insert(index, rect);
        self.show_frames(cx);
    }

    /// Draw the frames of the record on its images.
    fn show_frames(&mut self, cx: &mut Context<Self>) {
        self.picture.update(cx, |picture, cx| {
            let images = 0..picture.files().len();
            let areas = images.map(|i| self.frames.get(&i).copied()).collect();
            picture.set_areas(areas, cx);
        });
        cx.notify();
    }

    /// Frame the record on the image shown; the frame it has there stays until the new one is drawn.
    fn frame_shown(&mut self, cx: &mut Context<Self>) {
        self.picture
            .update(cx, |picture, cx| picture.start_framing(picture.index(), cx));
        cx.notify();
    }

    /// The record as the fields give it, or what is missing.
    fn asked(&self, again: bool, cx: &App) -> Result<Request, Failure> {
        let (person, _) = self
            .person
            .clone()
            .ok_or_else(|| tr("Say whom the record is for."))?;
        let event = self
            .event
            .and_then(|i| self.events.get(i))
            .ok_or_else(|| tr("Choose the event."))?;
        let (title, place, number) = self.fields(cx);
        let by_link = matches!(&self.proposed, Some((t, Proposed::Link)) if *t == title);
        let source = if by_link && self.link.is_some() {
            RecordSource::Link
        } else if title.is_empty() {
            return Err(tr("Name the source of the record.").into());
        } else {
            match named(&self.sources, &title) {
                Some((handle, _)) => RecordSource::Tree(handle.clone()),
                None => RecordSource::Title(title.clone()),
            }
        };
        Ok(Request {
            person,
            event: event.event.clone(),
            kind: event.kind,
            source,
            source_title: title,
            link: self.link.clone(),
            place,
            number,
            confidence: self.confidence,
            note: self.note.read(cx).value().trim().to_owned(),
            images: self.images.clone(),
            frames: self.frames.iter().map(|(i, rect)| (*i, *rect)).collect(),
            shown: self.picture.read(cx).index(),
            again,
        })
    }

    /// Save the record; then, with `again`, another one of the same view.
    pub fn save(&mut self, again: bool, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        match self.asked(again, cx) {
            Ok(request) => {
                self.saving = true;
                self.error = None;
                cx.emit(AddRecordEvent::Save(Box::new(request)));
            }
            Err(why) => self.error = Some((tr("Cannot save the record"), why.0)),
        }
        cx.notify();
    }

    /// The record was not saved: the screen stays, with the reason when there is one.
    pub fn failed(&mut self, error: Option<(String, String)>, cx: &mut Context<Self>) {
        self.saving = false;
        self.error = error;
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            cx.stop_propagation();
            if !self.picture.update(cx, |p, cx| p.stop_framing(cx)) {
                cx.emit(AddRecordEvent::Close);
            }
            cx.notify();
        }
    }

    /// The title, the person and the event.
    fn heading(&self) -> (String, String) {
        let title = if self.ask_person {
            tr("Another record on this view")
        } else {
            tr("Add a record")
        };
        let event = self.event.and_then(|i| self.events.get(i));
        let parts = [
            self.person.as_ref().map(|(_, name)| name.clone()),
            event.map(|e| e.label.clone()),
        ];
        (
            title,
            parts.into_iter().flatten().collect::<Vec<_>>().join(" · "),
        )
    }
}

impl Render for AddRecord {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = if self.step == Step::Fields {
            self.render_fields(cx)
        } else {
            self.render_choose(cx)
        };
        div()
            .id("add-record")
            .debug_selector(|| "add-record".to_owned())
            .role(Role::Dialog)
            .aria_label(tr("Add a record"))
            .track_focus(&self.focus)
            .absolute()
            .inset_0()
            .occlude()
            .font_family(fonts::TEXT)
            .text_size(px(14.))
            .text_color(rgb(theme::INK))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| this.on_key(event, cx)))
            .child(body)
    }
}
