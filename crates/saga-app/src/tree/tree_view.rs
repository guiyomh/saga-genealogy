//! The tree view of the D4 mockup and its action menu (D4 bis): the active person's ancestors over a number of generations (`crate::tree::pedigree`), their children on the left, or the ancestors above and the children under, or a wheel (`wheel`), drawn on a surface that pans by drag or scroll and zooms with the buttons or Ctrl and Cmd with the wheel.
//!
//! A click on a box shows the person in the preview on the right (facts, family, sources); a double click makes them the active person and centres the tree on them; a right click opens the action menu. The boxes take Gramps' colours by gender and alive status (`color_graph_box`), and a parent who is not a birth parent is joined by a dashed line, as Gramps' pedigree view draws it. The menu is a plain menu, not the mockup's radial one (`port/notes.md`, M7); its editing actions are enabled with batch 4.

mod boxes;
mod camera;
mod find;
mod kin;
pub mod layout;
mod menu;
mod preview;
mod toolbar;
pub mod wheel;
mod wheel_view;

use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, ClickEvent, Context, EventEmitter, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, Role, ScrollEvent, SharedString, Window, canvas, div, point, px,
    rgb,
};
use saga_model::baseobj::Handle;
use saga_usecases::media::MediaPaths;

use crate::i18n::tr;
use crate::media::thumbnails::Thumbnails;
use crate::person::card::PersonCard;
use crate::person::sheet::model::PersonSheet;
use crate::tree::pedigree::Pedigree;
use crate::tree::tree_settings::TreeSettings;
use crate::tree::tree_view::camera::Slide;
use crate::tree::tree_view::layout::{Slot, layout_spaced, layout_vertical};
use crate::tree::tree_view::wheel_view::WheelState;
use crate::ui::{colors, theme};

pub use find::Found;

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

    pub fn pedigree(&self) -> Option<&Pedigree> {
        self.pedigree.as_ref()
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
