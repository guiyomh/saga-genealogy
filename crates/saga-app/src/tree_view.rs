//! The tree view of the D4 mockup and its action menu (D4 bis): the active person's ancestors over a number of generations (`crate::pedigree`), their children on the left, drawn on a surface that pans by drag or scroll and zooms with the buttons or Ctrl and Cmd with the wheel.
//!
//! A click on a box shows the person in the preview on the right (facts, family, sources); a double click makes them the active person and centres the tree on them; a right click opens the action menu. The boxes take Gramps' colours by gender and alive status (`color_graph_box`), and a parent who is not a birth parent is joined by a dashed line, as Gramps' pedigree view draws it. The menu is a plain menu, not the mockup's radial one (`port/notes.md`, M7); its editing actions are enabled with batch 4.

use gpui::{
    AnyElement, ClickEvent, Context, EventEmitter, FontWeight, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, Role, ScrollEvent, SharedString, Window, anchored, deferred,
    div, point, prelude::*, px, rgb,
};
use saga_model::baseobj::Handle;
use saga_usecases::media::MediaPaths;

use crate::i18n::{gramps, tr};
use crate::pedigree::{MAX_GENERATIONS, MIN_GENERATIONS, Pedigree};
use crate::sheet::{PersonCard, PersonSheet};
use crate::sheet_view::{caption, colors, sourcing_color, sourcing_label};
use crate::shell::menu_label;
use crate::thumbnails::Thumbnails;
use crate::tree_settings::TreeSettings;
use crate::{fonts, theme};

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

/// A box's place on the surface, at zoom 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Slot {
    fn mid_y(&self) -> f32 {
        self.y + self.h / 2.
    }
}

/// The width of the children's column, on the left of the person.
const CHILDREN_W: f32 = 190.;
const MARGIN: f32 = 24.;
const COLUMN_GAP: f32 = 30.;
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

/// The size of a box in generation `g`: smaller as the tree goes back, as in the mockup.
fn box_size(generation: usize) -> (f32, f32) {
    match generation {
        0 => (220., 70.),
        1 => (222., 62.),
        2 => (196., 56.),
        3 => (170., 50.),
        _ => (154., 44.),
    }
}

/// The place of every slot of a tree of `generations` generations: each generation is a column, and each box is centred on the span its ancestors take in the last column.
pub fn layout(generations: usize) -> Vec<Slot> {
    layout_spaced(generations, 10.)
}

/// [`layout`] with `gap` between two boxes of the last column: wider when the marriage dates are written between the parents.
pub fn layout_spaced(generations: usize, gap: f32) -> Vec<Slot> {
    let last = generations - 1;
    let row = box_size(last).1 + gap;
    let height = (1usize << last) as f32 * row;
    let mut slots = Vec::with_capacity((1 << generations) - 1);
    let mut x = MARGIN + CHILDREN_W + COLUMN_GAP;
    for generation in 0..generations {
        let (w, h) = box_size(generation);
        let count = 1usize << generation;
        let span = height / count as f32;
        for i in 0..count {
            let mid = MARGIN + span * (i as f32 + 0.5);
            slots.push(Slot {
                x,
                y: mid - h / 2.,
                w,
                h,
            });
        }
        x += w + COLUMN_GAP;
    }
    slots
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
    /// The view's settings (`crate::tree_settings`).
    settings: TreeSettings,
    /// Whether the settings panel is open.
    settings_open: bool,
    /// Where the boxes' pictures are found: the tree's media paths and the thumbnail cache.
    photos: Option<(MediaPaths, Thumbnails)>,
}

impl EventEmitter<TreeEvent> for TreeView {}

impl Default for TreeView {
    fn default() -> Self {
        Self::new()
    }
}

impl TreeView {
    pub fn new() -> Self {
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
        }
    }

    pub fn settings(&self) -> TreeSettings {
        self.settings
    }

    /// Use these settings, without telling the workspace: it gave them.
    pub fn use_settings(&mut self, settings: TreeSettings, cx: &mut Context<Self>) {
        self.settings = settings;
        cx.notify();
    }

    /// Change the settings from the panel: the workspace keeps them.
    pub fn set_settings(&mut self, settings: TreeSettings, cx: &mut Context<Self>) {
        if settings != self.settings {
            self.settings = settings;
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
    fn photo_of(&self, item: &crate::pedigree::PedigreeBox) -> Option<std::path::PathBuf> {
        if !self.settings.show_images {
            return None;
        }
        let (paths, thumbs) = self.photos.as_ref()?;
        crate::document::thumb(paths, thumbs, item.photo.as_ref()?)
    }

    /// The slots of the boxes, with room for the marriage dates when they are shown.
    fn slots(&self) -> Vec<Slot> {
        layout_spaced(
            self.generations(),
            if self.settings.show_marriage {
                26.
            } else {
                10.
            },
        )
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

    /// Show another tree: the view goes back to its origin when the person changes.
    pub fn set_pedigree(&mut self, pedigree: Option<Pedigree>, cx: &mut Context<Self>) {
        let same = self
            .pedigree
            .as_ref()
            .and_then(|p| p.boxes[0].as_ref().map(|b| b.card.handle.clone()))
            == pedigree
                .as_ref()
                .and_then(|p| p.boxes[0].as_ref().map(|b| b.card.handle.clone()));
        if !same {
            self.pan = point(px(0.), px(0.));
        }
        self.pedigree = pedigree;
        self.menu = None;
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
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        cx.notify();
    }

    /// Back to zoom 1 at the origin.
    pub fn reset_view(&mut self, cx: &mut Context<Self>) {
        self.zoom = 1.;
        self.pan = point(px(0.), px(0.));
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
                    .mr_4()
                    .child(tr("Ancestors")),
            )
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
            .child(div().w(px(18.)))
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
                button("zoom-reset", tr("Reset the view"), "⟲", true)
                    .on_click(cx.listener(|this, _, _, cx| this.reset_view(cx))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("tree-print")
                    .debug_selector(|| "tree-print".to_owned())
                    .role(Role::Button)
                    .aria_label(tr("Print this tree…"))
                    .px_2p5()
                    .py_0p5()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(0xd5dadf))
                    .bg(rgb(theme::PANEL))
                    .text_color(rgb(theme::INK))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::HOVER)))
                    .child(tr("Print this tree…"))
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

    /// The settings panel: Gramps' `PedigreeView.config_panel` ("Layout"), with Saga's extended style. The tree size is the toolbar's generations.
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
        let style = |id: &'static str, label: String, extended: bool| {
            let on = s.extended == extended;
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
                    settings.extended = extended;
                    this.set_settings(settings, cx);
                }))
        };
        Some(
            div()
                .id("tree-settings-panel")
                .debug_selector(|| "tree-settings-panel".to_owned())
                .role(Role::Dialog)
                .aria_label(tr("Layout"))
                .absolute()
                .top(px(64.))
                .right(px(16.))
                .w(px(300.))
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
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .mb_1()
                        .child(tr("Layout")),
                )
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
                .child(check(
                    "tree-opt-unknown",
                    tr("Show unknown people"),
                    s.show_unknown,
                    |s, v| s.show_unknown = v,
                ))
                .child(check(
                    "tree-opt-tags",
                    tr("Show tags"),
                    s.show_tags,
                    |s, v| s.show_tags = v,
                ))
                .child(
                    div()
                        .mt_2()
                        .text_size(px(12.))
                        .text_color(rgb(colors::MUTED_2))
                        .child(tr("Tree style")),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(style("tree-style-standard", gramps("Standard"), false))
                        .child(style(
                            "tree-style-extended",
                            tr("Extended: siblings and spouses"),
                            true,
                        )),
                )
                .child(
                    div()
                        .mt_2()
                        .text_size(px(12.))
                        .text_color(rgb(colors::MUTED_2))
                        .child(tr(
                            "The tree size is the number of generations, in the toolbar.",
                        )),
                )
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
        let title_size = match generation {
            0 => 16.,
            1 => 15.,
            2 => 14.,
            _ => 13.,
        };
        Some(
            div()
                .id(SharedString::from(format!("box-{index}")))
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
                .gap(px(8. * z))
                .px(px(10. * z))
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
                    let side = (slot.h - 14.).max(20.) * z;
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
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_family(fonts::TITLE)
                                .text_size(px(title_size * z))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::INK))
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(item.card.name.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5. * z))
                                .text_size(px(12. * z))
                                .text_color(rgb(colors::MUTED_2))
                                .children(theme::gender_icon(item.card.gender).map(|icon| {
                                    gpui::svg()
                                        .path(crate::assets::icon(icon))
                                        .size(px(12. * z))
                                        .flex_none()
                                        .text_color(rgb(theme::gender_color(item.card.gender)))
                                }))
                                .child(item.card.years.clone()),
                        ),
                )
                .child(
                    div()
                        .size(px(7. * z))
                        .flex_none()
                        .rounded_full()
                        .bg(rgb(sourcing_color(item.sourcing))),
                )
                .into_any_element(),
        )
    }

    /// A Saga addition: a chevron beside each box of the last generation whose person has parents, which centres the tree on that person to show them. Gramps has only two "Jump to father/mother" arrows for the active person (`PedigreeView.rebuild`).
    fn render_more_ancestors(&self, slots: &[Slot], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        let last = pedigree.generations - 1;
        let z = self.zoom;
        slots
            .iter()
            .enumerate()
            .filter(|(index, _)| Pedigree::generation_of(*index) == last)
            .filter_map(|(index, slot)| {
                let item = pedigree.boxes[index].as_ref().filter(|b| b.has_parents)?;
                let handle = item.card.handle.clone();
                Some(
                    chevron(
                        SharedString::from(format!("more-ancestors-{index}")),
                        tr("Show the ancestors of %s").replace("%s", &item.card.name),
                        "▸",
                        z,
                    )
                    .left(px((slot.x + slot.w + 4.) * z))
                    .top(px((slot.mid_y() - CHEVRON / 2.) * z))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.click_box(&handle, 2, cx);
                    }))
                    .into_any_element(),
                )
            })
            .collect()
    }

    /// The lines from each person to their parents: across to the middle of the gap, along between the parents, then across to each. A parent who is not a birth parent has a dashed line.
    fn render_lines(&self, slots: &[Slot]) -> Vec<AnyElement> {
        let Some(pedigree) = &self.pedigree else {
            return Vec::new();
        };
        let z = self.zoom;
        let line = |x: f32, y: f32, w: f32, h: f32, dashed: bool| {
            let d = div()
                .absolute()
                .left(px(x * z))
                .top(px(y * z))
                .w(px(w.max(2.) * z))
                .h(px(h.max(2.) * z));
            if dashed {
                let d = if w > h {
                    d.border_t_2()
                } else {
                    d.border_l_2()
                };
                d.border_dashed()
                    .border_color(rgb(0x8a939b))
                    .into_any_element()
            } else {
                d.bg(rgb(0xc4ccc8)).into_any_element()
            }
        };
        let mut lines = Vec::new();
        for (index, slot) in slots.iter().enumerate() {
            if pedigree.boxes[index].is_none() {
                continue;
            }
            let parents: Vec<(Slot, bool)> = [2 * index + 1, 2 * index + 2]
                .into_iter()
                .filter(|p| *p < pedigree.boxes.len())
                .filter_map(|p| match &pedigree.boxes[p] {
                    Some(b) => Some((slots[p], b.birth)),
                    None if self.is_unknown(p) => Some((slots[p], true)),
                    None => None,
                })
                .collect();
            if parents.is_empty() {
                continue;
            }
            let x0 = slot.x + slot.w;
            let mid = x0 + COLUMN_GAP / 2.;
            lines.push(line(x0, slot.mid_y() - 1., mid - x0, 2., false));
            let top = parents
                .iter()
                .map(|(p, _)| p.mid_y())
                .fold(slot.mid_y(), f32::min);
            let bottom = parents
                .iter()
                .map(|(p, _)| p.mid_y())
                .fold(slot.mid_y(), f32::max);
            lines.push(line(mid - 1., top, 2., bottom - top, false));
            for (parent, birth) in parents {
                lines.push(line(mid, parent.mid_y() - 1., parent.x - mid, 2., !birth));
            }
        }
        lines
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
                let edit = if p % 2 == 1 {
                    TreeEdit::Father
                } else {
                    TreeEdit::Mother
                };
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
                let mid = slot.x + slot.w + COLUMN_GAP / 2.;
                Some(
                    div()
                        .debug_selector(move || format!("marriage-{index}"))
                        .absolute()
                        .left(px((mid + 4.) * z))
                        .top(px((slot.mid_y() - 8.) * z))
                        .px(px(4. * z))
                        .rounded(px(4. * z))
                        .bg(rgb(theme::BG))
                        .text_size(px(11. * z))
                        .text_color(rgb(colors::MUTED_2))
                        .whitespace_nowrap()
                        .child(format!("⚭ {date}"))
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
        const ROW: f32 = 30.;
        let row = |id: String, card: &PersonCard, note: String, cx: &mut Context<Self>| {
            let handle = card.handle.clone();
            let menu_card = card.clone();
            let selector = id.clone();
            div()
                .id(SharedString::from(id))
                .debug_selector(move || selector.clone())
                .role(Role::Button)
                .aria_label(format!("{} {}", card.name, card.years))
                .h(px((ROW - 4.) * z))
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
        let mut out = Vec::new();
        if !pedigree.siblings.is_empty() {
            let height = 18. + ROW * pedigree.siblings.len() as f32;
            let mut column = div()
                .absolute()
                .left(px(root.x * z))
                .top(px((root.y - 12. - height) * z))
                .w(px(root.w * z))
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
                .left(px(root.x * z))
                .top(px((root.y + root.h + 12.) * z))
                .w(px(root.w * z))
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

    fn render_children(&self, root: Slot, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pedigree = self.pedigree.as_ref()?;
        if pedigree.children.is_empty() {
            return None;
        }
        let z = self.zoom;
        let row = 30.;
        let height = 22. + row * pedigree.children.len() as f32;
        let top = (root.mid_y() - height / 2.).max(MARGIN);
        let mut column = div()
            .absolute()
            .left(px(MARGIN * z))
            .top(px(top * z))
            .w(px(CHILDREN_W * z))
            .flex()
            .flex_col()
            .gap(px(4. * z))
            .child(
                div()
                    .text_size(px(11. * z))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(colors::MUTED_2))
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
            let year = child.years.split('–').next().unwrap_or_default().to_owned();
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
                    .child(div().flex_1().min_w_0().child(given))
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
                                "◂",
                                z,
                            )
                            .left(px(-(CHEVRON + 6.) * z))
                            .top(px(((30. - 4. - CHEVRON) / 2.) * z))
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

    fn render_surface(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let slots = self.slots();
        let mut layer = div()
            .absolute()
            .left(self.pan.x)
            .top(self.pan.y)
            .size_full();
        for line in self.render_lines(&slots) {
            layer = layer.child(line);
        }
        if let Some(children) = self.render_children(slots[0], cx) {
            layer = layer.child(children);
        }
        for (index, slot) in slots.iter().enumerate() {
            if let Some(element) = self.render_box(index, *slot, cx) {
                layer = layer.child(element);
            }
        }
        for element in self.render_unknown(&slots, cx) {
            layer = layer.child(element);
        }
        for element in self.render_marriages(&slots) {
            layer = layer.child(element);
        }
        for element in self.render_kin(slots[0], cx) {
            layer = layer.child(element);
        }
        for chevron in self.render_more_ancestors(&slots, cx) {
            layer = layer.child(chevron);
        }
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
                }
            }))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let delta = event.delta.pixel_delta(px(20.));
                if event.modifiers.platform || event.modifiers.control {
                    this.zoom_by(if delta.y > px(0.) { 1.1 } else { 1. / 1.1 }, cx);
                } else {
                    this.pan += delta;
                    cx.notify();
                }
            }))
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
                                        .child(format!(
                                            "{} · {}",
                                            sheet.card.years, sheet.gramps_id
                                        )),
                                )
                                .children(sheet.relationship.as_ref().map(|(text, of)| {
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = if self.pedigree.is_some() {
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(self.render_surface(cx))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_centres_each_person_on_their_ancestors() {
        let slots = layout(4);
        assert_eq!(slots.len(), 15);
        // The person between their parents, each parent between theirs.
        for index in 0..7 {
            let (father, mother) = (slots[2 * index + 1], slots[2 * index + 2]);
            let middle = (father.mid_y() + mother.mid_y()) / 2.;
            assert!((slots[index].mid_y() - middle).abs() < 0.01, "slot {index}");
            assert!(father.x > slots[index].x + slots[index].w);
        }
        // The last generation does not overlap.
        let last = &slots[7..];
        for pair in last.windows(2) {
            assert!(pair[0].y + pair[0].h <= pair[1].y);
        }
        assert_eq!(layout(MAX_GENERATIONS).len(), 255);
    }
}
