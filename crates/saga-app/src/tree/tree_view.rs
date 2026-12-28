//! The tree view of the D4 mockup and its action menu (D4 bis): the active person's ancestors over a number of generations (`crate::tree::pedigree`), their children on the left, or the ancestors above and the children under, or a wheel (`wheel`), drawn on a surface that pans by drag or scroll and zooms with the buttons or Ctrl and Cmd with the wheel.
//!
//! A click on a box shows the person in the preview on the right (facts, family, sources); a double click makes them the active person and centres the tree on them; a right click opens the action menu. The boxes take Gramps' colours by gender and alive status (`color_graph_box`), and a parent who is not a birth parent is joined by a dashed line, as Gramps' pedigree view draws it. The menu is a plain menu, not the mockup's radial one (`port/notes.md`, M7); its editing actions are enabled with batch 4.

mod find;
pub mod layout;
pub mod wheel;
mod wheel_view;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Bounds, ClickEvent, Context, EventEmitter, FontWeight, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, Role, ScrollEvent, SharedString, Window, anchored, canvas,
    deferred, div, point, prelude::*, px, rgb,
};
use saga_model::baseobj::Handle;
use saga_usecases::media::MediaPaths;

use crate::i18n::{gramps, menu_label, tr};
use crate::media::thumbnails::Thumbnails;
use crate::person::sheet::components::sources::{sourcing_color, sourcing_label};
use crate::person::sheet::model::{PersonCard, PersonSheet};
use crate::tree::pedigree::{MAX_GENERATIONS, MIN_GENERATIONS, Pedigree};
use crate::tree::tree_settings::{TreeSettings, WheelColors};
use crate::ui::text::caption;
use crate::ui::{colors, fonts, theme};

pub use find::Found;
use layout::{KIN_ROW, KinPlaces, PHOTO, Slot, elbow, kin_places, layout_spaced, layout_vertical};
use wheel_view::WheelState;

/// What the tree view asks of the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeEvent {
    /// Show this person in the preview, or close it.
    Preview(Option<Handle>),
    /// Make this person the active one: the tree is centred on them.
    Activate(Handle),
    /// Make this person the tree's home person (Gramps' "Set Home Person").
    SetHome(Handle),
    /// Open this person's sheet.
    OpenSheet(Handle),
    /// Show this many generations.
    Generations(usize),
    /// The view's settings changed: the workspace keeps them.
    Settings(TreeSettings),
    /// An editing action of the menu on this person.
    Edit(Handle, TreeEdit),
    /// Print the tree: the ancestor chart of the centre person, over as many generations.
    Print(usize),
}

/// The editing actions of the box menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeEdit {
    Person,
    Father,
    Mother,
    Sibling,
    Spouse,
    Child,
}

impl TreeEdit {
    /// What adds the parent of slot `index`: a father at an odd one, a mother at an even one.
    fn parent_at(index: usize) -> TreeEdit {
        if index % 2 == 1 {
            TreeEdit::Father
        } else {
            TreeEdit::Mother
        }
    }
}

/// The size of the chevrons that mark more ancestors or descendants.
const CHEVRON: f32 = 18.;

/// A chevron that marks more ancestors or descendants, placed by the caller.
fn chevron(
    id: SharedString,
    label: String,
    glyph: &'static str,
    z: f32,
) -> gpui::Stateful<gpui::Div> {
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector.clone())
        .role(Role::Button)
        .aria_label(label)
        .absolute()
        .size(px(CHEVRON * z))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5. * z))
        .text_size(px(13. * z))
        .text_color(rgb(theme::ACCENT))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(theme::ACCENT_TINT)))
        .child(glyph)
}
/// The smallest and largest zoom.
pub const MIN_ZOOM: f32 = 0.4;
pub const MAX_ZOOM: f32 = 2.;

/// The largest zoom that shows the whole tree by itself: the text keeps its size, the wheel's grows a little.
const FIT_ZOOM: f32 = 1.;
const FIT_ZOOM_WHEEL: f32 = 1.4;
/// The zoom at which a person searched for can be read.
const READING_ZOOM: f32 = 0.8;
/// How long the view takes to slide to a person.
const SLIDE: Duration = Duration::from_millis(350);
/// The room of the hint at the bottom of the surface.
const HINT_H: f32 = 56.;

/// What the view does once it knows the size of its surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    /// Show the whole tree.
    Fit,
    /// Slide to the person of this slot.
    Show(usize),
}

/// A slide of the view from one place to another.
#[derive(Debug, Clone, Copy)]
struct Slide {
    from: Point<Pixels>,
    to: Point<Pixels>,
    since: Instant,
}

/// The tree view.
pub struct TreeView {
    pedigree: Option<Pedigree>,
    preview: Option<PersonSheet>,
    zoom: f32,
    pan: Point<Pixels>,
    /// Where a drag started, with the pan at that time.
    drag: Option<(Point<Pixels>, Point<Pixels>)>,
    /// The action menu: its person and where it opens, in window coordinates.
    menu: Option<(PersonCard, Point<Pixels>)>,
    /// Whether the tree can be changed: the menu's editing actions are enabled.
    writable: bool,
    /// The view's settings (`crate::tree::tree_settings`).
    settings: TreeSettings,
    /// Whether the settings panel is open.
    settings_open: bool,
    /// Where the boxes' pictures are found: the tree's media paths and the thumbnail cache.
    photos: Option<(MediaPaths, Thumbnails)>,
    /// The search of a person.
    finder: find::Finder,
    /// The person searched for, whose line to the centre is marked.
    marked: Option<Handle>,
    /// The wheel, when the settings ask for it.
    wheel: Option<WheelState>,
    /// Where the surface was drawn last, in window coordinates.
    surface: Rc<Cell<Bounds<Pixels>>>,
    pending: Option<Pending>,
    slide: Option<Slide>,
}

impl EventEmitter<TreeEvent> for TreeView {}

impl TreeView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        TreeView {
            pedigree: None,
            preview: None,
            zoom: 1.,
            pan: point(px(0.), px(0.)),
            drag: None,
            menu: None,
            writable: false,
            settings: TreeSettings::default(),
            settings_open: false,
            photos: None,
            finder: find::Finder::new(window, cx),
            marked: None,
            wheel: None,
            surface: Rc::default(),
            pending: Some(Pending::Fit),
            slide: None,
        }
    }

    pub fn settings(&self) -> TreeSettings {
        self.settings
    }

    /// Use these settings, without telling the workspace: it gave them.
    pub fn use_settings(&mut self, settings: TreeSettings, cx: &mut Context<Self>) {
        self.settings = settings;
        self.make_wheel(cx);
        cx.notify();
    }

    /// Change the settings from the panel: the workspace keeps them.
    pub fn set_settings(&mut self, settings: TreeSettings, cx: &mut Context<Self>) {
        if settings != self.settings {
            self.settings = settings;
            self.make_wheel(cx);
            self.pending = Some(Pending::Fit);
            cx.emit(TreeEvent::Settings(settings));
            cx.notify();
        }
    }

    pub fn settings_open(&self) -> bool {
        self.settings_open
    }

    pub fn toggle_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_open = !self.settings_open;
        cx.notify();
    }

    /// Where the boxes' pictures are found.
    pub fn set_photo_source(&mut self, paths: MediaPaths, thumbs: Thumbnails) {
        self.photos = Some((paths, thumbs));
    }

    /// The thumbnail of a box's picture, when "Show images" is on and the thumbnail is made.
    fn photo_of(&self, item: &crate::tree::pedigree::PedigreeBox) -> Option<std::path::PathBuf> {
        if !self.settings.show_images {
            return None;
        }
        let (paths, thumbs) = self.photos.as_ref()?;
        crate::media::document::thumb(paths, thumbs, item.photo.as_ref()?)
    }

    /// The slots of the boxes, with room for the marriage dates when they are shown.
    fn slots(&self) -> Vec<Slot> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        let generations = pedigree.drawn_generations(self.settings.show_unknown);
        let marriages = self.settings.show_marriage;
        if self.settings.vertical {
            let mut photos = vec![false; generations];
            if self.settings.show_images {
                for (index, item) in pedigree.boxes.iter().enumerate() {
                    if item.as_ref().is_some_and(|b| b.photo.is_some()) {
                        photos[Pedigree::generation_of(index)] = true;
                    }
                }
            }
            return layout_vertical(generations, if marriages { 46. } else { 32. }, &photos);
        }
        layout_spaced(generations, if marriages { 26. } else { 10. })
    }

    /// The slot of a person of the tree on show.
    fn slot_of(&self, handle: &str) -> Option<usize> {
        self.pedigree
            .as_ref()?
            .boxes
            .iter()
            .position(|b| b.as_ref().is_some_and(|b| b.card.handle == handle))
    }

    /// The slots from the person searched for down to the centre.
    fn marked_line(&self) -> Vec<usize> {
        self.marked
            .as_ref()
            .and_then(|h| self.slot_of(h))
            .map(Pedigree::line_of)
            .unwrap_or_default()
    }

    /// The person searched for and marked in the tree.
    pub fn marked(&self) -> Option<&str> {
        self.marked.as_deref()
    }

    /// The place of the family around the person's box.
    fn kin_places(&self, pedigree: &Pedigree, root: Slot) -> KinPlaces {
        let (siblings, spouses) = if self.settings.extended {
            (pedigree.siblings.len(), pedigree.spouses.len())
        } else {
            (0, 0)
        };
        kin_places(
            root,
            self.settings.vertical,
            pedigree.children.len(),
            siblings,
            spouses,
        )
    }

    /// The place of all that is drawn, and of the person at the centre, at zoom 1.
    fn content(&self) -> Option<(Slot, Slot)> {
        let pedigree = self.pedigree.as_ref()?;
        if let Some(state) = &self.wheel {
            let mut all = state.wheel.bounds().inflate(CHEVRON + 6.);
            if !pedigree.children.is_empty() {
                all = all.union(&self.wheel_children(&state.wheel, pedigree.children.len()));
            }
            return Some((all, Slot::default()));
        }
        let slots = self.slots();
        let root = *slots.first()?;
        let mut all = slots
            .iter()
            .enumerate()
            .filter(|(i, _)| pedigree.boxes[*i].is_some() || self.is_unknown(*i))
            .fold(root, |all, (_, slot)| all.union(slot))
            .inflate(CHEVRON + 6.);
        let places = self.kin_places(pedigree, root);
        if !pedigree.children.is_empty() {
            all = all.union(&places.children.inflate(CHEVRON + 6.));
        }
        if self.settings.extended {
            if !pedigree.siblings.is_empty() {
                all = all.union(&places.siblings);
            }
            if !pedigree.spouses.is_empty() {
                all = all.union(&places.spouses);
            }
        }
        Some((all, root))
    }

    /// Show the whole tree in the surface; when it is too large to be read, as much of it as the smallest zoom shows, with the person at the centre in sight.
    fn fit(&mut self) {
        let size = self.surface.get().size;
        let (width, height) = (size.width.as_f32(), size.height.as_f32() - HINT_H);
        let Some((all, root)) = self.content() else {
            return;
        };
        if width <= 0. || height <= 0. {
            return;
        }
        let most = if self.wheel.is_some() {
            FIT_ZOOM_WHEEL
        } else {
            FIT_ZOOM
        };
        let z = (width / all.w).min(height / all.h).clamp(MIN_ZOOM, most);
        // Along each side: the middle when all fits, else the person's box as near the middle as leaves no empty room.
        let place = |start: f32, length: f32, person: f32, room: f32| {
            if length * z <= room {
                (room - length * z) / 2. - start * z
            } else {
                (room / 2. - person * z).clamp(room - (start + length) * z, -start * z)
            }
        };
        self.zoom = z;
        self.slide = None;
        self.pan = point(
            px(place(all.x, all.w, root.mid_x(), width)),
            px(place(all.y, all.h, root.mid_y(), height)),
        );
    }

    /// Do what waited for the size of the surface.
    fn do_pending(&mut self, cx: &mut Context<Self>) {
        match self.pending.take() {
            Some(Pending::Fit) => self.fit(),
            Some(Pending::Show(index)) => self.show_slot(index),
            None => return,
        }
        cx.notify();
    }

    /// Slide to the person of a slot, at a zoom where they can be read.
    fn show_slot(&mut self, index: usize) {
        let middle = if let Some(state) = &self.wheel {
            state.wheel.middle_of(index)
        } else {
            self.slots().get(index).map(|s| (s.mid_x(), s.mid_y()))
        };
        let Some((x, y)) = middle else {
            return;
        };
        let size = self.surface.get().size;
        let centre = point(size.width / 2., size.height / 2.);
        let before = self.zoom;
        self.zoom = before.max(READING_ZOOM);
        // The zoom keeps the middle of the surface where it is.
        let from = centre - (centre - self.pan) * (self.zoom / before);
        let to = centre - point(px(x * self.zoom), px(y * self.zoom));
        self.pan = from;
        self.slide = Some(Slide {
            from,
            to,
            since: Instant::now(),
        });
    }

    /// Move the view along its slide, and ask for the next frame until it ends.
    fn follow_slide(&mut self, window: &mut Window) {
        let Some(slide) = self.slide else {
            return;
        };
        let t = (slide.since.elapsed().as_secs_f32() / SLIDE.as_secs_f32()).min(1.);
        let eased = 1. - (1. - t).powi(3);
        self.pan = slide.from + (slide.to - slide.from) * eased;
        if t < 1. {
            window.request_animation_frame();
        } else {
            self.slide = None;
        }
    }

    /// Where the view is going, or is: the pan at the end of its slide.
    pub fn target(&self) -> Point<Pixels> {
        self.slide.map_or(self.pan, |s| s.to)
    }

    /// Whether `index` is an empty slot drawn as an unknown person: a missing parent of a shown person, with "Show unknown people".
    fn is_unknown(&self, index: usize) -> bool {
        let Some(pedigree) = &self.pedigree else {
            return false;
        };
        self.settings.show_unknown
            && index > 0
            && index < pedigree.boxes.len()
            && pedigree.boxes[index].is_none()
            && pedigree.boxes[(index - 1) / 2].is_some()
    }

    /// Enable or disable the menu's editing actions.
    pub fn set_writable(&mut self, writable: bool) {
        self.writable = writable;
    }

    /// Show another tree: all of it when the person or the number of generations changes, and the view as it was after an edit.
    pub fn set_pedigree(&mut self, pedigree: Option<Pedigree>, cx: &mut Context<Self>) {
        let shown = |p: &Option<Pedigree>| {
            p.as_ref()
                .and_then(|p| Some((p.boxes[0].as_ref()?.card.handle.clone(), p.generations)))
        };
        let (before, after) = (shown(&self.pedigree), shown(&pedigree));
        if before != after {
            self.pending = Some(Pending::Fit);
        }
        if before.map(|b| b.0) != after.map(|a| a.0) {
            self.marked = None;
        }
        self.pedigree = pedigree;
        self.menu = None;
        self.make_wheel(cx);
        cx.notify();
    }

    pub fn set_preview(&mut self, preview: Option<PersonSheet>, cx: &mut Context<Self>) {
        self.preview = preview;
        cx.notify();
    }

    pub fn pedigree(&self) -> Option<&Pedigree> {
        self.pedigree.as_ref()
    }

    pub fn preview(&self) -> Option<&PersonSheet> {
        self.preview.as_ref()
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    /// The person of the open action menu.
    pub fn menu(&self) -> Option<&PersonCard> {
        self.menu.as_ref().map(|(card, _)| card)
    }

    /// Zoom in (`factor` > 1) or out, within [`MIN_ZOOM`] and [`MAX_ZOOM`].
    pub fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        let before = self.zoom;
        self.zoom = (before * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        // The middle of the surface stays where it is.
        let size = self.surface.get().size;
        let centre = point(size.width / 2., size.height / 2.);
        self.slide = None;
        self.pan = centre - (centre - self.pan) * (self.zoom / before);
        cx.notify();
    }

    /// Show the whole tree.
    pub fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.pending = Some(Pending::Fit);
        cx.notify();
    }

    /// Open the action menu on a person.
    pub fn open_menu(&mut self, card: PersonCard, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.menu = Some((card, at));
        cx.notify();
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        cx.notify();
    }

    /// A click on a box: one shows the preview, two make the person active.
    pub fn click_box(&mut self, handle: &str, clicks: usize, cx: &mut Context<Self>) {
        self.menu = None;
        if self.marked.as_deref() != Some(handle) {
            self.marked = None;
        }
        if clicks >= 2 {
            cx.emit(TreeEvent::Activate(handle.to_owned()));
        } else {
            cx.emit(TreeEvent::Preview(Some(handle.to_owned())));
        }
    }

    fn generations(&self) -> usize {
        self.pedigree.as_ref().map_or(4, |p| p.generations)
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let generations = self.generations();
        let button = |id: &'static str, label: String, glyph: &'static str, enabled: bool| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .px_2p5()
                .py_0p5()
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(0xd5dadf))
                .bg(rgb(theme::PANEL))
                .text_color(rgb(if enabled { theme::INK } else { theme::LINE }))
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(glyph)
        };
        let print = if self.settings.wheel {
            tr("Print this wheel…")
        } else {
            tr("Print this tree…")
        };
        let fewer = generations > MIN_GENERATIONS;
        let more = generations < MAX_GENERATIONS;
        div()
            .h(px(56.))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px_6()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .bg(rgb(0xfbfbf9))
            .text_size(px(13.))
            .text_color(rgb(colors::TEXT_2))
            .child(
                div()
                    .font_family(fonts::TITLE)
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::INK))
                    .mr_2()
                    .child(tr("Ancestors")),
            )
            .child(self.render_finder(cx))
            .child(tr("Generations"))
            .child(
                button("gen-fewer", tr("One generation fewer"), "−", fewer).on_click(cx.listener(
                    move |_, _, _, cx| {
                        if fewer {
                            cx.emit(TreeEvent::Generations(generations - 1));
                        }
                    },
                )),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(generations.to_string()),
            )
            .child(
                button("gen-more", tr("One generation more"), "+", more).on_click(cx.listener(
                    move |_, _, _, cx| {
                        if more {
                            cx.emit(TreeEvent::Generations(generations + 1));
                        }
                    },
                )),
            )
            .child(div().w(px(6.)))
            .child(tr("Zoom"))
            .child(
                button("zoom-out", tr("Zoom out"), "−", self.zoom > MIN_ZOOM)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1. / 1.2, cx))),
            )
            .child(format!("{:.0} %", self.zoom * 100.))
            .child(
                button("zoom-in", tr("Zoom in"), "+", self.zoom < MAX_ZOOM)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom_by(1.2, cx))),
            )
            .child(
                button("zoom-reset", tr("Show the whole tree"), "⟲", true)
                    .on_click(cx.listener(|this, _, _, cx| this.reset_view(cx))),
            )
            .child(self.render_modes(cx))
            .child(
                div()
                    .id("tree-print")
                    .debug_selector(|| "tree-print".to_owned())
                    .role(Role::Button)
                    .flex_none()
                    .whitespace_nowrap()
                    .aria_label(print.clone())
                    .px_2p5()
                    .py_0p5()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(0xd5dadf))
                    .bg(rgb(theme::PANEL))
                    .text_color(rgb(theme::INK))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .child(print)
                    .on_click(
                        cx.listener(move |_, _, _, cx| cx.emit(TreeEvent::Print(generations))),
                    ),
            )
            .child(
                button("tree-settings", tr("Layout"), "⚙", true)
                    .debug_selector(|| "tree-settings".to_owned())
                    .when(self.settings_open, |d| d.bg(rgb(theme::ACCENT_TINT)))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_settings(cx))),
            )
    }

    /// The choice between the tree and the wheel.
    fn render_modes(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = |id: &'static str, label: String, wheel: bool| {
            let on = self.settings.wheel == wheel;
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .px_2p5()
                .py_0p5()
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(rgb(theme::ACCENT_TINT))
                        .text_color(rgb(theme::ACCENT))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!on, |d| d.hover(|d| d.bg(rgb(theme::HOVER))))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut settings = this.settings;
                    settings.wheel = wheel;
                    this.set_settings(settings, cx);
                }))
        };
        div()
            .ml_auto()
            .flex_none()
            .flex()
            .rounded(px(8.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(0xd5dadf))
            .bg(rgb(theme::PANEL))
            .child(mode("tree-mode-tree", tr("Tree"), false))
            .child(mode("tree-mode-wheel", tr("Wheel"), true))
    }

    /// The settings panel: Gramps' `PedigreeView.config_panel` ("Layout"), with the wheel's options in its place when the wheel is on show, and Saga's extended style. The tree size is the toolbar's generations.
    fn render_settings(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.settings_open {
            return None;
        }
        let s = self.settings;
        let check =
            |id: &'static str, label: String, on: bool, set: fn(&mut TreeSettings, bool)| {
                div()
                    .id(id)
                    .debug_selector(move || id.to_owned())
                    .role(Role::CheckBox)
                    .aria_label(label.clone())
                    .flex()
                    .items_center()
                    .gap_2()
                    .py_1()
                    .cursor_pointer()
                    .child(
                        div()
                            .size(px(16.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.))
                            .border_1()
                            .border_color(rgb(if on { theme::ACCENT } else { 0xb8c0c6 }))
                            .bg(rgb(if on { theme::ACCENT } else { theme::PANEL }))
                            .text_size(px(11.))
                            .text_color(rgb(0xffffff))
                            .when(on, |d| d.child("✓")),
                    )
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut settings = this.settings;
                        set(&mut settings, !on);
                        this.set_settings(settings, cx);
                    }))
            };
        let choice = |id: &'static str, label: String, on: bool, set: fn(&mut TreeSettings)| {
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .px_3()
                .py_1()
                .rounded(px(8.))
                .border_1()
                .border_color(rgb(if on { theme::ACCENT } else { theme::LINE }))
                .bg(rgb(if on { theme::ACCENT_TINT } else { theme::PANEL }))
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut settings = this.settings;
                    set(&mut settings);
                    this.set_settings(settings, cx);
                }))
        };
        let title = |text: String| {
            div()
                .mt_2()
                .text_size(px(12.))
                .text_color(rgb(colors::MUTED_2))
                .child(text)
        };
        let choices = || div().flex().flex_wrap().gap_2();
        let unknown = check(
            "tree-opt-unknown",
            tr("Show unknown people"),
            s.show_unknown,
            |s, v| s.show_unknown = v,
        );
        let panel = div()
            .id("tree-settings-panel")
            .debug_selector(|| "tree-settings-panel".to_owned())
            .role(Role::Dialog)
            .aria_label(tr("Layout"))
            .absolute()
            .top(px(64.))
            .right(px(16.))
            .w(px(310.))
            .flex()
            .flex_col()
            .gap_1()
            .p_4()
            .rounded(px(12.))
            .bg(rgb(theme::PANEL))
            .border_1()
            .border_color(rgb(theme::LINE))
            .shadow_lg()
            .occlude()
            .text_size(px(13.))
            .text_color(rgb(theme::INK))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(tr("Layout")));
        let panel = if s.wheel {
            panel
                .child(title(tr("Shape of the wheel")))
                .child(
                    choices()
                        .child(choice(
                            "wheel-half",
                            tr("Half circle"),
                            !s.full_circle,
                            |s| s.full_circle = false,
                        ))
                        .child(choice(
                            "wheel-full",
                            tr("Full circle"),
                            s.full_circle,
                            |s| s.full_circle = true,
                        )),
                )
                .child(title(tr("Colours")))
                .child(
                    choices()
                        .child(choice(
                            "wheel-lines",
                            tr("One for each line"),
                            s.colors == WheelColors::Lines,
                            |s| s.colors = WheelColors::Lines,
                        ))
                        .child(choice(
                            "wheel-generations",
                            tr("One for each generation"),
                            s.colors == WheelColors::Generations,
                            |s| s.colors = WheelColors::Generations,
                        ))
                        .child(choice(
                            "wheel-genders",
                            tr("Men and women"),
                            s.colors == WheelColors::Genders,
                            |s| s.colors = WheelColors::Genders,
                        )),
                )
                .child(title(tr("What is shown")))
                .child(unknown)
        } else {
            panel
                .child(title(tr("Direction of the tree")))
                .child(
                    choices()
                        .child(choice(
                            "tree-horizontal",
                            tr("Horizontal"),
                            !s.vertical,
                            |s| s.vertical = false,
                        ))
                        .child(choice("tree-vertical", tr("Vertical"), s.vertical, |s| {
                            s.vertical = true
                        })),
                )
                .child(title(tr("What is shown")))
                .child(check(
                    "tree-opt-images",
                    tr("Show images"),
                    s.show_images,
                    |s, v| s.show_images = v,
                ))
                .child(check(
                    "tree-opt-marriage",
                    tr("Show marriage data"),
                    s.show_marriage,
                    |s, v| s.show_marriage = v,
                ))
                .child(unknown)
                .child(check(
                    "tree-opt-tags",
                    tr("Show tags"),
                    s.show_tags,
                    |s, v| s.show_tags = v,
                ))
                .child(title(tr("Tree style")))
                .child(
                    choices()
                        .child(choice(
                            "tree-style-standard",
                            gramps("Standard"),
                            !s.extended,
                            |s| s.extended = false,
                        ))
                        .child(choice(
                            "tree-style-extended",
                            tr("Extended: siblings and spouses"),
                            s.extended,
                            |s| s.extended = true,
                        )),
                )
        };
        Some(
            panel
                .child(title(tr(
                    "The tree size is the number of generations, in the toolbar.",
                )))
                .into_any_element(),
        )
    }

    fn render_box(&self, index: usize, slot: Slot, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pedigree = self.pedigree.as_ref()?;
        let item = pedigree.boxes[index].as_ref()?;
        let z = self.zoom;
        let selected = self
            .preview
            .as_ref()
            .is_some_and(|p| p.card.handle == item.card.handle);
        let root = index == 0;
        let handle = item.card.handle.clone();
        let card = item.card.clone();
        let generation = Pedigree::generation_of(index);
        let photo = self.photo_of(item);
        let tag = item.tag_color.filter(|_| self.settings.show_tags);
        let vertical = self.settings.vertical;
        let title_size = match generation {
            0 => 16.,
            1 => 15.,
            2 => 14.,
            _ => 13.,
        };
        let years = div()
            .flex()
            .items_center()
            .gap(px(5. * z))
            .text_size(px(12. * z))
            .text_color(rgb(colors::MUTED_2))
            .whitespace_nowrap()
            .children(theme::gender_icon(item.card.gender).map(|icon| {
                gpui::svg()
                    .path(crate::ui::assets::icon(icon))
                    .size(px(12. * z))
                    .flex_none()
                    .text_color(rgb(theme::gender_color(item.card.gender)))
            }))
            .child(item.card.years.clone());
        // One line of the name, cut when it is too long.
        let name_line = |text: String, size: f32| {
            div()
                .font_family(fonts::TITLE)
                .text_size(px(size * z))
                .text_color(rgb(theme::INK))
                .whitespace_nowrap()
                .text_ellipsis()
                .child(text)
        };
        let words = div().min_w_0().flex().flex_col();
        let words = if vertical {
            // The given name above the surname: the boxes are narrow.
            let line = |text: &str, size: f32, weight: FontWeight| {
                name_line(text.to_owned(), size)
                    .w_full()
                    .text_center()
                    .line_height(px((size + 4.) * z))
                    .font_weight(weight)
            };
            words
                .w_full()
                .items_center()
                .child(line(&item.given, 12., FontWeight::MEDIUM))
                .child(line(&item.surname, title_size, FontWeight::SEMIBOLD))
                .child(years)
        } else {
            words
                .flex_1()
                .child(
                    name_line(item.card.name.clone(), title_size).font_weight(FontWeight::SEMIBOLD),
                )
                .child(years)
        };
        let dot = div()
            .size(px(7. * z))
            .flex_none()
            .rounded_full()
            .bg(rgb(sourcing_color(item.sourcing)))
            .when(vertical, |d| d.absolute().right(px(6. * z)).top(px(6. * z)));
        Some(
            div()
                .id(SharedString::from(format!("box-{index}")))
                .debug_selector(move || format!("box-{index}"))
                .role(Role::Button)
                .aria_label(format!(
                    "{} {}, {}",
                    item.card.name,
                    item.card.years,
                    sourcing_label(item.sourcing)
                ))
                .absolute()
                .left(px(slot.x * z))
                .top(px(slot.y * z))
                .w(px(slot.w * z))
                .h(px(slot.h * z))
                .flex()
                .items_center()
                .when(vertical, |d| {
                    d.flex_col().justify_center().gap(px(2. * z)).px(px(6. * z))
                })
                .when(!vertical, |d| d.gap(px(8. * z)).px(px(10. * z)))
                .rounded(px(12. * z))
                .bg(rgb(item.fill))
                .border(px(if root || selected { 2. } else { 1. }))
                .border_color(rgb(if root || selected {
                    theme::ACCENT
                } else {
                    item.border
                }))
                .overflow_hidden()
                .cursor_pointer()
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    this.click_box(&handle, event.click_count(), cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_menu(card.clone(), event.position, cx);
                        cx.stop_propagation();
                    }),
                )
                // "Show tags": the colour of the person's first tag, as a band on the left.
                .children(tag.map(|color| {
                    div()
                        .debug_selector(move || format!("box-{index}-tag"))
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(6. * z))
                        .bg(rgb(color))
                }))
                // "Show images": the person's picture.
                .children(photo.map(|path| {
                    let side = if vertical {
                        PHOTO - 4.
                    } else {
                        (slot.h - 14.).max(20.)
                    } * z;
                    div()
                        .debug_selector(move || format!("box-{index}-photo"))
                        .size(px(side))
                        .flex_none()
                        .rounded(px(6. * z))
                        .overflow_hidden()
                        .bg(rgb(0xefe8da))
                        .child(
                            gpui::img(path)
                                .size_full()
                                .object_fit(gpui::ObjectFit::Cover),
                        )
                }))
                .child(words)
                .child(dot)
                .into_any_element(),
        )
    }

    /// A Saga addition: a chevron beside each box of the last generation whose person has parents, which centres the tree on that person to show them. Gramps has only two "Jump to father/mother" arrows for the active person (`PedigreeView.rebuild`).
    fn render_more_ancestors(&self, slots: &[Slot], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        let last = pedigree.generations - 1;
        let vertical = self.settings.vertical;
        let z = self.zoom;
        slots
            .iter()
            .enumerate()
            .filter(|(index, _)| Pedigree::generation_of(*index) == last)
            .filter_map(|(index, slot)| {
                let item = pedigree.boxes[index].as_ref().filter(|b| b.has_parents)?;
                let handle = item.card.handle.clone();
                let (left, top) = if vertical {
                    (slot.mid_x() - CHEVRON / 2., slot.y - CHEVRON - 4.)
                } else {
                    (slot.right() + 4., slot.mid_y() - CHEVRON / 2.)
                };
                Some(
                    chevron(
                        SharedString::from(format!("more-ancestors-{index}")),
                        tr("Show the ancestors of %s").replace("%s", &item.card.name),
                        if vertical { "▴" } else { "▸" },
                        z,
                    )
                    .left(px(left * z))
                    .top(px(top * z))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.click_box(&handle, 2, cx);
                    }))
                    .into_any_element(),
                )
            })
            .collect()
    }

    /// The lines from each person to their parents: to the middle of the gap, along between the parents, then to each. A parent who is not a birth parent has a dashed line. The line of the person searched for is drawn over the others.
    fn render_lines(&self, slots: &[Slot]) -> Vec<AnyElement> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        let z = self.zoom;
        let vertical = self.settings.vertical;
        let line = |at: Slot, color: u32, dashed: bool| {
            let d = div()
                .absolute()
                .left(px(at.x * z))
                .top(px(at.y * z))
                .w(px(at.w * z))
                .h(px(at.h * z));
            if dashed {
                let d = if at.w > at.h {
                    d.border_t_2()
                } else {
                    d.border_l_2()
                };
                d.border_dashed()
                    .border_color(rgb(0x8a939b))
                    .into_any_element()
            } else {
                d.bg(rgb(color)).into_any_element()
            }
        };
        let mut lines = Vec::new();
        for parent in 1..slots.len() {
            let birth = match &pedigree.boxes[parent] {
                Some(b) => b.birth,
                None if self.is_unknown(parent) => true,
                None => continue,
            };
            let [stem, bar, branch] = elbow(slots[(parent - 1) / 2], slots[parent], vertical, 2.);
            lines.push(line(stem, 0xc4ccc8, false));
            lines.push(line(bar, 0xc4ccc8, false));
            lines.push(line(branch, 0xc4ccc8, !birth));
        }
        for parent in self.marked_line() {
            if parent > 0 {
                for stroke in elbow(slots[(parent - 1) / 2], slots[parent], vertical, 3.) {
                    lines.push(line(stroke, theme::ACCENT, false));
                }
            }
        }
        lines
    }

    /// A halo around the person searched for.
    fn render_halo(&self, slots: &[Slot]) -> Option<AnyElement> {
        let at = slots.get(*self.marked_line().first()?)?.inflate(5.);
        let z = self.zoom;
        Some(
            div()
                .debug_selector(|| "tree-halo".to_owned())
                .absolute()
                .left(px(at.x * z))
                .top(px(at.y * z))
                .w(px(at.w * z))
                .h(px(at.h * z))
                .rounded(px(16. * z))
                .bg(rgb(0xb9d6d1))
                .into_any_element(),
        )
    }

    /// "Show unknown people": an empty box for each missing parent of a shown person, as Gramps draws it; a click adds that parent when the tree can be changed.
    fn render_unknown(&self, slots: &[Slot], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        let z = self.zoom;
        let writable = self.writable;
        (1..slots.len().min(pedigree.boxes.len()))
            .filter(|&p| self.is_unknown(p))
            .filter_map(|p| {
                let child = pedigree.boxes[(p - 1) / 2].as_ref()?.card.handle.clone();
                let edit = TreeEdit::parent_at(p);
                let label = match edit {
                    TreeEdit::Father => tr("Add the father"),
                    _ => tr("Add the mother"),
                };
                let slot = slots[p];
                let id = format!("unknown-{p}");
                Some(
                    div()
                        .id(SharedString::from(id.clone()))
                        .debug_selector(move || id.clone())
                        .role(Role::Button)
                        .aria_label(if writable { label } else { gramps("Unknown") })
                        .absolute()
                        .left(px(slot.x * z))
                        .top(px(slot.y * z))
                        .w(px(slot.w * z))
                        .h(px(slot.h * z))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(12. * z))
                        .border(px(1.))
                        .border_dashed()
                        .border_color(rgb(0xb8c0c6))
                        .text_size(px(12. * z))
                        .text_color(rgb(0x9aa5ad))
                        .child(gramps("Unknown"))
                        .when(writable, |d| {
                            d.cursor_pointer()
                                .hover(|d| d.bg(rgb(theme::HOVER)))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    cx.stop_propagation();
                                    cx.emit(TreeEvent::Edit(child.clone(), edit));
                                }))
                        })
                        .into_any_element(),
                )
            })
            .collect()
    }

    /// "Show marriage data": the date of each shown couple's marriage, written on the line between them.
    fn render_marriages(&self, slots: &[Slot]) -> Vec<AnyElement> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        if !self.settings.show_marriage {
            return Vec::new();
        }
        let z = self.zoom;
        (0..slots.len().min(pedigree.boxes.len()))
            .filter_map(|index| {
                let date = pedigree.boxes[index].as_ref()?.parents_marriage.clone()?;
                let father = 2 * index + 1;
                if father >= slots.len() {
                    return None;
                }
                let slot = slots[index];
                let [_, bar, _] = elbow(slot, slots[father], self.settings.vertical, 2.);
                let label = div()
                    .px(px(4. * z))
                    .rounded(px(4. * z))
                    .bg(rgb(theme::BG))
                    .child(format!("⚭ {date}"));
                Some(
                    div()
                        .debug_selector(move || format!("marriage-{index}"))
                        .absolute()
                        // On the line above the person of a vertical tree, beside it otherwise.
                        .map(|d| {
                            if self.settings.vertical {
                                d.left(px((slot.mid_x() - 80.) * z))
                                    .top(px((bar.y - 8.) * z))
                                    .w(px(160. * z))
                                    .flex()
                                    .justify_center()
                            } else {
                                d.left(px((bar.x + 5.) * z))
                                    .top(px((slot.mid_y() - 8.) * z))
                            }
                        })
                        .text_size(px(11. * z))
                        .text_color(rgb(colors::MUTED_2))
                        .whitespace_nowrap()
                        .child(label)
                        .into_any_element(),
                )
            })
            .collect()
    }

    /// Saga's extended style: the person's brothers and sisters above their box, their spouses with the marriage dates under it.
    fn render_kin(&self, root: Slot, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        if !self.settings.extended {
            return Vec::new();
        }
        let z = self.zoom;
        let row = |id: String, card: &PersonCard, note: String, cx: &mut Context<Self>| {
            let handle = card.handle.clone();
            let menu_card = card.clone();
            let selector = id.clone();
            div()
                .id(SharedString::from(id))
                .debug_selector(move || selector.clone())
                .role(Role::Button)
                .aria_label(format!("{} {}", card.name, card.years))
                .h(px((KIN_ROW - 4.) * z))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6. * z))
                .px(px(8. * z))
                .rounded(px(8. * z))
                .bg(rgb(theme::PANEL))
                .border_l(px(3. * z))
                .border_color(rgb(theme::gender_color(card.gender)))
                .text_size(px(13. * z))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    this.click_box(&handle, event.click_count(), cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.open_menu(menu_card.clone(), event.position, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(card.name.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(colors::MUTED_2))
                        .child(note),
                )
        };
        let header = |text: String| {
            div()
                .h(px(18. * z))
                .text_size(px(11. * z))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colors::MUTED_2))
                .child(text)
        };
        let places = self.kin_places(pedigree, root);
        let mut out = Vec::new();
        if !pedigree.siblings.is_empty() {
            let mut column = div()
                .absolute()
                .left(px(places.siblings.x * z))
                .top(px(places.siblings.y * z))
                .w(px(places.siblings.w * z))
                .flex()
                .flex_col()
                .gap(px(4. * z))
                .child(header(format!(
                    "{} · {}",
                    tr("Siblings").to_uppercase(),
                    pedigree.siblings.len()
                )));
            for (i, sibling) in pedigree.siblings.iter().enumerate() {
                column = column.child(row(
                    format!("tree-sibling-{i}"),
                    sibling,
                    sibling.years.clone(),
                    cx,
                ));
            }
            out.push(column.into_any_element());
        }
        if !pedigree.spouses.is_empty() {
            let mut column = div()
                .absolute()
                .left(px(places.spouses.x * z))
                .top(px(places.spouses.y * z))
                .w(px(places.spouses.w * z))
                .flex()
                .flex_col()
                .gap(px(4. * z))
                .child(header(format!(
                    "{} · {}",
                    tr("Spouses").to_uppercase(),
                    pedigree.spouses.len()
                )));
            for (i, spouse) in pedigree.spouses.iter().enumerate() {
                let note = spouse
                    .marriage
                    .as_ref()
                    .map_or_else(|| spouse.card.years.clone(), |d| format!("⚭ {d}"));
                column = column.child(row(format!("tree-spouse-{i}"), &spouse.card, note, cx));
            }
            out.push(column.into_any_element());
        }
        out
    }

    /// The children of the person at the centre, at `at`: in rows, or in a column.
    fn render_children(&self, at: Slot, rows: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pedigree = self.pedigree.as_ref()?;
        if pedigree.children.is_empty() {
            return None;
        }
        let z = self.zoom;
        // A column on the left of the person, or rows under them.
        let mut column = div()
            .absolute()
            .left(px(at.x * z))
            .top(px(at.y * z))
            .w(px(at.w * z))
            .flex()
            .gap(px(4. * z))
            .map(|d| {
                if rows {
                    d.flex_wrap().justify_center()
                } else {
                    d.flex_col()
                }
            })
            .child(
                div()
                    .text_size(px(11. * z))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(colors::MUTED_2))
                    .when(rows, |d| d.w_full().text_center())
                    .child(format!(
                        "{} · {}",
                        gramps("Children").to_uppercase(),
                        pedigree.children.len()
                    )),
            );
        for (c, child) in pedigree.children.iter().enumerate() {
            let handle = child.handle.clone();
            let more_handle = child.handle.clone();
            let card = child.clone();
            let descendants = pedigree.child_has_children.get(c).copied().unwrap_or(false);
            let given = child
                .name
                .split_once(", ")
                .map_or(child.name.as_str(), |(_, g)| g)
                .to_owned();
            let year = child.birth_year.clone();
            column = column.child(
                div()
                    .id(SharedString::from(format!("tree-child-{c}")))
                    .role(Role::Button)
                    .aria_label(format!("{} {}", child.name, child.years))
                    .debug_selector({
                        let id = format!("tree-child-{c}");
                        move || id.clone()
                    })
                    .relative()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(4. * z))
                    .px(px(8. * z))
                    .py(px(4. * z))
                    .rounded(px(8. * z))
                    .bg(rgb(theme::PANEL))
                    .border_l(px(3. * z))
                    .border_color(rgb(theme::gender_color(child.gender)))
                    .text_size(px(13. * z))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        this.click_box(&handle, event.click_count(), cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            this.open_menu(card.clone(), event.position, cx);
                            cx.stop_propagation();
                        }),
                    )
                    // A long given name wraps instead of being cut.
                    .when(rows, |d| d.max_w(px(240. * z)))
                    .child(div().min_w_0().when(!rows, |d| d.flex_1()).child(given))
                    .child(
                        div()
                            .flex_none()
                            .text_color(rgb(colors::MUTED_2))
                            .child(year),
                    )
                    // A Saga addition: a chevron on the left of a child who has children, which centres the tree on them.
                    .when(descendants, |d| {
                        d.child(
                            chevron(
                                SharedString::from(format!("more-descendants-{c}")),
                                tr("Show the descendants of %s").replace("%s", &child.name),
                                if rows { "▾" } else { "◂" },
                                z,
                            )
                            // On its left in the column; after the year in the rows.
                            .map(|d| {
                                if rows {
                                    d.relative().flex_none()
                                } else {
                                    d.left(px(-(CHEVRON + 6.) * z)).top(px(((KIN_ROW
                                        - 4.
                                        - CHEVRON)
                                        / 2.)
                                        * z))
                                }
                            })
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.click_box(&more_handle, 2, cx);
                                },
                            )),
                        )
                    }),
            );
        }
        Some(column.into_any_element())
    }

    /// The boxes of the tree, its lines and the family around the person.
    fn render_tree(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let slots = self.slots();
        let (Some(pedigree), Some(&root)) = (&self.pedigree, slots.first()) else {
            return Vec::new();
        };
        let mut out = self.render_lines(&slots);
        let children = self.kin_places(pedigree, root).children;
        out.extend(self.render_children(children, self.settings.vertical, cx));
        out.extend(self.render_halo(&slots));
        for (index, slot) in slots.iter().enumerate() {
            out.extend(self.render_box(index, *slot, cx));
        }
        out.extend(self.render_unknown(&slots, cx));
        out.extend(self.render_marriages(&slots));
        out.extend(self.render_kin(root, cx));
        out.extend(self.render_more_ancestors(&slots, cx));
        out
    }

    fn render_surface(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_slide(window);
        let under = self
            .wheel
            .as_ref()
            .zip(self.pedigree.as_ref())
            .map(|(state, p)| self.wheel_children(&state.wheel, p.children.len()));
        let mut drawn = if under.is_some() {
            self.render_wheel(window, cx)
        } else {
            self.render_tree(cx)
        };
        if let Some(at) = under {
            drawn.extend(self.render_children(at, true, cx));
        }
        let layer = div()
            .absolute()
            .left(self.pan.x)
            .top(self.pan.y)
            .size_full()
            .children(drawn);
        let (wheel, waits) = (under.is_some(), self.pending.is_some());
        let surface = self.surface.clone();
        let view = cx.entity().downgrade();
        div()
            .id("tree-surface")
            .debug_selector(|| "tree-surface".to_owned())
            .role(Role::Group)
            .aria_label(tr("Ancestor tree"))
            .flex_1()
            .min_w_0()
            .h_full()
            .relative()
            .overflow_hidden()
            .bg(rgb(theme::BG))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    this.slide = None;
                    this.drag = Some((event.position, this.pan));
                    if this.menu.take().is_some() {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    this.drag = None;
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if let Some((start, pan)) = this.drag {
                    if event.pressed_button != Some(MouseButton::Left) {
                        this.drag = None;
                        return;
                    }
                    this.pan = pan + (event.position - start);
                    cx.notify();
                } else if this.wheel.is_some() {
                    this.hover_wedge(event.position, cx);
                }
            }))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(20.));
                if event.modifiers.platform || event.modifiers.control {
                    this.zoom_by(if delta.y > px(0.) { 1.1 } else { 1. / 1.1 }, cx);
                } else {
                    this.slide = None;
                    this.pan += delta;
                    cx.notify();
                }
            }))
            .when(wheel, |d| {
                d.on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                    // The end of a drag is no click.
                    if let ClickEvent::Mouse(mouse) = event {
                        let moved = mouse.up.position - mouse.down.position;
                        if moved.x.abs() > px(4.) || moved.y.abs() > px(4.) {
                            return;
                        }
                    }
                    this.click_wedge(event.position(), event.click_count(), cx);
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, event: &MouseDownEvent, _, cx| {
                        let card = this
                            .wedge_at(event.position)
                            .and_then(|i| this.pedigree.as_ref()?.boxes.get(i)?.as_ref())
                            .map(|b| b.card.clone());
                        if let Some(card) = card {
                            this.open_menu(card, event.position, cx);
                            cx.stop_propagation();
                        }
                    }),
                )
            })
            // Where the surface is; what waited for its size is done after this frame.
            .child(
                canvas(
                    move |bounds, window, cx| {
                        surface.set(bounds);
                        if waits {
                            window.defer(cx, move |_, cx| {
                                let _ = view.update(cx, |this, cx| this.do_pending(cx));
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(layer)
            .child(
                div()
                    .absolute()
                    .left(px(24.))
                    .bottom(px(20.))
                    .px_3()
                    .py_1p5()
                    .rounded(px(12.))
                    .bg(rgb(theme::PANEL))
                    .text_size(px(12.))
                    .text_color(rgb(colors::TEXT_2))
                    .child(tr("Click: preview · Double click: centre on the person · Right click: actions")),
            )
    }

    fn render_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (card, at) = self.menu.clone()?;
        let kin = self
            .pedigree
            .as_ref()
            .and_then(|p| p.kin_of(&card.handle))
            .unwrap_or_default();
        let item = |id: &'static str, label: String, enabled: bool| {
            div()
                .id(id)
                .debug_selector(|| id.to_owned())
                .role(Role::MenuItem)
                .aria_label(label.clone())
                .px_3()
                .py_1p5()
                .rounded(px(7.))
                .text_size(px(13.))
                .text_color(rgb(if enabled { theme::INK } else { 0x9aa5ad }))
                .when(enabled, |d| {
                    d.cursor_pointer().hover(|d| d.bg(rgb(theme::HOVER)))
                })
                .child(label)
        };
        let open = card.handle.clone();
        let centre = card.handle.clone();
        let home = card.handle.clone();
        let menu = div()
            .id("tree-menu")
            .role(Role::Menu)
            .aria_label(card.name.clone())
            .w(px(250.))
            .flex()
            .flex_col()
            .p_1p5()
            .rounded(px(12.))
            .bg(rgb(theme::PANEL))
            .border_1()
            .border_color(rgb(theme::LINE))
            .shadow_lg()
            // Drawn over the tree: a click on the menu must not reach the surface, which closes the menu on mouse down, nor the cards under it.
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_menu(cx)))
            .child(
                div()
                    .px_3()
                    .py_1()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(colors::MUTED_2))
                    .child(card.name.clone()),
            )
            .child(
                item("menu-open", tr("Open the sheet"), true).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.menu = None;
                        cx.emit(TreeEvent::OpenSheet(open.clone()));
                    },
                )),
            )
            .child(
                item("menu-centre", tr("Centre the tree on this person"), true).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.menu = None;
                        cx.emit(TreeEvent::Activate(centre.clone()));
                    }),
                ),
            )
            .child(
                item("menu-home", menu_label("Set _Home Person"), self.writable).when(
                    self.writable,
                    |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            cx.emit(TreeEvent::SetHome(home.clone()));
                        }))
                    },
                ),
            )
            .child(div().my_1().h(px(1.)).bg(rgb(0xeceeec)))
            .children(
                [
                    ("menu-edit", tr("Edit the person"), TreeEdit::Person, true),
                    (
                        "menu-father",
                        tr("Add the father"),
                        TreeEdit::Father,
                        !kin.father,
                    ),
                    (
                        "menu-mother",
                        tr("Add the mother"),
                        TreeEdit::Mother,
                        !kin.mother,
                    ),
                    (
                        "menu-sibling",
                        tr("Add a brother or sister"),
                        TreeEdit::Sibling,
                        kin.parents,
                    ),
                    ("menu-spouse", tr("Add a spouse"), TreeEdit::Spouse, true),
                    ("menu-child", tr("Add a child"), TreeEdit::Child, true),
                ]
                .into_iter()
                .map(|(id, text, edit, possible)| {
                    let handle = card.handle.clone();
                    // A father or mother the person already has is not added again; a sibling needs a parent family.
                    let enabled = self.writable && possible;
                    item(id, text, enabled).when(enabled, |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            cx.emit(TreeEvent::Edit(handle.clone(), edit));
                        }))
                    })
                }),
            );
        Some(
            deferred(anchored().position(at).snap_to_window().child(menu))
                .with_priority(1)
                .into_any_element(),
        )
    }

    fn render_preview(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sheet = self.preview.as_ref()?;
        let handle = sheet.card.handle.clone();
        let centre = handle.clone();
        let at_centre = self.slot_of(&handle) == Some(0);
        // A person as a small card, as in the children's column: the gender bar, the name, the years; a click previews them.
        let person = |id: String, card: &PersonCard, cx: &mut Context<Self>| {
            let handle = card.handle.clone();
            div()
                .id(SharedString::from(id))
                .role(Role::Link)
                .aria_label(format!("{} {}", card.name, card.years))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2p5()
                .py_1p5()
                .rounded(px(8.))
                .bg(rgb(theme::BG))
                .border_l(px(3.))
                .border_color(rgb(theme::gender_color(card.gender)))
                .text_size(px(13.))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::HOVER)))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(TreeEvent::Preview(Some(handle.clone())));
                }))
                .child(
                    div()
                        .min_w_0()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(rgb(theme::INK))
                        .child(card.name.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(rgb(colors::MUTED_2))
                        .child(card.years.clone()),
                )
        };
        let label = |text: String| {
            div()
                .text_size(px(12.))
                .text_color(rgb(colors::MUTED_2))
                .child(text)
        };
        let section = |title: String| div().flex().flex_col().gap_2().child(caption(title));

        let mut facts = section(tr("Facts"));
        for vital in &sheet.vitals {
            let date = if vital.event.date.is_empty() {
                "—".to_owned()
            } else {
                vital.event.date.clone()
            };
            facts = facts.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_baseline()
                            .gap_3()
                            .text_size(px(14.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(vital.kind.clone()),
                            )
                            .child(
                                div()
                                    .text_color(rgb(if vital.event.date.is_empty() {
                                        colors::MUTED_2
                                    } else {
                                        theme::INK
                                    }))
                                    .child(date),
                            ),
                    )
                    .when(!vital.event.place.is_empty(), |d| {
                        d.child(label(vital.event.place.clone()))
                    }),
            );
        }

        let mut family = section(gramps("Family"));
        for (f, parents) in sheet.parents.iter().enumerate() {
            let mut block = div().flex().flex_col().gap_1().child(label(tr("Parents")));
            for (p, parent) in [&parents.father, &parents.mother]
                .into_iter()
                .flatten()
                .enumerate()
            {
                block = block.child(person(format!("pv-par{f}-{p}"), parent, cx));
            }
            family = family.child(block);
        }
        for (u, union) in sheet.unions.iter().enumerate() {
            let mut block = div().flex().flex_col().gap_1();
            if let Some(spouse) = &union.spouse {
                block =
                    block
                        .child(label(tr("Spouse")))
                        .child(person(format!("pv-sp{u}"), spouse, cx));
            }
            if !union.children.is_empty() {
                let mut children = div().flex().flex_col().gap_1().pl_3().child(label(format!(
                    "{} · {}",
                    gramps("Children"),
                    union.children.len()
                )));
                for (c, child) in union.children.iter().enumerate() {
                    children = children.child(person(format!("pv-ch{u}-{c}"), child, cx));
                }
                block = block.child(children);
            }
            family = family.child(block);
        }

        let mut sources = section(tr("Sources"));
        for vital in &sheet.vitals {
            let missing = vital.event.citations.is_empty();
            let text = if missing {
                tr("No source: to be researched")
            } else {
                vital
                    .event
                    .citations
                    .iter()
                    .map(|c| c.text.clone())
                    .collect::<Vec<_>>()
                    .join(" · ")
            };
            sources = sources.child(
                div()
                    .flex()
                    .gap_2()
                    .items_start()
                    .text_size(px(13.))
                    .child(
                        div()
                            .mt(px(6.))
                            .size(px(7.))
                            .flex_none()
                            .rounded_full()
                            .bg(rgb(if missing { colors::NONE } else { theme::ACCENT })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(vital.kind.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .line_clamp(2)
                                    .text_ellipsis()
                                    .text_color(rgb(if missing {
                                        colors::NONE_TEXT
                                    } else {
                                        colors::TEXT_2
                                    }))
                                    .child(text),
                            ),
                    ),
            );
        }
        let rule = || div().h(px(1.)).bg(rgb(0xeceeec));
        Some(
            div()
                .id("tree-preview")
                .role(Role::Complementary)
                .aria_label(sheet.card.name.clone())
                .w(px(340.))
                .flex_none()
                .h_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_4()
                .p_5()
                .bg(rgb(theme::PANEL))
                .border_l_1()
                .border_color(rgb(theme::LINE))
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .items_start()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .font_family(fonts::TITLE)
                                        .text_size(px(19.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(sheet.card.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(rgb(colors::MUTED_2))
                                        .child(format!("{} · {}", sheet.card.years, sheet.saga_id)),
                                )
                                .children(sheet.relationship().map(|(text, of)| {
                                    div()
                                        .text_size(px(12.))
                                        .text_color(rgb(colors::MUTED_2))
                                        .child(format!("{text} {} {}", tr("of"), of.name))
                                })),
                        )
                        .child(
                            div()
                                .id("preview-close")
                                .role(Role::Button)
                                .aria_label(tr("Close the preview"))
                                .size(px(30.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(8.))
                                .bg(rgb(0xf1f3f1))
                                .cursor_pointer()
                                .on_click(
                                    cx.listener(|_, _, _, cx| cx.emit(TreeEvent::Preview(None))),
                                )
                                .child("×"),
                        ),
                )
                .child(
                    div()
                        .id("preview-open")
                        .role(Role::Button)
                        .aria_label(tr("Open the sheet"))
                        .py_2()
                        .flex()
                        .justify_center()
                        .rounded(px(10.))
                        .bg(rgb(theme::ACCENT))
                        .text_color(rgb(theme::PANEL))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .cursor_pointer()
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(TreeEvent::OpenSheet(handle.clone()))
                        }))
                        .child(tr("Open the sheet")),
                )
                .when(!at_centre, |d| {
                    d.child(
                        div()
                            .id("preview-centre")
                            .debug_selector(|| "preview-centre".to_owned())
                            .role(Role::Button)
                            .aria_label(tr("Centre the tree on this person"))
                            .mt(px(-8.))
                            .py_1p5()
                            .flex()
                            .justify_center()
                            .rounded(px(10.))
                            .border_1()
                            .border_color(rgb(0xd5dadf))
                            .text_size(px(13.))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(theme::HOVER)))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(TreeEvent::Activate(centre.clone()))
                            }))
                            .child(tr("Centre the tree on this person")),
                    )
                })
                .child(rule())
                .child(facts)
                .child(rule())
                .child(family)
                .child(rule())
                .child(sources)
                .into_any_element(),
        )
    }
}

impl Render for TreeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The size of the surface is known from the last frame: no frame then shows the new tree out of place.
        if self.pending == Some(Pending::Fit) && self.surface.get().size.width > px(0.) {
            self.pending = None;
            self.fit();
        }
        let body = if self.pedigree.is_some() {
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(self.render_surface(window, cx))
                .children(self.render_preview(cx))
                .into_any_element()
        } else {
            div()
                .flex_1()
                .p_8()
                .text_color(rgb(theme::MUTED))
                .child(tr("No person is selected."))
                .into_any_element()
        };
        div()
            .id("tree-view")
            .role(Role::Main)
            .aria_label(tr("Tree"))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .relative()
            .child(self.render_toolbar(cx))
            .child(body)
            .children(self.render_settings(cx))
            .children(self.render_menu(cx))
    }
}
